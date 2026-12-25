#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInAnim as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;

#[test]
fn easing_matches_the_luau_curves() {
    assert_eq!(ease(0.0, "Quad", "Out"), 0.0);
    assert_eq!(ease(1.0, "Quad", "Out"), 1.0);
    assert_eq!(ease(0.5, "Linear", "In"), 0.5);
    assert_eq!(ease(0.5, "Quad", "Out"), 0.75);
    assert_eq!(ease(0.25, "Quad", "InOut"), 0.125);
    assert_eq!(round_half_away(-2.5), -3.0);
    assert_eq!(lerp_offset(0, 5, 0.5), 3);
}

/// The recorded strings of every kind (tools/parity/probes/studio_tween_info_strings.luau)
#[test]
fn a_text_gives_a_tween_info_its_numbers_in_order() {
    for (text, fields) in [
        (" ", (1.0, 0.0, 0.0, false)),
        ("\n", (1.0, 0.0, 0.0, false)),
        (".5", (0.5, 0.0, 0.0, false)),
        ("5.", (5.0, 0.0, 0.0, false)),
        ("+3", (3.0, 0.0, 0.0, false)),
        ("1e2", (100.0, 0.0, 0.0, false)),
        ("0x10", (16.0, 0.0, 0.0, false)),
        ("inf", (0.0, 0.0, 0.0, false)),
        ("nan", (0.0, 0.0, 0.0, false)),
        ("2x", (2.0, 0.0, 0.0, false)),
        (" 2 ", (2.0, 0.0, 0.0, false)),
        ("2  3", (2.0, 3.0, 0.0, false)),
        ("2, 3", (2.0, 0.0, 0.0, false)),
        ("2 3 4 5 1 7", (2.0, 3.0, 4.0, true)),
        ("2 0 1 5 1 0.25", (2.0, 0.0, 1.0, true)),
        ("2 Sine In 5 true 0.25", (2.0, 0.0, 0.0, false)),
        ("2 5 true 0.25", (2.0, 5.0, 0.0, false)),
        ("x x", (0.0, 0.0, 0.0, false)),
        ("Time:2", (0.0, 0.0, 0.0, false)),
    ] {
        assert_eq!(text_fields(text.as_bytes()), fields, "{text:?}");
    }
}

#[test]
fn coerce_fast_matches_assign_bit_for_bit_on_float_edges() {
    let engine = Engine::new(crate::Options::default()).expect("engine");
    let lua = Lua::new();
    crate::lua::start(&lua, &engine).expect("start");
    let reflection = &engine.reflection;
    let check_num = |class_name: &str, prop_name: &str, cases: &[f64]| {
        let class = reflection.class_id(class_name).expect(class_name);
        let name = reflection.name_id(prop_name).expect(prop_name);
        let Member::Property { property: Some(prop_id), setter: false, write: WriteGate::Open, .. } = engine.resolve_member(class, name) else {
            panic!("{class_name}.{prop_name} expected plain writable property");
        };
        let fast = FastWrite { class, prop_id, plan: write_plan(&engine, class, name) };
        let key = LuaValue::String(lua.create_string(prop_name).expect("key"));
        let (id_fast, id_plain) = {
            let mut state = engine.state.borrow_mut();
            (core::create(&mut state, reflection, class), core::create(&mut state, reflection, class))
        };
        for &x in cases {
            let fast_res = coerce_fast(&engine, id_fast, name, Kind::Number, &fast, Value::Number(x)).map(|v| {
                script_set_property_planned(&engine, id_fast, name, v, &fast.plan);
            });
            let plain_res = assign(&lua, &engine, id_plain, &key, &LuaValue::Number(x));
            assert_eq!(fast_res.is_ok(), plain_res.is_ok(), "{class_name}.{prop_name} ok mismatch on {x:?}");
            if fast_res.is_ok() {
                let state = engine.state.borrow();
                let vf = state.dom.raw_get(id_fast, name).and_then(Value::as_number).unwrap_or(0.0);
                let vp = state.dom.raw_get(id_plain, name).and_then(Value::as_number).unwrap_or(0.0);
                let xb = x.to_bits();
                assert_eq!(vf.to_bits(), vp.to_bits(), "{class_name}.{prop_name} bits mismatch on {x:?} ({xb:#x}): fast={vf:?} plain={vp:?}");
            }
        }
    };
    let edges = [-0.0, 0.0, 1e-12, -1e-12, 0.5, -0.5, 2.5, -2.5, 10.0, 11.0, -1.0, f64::NAN, -f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e30, -1e30];
    check_num("Sound", "Volume", &edges);
    check_num("SoundGroup", "Volume", &edges);
    check_num("NumberValue", "Value", &edges);
    check_num("IntValue", "Value", &edges);
    check_num("UIScale", "Scale", &edges);
    check_num("UIAspectRatioConstraint", "AspectRatio", &edges);
}

fn assert_indexes_consistent(tweens: &Tweens) {
    let mut seen_displaced = rustc_hash::FxHashSet::default();
    for &id in &tweens.displaced {
        assert!(seen_displaced.insert(id), "duplicate displaced tween {id:?}");
        assert!(tweens.data.get(&id).is_some_and(|data| data.displaced), "displaced tween {id:?} missing flag");
    }
    let mut total_indexed = 0usize;
    for (&target, bucket) in &tweens.active_by_target {
        if let TargetTweens::Many(list) = bucket {
            assert!(list.len() >= 2, "TargetTweens::Many should hold at least 2 tweens, found {}", list.len());
        }
        for (pos, &tween) in bucket.as_slice().iter().enumerate() {
            let data = tweens.data.get(&tween).expect("indexed tween in data");
            assert_eq!(data.target, Some(target), "indexed tween {tween:?} target mismatch");
            assert!(data.active_pos.is_some(), "indexed tween {tween:?} must be active");
            assert_eq!(data.target_pos, pos, "indexed tween {tween:?} target_pos mismatch");
            total_indexed += 1;
        }
    }
    assert_eq!(total_indexed, tweens.active.len(), "active_by_target count must match active len");
    for (pos, &tween) in tweens.active.iter().enumerate() {
        let data = tweens.data.get(&tween).expect("active tween in data");
        assert_eq!(data.active_pos, Some(pos), "active tween {tween:?} active_pos mismatch");
        let target = data.target.expect("active tween has target");
        let slice = tweens.active_by_target.get(&target).expect("target bucket").as_slice();
        assert_eq!(slice.get(data.target_pos).copied(), Some(tween));
    }
    for (&id, data) in &tweens.data {
        assert_eq!(data.displaced, seen_displaced.contains(&id), "tween {id:?} displaced flag mismatch");
        if data.active_pos.is_none() {
            assert!(!tweens.active.contains(&id), "inactive tween {id:?} still in active");
            if let Some(target) = data.target
                && let Some(bucket) = tweens.active_by_target.get(&target)
            {
                assert!(!bucket.as_slice().contains(&id), "inactive tween {id:?} still in active_by_target");
            }
        }
    }
    for (&(target, prop), &owner) in &tweens.owners {
        let data = tweens.data.get(&owner).expect("owner tween must still exist in data");
        assert_eq!(data.target, Some(target), "owner {owner:?} target mismatch");
        assert!(data.properties.iter().any(|p| p.name == prop), "owner {owner:?} does not own {prop}");
    }
}

fn run_chunk(lua: &Lua, engine: &Rc<Engine>, source: &str) {
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        core::create_named(&mut state, &engine.reflection, class, "TweenIndexTest")
    };
    let env = crate::lua::modules::environment(lua, engine, script).expect("env");
    let function = lua.load(source).set_name("=TweenIndexTest").set_environment(env).into_function().expect("compile");
    let call = crate::lua::globals::call(lua, engine, function, LuaMultiValue::new()).expect("call");
    if let crate::lua::globals::CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("test script failed: {message}");
    }
    call.finish(lua, engine).expect("finish");
}

/// The per-target active index, displaced flag, and targeted GC ownership cleanup preserve exact
/// TweenService and GuiObject:Tween* semantics across promotion/demotion, partial overrides,
/// same-frame multi-displacement, pause/replay, and garbage collection.
#[test]
fn active_by_target_displaced_and_owners_stay_in_sync_across_edge_cases() {
    let engine = Engine::new(crate::Options { mode: "play".into(), ..crate::Options::default() }).expect("engine");
    let lua = Lua::new();
    crate::lua::start(&lua, &engine).expect("start");
    let shared = engine.tweens.clone();

    // Phase 1: One -> Many(4) -> middle swap_remove -> demote back to One -> empty, plus GuiObject override checks
    run_chunk(
        &lua,
        &engine,
        r#"
            local TweenService = game:GetService("TweenService")
            local RS = game:GetService("ReplicatedStorage")
            local Frame = Instance.new("Frame")
            Frame.Parent = RS
            local Out, Linear = Enum.EasingDirection.Out, Enum.EasingStyle.Linear
            local Info = TweenInfo.new(0.2, Linear, Out)

            -- Promote target bucket: One -> Many(4) with distinct properties and empty goals
            local T1 = TweenService:Create(Frame, Info, { BackgroundTransparency = 0.5 })
            local T2 = TweenService:Create(Frame, Info, { Rotation = 90 })
            local T3 = TweenService:Create(Frame, Info, {})
            local T4 = TweenService:Create(Frame, Info, {})
            T1:Play()
            T2:Play()
            T3:Play()
            T4:Play()

            -- GuiObject:TweenPosition with override=false must see the active tweens on Frame
            assert(Frame:TweenPosition(UDim2.fromOffset(10, 20), Out, Linear, 0.2, false) == false)

            -- Pause and replay T2 (tests unlist + re-index inside Many without duplicating)
            T2:Pause()
            T2:Play()

            -- Cancel T1 and T3 so the next step unlists them from the middle of Many
            T1:Cancel()
            T3:Cancel()

            -- Keep references in _G for inspection across phases
            _G.Frame = Frame
            _G.T2 = T2
            _G.T4 = T4
            "#,
    );
    assert_indexes_consistent(&shared.borrow());
    assert_eq!(shared.borrow().active.len(), 4);
    assert!(matches!(shared.borrow().active_by_target.values().next(), Some(TargetTweens::Many(list)) if list.len() == 4));

    // Step one frame: T1 and T3 leave active (Many(4) -> Many(2)), T2 and T4 stay active
    crate::scheduler::run_until(&lua, &engine, 0.05).unwrap();
    assert_indexes_consistent(&shared.borrow());
    assert_eq!(shared.borrow().active.len(), 2);

    // Cancel T4 so Many(2) demotes cleanly back to One(T2) on next step
    run_chunk(&lua, &engine, "_G.T4:Cancel()");
    crate::scheduler::run_until(&lua, &engine, 0.08).unwrap();
    assert_indexes_consistent(&shared.borrow());
    assert_eq!(shared.borrow().active.len(), 1);
    assert!(matches!(shared.borrow().active_by_target.values().next(), Some(TargetTweens::One(_))));

    // Let T2 finish -> active and active_by_target both become empty, then GuiObject:TweenPosition succeeds
    crate::scheduler::run_until(&lua, &engine, 0.35).unwrap();
    assert_indexes_consistent(&shared.borrow());
    assert!(shared.borrow().active.is_empty());
    assert!(shared.borrow().active_by_target.is_empty());

    run_chunk(
        &lua,
        &engine,
        r#"
            local Frame = _G.Frame
            local Out, Linear = Enum.EasingDirection.Out, Enum.EasingStyle.Linear
            local Log = {}
            local function Cb(Name) return function(Status) table.insert(Log, Name .. ":" .. Status.Name) end end
            assert(Frame:TweenPosition(UDim2.fromOffset(50, 60), Out, Linear, 0.1, false, Cb("p1")) == true)
            assert(Frame:TweenPosition(UDim2.fromOffset(90, 90), Out, Linear, 0.1, false, Cb("p2")) == false)
            assert(Frame:TweenPosition(UDim2.fromOffset(70, 80), Out, Linear, 0.1, true, Cb("p3")) == true)
            _G.GuiLog = Log
            "#,
    );
    assert_indexes_consistent(&shared.borrow());
    crate::scheduler::run_until(&lua, &engine, 0.55).unwrap();
    assert_indexes_consistent(&shared.borrow());
    run_chunk(
        &lua,
        &engine,
        r#"
            assert(_G.Frame.Position == UDim2.fromOffset(70, 80))
            assert(table.concat(_G.GuiLog, ",") == "p1:Canceled,p3:Completed", table.concat(_G.GuiLog, ","))
            "#,
    );

    // Phase 2: Same-frame multi-displacement ping-pong + partial override + callback re-displacement
    run_chunk(
        &lua,
        &engine,
        r#"
            local TweenService = game:GetService("TweenService")
            local Info = TweenInfo.new(0.1, Enum.EasingStyle.Linear)
            local P = Instance.new("Part")
            local Events = {}
            local function Track(Label, Tw)
                Tw.Completed:Connect(function(State) table.insert(Events, Label .. ":" .. State.Name) end)
                return Tw
            end
            local A = Track("A", TweenService:Create(P, Info, { Transparency = 0.2 }))
            local B = Track("B", TweenService:Create(P, Info, { Transparency = 0.4 }))
            local C = Track("C", TweenService:Create(P, Info, { Transparency = 0.6 }))
            -- A displaced by B -> A replayed (displacing B while A already displaced) -> C displaces A again
            A:Play()
            B:Play()
            A:Play()
            C:Play()

            -- Partial override: Multi owns Transparency + Reflectance on P2; taking Reflectance alone keeps Multi active
            local P2 = Instance.new("Part")
            local Multi = Track("M", TweenService:Create(P2, Info, { Transparency = 0.5, Reflectance = 0.5 }))
            local R1 = Track("R1", TweenService:Create(P2, Info, { Reflectance = 0.9 }))
            local T1 = Track("T1", TweenService:Create(P2, Info, { Transparency = 0.9 }))
            Multi:Play()
            R1:Play()
            _G.P = P
            _G.P2 = P2
            _G.A, _G.B, _G.C = A, B, C
            _G.Multi, _G.R1, _G.T1 = Multi, R1, T1
            _G.Events = Events
            "#,
    );
    assert_indexes_consistent(&shared.borrow());
    assert_eq!(shared.borrow().displaced.len(), 2, "A and B should each appear once in displaced");

    // Now take Multi's remaining property (Transparency) so Multi is displaced too
    run_chunk(&lua, &engine, "_G.T1:Play()");
    assert_indexes_consistent(&shared.borrow());
    assert_eq!(shared.borrow().displaced.len(), 3);

    crate::scheduler::run_until(&lua, &engine, 0.75).unwrap();
    assert_indexes_consistent(&shared.borrow());
    run_chunk(
        &lua,
        &engine,
        r#"
            assert(_G.A.PlaybackState == Enum.PlaybackState.Cancelled)
            assert(_G.B.PlaybackState == Enum.PlaybackState.Cancelled)
            assert(_G.C.PlaybackState == Enum.PlaybackState.Completed)
            assert(_G.Multi.PlaybackState == Enum.PlaybackState.Cancelled)
            assert(_G.R1.PlaybackState == Enum.PlaybackState.Completed)
            assert(_G.T1.PlaybackState == Enum.PlaybackState.Completed)
            assert(table.concat(_G.Events, ",") == "A:Cancelled,B:Cancelled,M:Cancelled,T1:Completed,R1:Completed,C:Completed", table.concat(_G.Events, ","))
            "#,
    );

    // Phase 3: Re-displacing a tween inside a Completed callback after displaced flags were cleared
    run_chunk(
        &lua,
        &engine,
        r#"
            local TweenService = game:GetService("TweenService")
            local Info = TweenInfo.new(0.1, Enum.EasingStyle.Linear)
            local P = Instance.new("Part")
            local X = TweenService:Create(P, Info, { Transparency = 0.1 })
            local Y = TweenService:Create(P, Info, { Transparency = 0.2 })
            local Z = TweenService:Create(P, Info, { Transparency = 0.3 })
            local ReDisplaced = 0
            local Conn
            Conn = X.Completed:Connect(function(State)
                if State == Enum.PlaybackState.Cancelled then
                    ReDisplaced += 1
                    if ReDisplaced == 1 then
                        X:Play()
                        Z:Play()
                    else
                        Conn:Disconnect()
                    end
                end
            end)
            X:Play()
            Y:Play()
            _G.ReDisplaced = function() return ReDisplaced end
            _G.XYZ = { P, X, Y, Z }
            "#,
    );
    assert_indexes_consistent(&shared.borrow());
    crate::scheduler::run_until(&lua, &engine, 1.0).unwrap();
    assert_indexes_consistent(&shared.borrow());
    run_chunk(&lua, &engine, "assert(_G.ReDisplaced() == 2, 'X should be cancelled twice across consecutive steps')");

    // Phase 4: Targeted owners cleanup on GC preserves active/overriding owners and leaks nothing
    run_chunk(
        &lua,
        &engine,
        r#"
            _G.Frame, _G.T2, _G.T4, _G.GuiLog = nil, nil, nil, nil
            _G.P, _G.P2, _G.A, _G.B, _G.C, _G.Multi, _G.R1, _G.T1, _G.Events = nil, nil, nil, nil, nil, nil, nil, nil, nil
            _G.ReDisplaced, _G.XYZ = nil, nil

            local TweenService = game:GetService("TweenService")
            local Short = TweenInfo.new(0.01, Enum.EasingStyle.Linear)
            local Long = TweenInfo.new(10.0, Enum.EasingStyle.Linear)
            local KeepTargets = {}
            local KeepTweens = {}
            for i = 1, 150 do
                -- Batch A: finishes and becomes unreachable (should remove its own entries from owners on GC)
                local pA = Instance.new("Part")
                TweenService:Create(pA, Short, { Transparency = 0.5, Reflectance = 0.25 }):Play()
                -- Batch B: old tween overridden by surviving tween (freeing old tween must keep surviving owner!)
                local pB = Instance.new("Part")
                KeepTargets[i] = pB
                TweenService:Create(pB, Short, { Transparency = 0.2 }):Play()
                local survivor = TweenService:Create(pB, Long, { Transparency = 0.8 })
                survivor:Play()
                KeepTweens[i] = survivor
            end
            _G.KeepTargets = KeepTargets
            _G.KeepTweens = KeepTweens
            "#,
    );
    assert_indexes_consistent(&shared.borrow());
    crate::scheduler::run_until(&lua, &engine, 1.05).unwrap();
    for _ in 0..3 {
        lua.gc_collect().unwrap();
        crate::lua::raw::collect(&lua, &engine).unwrap();
    }
    assert_indexes_consistent(&shared.borrow());
    assert_eq!(shared.borrow().owners.len(), 150, "only the 150 surviving tweens' properties should remain in owners");
    assert_eq!(shared.borrow().data.len(), 150, "all 300 finished/displaced unreachable tweens should be freed");

    // Cancel and drop survivors too -> every internal table drains completely to zero
    run_chunk(
        &lua,
        &engine,
        r#"
            for _, tw in _G.KeepTweens do tw:Cancel() end
            _G.KeepTweens = nil
            _G.KeepTargets = nil
            "#,
    );
    crate::scheduler::run_until(&lua, &engine, 1.1).unwrap();
    for _ in 0..3 {
        lua.gc_collect().unwrap();
        crate::lua::raw::collect(&lua, &engine).unwrap();
    }
    assert_indexes_consistent(&shared.borrow());
    let state = shared.borrow();
    assert!(state.data.is_empty() && state.owners.is_empty() && state.active.is_empty() && state.active_by_target.is_empty() && state.displaced.is_empty(),
        "expected all tween tables empty after GC: data={} owners={} active={} by_target={} displaced={}",
        state.data.len(), state.owners.len(), state.active.len(), state.active_by_target.len(), state.displaced.len());
}
