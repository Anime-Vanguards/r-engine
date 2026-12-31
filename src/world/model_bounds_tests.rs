//! model_bounds.rs against the Luau it stands for (lua/services.luau): the same models, read with the native versions on and off,
//! answer the same bits and charge the work clock the same.

#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::rc::Rc;

use crate::luau::prelude::*;

use crate::{Engine, InstanceId, Options, lua as engine_lua};

/// The lines `source` prints, with the native versions on or off. `Poke(part, name, value)` stores a property past the script
/// API's own limits (a size that is not a number), and `Native(model)` says whether the native version answers for a model. The
/// collector runs only where `collect` has `NextFrame` run it whole.
fn lines(source: &str, native: bool, collect: bool) -> Vec<String> {
    let job = crate::env_track::Job::new([("R_ENGINE_NATIVE_MODEL_BOUNDS", Some(if native { "1" } else { "0" }))]).unwrap();
    let _here = crate::env_track::enter(Some(job));
    let engine: Rc<Engine> = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new().expect("VM");
    // (as a play's client runs its scripts: each instruction is charged)
    engine_lua::modules::interpret_all(&lua, &engine);
    engine_lua::start(&lua, &engine).expect("start");
    // (the Luau versions leave garbage, so on its own the collector runs at other times and frees handles a later read then makes
    // again, at a charge: a play's work clock differs by that alone, some us either way. Held off, or run whole at the same points,
    // it charges both alike)
    lua.gc_running(false).unwrap();
    // (as from a played place's first frame: the frame's first use of a function, its code or a table is charged)
    crate::scheduler::start_cold_tracking(&lua, &engine);
    assert!(engine.state.borrow().sched.cold_tracking);
    let answered = super::model_bounds::ANSWERED.with(std::cell::Cell::get);
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    let id = |value: &LuaValue| -> InstanceId { engine_lua::instance_id(value).expect("an instance") };
    let e = engine.clone();
    let poke = lua.create_action(c"", move |_, input| {
        let part = input.first().cloned().unwrap_or_default();
        let name = LuaValue::argument::<String>(input, 1)?;
        let value = input.get(2).cloned().unwrap_or_default();
        let name = e.reflection.name_id(&name).expect("a property");
        crate::instance::raw_set_silent(&mut e.state.borrow_mut(), &e.reflection, id(&part), name, engine_lua::convert::from_lua(&value));
        Ok(())
    });
    env.raw_put("Poke", poke.unwrap()).unwrap();
    let e = engine.clone();
    let answers = lua.create_scalar(c"", move |_, input| {
        let model = input.first().cloned().unwrap_or_default();
        Ok(!native || super::model_bounds::bounding_box(&e, id(&model)).is_some())
    });
    env.raw_put("Native", answers.unwrap()).unwrap();
    // (a frame's start, as the render step marks it: what the frame touches first costs more)
    let (e, frame) = (engine.clone(), std::cell::Cell::new(1000));
    let next_frame = lua.create_action(c"", move |lua, _| {
        frame.set(frame.get() + 1);
        crate::cost::cold_frame(lua);
        e.state.borrow().sched.touched.borrow_mut().begin_frame(frame.get());
        if collect {
            lua.gc_collect()?;
            lua.gc_running(false).unwrap();
        }
        Ok(())
    });
    env.raw_put("NextFrame", next_frame.unwrap()).unwrap();
    let e = engine.clone();
    let work = lua.create_scalar(c"", move |_, _| Ok(e.state.borrow().sched.work_total()));
    env.raw_put("Work", work.unwrap()).unwrap();
    let function = lua.load_in("=Test", source, &env).expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let Err(message) = call.finish(&lua, &engine) {
        panic!("native {native}: {message}");
    }
    // (the methods ran the native bodies, or none)
    let answered = super::model_bounds::ANSWERED.with(std::cell::Cell::get) - answered;
    assert!(if native { answered > 100 } else { answered == 0 }, "{answered} native answers");
    engine.state.borrow().output.entries.iter().map(|entry| format!("{}: {}", entry.kind, entry.message)).collect()
}

const HELPERS: &str = r#"
    local function Bits(...)
        local Text, Scratch = {}, buffer.create(4)
        for _, Value in { ... } do
            buffer.writef32(Scratch, 0, Value)
            table.insert(Text, string.format("%08x", buffer.readu32(Scratch, 0)))
        end
        return table.concat(Text, " ")
    end
    local function Frame(Value) return Bits(Value:GetComponents()) end
    local function Odd(...)
        for _, Value in { ... } do
            if Value ~= Value then return true end
        end
        return false
    end
    -- (a method's first call in a session makes its function: a native one costs 27 ns more, once)
    local First = Instance.new("Model")
    for _, Method in { "GetPivot", "GetBoundingBox", "GetExtentsSize" } do
        local _ = (First :: any)[Method](First)
    end
    local Left, Switched = 0, not Native(Instance.new("Folder")) -- (Left: the models the native version left to the Luau)
    local function Show(Case, Model)
        local Before = Work()
        local Pivot = Model:GetPivot()
        local Box, Size = Model:GetBoundingBox()
        local Extents = Model:GetExtentsSize()
        local Spent = Work() - Before
        print(Case, "pivot", Frame(Pivot), "box", Frame(Box), Bits(Size.X, Size.Y, Size.Z), "extents", Bits(Extents.X, Extents.Y, Extents.Z), string.format("%.4f", Spent * 1e9))
        if not Native(Model) then
            assert(Odd(Box:GetComponents()) or Odd(Size.X, Size.Y, Size.Z), Case .. ": left to the Luau")
            Left += 1
        end
        -- (what each call costs in a new frame, and what a script then pays for its own reads, which the call's first touches decide)
        for _, Method in { "GetPivot", "GetBoundingBox", "GetExtentsSize" } do
            NextFrame()
            Before = Work()
            local _ = (Model :: any)[Method](Model)
            local Called = Work()
            -- (its neighbours in the same frame, some of which the Luau pricing function is shared with)
            local _ = (Model :: any):GetBoundingBox(), (Model :: any):GetPivot(), Model:GetScale()
            Model:PivotTo(Model:GetPivot())
            for _, Item in Model:GetDescendants() do
                local _ = Item.Name, Item.Parent, Item:IsA("BasePart") and (Item :: any).CFrame
            end
            local Read = Work()
            assert(Called > Before and Read > Called, "nothing was charged")
            print(Case, Method, string.format("%.4f ns then reads %.4f", (Called - Before) * 1e9, (Read - Called) * 1e9))
        end
    end
    local Rng = Random.new(7)
    local function Turn() return CFrame.Angles(Rng:NextNumber(-4, 4), Rng:NextNumber(-4, 4), Rng:NextNumber(-4, 4)) end
    local function Part(Parent, Class)
        local New = Instance.new(Class or "Part")
        New.Size = Vector3.new(Rng:NextNumber(0.05, 30), Rng:NextNumber(0.05, 30), Rng:NextNumber(0.05, 30))
        New.CFrame = CFrame.new(Rng:NextNumber(-900, 900), Rng:NextNumber(-900, 900), Rng:NextNumber(-900, 900)) * Turn()
        New.Parent = Parent
        return New
    end
    local function Model(Parent) local New = Instance.new("Model") New.Parent = Parent return New end
"#;

fn same(cases: &str) -> Vec<String> {
    let source = format!("{HELPERS}\n{cases}");
    let [held, collected] = [false, true].map(|collect| {
        let (native, luau) = (lines(&source, true, collect), lines(&source, false, collect));
        for (native, luau) in native.iter().zip(&luau) {
            assert_eq!(native, luau, "collecting {collect}");
        }
        assert_eq!(native.len(), luau.len());
        native
    });
    assert_ne!(held, collected, "the collector freed no handle a read made again");
    held
}

#[test]
fn pivots_and_boxes_are_the_luau_versions_to_the_bit() {
    let lines = same(
        r#"
        for _, World in { false, true } do
            local Under = if World then workspace else nil
            local Case = if World then "world " else "loose "
            Show(Case .. "empty", Model(Under))
            local Folders = Model(Under)
            Instance.new("Folder", Folders)
            Show(Case .. "no parts", Folders)

            local One = Model(Under)
            local Only = Part(One)
            Show(Case .. "one part", One)
            Only.CFrame *= CFrame.new(0.1, 3, -7) * Turn()
            Show(Case .. "moved", One)
            Only.Size *= 1.7
            Show(Case .. "resized", One)
            Part(One)
            Show(Case .. "joined", One)
            Only.Parent = nil
            Show(Case .. "left", One)

            local Deep = Model(Under)
            for Index = 1, 12 do
                local Inner = Model(if Index % 3 == 0 then Deep else Instance.new("Folder", Deep))
                for _ = 1, Index % 4 do Part(Part(Inner, if Index % 2 == 0 then "WedgePart" else "Part"), "MeshPart") end
                if Index % 5 == 0 then Inner.WorldPivot = Turn() + Vector3.new(Index, 2, 3) end
                Show(Case .. "inner " .. Index, Inner)
            end
            Show(Case .. "nested", Deep)

            local Primary = Part(Deep.Folder)
            Deep.PrimaryPart = Primary
            Show(Case .. "primary", Deep)
            Primary.PivotOffset = CFrame.new(1, -2, 0.3) * Turn()
            Show(Case .. "primary with an offset", Deep)
            Deep.WorldPivot = Turn() + Vector3.new(5, 6, 7)
            Show(Case .. "primary, pivot written", Deep)
            Deep.PrimaryPart = nil
            Show(Case .. "primary gone", Deep)

            local Stored = Model(Under)
            for _ = 1, 5 do Part(Stored) end
            Stored.WorldPivot = Turn() + Vector3.new(-40, 0.001, 1e5)
            Show(Case .. "world pivot", Stored)
            Stored:PivotTo(Turn() + Vector3.new(3, 3, 3))
            Show(Case .. "pivoted", Stored)
            Stored:ScaleTo(0.37)
            Show(Case .. "scaled", Stored)
            local Copy = Stored:Clone()
            Copy:ScaleTo(2.5)
            Copy.Parent = Deep
            Show(Case .. "clone", Copy)
            Show(Case .. "holding the clone", Deep)

            local Level = Model(Under)
            for Index = 1, 3 do Part(Level).CFrame = CFrame.new(Index, 0, -0) end
            Show(Case .. "unturned", Level)
        end
        local Twice = Model(workspace)
        local A, B = Part(Twice), Part(Twice)
        B.Size, B.CFrame = A.Size, A.CFrame * CFrame.new(0, 50, 0)
        Show("equal ground", Twice)
        Show("a world model", Part(Instance.new("WorldModel")).Parent)
        local Clock = Work()
        A.PivotOffset = CFrame.new(3, 0.2, -1) * Turn()
        for _, Item in { A, B, Part(nil, "MeshPart"), Instance.new("Tool") } do
            print("pivot of", Item.ClassName, Frame(Item:GetPivot()), Frame(Item.GetPivot(Item)), string.format("%.4f", (Work() - Clock) * 1e9))
        end
        print(pcall(function() return Twice.GetBoundingBox(workspace.Parent) end))
        print(pcall(function() return (Twice :: any).GetBoundingBox() end))
        print(pcall(function() return Frame(Twice:GetPivot(1, 2, 3)) end))
        print(debug.info(Twice.GetBoundingBox, "sna"), select('#', Twice:GetExtentsSize()), select('#', Twice:GetBoundingBox()))
        "#,
    );
    assert!(lines.len() > 60, "{}", lines.len());
}

#[test]
fn sizes_and_places_that_are_no_numbers_answer_as_the_luau_does() {
    let lines = same(
        r#"
        local Nan, Inf = 0 / 0, math.huge
        local Odd = { Nan, -Nan, Inf, -Inf, 0, -0, 1e-42, 3e38, 2 }
        for Seed = 1, 160 do
            local Subject = Model()
            for Index = 1, Seed % 4 + 1 do
                local Piece = Part(Subject)
                local function Pick() return Odd[Rng:NextInteger(1, #Odd)] end
                if (Seed + Index) % 2 == 0 then Poke(Piece, "Size", Vector3.new(Pick(), Pick(), Pick())) end
                if (Seed + Index) % 3 == 0 then Poke(Piece, "CFrame", CFrame.new(Pick(), Pick(), Pick()) * Turn()) end
                if Seed % 7 == 0 and Index == 1 then Subject.PrimaryPart = Piece end
            end
            if Seed % 11 == 0 then Poke(Subject, "WorldPivotData", CFrame.new(Nan, 1, Inf)) end
            Show("odd " .. Seed, Subject)
        end
        -- (an answer that is not a number is the Luau's, the others are native: both kinds are among these)
        assert(if Switched then Left > 20 and Left < 140 else Left == 0, tostring(Left))
        "#,
    );
    assert_eq!(lines.len(), 640);
}

/// A PrimaryPart of another class than a part (only a file holds one) is left to the Luau, as is anything that is no Model.
#[test]
fn what_the_native_version_does_not_know_is_left_to_the_luau() {
    let engine = Engine::new(Options::default()).unwrap();
    let (model, folder) = {
        let mut state = engine.state.borrow_mut();
        let mut make = |class: &str| crate::instance::create_named(&mut state, &engine.reflection, engine.reflection.class_id(class).unwrap(), class);
        let (model, folder) = (make("Model"), make("Folder"));
        let primary = engine.reflection.name_id("PrimaryPart").unwrap();
        crate::instance::raw_set_silent(&mut state, &engine.reflection, model, primary, crate::value::Value::Instance(folder));
        (model, folder)
    };
    assert!(super::model_bounds::bounding_box(&engine, model).is_none());
    assert!(super::model_bounds::pivot(&engine, model).is_none());
    assert!(super::model_bounds::pivot(&engine, folder).is_none());
}
