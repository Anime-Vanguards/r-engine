#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use crate::{Emulator, Options, mount::ProjectSpec};

fn play() -> Emulator {
    Emulator::start(Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine"), &ProjectSpec::default()).expect("start")
}

fn run(emulator: &Emulator, name: &str, source: &str) {
    emulator.run(name, source).unwrap_or_else(|e| panic!("{name}: {e}")).finish(&emulator.lua, &emulator.engine).unwrap_or_else(|e| panic!("{name}: {e}"));
}

#[test]
fn destroyed_collections_compact_and_keep_pending_gc_roots() {
    let emulator = play();
    // (how many handles each change walks)
    let engine = Rc::downgrade(&emulator.engine);
    let mark = emulator.lua.create_scalar(c"", move |_, _| Ok(engine.upgrade().map(|engine| engine.state.borrow().collection.handles.list.len()))).expect("mark");
    emulator.engine.lua.borrow().shared_globals().expect("shared").raw_put("Mark", mark).expect("set");
    run(&emulator, "Churn", r##"
            local CS = game:GetService("CollectionService")
            local ActiveRoot, A, B, GoneRoot =
                Instance.new("Folder", workspace), Instance.new("Folder", workspace), Instance.new("Folder", workspace), Instance.new("Folder", workspace)
            GoneRoot.Name = "GoneRoot"
            local ActivePart = Instance.new("Part", ActiveRoot)
            ActivePart.Name = "P"
            ActivePart:AddTag("Live")
            ActivePart:SetAttribute("F", 1)
            local GonePart = Instance.new("Part", GoneRoot)
            GonePart.Name = "GonePart"
            GonePart:AddTag("Gone")
            local Mover = Instance.new("Part", A)
            Mover.Name = "M0"
            local Active = CS:CreateCollection("Part.Live[$F = 1]", ActiveRoot)
            local Log = {}
            Active.OnAdded = function(I) table.insert(Log, "+" .. I.Name) end
            Active.OnRemoved = function(I) table.insert(Log, "-" .. I.Name) end
            Active.OnChanged = function(I, P) table.insert(Log, "~" .. I.Name .. "." .. P) end
            task.wait()
            assert(Active:GetCount() == 1 and Log[1] == "+P")
            local function victims()
                local V = {}
                for I = 1, 6 do
                    V[I] = Instance.new("Folder", A)
                end
                task.wait()
                return V
            end
            local function workload(V)
                local _ = Mark()
                for I = 1, 6 do
                    Mover.Parent = if I % 2 == 0 then A else B
                    Mover.Name = if I % 2 == 0 then "M0" else "M1"
                    Mover:SetAttribute("Other", I)
                    Mover:AddTag("T")
                    Mover:RemoveTag("T")
                    V[I]:Destroy()
                    local F = CS:GetCollections(ActivePart)
                    assert(#F == 1 and F[1] == Active)
                end
                return Mark()
            end
            local Control = workload(victims())
            assert(Control > 0)
            local V1, Batch = victims(), {}
            for I = 1, 100 do
                Batch[I] = CS:CreateCollection(".Gone", GoneRoot)
            end
            for I = 1, 100 do
                Batch[I]:Destroy()
            end
            local SameFrame = workload(V1)
            assert(SameFrame == Control, `same-frame {SameFrame} ~= {Control}`)
            task.wait()
            local RootDead
            for I = 1, 100 do
                local R = Instance.new("Folder", workspace)
                RootDead = CS:CreateCollection(".Gone", R)
                R:Destroy()
            end
            task.wait()
            task.wait()
            for _, Dead in { Batch[1], Batch[100], RootDead } do
                local Ok, Err = pcall(function() return Dead:GetCount() end)
                assert(not Ok and string.find(tostring(Err), "Collection does not exist", 1, true))
            end
            local AfterRoot = workload(victims())
            assert(AfterRoot == Control, `after-root {AfterRoot} ~= {Control}`)
            table.clear(Log)
            local Q = Instance.new("Part")
            Q.Name = "Q"
            Q:AddTag("Live")
            Q:SetAttribute("F", 1)
            Q.Parent = ActiveRoot
            task.wait()
            Q.Name = "Q2"
            task.wait()
            Q:SetAttribute("F", 2)
            task.wait()
            assert(table.concat(Log, ",") == "+Q,~Q.Parent,~Q2.Name,-Q2", table.concat(Log, ","))
        "##);
    let (gone_root, gone_part) = {
        let state = emulator.engine.state.borrow();
        let workspace = state.dom.at(emulator.engine.world().workspace);
        let root = workspace.children.iter().copied().find(|&id| state.dom.at(id).name.as_bytes() == b"GoneRoot").expect("root");
        (root, state.dom.at(root).children.slice()[0])
    };
    let handle = create(&emulator.lua, &emulator.engine, b".Gone", gone_root).expect("create");
    destroy(&emulator.engine, handle).expect("destroy");
    let mut refs = Vec::new();
    visit_instance_refs(&emulator.engine.state.borrow(), &mut |id| refs.push(id));
    assert!(refs.contains(&gone_part), "gone member without OnRemoved must stay GC-rooted until drained");
    emulator.step(1.0 / 60.0).expect("step");
    refs.clear();
    visit_instance_refs(&emulator.engine.state.borrow(), &mut |id| refs.push(id));
    assert!(!refs.contains(&gone_part) && emulator.engine.state.borrow().collection.handles.list.len() == 1);
}

#[test]
fn deferred_destroy_reentrancy_and_order_survive_compaction() {
    run(&play(), "Edges", r##"
            local CS = game:GetService("CollectionService")
            local function mk(Tag, N)
                local R = Instance.new("Folder", workspace)
                for I = 1, N do
                    local P = Instance.new("Part", R)
                    P.Name = Tag .. I
                    P:AddTag(Tag)
                end
                return R
            end
            local RA, RB, RC = mk("A", 2), mk("B", 1), mk("C", 1)
            local HA, HB, HC = CS:CreateCollection(".A", RA), CS:CreateCollection(".B", RB), CS:CreateCollection(".C", RC)
            local LA, LB, LC = {}, {}, {}
            HA.OnRemoved = function(I) table.insert(LA, I.Name) end
            HB.OnRemoved = function(I) table.insert(LB, I.Name) end
            HC.OnRemoved = function(I) table.insert(LC, I.Name) end
            task.wait()
            HA.Enabled = false
            HA:Destroy()
            RB:Destroy()
            HB.Enabled = false
            RC:Destroy()
            HC:Destroy()
            task.wait()
            assert(table.concat(LA, ",") == "A1,A2" and table.concat(LB, ",") == "B1" and table.concat(LC, ",") == "C1")
            for _, H in { HA, HB, HC } do
                assert(not pcall(function() return H:GetCount() end))
            end
            local RD, Pre = mk("D", 3), {}
            for I = 1, 20 do
                Pre[I] = CS:CreateCollection(".D", RD)
            end
            local HD, LD = CS:CreateCollection(".D", RD), {}
            HD.OnAdded = function(I)
                table.insert(LD, "+" .. I.Name)
                if I.Name == "D1" then
                    for _, H in Pre do
                        H:Destroy()
                    end
                elseif I.Name == "D2" then
                    HD:Destroy()
                end
            end
            HD.OnRemoved = function(I) table.insert(LD, "-" .. I.Name) end
            task.wait()
            assert(table.concat(LD, ",") == "+D1,+D2,-D1,-D2,-D3", table.concat(LD, ","))
            local RE = mk("E", 1)
            local E1 = RE:FindFirstChild("E1")
            local C1, C2, C3 = CS:CreateCollection(".E", RE), CS:CreateCollection("Part", RE), CS:CreateCollection("#E1", RE)
            task.wait()
            C2:Destroy()
            local T = {}
            for I = 1, 10 do
                T[I] = CS:CreateCollection(".E", RE)
            end
            for I = 1, 10 do
                T[I]:Destroy()
            end
            task.wait()
            local C4 = CS:CreateCollection("Part.E", RE)
            task.wait()
            local Got = CS:GetCollections(E1)
            assert(#Got == 3 and Got[1] == C1 and Got[2] == C3 and Got[3] == C4 and C3:GetCount() == 1 and C4:GetCount() == 1)
        "##);
}
