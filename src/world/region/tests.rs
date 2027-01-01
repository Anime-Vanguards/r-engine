#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::super::tests::{run, start, start_play};
use super::{broadphase, query};

/// The Region3 queries as a playing client answers them (Studio 0.748; world/region.rs's notes): the parts of the WorldRoot's
/// own world the spatial index holds, their world-aligned collision boxes against the region's, touching included; CanQuery
/// off alone hides nothing; the ignored instance, ignore list and whitelist with their descendants; maxParts as an int, 20 when
/// nil, none past 0 for all; the argument errors from the last argument to the first.
/// studio_terrain_queries.luau
#[test]
fn only_the_emptiness_of_a_region_sees_the_terrains_cells() {
    let (lua, engine) = start();
    run(
        &lua,
        &engine,
        r#"
            local V, terrain = Vector3.new, workspace.Terrain
            terrain:FillBlock(CFrame.new(32, 2, 32), V(64, 4, 64), Enum.Material.Grass)
            terrain:FillBlock(CFrame.new(132, 2, 32), V(64, 4, 64), Enum.Material.Water)
            local function empty(low, high)
                return workspace:IsRegion3Empty(Region3.new(low, high))
            end
            local inside = Region3.new(V(33, 1, 33), V(35, 3, 35))
            assert(not workspace:IsRegion3Empty(inside) and not workspace:IsRegion3Empty(inside, terrain))
            assert(not workspace:IsRegion3EmptyWithIgnoreList(inside, { terrain }) and not empty(V(133, 1, 33), V(135, 3, 35)))
            assert(#workspace:FindPartsInRegion3(inside) == 0 and #workspace:GetPartBoundsInBox(CFrame.new(34, 2, 34), V(3, 3, 3)) == 0)
            assert(not empty(V(33, 3.99, 33), V(35, 5, 35)) and empty(V(33, 4, 33), V(35, 5, 35)), "the cells' top")
            assert(not empty(V(33, 2, 33), V(33, 2, 33)) and empty(V(32, 2, 33), V(32, 2, 33)), "a point")
            assert(not empty(V(-900, -900, -900), V(900, 900, 900)) and empty(V(65, 1, 1), V(99, 2, 2)))
            assert(not empty(V(35, 3, 35), V(33, 1, 33)) and empty(V(62, 3, 62), V(2, 1, 2)) and empty(V(900, 3, 900), V(-900, 1, -900)), "inside out")
            assert(empty(V(-1e9, -1e9, 0), V(1e9, 1e9, 0)) and empty(V(0, -1e9, -1e9), V(0, 1e9, 1e9)), "a wide plane on a face")
            assert(not empty(V(-1e9, -1e9, 1), V(1e9, 1e9, 1)), "a wide plane through cells")
            local model = Instance.new("WorldModel")
            model.Parent = workspace
            assert(model:IsRegion3Empty(inside), "a WorldModel's world has no Terrain")
            local ok, message = pcall(workspace.GetPartsInPart, workspace, terrain)
            assert(not ok and message == "GetPartsInPart does not support Terrain.", message)
            terrain:Clear()
            assert(workspace:IsRegion3Empty(inside))
        "#,
    );
}

#[test]
fn region3_queries_find_what_a_client_finds() {
    let (lua, engine) = start();
    run(
        &lua,
        &engine,
        r##"
            local function Fails(Message, F, ...)
                local Ok, E = pcall(F, ...)
                if Ok or tostring(E) ~= Message then
                    error(`{Message}: {E}`, 2)
                end
            end
            local function Names(List)
                local Out = {}
                for I, P in List do
                    Out[I] = P.Name
                end
                table.sort(Out)
                return table.concat(Out, " ")
            end
            local function Index(Root)
                (Root or workspace):GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            end
            local Folder = Instance.new("Folder")
            Folder.Parent = workspace
            local function Part(Name, At, Size, Props)
                local P = Instance.new("Part")
                P.Name = Name
                P.Anchored = true
                P.Size = Size or Vector3.new(0.2, 0.2, 0.2)
                P.CFrame = if typeof(At) == "CFrame" then At else CFrame.new(At)
                for K, V in Props or {} do
                    (P :: any)[K] = V
                end
                P.Parent = Folder
                return P
            end
            local Region = Region3.new(Vector3.new(500, 500, 500), Vector3.new(508, 508, 508))
            local Find = workspace.FindPartsInRegion3
            -- a part that just entered the Workspace is not in the spatial index, and these queries take none in
            local Fresh = Part("Fresh", Vector3.new(504, 504, 504))
            assert(#workspace:FindPartsInRegion3(Region) == 0 and workspace:IsRegion3Empty(Region))
            assert(#workspace:FindPartsInRegion3WithIgnoreList(Region, {}) == 0 and #workspace:FindPartsInRegion3(Region) == 0)
            Index()
            assert(Names(workspace:FindPartsInRegion3(Region)) == "Fresh" and not workspace:IsRegion3Empty(Region))
            Fresh.CFrame = CFrame.new(504, 520, 504)
            assert(workspace:IsRegion3Empty(Region), "a moved part counts at once")
            Fresh:Destroy()

            Part("Inside", Vector3.new(504, 504, 504))
            Part("TouchHigh", Vector3.new(509, 504, 504), Vector3.new(2, 2, 2))
            Part("TouchLow", Vector3.new(499, 504, 504), Vector3.new(2, 2, 2))
            -- its box's min is 508.1 - 0.1 in float32, 6e-6 past 508 in double: a client does not find it
            Part("Past", Vector3.new(508.1, 504, 504))
            -- turned, its box reaches 1.414 from its centre: 507.79 and 508.09
            Part("Turned", CFrame.new(509.2, 504, 504) * CFrame.Angles(0, 0, math.rad(45)), Vector3.new(2, 2, 2))
            Part("TurnedAway", CFrame.new(509.5, 504, 504) * CFrame.Angles(0, 0, math.rad(45)), Vector3.new(2, 2, 2))
            -- a ball by its cube (whose corner is in), a cylinder by its length and diameter (0.5 from its axis, not 1.5)
            Part("Ball", Vector3.new(508.8, 508.8, 508.8), Vector3.new(2, 2, 2), { Shape = Enum.PartType.Ball })
            Part("Cylinder", CFrame.new(509.2, 504, 504) * CFrame.Angles(0, 0, math.rad(90)), Vector3.new(4, 3, 1), { Shape = Enum.PartType.Cylinder })
            Part("NoQuery", Vector3.new(503, 503, 503), nil, { CanQuery = false })
            Part("NoCollide", Vector3.new(503, 505, 503), nil, { CanCollide = false })
            Part("Neither", Vector3.new(503, 506, 503), nil, { CanCollide = false, CanQuery = false })
            Part("Clear", Vector3.new(503, 507, 503), nil, { Transparency = 1, CanTouch = false })
            local Model = Instance.new("Model")
            Model.Parent = Folder
            local InModel = Part("InModel", Vector3.new(505, 505, 505))
            InModel.Parent = Model
            local Outside = Part("Outside", Vector3.new(504, 504, 504))
            Outside.Parent = game:GetService("ReplicatedStorage")
            local World = Instance.new("WorldModel")
            World.Parent = workspace
            Part("InWorldModel", Vector3.new(504, 505, 504)).Parent = World
            Index()
            Index(World)
            local All = "Ball Clear InModel Inside NoCollide NoQuery TouchHigh TouchLow Turned"
            assert(Names(workspace:FindPartsInRegion3(Region)) == All, Names(workspace:FindPartsInRegion3(Region)))
            assert(Names(workspace:findPartsInRegion3(Region)) == All)
            assert(Names(World:FindPartsInRegion3(Region)) == "InWorldModel")
            assert(not table.find(workspace:FindPartsInRegion3(Region3.new(-Vector3.one * 1e4, Vector3.one * 1e4), nil, 0), workspace.Terrain))
            -- what each ignores or keeps, with descendants
            assert(Names(workspace:FindPartsInRegion3(Region, Model)) == "Ball Clear Inside NoCollide NoQuery TouchHigh TouchLow Turned")
            assert(Names(workspace:FindPartsInRegion3(Region, Folder)) == "" and workspace:IsRegion3Empty(Region, Folder))
            assert(Names(workspace:FindPartsInRegion3(Region, Outside)) == All and not workspace:IsRegion3Empty(Region, Outside))
            local Ball, Inside = Folder.Ball, Folder.Inside
            assert(Names(workspace:FindPartsInRegion3WithIgnoreList(Region, { Model, nil, Ball })) == "Clear Inside NoCollide NoQuery TouchHigh TouchLow Turned")
            assert(Names(workspace:FindPartsInRegion3WithIgnoreList(Region, { a = Ball } :: any)) == All)
            assert(Names(workspace:FindPartsInRegion3WithWhiteList(Region, { Model, nil, Ball })) == "Ball InModel")
            assert(Names(workspace:FindPartsInRegion3WithWhiteList(Region, {})) == "" and Names(workspace:FindPartsInRegion3WithWhiteList(Region, { workspace })) == All)
            assert(workspace:IsRegion3EmptyWithIgnoreList(Region, { Folder }) and not workspace:IsRegion3EmptyWithIgnoreList(Region, { Model, Ball }))
            -- maxParts, an int: 20 when nil, every part when not past 0
            for I = 1, 25 do
                Part("Extra" .. I, Vector3.new(501 + I * 0.2, 501, 501))
            end
            Index()
            local Count = function(...) return #workspace:FindPartsInRegion3(Region, nil, ...) end
            assert(Count() == 20 and Count(nil) == 20 and Count(0) == 34 and Count(-1) == 34 and Count(1e10) == 34 and Count(0 / 0) == 34)
            assert(Count(1) == 1 and Count(2.5) == 3 and Count(2.4) == 2 and Count(-2.5) == 34 and Count("3") == 3 and Count(" 3.7 ") == 4)
            assert(Count(true) == 1 and Count(false) == 34)
            assert(#workspace:FindPartsInRegion3WithIgnoreList(Region, {}) == 20 and #workspace:FindPartsInRegion3WithWhiteList(Region, { Folder }, 2.5) == 3)
            -- an inverted region keeps its corners: a part reaching past both is found
            local Inverted = Region3.new(Vector3.new(901, 901, 901), Vector3.new(899, 899, 899))
            Part("Big", Vector3.new(900, 900, 900), Vector3.new(20, 20, 20))
            Part("Small", Vector3.new(903, 900, 900), Vector3.new(0.5, 0.5, 0.5))
            Index()
            assert(Names(workspace:FindPartsInRegion3(Inverted)) == "Big")
            -- results
            local Result = workspace:FindPartsInRegion3(Region)
            assert(typeof(Result) == "table" and getmetatable(Result) == nil and typeof(workspace:IsRegion3Empty(Region)) == "boolean")
            -- errors, the last argument checked first
            Fails("Argument 1 missing or nil", Find, workspace)
            Fails("Argument 1 missing or nil", Find, workspace, nil)
            Fails("Unable to cast double to Region3", Find, workspace, 5)
            Fails("Unable to cast Array to Region3", workspace.FindPartsInRegion3WithIgnoreList, workspace, {}, {})
            Fails("Unable to cast CoordinateFrame to Region3", workspace.IsRegion3Empty, workspace, CFrame.new())
            Fails("Unable to cast Region3int16 to Region3", Find, workspace, Region3int16.new())
            Fails("Unable to cast KeyCode to Region3", workspace.IsRegion3EmptyWithIgnoreList, workspace, Enum.KeyCode.A, {})
            Fails("Unable to cast value to Object", Find, workspace, Region, 5)
            Fails("Unable to cast value to Object", workspace.IsRegion3Empty, workspace, 5, 5)
            Fails("Unable to cast string to int", Find, workspace, 5, 5, "x")
            Fails("Unable to cast Instance to int", Find, workspace, Region, nil, workspace)
            Fails("Unable to cast KeyCode to int", workspace.FindPartsInRegion3WithWhiteList, workspace, Region, {}, Enum.KeyCode.A)
            Fails("Argument 2 missing or nil", workspace.FindPartsInRegion3WithIgnoreList, workspace)
            Fails("Argument 2 missing or nil", workspace.IsRegion3EmptyWithIgnoreList, workspace, Region)
            Fails("Argument 1 missing or nil", workspace.FindPartsInRegion3WithIgnoreList, workspace, nil, {})
            Fails("Expected table argument, got nil", workspace.FindPartsInRegion3WithWhiteList, workspace, Region, nil)
            Fails("Expected table argument, got userdata", workspace.FindPartsInRegion3WithWhiteList, workspace, Region, workspace)
            Fails("Expected table argument, got vector", workspace.IsRegion3EmptyWithIgnoreList, workspace, Region, Vector3.one)
            Fails("Unable to cast value to Object", workspace.FindPartsInRegion3WithIgnoreList, workspace, 5, { 5 }, 3)
            Fails("Unable to cast value to Object", workspace.FindPartsInRegion3WithIgnoreList, workspace, Region, { Inside, "Inside" })
            Fails("Expected ':' not '.' calling member function FindPartsInRegion3", Find, nil, Region)
            Fails("Expected ':' not '.' calling member function IsRegion3Empty", workspace.IsRegion3Empty, Inside, Region)
            Folder:Destroy()
            World:Destroy()
            "##,
    );
    assert!(!engine.state.borrow().log_history.iter().any(|entry| entry.text.contains("is not emulated")));
}

/// A WorldModel's own world, as a playing client keeps it (Studio 0.748): outside the Workspace, its parts wait for a spatial
/// query of it (an ArePartsTouchingOthers too) or a physics step, and the Workspace's queries never see them; a part that
/// moves between worlds comes into its new one anew; a WorldModel moved within the DataModel keeps its parts in, one in nil
/// has no world (it finds nothing, and its parts are not in it) and brings them in anew when it comes back.
#[test]
fn region3_queries_see_a_worldmodels_own_world() {
    let (lua, engine) = start_play();
    run(
        &lua,
        &engine,
        r##"
            local function Names(List)
                local Out = {}
                for I, P in List do
                    Out[I] = P.Name
                end
                table.sort(Out)
                return table.concat(Out, " ")
            end
            local function Part(Name, At, Parent, Size)
                local P = Instance.new("Part")
                P.Name = Name
                P.Anchored = true
                P.Size = Size or Vector3.new(0.2, 0.2, 0.2)
                P.CFrame = CFrame.new(At)
                P.Parent = Parent
                return P
            end
            local function Index(Root)
                (Root or workspace):GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            end
            local Region = Region3.new(Vector3.new(500, 500, 500), Vector3.new(508, 508, 508))
            local Holder = Instance.new("Folder")
            Holder.Name = "Holder"
            Holder.Parent = game:GetService("ReplicatedStorage")
            local World = Instance.new("WorldModel")
            World.Parent = Holder
            -- a part made in it waits for its spatial index; its own query takes it in, the Workspace's never see it nor take it in
            local P1 = Part("P1", Vector3.new(504, 504, 504), World)
            assert(#World:FindPartsInRegion3(Region) == 0 and World:IsRegion3Empty(Region) and #workspace:FindPartsInRegion3(Region) == 0)
            Index()
            assert(#World:FindPartsInRegion3(Region) == 0)
            -- and the other way round: a part made in the Workspace waits for the Workspace's index alone
            local W1 = Part("W1", Vector3.new(504, 504, 504), workspace)
            Index(World)
            assert(#workspace:FindPartsInRegion3(Region) == 0)
            Index()
            assert(Names(workspace:FindPartsInRegion3(Region)) == "W1")
            W1:Destroy()
            assert(Names(World:FindPartsInRegion3(Region)) == "P1" and not World:IsRegion3Empty(Region) and #workspace:FindPartsInRegion3(Region) == 0)
            -- moved out of the region and back: at once
            P1.CFrame = CFrame.new(504, 600, 504)
            assert(#World:FindPartsInRegion3(Region) == 0 and World:IsRegion3Empty(Region))
            P1.CFrame = CFrame.new(504, 504, 504)
            assert(Names(World:FindPartsInRegion3(Region)) == "P1")
            -- its ArePartsTouchingOthers takes new parts in too
            Part("P2", Vector3.new(503, 503, 503), World)
            assert(Names(World:FindPartsInRegion3(Region)) == "P1")
            assert(not World:ArePartsTouchingOthers({ P1 }) and Names(World:FindPartsInRegion3(Region)) == "P1 P2")
            -- a part moved in from the Workspace comes into its world anew, and leaves the Workspace's
            local P3 = Part("P3", Vector3.new(505, 505, 505), workspace)
            Index()
            assert(Names(workspace:FindPartsInRegion3(Region)) == "P3")
            P3.Parent = World
            assert(Names(World:FindPartsInRegion3(Region)) == "P1 P2" and #workspace:FindPartsInRegion3(Region) == 0)
            Index(World)
            assert(Names(World:FindPartsInRegion3(Region)) == "P1 P2 P3")
            -- two of its parts touching, which the Workspace does not hold
            local A = Part("A", Vector3.new(700, 700, 700), World, Vector3.new(2, 2, 2))
            local B = Part("B", Vector3.new(700, 701, 700), World, Vector3.new(2, 2, 2))
            assert(World:ArePartsTouchingOthers({ A }) and World:ArePartsTouchingOthers({ A }, 0.999) and not World:ArePartsTouchingOthers({ A }, 1) and not World:ArePartsTouchingOthers({ A, B }))
            local Ok, E = pcall(workspace.ArePartsTouchingOthers, workspace, { A })
            assert(not Ok and E == "All parts passed to ArePartsTouchingOthers must be in the WorldRoot", E)
            -- in nil it has no world; back in the DataModel, its parts come in anew
            World.Parent = nil
            assert(#World:FindPartsInRegion3(Region) == 0 and World:IsRegion3Empty(Region) and not World:ArePartsTouchingOthers({}))
            Ok, E = pcall(World.ArePartsTouchingOthers, World, { A })
            assert(not Ok and E == "All parts passed to ArePartsTouchingOthers must be in the WorldRoot", E)
            World.Parent = Holder
            assert(#World:FindPartsInRegion3(Region) == 0)
            Index(World)
            assert(Names(World:FindPartsInRegion3(Region)) == "P1 P2 P3")
            -- moved into the Workspace, it keeps them, and the Workspace's queries still do not see them
            World.Parent = workspace
            assert(Names(World:FindPartsInRegion3(Region)) == "P1 P2 P3" and #workspace:FindPartsInRegion3(Region) == 0)
            -- a part moved out of it into the Workspace comes into the Workspace's world anew
            P3.Parent = workspace
            assert(#workspace:FindPartsInRegion3(Region) == 0 and Names(World:FindPartsInRegion3(Region)) == "P1 P2")
            Index()
            assert(Names(workspace:FindPartsInRegion3(Region)) == "P3")
            P3:Destroy()
            World:Destroy()
            -- (the physics step takes new parts in: below)
            local Later = Instance.new("WorldModel")
            Later.Name = "Later"
            Later.Parent = Holder
            Part("Q", Vector3.new(504, 504, 504), Later)
            assert(#Later:FindPartsInRegion3(Region) == 0)
            "##,
    );
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step");
    run(
        &lua,
        &engine,
        r##"
            local Holder = game:GetService("ReplicatedStorage").Holder
            assert(#Holder.Later:FindPartsInRegion3(Region3.new(Vector3.new(500, 500, 500), Vector3.new(508, 508, 508))) == 1)
            Holder:Destroy()
            "##,
    );
}

/// A rejected list pays for its entries and error, but leaves the first index walk to a valid query.
#[test]
fn rejected_touching_list_does_not_open_a_worldmodel() {
    let (lua, engine) = start();
    run(
        &lua,
        &engine,
        r##"
            local W = Instance.new("WorldModel")
            W.Parent = game:GetService("ReplicatedStorage")
            shared.World = W
            shared.Inside = Instance.new("Part", W)
            shared.Outside = Instance.new("Part", workspace)
            shared.Folder = Instance.new("Folder", W)
            shared.Nested = Instance.new("Part", Instance.new("WorldModel", W))
        "##,
    );
    broadphase::MODEL_WALKS.with(|walks| walks.set(0));
    run(
        &lua,
        &engine,
        r##"
            local W = shared.World
            local function Reject(List, Message)
                local Ok, Why = pcall(function() W:ArePartsTouchingOthers(List) end)
                assert(not Ok and string.find(Why, Message, 1, true), tostring(Why))
            end
            Reject({ shared.Inside, shared.Folder }, "must be BaseParts")
            Reject({ nil, shared.Inside }, "got a Nil.")
            Reject({ shared.Inside, shared.Outside }, "must be in the WorldRoot")
            Reject({ shared.Inside, shared.Nested }, "must be in the WorldRoot")
        "##,
    );
    let rejected = broadphase::MODEL_WALKS.with(|walks| walks.get());
    run(&lua, &engine, r##"assert(not shared.World:ArePartsTouchingOthers({}))"##);
    assert_eq!(broadphase::MODEL_WALKS.with(|walks| walks.get()), 1);
    run(&lua, &engine, r##"assert(not shared.World:ArePartsTouchingOthers({ shared.Inside }))"##);
    let visits = || broadphase::MODEL_SYNC_VISITS.with(|visits| visits.replace(0));
    visits();
    run(
        &lua,
        &engine,
        r##"
            local W = shared.World
            Instance.new("Part", W)
            local Ok, Why = pcall(function() W:ArePartsTouchingOthers({ shared.Inside, shared.Nested }) end)
            assert(not Ok and string.find(Why, "must be in the WorldRoot", 1, true), tostring(Why))
        "##,
    );
    let synced = visits();
    run(&lua, &engine, r##"assert(shared.World:ArePartsTouchingOthers({ shared.Inside }))"##);
    assert_eq!((rejected, synced, visits()), (0, 0, 1), "cold walks on rejection, pending visits on rejection and on success");
}

/// The trees the queries here walk do work for what changes in their own world (a client keeps an index for each world): a
/// WorldModel's index walks its world when it is first made and not again for writes, attributes or parts made elsewhere
/// (a 2,000-part WorldModel queried 50 times with another part's attribute and position written and a part made between),
/// for a write or a move inside it, or for other WorldModels queried in turn; a WorldModel outside the DataModel makes none;
/// the Workspace's is the broadphase's (no walk of the Workspace), whose walks are given none of a WorldModel's parts in it;
/// ArePartsTouchingOthers' walk stops at the first part touching (a part with 300 stacked on it is given at most 2), and an
/// empty list makes no index.
#[test]
fn region3_queries_follow_their_worlds_and_touching_stops_at_a_touch() {
    let (lua, engine) = start();
    run(
        &lua,
        &engine,
        r##"
            local Store = game:GetService("ReplicatedStorage")
            local function Part(At, Parent, Size)
                local P = Instance.new("Part")
                P.Anchored = true
                P.Size = Size or Vector3.new(2, 2, 2)
                P.CFrame = CFrame.new(At)
                P.Parent = Parent
                return P
            end
            shared.World = Instance.new("WorldModel")
            shared.World.Parent = Store
            for I = 1, 2000 do
                Part(Vector3.new(I % 50 * 3, I // 50 * 3, 0), shared.World)
            end
            shared.Inside = Part(Vector3.new(500, 0, 0), shared.World)
            shared.Worlds = {}
            for I = 1, 10 do
                local W = Instance.new("WorldModel")
                W.Parent = Store
                for J = 1, 10 do
                    Part(Vector3.new(J * 3, 0, 0), W)
                end
                table.insert(shared.Worlds, W)
            end
            shared.Lone = Part(Vector3.new(0, -500, 0), workspace)
            shared.Stacked = Part(Vector3.new(0, 500, 0), workspace)
            for _ = 1, 300 do
                Part(Vector3.new(0, 500.5, 0), workspace)
            end
            local Nested = Instance.new("WorldModel")
            Nested.Parent = workspace
            for I = 1, 500 do
                Part(Vector3.new(I % 20, 800, I // 20), Nested, Vector3.new(0.5, 0.5, 0.5))
            end
            shared.R = Region3.new(Vector3.new(490, -10, -10), Vector3.new(510, 10, 10))
            shared.NestedRegion = Region3.new(Vector3.new(-5, 795, -5), Vector3.new(30, 805, 30))
            -- (everything taken into the spatial index)
            workspace:GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            for _, W in shared.Worlds do
                W:ArePartsTouchingOthers({})
            end
            shared.World:ArePartsTouchingOthers({})
            Nested:ArePartsTouchingOthers({})
            "##,
    );
    assert_eq!(broadphase::MODEL_WALKS.with(|walks| walks.get()), 12, "each WorldModel's world walked once, when its first take-in made its index");
    broadphase::MODEL_WALKS.with(|walks| walks.set(0));
    run(&lua, &engine, r##"for _, W in shared.Worlds do assert(W:IsRegion3Empty(shared.R)) end assert(not shared.World:IsRegion3Empty(shared.R))"##);
    assert_eq!(broadphase::MODEL_WALKS.with(|walks| walks.get()), 0, "and not again");
    broadphase::MODEL_WALKS.with(|walks| walks.set(0));
    run(
        &lua,
        &engine,
        r##"
            for I = 1, 50 do
                shared.Lone:SetAttribute("a", I)
                shared.Lone.Position += Vector3.new(0, 0, 0.1)
                Instance.new("Part").Parent = workspace
                assert(not shared.World:IsRegion3Empty(shared.R))
            end
            -- a write and moves inside it are followed
            shared.Inside.Position = Vector3.new(0, 900, 0)
            assert(shared.World:IsRegion3Empty(shared.R))
            shared.Inside.Position = Vector3.new(500, 0, 0)
            assert(#shared.World:FindPartsInRegion3(shared.R) == 1)
            shared.Inside.Parent = workspace
            assert(shared.World:IsRegion3Empty(shared.R))
            shared.Inside.Parent = shared.World
            shared.World:ArePartsTouchingOthers({})
            assert(#shared.World:FindPartsInRegion3(shared.R) == 1)
            for _ = 1, 3 do
                for _, W in shared.Worlds do
                    assert(W:IsRegion3Empty(shared.R))
                end
            end
            "##,
    );
    assert_eq!(broadphase::MODEL_WALKS.with(|walks| walks.get()), 0, "no WorldModel walked again");
    broadphase::WORKSPACE_WALKS.with(|walks| walks.set(0));
    broadphase::TAKEN.with(|taken| taken.set(0));
    run(&lua, &engine, r##"assert(workspace:IsRegion3Empty(shared.NestedRegion))"##);
    assert_eq!(broadphase::TAKEN.with(|taken| taken.get()), 0, "a WorldModel's parts in the Workspace are not given to its walk");
    broadphase::TAKEN.with(|taken| taken.set(0));
    run(&lua, &engine, r##"assert(workspace:ArePartsTouchingOthers({ shared.Stacked }))"##);
    let taken = broadphase::TAKEN.with(|taken| taken.get());
    assert!(taken <= 2, "the walk stops at the first part touching: given {taken} of 301");
    assert_eq!(broadphase::WORKSPACE_WALKS.with(|walks| walks.get()), 0, "no walk of the Workspace");
    broadphase::MODEL_WALKS.with(|walks| walks.set(0));
    run(&lua, &engine, r##"local W = Instance.new("WorldModel") W.Parent = workspace assert(not W:ArePartsTouchingOthers({}))"##);
    assert_eq!(broadphase::MODEL_WALKS.with(|walks| walks.get()), 1, "an empty list still takes its world in, which makes its index");
    broadphase::MODEL_WALKS.with(|walks| walks.set(0));
    let held = broadphase::worlds(&engine.state.borrow());
    run(
        &lua,
        &engine,
        r##"
            local W = Instance.new("WorldModel")
            local Listed
            for I = 1, 100 do
                local P = Instance.new("Part")
                P.CFrame = CFrame.new(500, I, 0)
                P.Parent = W
                Listed = P
            end
            assert(W:IsRegion3Empty(shared.R) and #W:FindPartsInRegion3(shared.R) == 0)
            local Ok = pcall(W.ArePartsTouchingOthers, W, { Listed })
            assert(not Ok)
            "##,
    );
    assert_eq!(broadphase::MODEL_WALKS.with(|walks| walks.get()), 0, "a WorldModel in nil makes no index");
    assert_eq!(broadphase::worlds(&engine.state.borrow()), held, "nor keeps one");
}

/// A WorldModel's index holds what a walk of its world finds after each kind of change in it (dom.rs WorldLog): parts written
/// (CFrame, Size, Shape, CanCollide, CanQuery), moved in and out (alone, in a Model, from and to the Workspace and a WorldModel
/// inside it), destroyed, cloned in, the inner WorldModel moved out and back, the WorldModel itself in nil and back, and a log
/// that overflowed (5,000 writes), which walks it again once; a child put in place of another and a Folder turned into a
/// WorldModel and back, a part added below it while it is a Folder (from Rust: dom.rs replace_child, set_class), a child put in
/// place of another that keeps its parts, a new Part in place of one of the world's, and a WorldModel holding a child's
/// parts in its place. Its parts wait out of the tree until a query of its world takes them in, also after it comes back
/// into the DataModel. The Workspace's index keeps a WorldModel's parts in it apart and still matches a walk of the
/// Workspace; with every part taken (broadphase.rs SCAN) and with a box that is not finite, the walks are given every part
/// of their own world (beside a WorldModel in the Workspace with a part in the region, one of them with a NaN position).
#[test]
fn a_worldmodels_index_matches_a_walk_of_its_world() {
    let (lua, engine) = start();
    let steps: [&str; 7] = [
        r##"
            local Store = game:GetService("ReplicatedStorage")
            local function Part(Name, At, Parent)
                local P = Instance.new("Part")
                P.Name = Name
                P.Anchored = true
                P.CFrame = CFrame.new(At)
                P.Parent = Parent
                return P
            end
            local World = Instance.new("WorldModel")
            World.Name = "World"
            World.Parent = Store
            local F = Instance.new("Folder")
            F.Name = "F"
            F.Parent = World
            for I = 1, 20 do
                Part("F" .. I, Vector3.new(I * 3, 0, 0), F)
            end
            local M = Instance.new("Model")
            M.Name = "M"
            M.Parent = World
            for I = 1, 10 do
                Part("M" .. I, Vector3.new(I * 3, 10, 0), M)
            end
            local Inner = Instance.new("WorldModel")
            Inner.Name = "Inner"
            Inner.Parent = World
            for I = 1, 5 do
                Part("I" .. I, Vector3.new(I * 3, 20, 0), Inner)
            end
            Part("P0", Vector3.new(0, 30, 0), workspace)
            shared.World, shared.Inner, shared.M = World, Inner, M
            "##,
        r##"
            local F = shared.World.F
            F.F1.CFrame = CFrame.new(1, 2, 3) * CFrame.Angles(0.3, 0.2, 0.1)
            F.F2.Size = Vector3.new(4, 1, 9)
            F.F3.Shape = Enum.PartType.Ball
            F.F4.CanCollide = false
            F.F5.CanQuery = false
            F.F6.Position = Vector3.new(0, 0 / 0, 0)
            "##,
        r##"
            local World, F = shared.World, shared.World.F
            F.F7.Parent = workspace
            workspace.P0.Parent = F
            shared.M.Parent = workspace
            shared.M.Parent = World
            F.F8.Parent = shared.Inner
            shared.Inner.I1.Parent = F
            "##,
        r##"
            local Store = game:GetService("ReplicatedStorage")
            shared.Inner.Parent = Store
            shared.World.F.F9:Destroy()
            shared.M:Clone().Parent = shared.World
            shared.Inner.Parent = shared.World.F
            "##,
        r##"
            shared.World.Parent = nil
            shared.World.F.F10.CFrame += Vector3.new(0, 1, 0)
            shared.World.Parent = game:GetService("ReplicatedStorage")
            shared.Inner.Parent = workspace
            "##,
        r##"
            -- a part written 5,000 times is logged once; 5,000 parts made in it overflow its log
            local P = shared.World.F.F11
            for I = 1, 5000 do
                P.CFrame = CFrame.new(I, 0, 0)
            end
            local Many = Instance.new("Folder")
            Many.Parent = shared.World
            for I = 1, 5000 do
                local Q = Instance.new("Part")
                Q.CFrame = CFrame.new(I, 60, 0)
                Q.Parent = shared.World
                Q.Parent = Many
            end
            Many:Destroy()
            "##,
        r##"
            shared.Inner.Parent = shared.World
            "##,
    ];
    let (mut world, mut inner) = (None, None);
    for (at, step) in steps.iter().enumerate() {
        broadphase::MODEL_WALKS.with(|walks| walks.set(0));
        run(&lua, &engine, step);
        if world.is_none() {
            let state = engine.state.borrow();
            let store = state.dom.find_child(engine.world().game, b"ReplicatedStorage").expect("ReplicatedStorage");
            world = state.dom.find_child(store, b"World");
            inner = world.and_then(|world| state.dom.find_child(world, b"Inner"));
        }
        let (world, inner) = (world.expect("World"), inner.expect("Inner"));
        for model in [world, inner] {
            query::model_index_matches_a_walk(&engine, model).unwrap_or_else(|error| panic!("step {at}: {error}"));
        }
        let walks = broadphase::MODEL_WALKS.with(|walks| walks.get());
        // (made at the first step; walked again after the overflowed log)
        let expected = match at {
            0 => 2,
            // (World left the DataModel and came back, Inner inside it: their indexes went with them, made again)
            4 => 2,
            5 => 1,
            _ => 0,
        };
        assert_eq!(walks, expected, "step {at}: walks of the WorldModels' worlds");
        query::index_matches_a_walk(&engine).unwrap_or_else(|error| panic!("step {at}, the Workspace: {error}"));
    }
    let (world, inner) = (world.expect("World"), inner.expect("Inner"));
    // a child put in place of another, holding its children (dom.rs replace_child, as a project mount does), and a Folder
    // turned into a WorldModel and back (dom.rs set_class), its parts leaving the world and coming back
    run(&lua, &engine, r##"local G = Instance.new("Folder") G.Name = "G" G.Parent = shared.World for I = 1, 4 do local P = Instance.new("Part") P.CFrame = CFrame.new(I, 40, 0) P.Parent = G end"##);
    query::model_index_matches_a_walk(&engine, world).expect("before");
    let (folder, world_model) = (engine.reflection.class_id("Folder").expect("Folder"), engine.reflection.class_id("WorldModel").expect("WorldModel"));
    let (f, g) = {
        let state = engine.state.borrow();
        (state.dom.find_child(world, b"F").expect("F"), state.dom.find_child(world, b"G").expect("G"))
    };
    {
        let mut state = engine.state.borrow_mut();
        let new = state.dom.create(&engine.reflection, folder);
        state.dom.hand_children(f, new);
        state.dom.replace_child(world, f, new);
    }
    query::model_index_matches_a_walk(&engine, world).expect("a child replaced");
    query::model_index_matches_a_walk(&engine, inner).expect("a child replaced, the inner WorldModel");
    engine.state.borrow_mut().dom.set_class(&engine.reflection, g, world_model);
    query::model_index_matches_a_walk(&engine, world).expect("a Folder made a WorldModel");
    query::model_index_matches_a_walk(&engine, g).expect("the Folder made a WorldModel, its own world");
    engine.state.borrow_mut().dom.set_class(&engine.reflection, g, folder);
    query::model_index_matches_a_walk(&engine, world).expect("the WorldModel made a Folder again");
    // while it is a Folder a part goes below it; made a WorldModel again, its index starts over (its log was dropped)
    run(&lua, &engine, r##"local P = Instance.new("Part") P.CFrame = CFrame.new(9, 40, 0) P.Parent = shared.World.G"##);
    engine.state.borrow_mut().dom.set_class(&engine.reflection, g, world_model);
    query::model_index_matches_a_walk(&engine, g).expect("a Folder made a WorldModel again, a part added below it");
    engine.state.borrow_mut().dom.set_class(&engine.reflection, g, folder);
    query::model_index_matches_a_walk(&engine, world).expect("and a Folder again");
    // a child put in place of another that keeps its parts (they leave the world), and a new Part put in place of a part of
    // the world (one of M's: the index takes the new one in, from the log, and drops the old)
    run(&lua, &engine, r##"local H = Instance.new("Folder") H.Name = "H" H.Parent = shared.World for I = 1, 3 do local P = Instance.new("Part") P.Name = "Q" .. I P.CFrame = CFrame.new(I, 50, 0) P.Parent = H end"##);
    query::model_index_matches_a_walk(&engine, world).expect("H made");
    let (h, m, m2) = {
        let state = engine.state.borrow();
        let m = state.dom.find_child(world, b"M").expect("M");
        (state.dom.find_child(world, b"H").expect("H"), m, state.dom.find_child(m, b"M2").expect("M2"))
    };
    {
        let mut state = engine.state.borrow_mut();
        let new = state.dom.create(&engine.reflection, folder);
        state.dom.replace_child(world, h, new);
    }
    query::model_index_matches_a_walk(&engine, world).expect("a child that keeps its parts replaced");
    {
        let part = engine.reflection.class_id("Part").expect("Part");
        let mut state = engine.state.borrow_mut();
        let other = state.dom.create(&engine.reflection, part);
        state.dom.replace_child(m, m2, other);
    }
    query::model_index_matches_a_walk(&engine, world).expect("a part of the world replaced by a new Part");
    // a WorldModel put in place of a child, holding the children handed over to it: their parts leave this world for its
    // own
    run(&lua, &engine, r##"local J = Instance.new("Folder") J.Name = "J" J.Parent = shared.World for I = 1, 3 do local P = Instance.new("Part") P.CFrame = CFrame.new(I, 70, 0) P.Parent = J end"##);
    query::model_index_matches_a_walk(&engine, world).expect("J made");
    {
        let mut state = engine.state.borrow_mut();
        let j = state.dom.find_child(world, b"J").expect("J");
        let new = state.dom.create(&engine.reflection, world_model);
        state.dom.hand_children(j, new);
        state.dom.replace_child(world, j, new);
    }
    query::model_index_matches_a_walk(&engine, world).expect("a WorldModel put in place of a child, holding its parts");
    query::index_matches_a_walk(&engine).expect("the Workspace");
    // the notes' walk of every cell (SCAN), beside a WorldModel in the Workspace holding a part in the region, which its walks
    // never meet
    run(
        &lua,
        &engine,
        r##"
            local function Part(At)
                local P = Instance.new("Part")
                P.Anchored = true
                P.CFrame = CFrame.new(At)
                P.Parent = workspace
                return P
            end
            for I = 1, 5 do
                Part(Vector3.new(2000 + I * 3, 0, 0))
            end
            Part(Vector3.new(2000, 50, 0))
            local Beside = Instance.new("WorldModel")
            Beside.Parent = workspace
            Part(Vector3.new(2009, 0, 0)).Parent = Beside
            Part(Vector3.new(0 / 0, 0, 0)).Parent = Beside
            workspace:GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            shared.Scan = Region3.new(Vector3.new(1995, -5, -5), Vector3.new(2020, 5, 5))
            function shared.Seen()
                local Found = workspace:FindPartsInRegion3(shared.Scan, nil, 0)
                return `{#Found} {workspace:IsRegion3Empty(shared.Scan)} {workspace:ArePartsTouchingOthers({ Found[1] })} {workspace:ArePartsTouchingOthers({ workspace:FindPartsInRegion3(Region3.new(Vector3.new(1995, 45, -5), Vector3.new(2005, 55, 5)))[1] })}`
            end
            shared.Before = shared.Seen()
            assert(shared.Before == "5 false true false", shared.Before)
            "##,
    );
    broadphase::SCAN.with(|scan| scan.set(true));
    run(&lua, &engine, r##"assert(shared.Seen() == shared.Before, shared.Seen())"##);
    broadphase::SCAN.with(|scan| scan.set(false));
}

/// A WorldModel's index takes each changed instance once (dom.rs WorldLog): a chain of 2,000 parts (each in the one before)
/// moved within its world, parented out and built inside costs the next query's sync about the chain's length each time, where
/// each part's walk went down the rest of it; and the index holds what a walk of its world finds after each.
#[test]
fn a_chain_of_parts_that_moves_costs_a_worldmodels_index_its_length() {
    let (lua, engine) = start();
    let visits = || broadphase::MODEL_SYNC_VISITS.with(|visits| visits.replace(0));
    run(
        &lua,
        &engine,
        r##"
            local World = Instance.new("WorldModel")
            World.Name = "World"
            World.Parent = game:GetService("ReplicatedStorage")
            local Holder, Other = Instance.new("Folder"), Instance.new("Folder")
            Holder.Parent, Other.Parent = World, World
            function shared.Chain(Count)
                local First, At = nil, Holder
                for I = 1, Count do
                    local Piece = Instance.new("Part")
                    Piece.Anchored = true
                    Piece.Size = Vector3.new(1, 1, 1)
                    Piece.CFrame = CFrame.new(I * 2, 0, 0)
                    Piece.Parent = At
                    First = First or Piece
                    At = Piece
                end
                return First
            end
            function shared.Count()
                World:ArePartsTouchingOthers({})
                return #World:FindPartsInRegion3(Region3.new(Vector3.new(0, -1, -1), Vector3.new(4002, 1, 1)), nil, 0)
            end
            shared.World, shared.First, shared.Other = World, shared.Chain(2000), Other
            assert(shared.Count() == 2000)
            "##,
    );
    let world = {
        let state = engine.state.borrow();
        let store = state.dom.find_child(engine.world().game, b"ReplicatedStorage").expect("ReplicatedStorage");
        state.dom.find_child(store, b"World").expect("World")
    };
    visits();
    run(&lua, &engine, r##"shared.First.Parent = shared.Other assert(shared.Count() == 2000, "moved within the world")"##);
    let moved = visits();
    query::model_index_matches_a_walk(&engine, world).unwrap();
    run(&lua, &engine, r##"shared.First.Parent = nil assert(shared.Count() == 0, "parented out")"##);
    let out = visits();
    query::model_index_matches_a_walk(&engine, world).unwrap();
    run(&lua, &engine, r##"shared.Chain(2000) assert(shared.Count() == 2000, "built inside")"##);
    let built = visits();
    query::model_index_matches_a_walk(&engine, world).unwrap();
    for (what, visits) in [("moved within the world", moved), ("parented out", out), ("built inside", built)] {
        assert!(visits <= 2 * 2000 + 10, "a chain of 2,000 parts {what}: the next sync looked at {visits} instances");
    }
}

/// An instance that left a WorldModel's world is taken out of its index without a walk of what is below it now (dom.rs
/// logged the parts that left with it one by one), and a sync that walks pays FIND_NODE for each instance it looks at: a
/// Folder moved through 200 WorldModels, each queried once before, sits in all their logs, and given 2,000 Folders outside
/// them all it costs each one's next sync a look, where each sync walked the 2,000 (400,400 instances in all); moved into
/// one of them, the 2,002 it brings cost that one's next query 2,002 FIND_NODE.
#[test]
fn a_folder_that_passed_through_many_worldmodels_costs_them_no_walk_of_what_it_holds() {
    let (lua, engine) = start();
    crate::lua::modules::interpret_all(&lua, &engine);
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step");
    let visits = || broadphase::MODEL_SYNC_VISITS.with(|visits| visits.replace(0));
    run(
        &lua,
        &engine,
        r##"
            local Store = game:GetService("ReplicatedStorage")
            local Region = Region3.new(Vector3.new(-1, -1, -1), Vector3.new(1, 1, 1))
            local Worlds = {}
            for I = 1, 200 do
                local World = Instance.new("WorldModel")
                World.Parent = Store
                assert(#World:FindPartsInRegion3(Region, nil, 0) == 0)
                Worlds[I] = World
            end
            local Passing = Instance.new("Folder")
            for _, World in Worlds do
                Passing.Parent = World
            end
            Passing.Parent = Store
            local Held = Instance.new("Folder")
            for _ = 1, 2000 do
                Instance.new("Folder").Parent = Held
            end
            Held.Parent = Passing
            shared.Worlds, shared.Passing, shared.Region = Worlds, Passing, Region
            "##,
    );
    visits();
    run(&lua, &engine, r##"for _, World in shared.Worlds do assert(#World:FindPartsInRegion3(shared.Region, nil, 0) == 0) end"##);
    let passed = visits();
    assert!(passed <= 400, "200 WorldModels' syncs after a Folder holding 2,000 passed through them looked at {passed} instances");
    run(
        &lua,
        &engine,
        r##"
            local World = shared.Worlds[1]
            local function Once()
                local Start = os.clock()
                assert(#World:FindPartsInRegion3(shared.Region, nil, 0) == 0)
                return (os.clock() - Start) * 1e6
            end
            shared.Passing.Parent = World
            local Moved = Once()
            shared.Paid = Moved - Once()
            "##,
    );
    assert_eq!(visits(), 2002, "the Folder, what it holds and its 2,000 moved into a WorldModel");
    let expected = 2002.0 * crate::cost::FIND_NODE * 1e6;
    run(&lua, &engine, &format!(r##"assert(math.abs(shared.Paid - {expected}) < 0.3, `the walk of 2,002 instances cost {{shared.Paid}} us`)"##));
    for world in 0..2 {
        let model = {
            let state = engine.state.borrow();
            let store = state.dom.find_child(engine.world().game, b"ReplicatedStorage").expect("ReplicatedStorage");
            state.dom.children_of(store).iter().copied().filter(|&child| state.dom.at(child).class == engine.reflection.class_id("WorldModel").expect("WorldModel")).nth(world).expect("a WorldModel")
        };
        query::model_index_matches_a_walk(&engine, model).unwrap();
    }
}

/// A WorldModel's index looks at its world's wait again only when that wait changed other than as its log shows: a query of
/// that world took its parts in, the WorldModel came back into the DataModel, or the physics step ran. Another world's intake
/// leaves it alone, so 1,000 parts waiting in one WorldModel cost nothing to a query of it while another WorldModel's queries
/// take their own parts in.
#[test]
fn another_worlds_intake_leaves_a_worldmodels_wait_alone() {
    let (lua, engine) = start();
    let looks = || broadphase::MODEL_SYNC_VISITS.with(|looks| looks.replace(0));
    run(
        &lua,
        &engine,
        r##"
            local Store = game:GetService("ReplicatedStorage")
            local A, B = Instance.new("WorldModel"), Instance.new("WorldModel")
            A.Name = "A"
            A.Parent, B.Parent = Store, Store
            local Region = Region3.new(Vector3.new(-1, -1, -1), Vector3.new(1, 1, 1))
            assert(#A:FindPartsInRegion3(Region, nil, 0) == 0)
            for _ = 1, 1000 do
                local P = Instance.new("Part")
                P.Anchored = true
                P.Size = Vector3.new(1, 1, 1)
                P.Parent = A
            end
            assert(#A:FindPartsInRegion3(Region, nil, 0) == 0, "waiting")
            function shared.Round()
                local P = Instance.new("Part")
                P.Anchored = true
                P.Parent = B
                B:GetPartBoundsInBox(CFrame.new(), Vector3.one)
                return #A:FindPartsInRegion3(Region, nil, 0)
            end
            shared.A, shared.Store, shared.Region = A, Store, Region
            "##,
    );
    looks();
    run(&lua, &engine, r##"for _ = 1, 20 do assert(shared.Round() == 0, "still waiting") end"##);
    assert!(looks() <= 20, "B's intakes look at B's one new part a round, never at A's wait");
    run(&lua, &engine, r##"shared.A:GetPartBoundsInBox(CFrame.new(), Vector3.one) assert(#shared.A:FindPartsInRegion3(shared.Region, nil, 0) == 1000)"##);
    run(&lua, &engine, r##"shared.A.Parent = nil shared.A.Parent = shared.Store assert(#shared.A:FindPartsInRegion3(shared.Region, nil, 0) == 0, "back from nil")"##);
    looks();
    run(&lua, &engine, r##"for _ = 1, 20 do assert(shared.Round() == 0, "waiting again") end"##);
    assert!(looks() <= 20, "B's intakes leave A's wait alone again");
    let world = {
        let state = engine.state.borrow();
        let store = state.dom.find_child(engine.world().game, b"ReplicatedStorage").expect("ReplicatedStorage");
        state.dom.find_child(store, b"A").expect("A")
    };
    query::model_index_matches_a_walk(&engine, world).unwrap();
}

/// A region whose bounds are finite but whose centre overflows float32 (2e38 to 2e38 along x) finds nothing and walks no
/// part, as a client's finds nothing (its Region3's centre is infinite: measured); one whose size alone overflows (-3e38 to
/// 3e38) still finds what it holds, as a client's does; and ArePartsTouchingOthers for a part at 2e38 walks the parts near
/// it alone (World::visit works a box out from the halves of its bounds).
#[test]
fn a_region_or_a_part_whose_centre_overflows_walks_no_world() {
    let (lua, engine) = start();
    run(
        &lua,
        &engine,
        r##"
            for I = 1, 1000 do
                local P = Instance.new("Part")
                P.Anchored = true
                P.Size = Vector3.one
                P.CFrame = CFrame.new(I % 10 * 2, 3 + I // 10 % 10 * 2, I // 100 * 2)
                P.Parent = workspace
            end
            local O = Instance.new("Part")
            O.Anchored = true
            O.Size = Vector3.one
            O.CFrame = CFrame.new(0.5, 0.5, 0.5)
            O.Parent = workspace
            local Far = Instance.new("Part")
            Far.Anchored = true
            Far.Size = Vector3.new(4, 1, 2)
            Far.CFrame = CFrame.new(2e38, 100, 0)
            Far.Parent = workspace
            workspace:GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            shared.Far = Far
            "##,
    );
    let taken = || broadphase::TAKEN.with(|taken| taken.replace(0));
    taken();
    run(&lua, &engine, r##"local R = Region3.new(Vector3.new(2e38, 0, 0), Vector3.new(2e38, 1, 1)) assert(workspace:IsRegion3Empty(R) and #workspace:FindPartsInRegion3(R, nil, 0) == 0)"##);
    assert_eq!(taken(), 0, "a region whose centre overflows walks no part");
    run(&lua, &engine, r##"assert(not workspace:ArePartsTouchingOthers({ shared.Far }))"##);
    let near = taken();
    assert!(near <= 1, "a part at 2e38 walks the parts near it alone: given {near}");
    run(&lua, &engine, r##"local Found = workspace:FindPartsInRegion3(Region3.new(Vector3.new(-3e38, 0, 0), Vector3.new(3e38, 1, 1)), nil, 0) assert(#Found == 1, #Found)"##);
}

/// A WorldModel freed takes its index, its wait and its change log with it
/// (world/camera_moves.rs's instance_freed hook, dom.rs Dom::free): one made, queried, a part taken in by a query of it,
/// destroyed and collected leaves none of them (its Destroy drops the wait alone).
#[test]
fn a_freed_worldmodel_takes_its_index_and_log_with_it() {
    let (lua, engine) = start();
    run(
        &lua,
        &engine,
        r##"
            local World = Instance.new("WorldModel")
            World.Name = "Gone"
            World.Parent = game:GetService("ReplicatedStorage")
            local P = Instance.new("Part")
            P.Parent = World
            World:IsRegion3Empty(Region3.new(Vector3.new(-1, -1, -1), Vector3.new(1, 1, 1)))
            Instance.new("Part").Parent = World
            World:GetPartBoundsInBox(CFrame.new(), Vector3.one)
            Instance.new("Part").Parent = World
            "##,
    );
    let world = {
        let state = engine.state.borrow();
        let store = state.dom.find_child(engine.world().game, b"ReplicatedStorage").expect("ReplicatedStorage");
        state.dom.find_child(store, b"Gone").expect("Gone")
    };
    {
        let mut state = engine.state.borrow_mut();
        assert!(state.spatial.world(world).is_some(), "an index made");
        assert!(crate::world::broadphase::waiting(&state, world) > 0, "a part waiting");
        assert!(state.dom.world_log(world).is_some(), "a log kept");
    }
    run(&lua, &engine, r##"game:GetService("ReplicatedStorage").Gone:Destroy()"##);
    lua.gc_collect().unwrap();
    lua.gc_collect().unwrap();
    crate::lua::raw::collect(&lua, &engine).unwrap();
    let mut state = engine.state.borrow_mut();
    assert!(state.dom.get(world).is_none(), "the WorldModel freed");
    assert!(state.spatial.world(world).is_none(), "its index dropped");
    assert!(crate::world::broadphase::waiting(&state, world) == 0, "its wait dropped");
    assert!(state.dom.world_log(world).is_none(), "its log dropped");
}

/// A WorldModel's change log keeps the writes of its parts alone (dom.rs WorldLog, the classes Dom::keep_logged_classes
/// names), as the Workspace's keeps those of the parts it indexes: its index reads nothing else, so 100 Values and a Folder
/// written in its world leave the log empty, and a part written is in it.
#[test]
fn a_worldmodels_log_keeps_its_parts_writes_alone() {
    let (lua, engine) = start();
    run(
        &lua,
        &engine,
        r##"
            local World = Instance.new("WorldModel")
            World.Name = "World"
            World.Parent = game:GetService("ReplicatedStorage")
            local P = Instance.new("Part")
            P.Parent = World
            local Values = {}
            for I = 1, 100 do
                local V = Instance.new("StringValue")
                V.Parent = World
                Values[I] = V
            end
            local F = Instance.new("Folder")
            F.Parent = World
            World:IsRegion3Empty(Region3.new(Vector3.new(-1, -1, -1), Vector3.new(1, 1, 1)))
            shared.Values, shared.P, shared.F = Values, P, F
            "##,
    );
    let world = {
        let state = engine.state.borrow();
        let store = state.dom.find_child(engine.world().game, b"ReplicatedStorage").expect("ReplicatedStorage");
        state.dom.find_child(store, b"World").expect("World")
    };
    let logged = || {
        let mut state = engine.state.borrow_mut();
        let log = state.dom.world_log(world).expect("followed");
        (log.moved.len(), log.written.len())
    };
    assert_eq!(logged(), (0, 0), "taken by the query");
    run(&lua, &engine, r##"for I, V in shared.Values do V.Value = tostring(I) end shared.F.Name = "G""##);
    assert_eq!(logged(), (0, 0), "Values and a Folder written");
    run(&lua, &engine, r##"shared.P.CFrame = CFrame.new(5, 0, 0)"##);
    assert_eq!(logged(), (0, 1), "a part written");
    query::model_index_matches_a_walk(&engine, world).unwrap();
}

/// The PlayerMouse's ray and GetLargestCutoffDistance never meet a WorldModel's parts in the Workspace, settled or just made,
/// as a client's do not (measured, Studio 0.748: a wall in a WorldModel in the Workspace between a camera and its focus leaves
/// its cutoff 0 and the mouse's Target nil, where the same wall in the Workspace gives 18 and the wall).
#[test]
fn the_mouse_and_cutoff_rays_never_meet_a_worldmodels_parts() {
    let (lua, engine) = start_play();
    run(
        &lua,
        &engine,
        r##"
            local O = Vector3.new(200, 100, 200)
            local Cam = Instance.new("Camera")
            Cam.Parent = workspace
            Cam.CFrame = CFrame.lookAt(O + Vector3.new(0, 5, 30), O + Vector3.new(0, 5, 0))
            Cam.Focus = CFrame.new(O + Vector3.new(0, 5, 0))
            local WM = Instance.new("WorldModel")
            WM.Parent = workspace
            local function Wall(Parent, At)
                local P = Instance.new("Part")
                P.Anchored = true
                P.Size = Vector3.new(60, 60, 1)
                P.CFrame = At
                P.Parent = Parent
                return P
            end
            local function Cut()
                return string.format("%.3f", Cam:GetLargestCutoffDistance({}))
            end
            -- the control: a Workspace wall
            local W = Wall(workspace, CFrame.new(O + Vector3.new(0, 5, 12)))
            workspace:GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            assert(Cut() == "18.000", Cut())
            W:Destroy()
            -- a WorldModel's wall, just made and then taken in by its own query and the Workspace's
            W = Wall(WM, CFrame.new(O + Vector3.new(0, 5, 12)))
            assert(Cut() == "0.000", Cut())
            WM:GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            workspace:GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            assert(Cut() == "0.000", Cut())
            W:Destroy()
            -- the mouse: a wall along its ray, in the Workspace and in the WorldModel
            local M = game:GetService("Players").LocalPlayer:GetMouse()
            local Ray = M.UnitRay
            local At = CFrame.lookAt(Ray.Origin + Ray.Direction * 40, Ray.Origin + Ray.Direction * 41)
            W = Wall(workspace, At)
            workspace:GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            assert(M.Target == W, tostring(M.Target))
            W:Destroy()
            W = Wall(WM, At)
            assert(M.Target == nil, tostring(M.Target))
            WM:GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            workspace:GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            assert(M.Target == nil, tostring(M.Target))
            "##,
    );
}

/// ArePartsTouchingOthers as a playing client answers it (Studio 0.748): whether a listed part with CanCollide on overlaps a part
/// not listed with CanCollide on by more than overlapIgnored (0.0002 when nil), boxes by their least overlap along a separating
/// axis and balls by their spheres; a gap counts for a negative overlapIgnored only up to 0.3125; parts that just entered count;
/// the argument errors from the last argument to the first, then each entry in turn.
#[test]
fn are_parts_touching_others_follows_a_client() {
    let (lua, engine) = start();
    run(
        &lua,
        &engine,
        r##"
            local function Fails(Message, F, ...)
                local Ok, E = pcall(F, ...)
                if Ok or tostring(E) ~= Message then
                    error(`{Message}: {E}`, 2)
                end
            end
            local Folder = Instance.new("Folder")
            Folder.Parent = workspace
            local Next = 0
            local function Pair(Offset, AProps, BProps, ASize, BSize, Turn)
                Next += 1
                local Base = Vector3.new(800 + 50 * Next, 800, 800)
                local function Make(Name, At, Props, Size)
                    local P = Instance.new("Part")
                    P.Name = Name
                    P.Anchored = true
                    P.Size = Size or Vector3.new(2, 2, 2)
                    P.CFrame = CFrame.new(At)
                    for K, V in Props or {} do
                        (P :: any)[K] = V
                    end
                    P.Parent = Folder
                    return P
                end
                local A = Make("A", Base, AProps, ASize)
                local B = Make("B", Base + Offset, BProps, BSize)
                if Turn then
                    B.CFrame = CFrame.new(Base + Offset) * Turn
                end
                return A, B
            end
            local T = function(List, ...) return workspace:ArePartsTouchingOthers(List, ...) end
            -- the reference's sample: two 2-stud cubes overlapping by 1 (and both just made: they count at once)
            local A, B = Pair(Vector3.new(0, 1, 0))
            assert(T({ A }) and T({ A }, 0) and T({ A }, 0.999) and not T({ A }, 1) and T({ A }, "0.5") and not T({ A }, true))
            assert(#workspace:FindPartsInRegion3(Region3.new(A.Position - Vector3.one, A.Position + Vector3.one)) == 2, "it took them into the index")
            assert(not T({ A, B }) and T({ A, A }) and not T({}) and not T({ a = A } :: any))
            assert(T(table.create(500, A)) and not T(table.create(500, B), 1))
            -- faces touching: not by default, yes once a gap may count; a gap up to 0.3125
            A = Pair(Vector3.new(0, 2, 0))
            assert(not T({ A }) and not T({ A }, 0) and T({ A }, -0.0001))
            A = Pair(Vector3.new(0, 2.3, 0))
            assert(T({ A }, -1) and not T({ A }, -0.29))
            A = Pair(Vector3.new(2.33, 0, 0))
            assert(not T({ A }, -1))
            -- the least overlap along an axis: 1 in y, 0.3 in x
            A = Pair(Vector3.new(1.7, 1, 0))
            assert(T({ A }, 0.29) and not T({ A }, 0.31))
            -- a cube turned 45 degrees by a's edge: their world boxes overlap, they do not
            A = Pair(Vector3.new(2.214, 0, 2.214), nil, nil, nil, nil, CFrame.Angles(0, math.rad(45), 0))
            assert(not T({ A }, 0))
            -- its corner 0.3 into a's face
            A = Pair(Vector3.new(2.114, 0, 0), nil, nil, nil, nil, CFrame.Angles(0, math.rad(45), 0))
            assert(T({ A }, 0.29) and not T({ A }, 0.31))
            -- balls by their spheres
            A = Pair(Vector3.new(1.8, 1.8, 0), { Shape = Enum.PartType.Ball }, { Shape = Enum.PartType.Ball })
            assert(not T({ A }, 0))
            A = Pair(Vector3.new(1.9, 0, 0), { Shape = Enum.PartType.Ball }, { Shape = Enum.PartType.Ball })
            assert(T({ A }, 0.09) and not T({ A }, 0.11))
            -- a ball and a block by the sphere against the box, whichever is listed and whichever was made first: sunk 0.3 into
            -- its face; by its corner, where their boxes overlap and the sphere is 0.131 from it; its centre inside, 1.5 deep by
            -- the nearest face; a turned block's edge 0.3 into the sphere
            local function Both(Ball, Block, Low, High)
                return T({ Ball }, Low) and not T({ Ball }, High) and T({ Block }, Low) and not T({ Block }, High)
            end
            local Ball = { Shape = Enum.PartType.Ball }
            local Sphere, Block = Pair(Vector3.new(1.7, 0, 0), Ball)
            assert(Both(Sphere, Block, 0.29, 0.31))
            Block, Sphere = Pair(Vector3.new(1.7, 0, 0), nil, Ball)
            assert(Both(Sphere, Block, 0.29, 0.31))
            Sphere, Block = Pair(Vector3.new(1.8, 1.8, 0), Ball)
            assert(Both(Sphere, Block, -0.14, -0.12) and not T({ Sphere }, 0) and not T({ Block }, 0))
            Sphere, Block = Pair(Vector3.new(0.5, 0, 0), Ball)
            assert(Both(Sphere, Block, 1.49, 1.51))
            Sphere, Block = Pair(Vector3.new(2.114, 0, 0), Ball, nil, nil, nil, CFrame.Angles(0, math.rad(45), 0))
            assert(Both(Sphere, Block, 0.29, 0.31))
            -- CanCollide off on either side: never; CanQuery, CanTouch and Transparency do not matter
            assert(not T({ (Pair(Vector3.new(0, 1.5, 0), nil, { CanCollide = false })) }))
            assert(not T({ (Pair(Vector3.new(0, 1.5, 0), { CanCollide = false })) }))
            assert(T({ (Pair(Vector3.new(0, 1.5, 0), nil, { CanQuery = false, CanTouch = false, Transparency = 1 })) }))
            -- Terrain may be listed, and never counts
            assert(not T({ workspace.Terrain }))
            -- errors: the float, the list, then each entry
            local Inside = (Pair(Vector3.new(0, 10, 0)))
            local Outside = Instance.new("Part")
            local World = Instance.new("WorldModel")
            World.Parent = workspace
            local InWorld = Instance.new("Part")
            InWorld.Parent = World
            Fails("Argument 1 missing or nil", workspace.ArePartsTouchingOthers, workspace)
            Fails("Expected table argument, got nil", workspace.ArePartsTouchingOthers, workspace, nil)
            Fails("Expected table argument, got userdata", workspace.ArePartsTouchingOthers, workspace, Inside)
            Fails("Unable to cast string to float", workspace.ArePartsTouchingOthers, workspace, 5, "x")
            Fails("Unable to cast Array to float", workspace.ArePartsTouchingOthers, workspace, { Inside }, {})
            Fails("Unable to cast Instance to float", workspace.ArePartsTouchingOthers, workspace, { Inside }, workspace)
            Fails("Unable to cast value to Object", workspace.ArePartsTouchingOthers, workspace, { Folder, 5 })
            Fails("All objects passed to ArePartsTouchingOthers must be BaseParts, got a Folder.", workspace.ArePartsTouchingOthers, workspace, { Folder, Outside })
            Fails("All parts passed to ArePartsTouchingOthers must be in the WorldRoot", workspace.ArePartsTouchingOthers, workspace, { Outside, Folder })
            Fails("All objects passed to ArePartsTouchingOthers must be BaseParts, got a Nil.", workspace.ArePartsTouchingOthers, workspace, { nil, Inside })
            Fails("All parts passed to ArePartsTouchingOthers must be in the WorldRoot", workspace.ArePartsTouchingOthers, workspace, { InWorld })
            Fails("All parts passed to ArePartsTouchingOthers must be in the WorldRoot", World.ArePartsTouchingOthers, World, { Inside })
            assert(not World:ArePartsTouchingOthers({ InWorld }))
            Folder:Destroy()
            World:Destroy()
            "##,
    );
}

/// The Region3 queries and ArePartsTouchingOthers cost the work clock what a playing client spent on them (cost.rs REGION_FOUND,
/// TOUCHING_LIST; Studio 0.748, os.clock less an empty loop): FindPartsInRegion3 over 50 parts 7.2 us, over 200 with maxParts 5
/// 5.2, with the 50 ignored 3.4; an ignore list of another folder over 50 parts under 256 Folders 21.5, with maxParts 5 3.7 (its
/// ancestor checks stop once the result is full); over 100 parts with CanQuery and CanCollide off 7.37, over 1,000 waiting for
/// the spatial index 0.42 (nothing for them); beside 196 parts 0.1 past its face 16.8 to 18.6, 0.5 past it 2.4; IsRegion3Empty
/// over 200 parts 4.57; ArePartsTouchingOthers of 30 parts with nothing near 4.67, of 30 whose first touches 2.53, of 30 in one
/// spot 65.2 (each meets the others), of one among 100 with CanCollide off 7.71, of one beside 100 17.4, of a cube beside 196
/// parts 0.5 from it 2.65 to 3.0, taking in 100 parts 120 more than alone, and nothing more for 100 parts a WorldModel's world
/// is waiting for; and the first query of a WorldModel of 1,000 parts pays for its index (r-engine's own cost: cost.rs
/// MODEL_INDEX_PART), but not for parts a query of it took in and paid for. An ignore list of 100 over 10 parts 100 deep 58 to
/// 79 (each part walked to the top for each entry); a region from -inf to inf 0.27, finding nothing; a raise past an empty pcall
/// 3.7 to 4.5 (FindPartsInRegion3's argument errors) and 7.0 to 8.4 (ArePartsTouchingOthers' overlap), a bad entry after
/// 1,000 233 to 241 and a Folder after 1,000 in ArePartsTouchingOthers' list 30 to 37.
#[test]
fn region3_queries_cost_what_a_client_spent() {
    let (lua, engine) = start();
    crate::lua::modules::interpret_all(&lua, &engine);
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step");
    run(
        &lua,
        &engine,
        r##"
            local function Per(Body)
                local N = 5
                local Start = os.clock()
                Body(N)
                local Middle = os.clock()
                for _ = 1, N do end
                return ((Middle - Start) - (os.clock() - Middle)) / N * 1e6
            end
            local function Within(Label, Value, Low, High)
                assert(Value >= Low and Value <= High, `{Label} (us): {Value}`)
            end
            local function Line(At, K)
                local F = Instance.new("Folder")
                F.Parent = workspace
                for I = 1, K do
                    local P = Instance.new("Part")
                    P.Anchored = true
                    P.Size = Vector3.new(0.5, 0.5, 0.5)
                    P.CFrame = CFrame.new(At + Vector3.new(I, 0, 0))
                    P.Parent = F
                end
                return F, Region3.new(At - Vector3.new(0, 2, 2), At + Vector3.new(K + 2, 2, 2))
            end
            local Fifty, R50 = Line(Vector3.new(3000, 900, 900), 50)
            local _, R200 = Line(Vector3.new(4000, 900, 900), 200)
            local Listed, Apart = {}, {}
            for I = 1, 30 do
                local Base = Vector3.new(-3000 + 10 * I, 900, -3000)
                for _, Spec in { { Listed, Base }, { false, Base + Vector3.new(0, 1.5, 0) }, { Apart, Base + Vector3.new(0, 20, 0) } } do
                    local P = Instance.new("Part")
                    P.Anchored = true
                    P.Size = Vector3.new(2, 2, 2)
                    P.CFrame = CFrame.new(Spec[2])
                    P.Parent = workspace
                    if Spec[1] then
                        table.insert(Spec[1], P)
                    end
                end
            end
            -- 50 parts under a chain of 256 Folders, checked against an ignore list of another folder: each of their ancestors
            local Deepest = workspace
            for _ = 1, 256 do
                local F = Instance.new("Folder")
                F.Parent = Deepest
                Deepest = F
            end
            local Deep, RDeep = Line(Vector3.new(5000, 900, 900), 50)
            Deep.Parent = Deepest
            local Unrelated = Instance.new("Folder")
            Unrelated.Parent = workspace
            -- the parts ArePartsTouchingOthers meets near a listed one: 30 in one spot, all listed; one among 100 with CanCollide
            -- off; one beside 100 others 0.1 away
            local function Make(At, Size, Props)
                local P = Instance.new("Part")
                P.Anchored = true
                P.Size = Size
                P.CFrame = CFrame.new(At)
                for K, V in Props or {} do
                    (P :: any)[K] = V
                end
                P.Parent = workspace
                return P
            end
            local Stacked = {}
            for _ = 1, 30 do
                table.insert(Stacked, Make(Vector3.new(-5000, 900, 0), Vector3.new(2, 2, 2)))
            end
            local Among, Beside = { Make(Vector3.new(-5000, 1000, 0), Vector3.new(2, 2, 2)) }, { Make(Vector3.new(-5000, 1100, 0), Vector3.new(2, 2, 2)) }
            for _ = 1, 100 do
                Make(Vector3.new(-5000, 1000, 0), Vector3.new(2, 2, 2), { CanCollide = false })
                Make(Vector3.new(-4997.9, 1100, 0), Vector3.new(2, 2, 2))
            end
            -- a region holding 100 parts with CanQuery and CanCollide off, and one holding 1,000 waiting for the spatial index
            local function Grid(At, K, Props)
                for I = 0, K - 1 do
                    Make(At + Vector3.new(I % 10, I // 10 % 10, I // 100) * 0.6, Vector3.new(0.5, 0.5, 0.5), Props)
                end
                return Region3.new(At - Vector3.one, At + Vector3.new(7, 7, 7))
            end
            local RHidden = Grid(Vector3.new(6000, 900, 900), 100, { CanQuery = false, CanCollide = false })
            -- 196 half-stud cubes spread over a region's +X face, 0.1 and 0.5 past it, and over a listed 8-stud cube's face 0.5 from
            -- it (at 4 mod 8, as measured)
            local function Plane(Base, X)
                for I = 0, 13 do
                    for J = 0, 13 do
                        Make(Base + Vector3.new(X, 0.35 + I * 0.56, 0.35 + J * 0.56), Vector3.new(0.5, 0.5, 0.5))
                    end
                end
            end
            local NearBase, FarBase, CubeBase = Vector3.new(10004, 1004, 4), Vector3.new(10100, 1004, 4), Vector3.new(12004, 1004, 4)
            Plane(NearBase, 8.1 + 0.25)
            Plane(FarBase, 8.5 + 0.25)
            Plane(CubeBase, 8.5 + 0.25)
            local RNear, RFar = Region3.new(NearBase, NearBase + Vector3.new(8, 8, 8)), Region3.new(FarBase, FarBase + Vector3.new(8, 8, 8))
            local Cube = { Make(CubeBase + Vector3.new(4, 4, 4), Vector3.new(8, 8, 8)) }
            local Lone = { Make(Vector3.new(-9000, 900, 0), Vector3.new(2, 2, 2)) }
            workspace:GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            local RWaiting = Grid(Vector3.new(7000, 900, 900), 1000)
            Within("FindPartsInRegion3 over 1,000 parts waiting for the index", Per(function(N) for _ = 1, N do workspace:FindPartsInRegion3(RWaiting, nil, 0) end end), 0.2, 0.6)
            Within("over 100 parts with CanQuery and CanCollide off", Per(function(N) for _ = 1, N do workspace:FindPartsInRegion3(RHidden, nil, 0) end end), 5.2, 8.5)
            Within("beside 196 parts 0.1 past its face", Per(function(N) for _ = 1, N do workspace:FindPartsInRegion3(RNear, nil, 1) end end), 15.5, 19.5)
            Within("IsRegion3Empty beside them", Per(function(N) for _ = 1, N do workspace:IsRegion3Empty(RNear) end end), 15.5, 19.5)
            Within("beside 196 parts 0.5 past its face", Per(function(N) for _ = 1, N do workspace:FindPartsInRegion3(RFar, nil, 1) end end), 1.8, 3.2)
            -- what ArePartsTouchingOthers takes into the index costs it as other queries pay; what a WorldModel's world waits for,
            -- nothing
            workspace:GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            local Alone = Per(function(N) for _ = 1, N do workspace:ArePartsTouchingOthers(Lone) end end)
            local function Took(Holder, List)
                local Start = os.clock()
                Holder:ArePartsTouchingOthers(List)
                return (os.clock() - Start) * 1e6 - Alone
            end
            local World = Instance.new("WorldModel")
            World.Parent = game:GetService("ReplicatedStorage")
            local InWorld = { Make(Vector3.new(0, 0, 0), Vector3.new(2, 2, 2)) }
            InWorld[1].Parent = World
            for I = 1, 100 do
                Make(Vector3.new(I * 3, 50, 0), Vector3.one).Parent = World
            end
            Within("ArePartsTouchingOthers of the Workspace with 100 of a WorldModel's parts waiting", Took(workspace, Lone), -0.3, 0.3)
            Within("of the WorldModel, taking them in", Took(World, InWorld), 100, 135)
            Within("of the WorldModel, after", Took(World, InWorld), -0.3, 0.3)
            -- the first query of a WorldModel of 1,000 parts makes its index (r-engine's own work: cost.rs FIND_NODE an instance walked;
            -- the parts wait, and a query that takes them in pays for that, so its walk files none, MODEL_INDEX_PART); one after an
            -- ArePartsTouchingOthers of nothing, which took them in and made the index, pays nothing more
            local function Once(F)
                local Start = os.clock()
                F()
                return (os.clock() - Start) * 1e6
            end
            local Region = Region3.new(Vector3.new(-1, -1, -1), Vector3.new(1, 1, 1))
            for _, Paid in { false, true } do
                local Big = Instance.new("WorldModel")
                Big.Parent = game:GetService("ReplicatedStorage")
                for I = 1, 1000 do
                    Make(Vector3.new(I * 3, 80, 0), Vector3.one).Parent = Big
                end
                if Paid then
                    Big:ArePartsTouchingOthers({})
                end
                local Made = Once(function() Big:IsRegion3Empty(Region) end)
                local After = Once(function() Big:IsRegion3Empty(Region) end)
                if Paid then
                    Within("the first IsRegion3Empty of a WorldModel of 1,000 parts it took in, its index made", Made - After, -0.3, 0.3)
                else
                    Within("the first IsRegion3Empty of a WorldModel of 1,000 parts, its index made", Made - After, 3, 5)
                end
                Big:Destroy()
            end
            for I = 1, 100 do
                Make(Vector3.new(I * 3, -9000, 0), Vector3.one)
            end
            Within("of the Workspace, taking in 100 parts", Took(workspace, Lone), 100, 135)
            World:Destroy()
            Within("of a cube beside 196 parts 0.5 from it", Per(function(N) for _ = 1, N do workspace:ArePartsTouchingOthers(Cube) end end), 2.2, 3.4)
            -- a list checked against parts deep down: 100 entries elsewhere over 10 parts 100 deep, each walked to the top for each
            -- entry (a client 58 to 79 us)
            local Chain = workspace
            for _ = 1, 100 do
                local F = Instance.new("Folder")
                F.Parent = Chain
                Chain = F
            end
            local Ten, RTen = Line(Vector3.new(8000, 900, 900), 10)
            Ten.Parent = Chain
            local Hundred = {}
            for I = 1, 100 do
                Hundred[I] = Make(Vector3.new(-8000, I * 3, 0), Vector3.one)
            end
            workspace:GetPartBoundsInBox(CFrame.new(0, -1000, 0), Vector3.one)
            Within("an ignore list of 100 over 10 parts 100 deep", Per(function(N) for _ = 1, N do workspace:FindPartsInRegion3WithIgnoreList(RTen, Hundred, 0) end end), 50, 85)
            -- regions that are not finite find nothing, for less than a finite empty one (a client 0.27 us)
            local Inf = math.huge
            Within("a region from -inf to inf", Per(function(N) for _ = 1, N do workspace:FindPartsInRegion3(Region3.new(-Vector3.one * Inf, Vector3.one * Inf), nil, 1) end end), 0.2, 0.5)
            assert(#workspace:FindPartsInRegion3(Region3.new(Vector3.new(2990, 890, 890), Vector3.new(Inf, 910, 910)), nil, 0) == 0)
            -- a call that raises (a client's Region3 query that raises costs past an empty pcall, its call included, 3.7 to 4.5
            -- us for FindPartsInRegion3's argument errors, 3.8 to 6.0 for IsRegion3Empty's and 6.2 to 9.5 for
            -- FindPartsInRegion3WithIgnoreList given a list whose first entry is no Instance, not matched;
            -- ArePartsTouchingOthers 4.6 to 9.2); a bad entry after 1,000 parts costs each entry before it (0.23 to 0.26 us a
            -- client)
            local function Empty() end
            local Pcall = Per(function(N) for _ = 1, N do pcall(Empty) end end)
            Within("FindPartsInRegion3 with no region", Per(function(N) for _ = 1, N do pcall(workspace.FindPartsInRegion3, workspace) end end) - Pcall, 3.4, 4.5)
            Within("ArePartsTouchingOthers with an overlap that is no number", Per(function(N) for _ = 1, N do pcall(workspace.ArePartsTouchingOthers, workspace, {}, "x") end end) - Pcall, 6.5, 8)
            local Bad = table.clone(Hundred)
            for I = 101, 1000 do
                Bad[I] = Hundred[1]
            end
            Bad[1001] = 5
            Within("an ignore list with a bad entry after 1,000", Per(function(N) for _ = 1, N do pcall(workspace.FindPartsInRegion3WithIgnoreList, workspace, RTen, Bad) end end) - Pcall, 190, 245)
            Bad[1001] = Instance.new("Folder")
            Within("ArePartsTouchingOthers with a Folder after 1,000", Per(function(N) for _ = 1, N do pcall(workspace.ArePartsTouchingOthers, workspace, Bad) end end) - Pcall, 26, 37)
            Within("ArePartsTouchingOthers of 30 parts in one spot", Per(function(N) for _ = 1, N do workspace:ArePartsTouchingOthers(Stacked) end end), 55, 80)
            Within("of one among 100 with CanCollide off", Per(function(N) for _ = 1, N do workspace:ArePartsTouchingOthers(Among) end end), 5.5, 9)
            Within("of one beside 100", Per(function(N) for _ = 1, N do workspace:ArePartsTouchingOthers(Beside) end end), 15.5, 19.5)
            Within("FindPartsInRegion3 over 50 parts", Per(function(N) for _ = 1, N do workspace:FindPartsInRegion3(R50, nil, 0) end end), 6.5, 8)
            Within("an ignore list over 50 parts under 256 Folders", Per(function(N) for _ = 1, N do workspace:FindPartsInRegion3WithIgnoreList(RDeep, { Unrelated }, 0) end end), 17, 23.5)
            Within("with maxParts 5", Per(function(N) for _ = 1, N do workspace:FindPartsInRegion3WithIgnoreList(RDeep, { Unrelated }, 5) end end), 2.8, 4.2)
            Within("over 200 parts, maxParts 5", Per(function(N) for _ = 1, N do workspace:FindPartsInRegion3(R200, nil, 5) end end), 4.5, 5.8)
            Within("over 50 parts ignored", Per(function(N) for _ = 1, N do workspace:FindPartsInRegion3(R50, Fifty, 0) end end), 3, 3.8)
            Within("IsRegion3Empty over 200 parts", Per(function(N) for _ = 1, N do workspace:IsRegion3Empty(R200) end end), 4, 5.2)
            Within("ArePartsTouchingOthers of 30 apart", Per(function(N) for _ = 1, N do workspace:ArePartsTouchingOthers(Apart) end end), 4.2, 5.2)
            Within("of 30, the first touching", Per(function(N) for _ = 1, N do workspace:ArePartsTouchingOthers(Listed) end end), 2.2, 2.9)
            "##,
    );
}
