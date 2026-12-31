#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use crate::{Options, RunContext, lua, scheduler};
use crate::world::{physics::rows, tests::run};
use std::{cell::RefCell, rc::Rc};

#[test]
fn retained_visual_endpoints_share_fixed_inertia_and_follow_their_carrier() {
    type Motions = Rc<RefCell<Vec<(InstanceId, BodyId, Option<(Vec3, Vec3)>)>>>;
    struct Observer(Motions);
    impl rows::Source for Observer {
        fn active(&self) -> bool { false }
        fn emit(&mut self, _: &rows::Step<'_>, _: &mut Vec<rows::Row>) {}
        fn endpoints_changed(&mut self, step: &rows::Step<'_>, parts: &[InstanceId]) {
            let mut out = self.0.borrow_mut();
            for &part in parts {
                if let (Some(id), Some(pose)) = (step.body(part), step.part_pose(part)) {
                    out.push((part, id, step.fixed_endpoint_motion(part, pose.pos + Vec3::X)));
                }
            }
        }
    }

    let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    lua::start(&vm, &engine).unwrap();
    let samples = Rc::new(RefCell::new(Vec::new()));
    rows::register(&engine, Observer(samples.clone()));
    // Give the three referenced endpoints high instance indices among unreferenced decorations.
    let visuals = include_str!("../../../../tests/data/physics-visual-parts.luau");
    run(&vm, &engine, &format!("(function()\n{visuals}\nend)()()"));
    run(&vm, &engine, r#"
            game:GetService("Players").CharacterAutoLoads = false
            workspace.Gravity = 0
            local function part(name, x, fixed, visible)
                local p = Instance.new("Part")
                p.Name, p.Anchored, p.CFrame = name, fixed, CFrame.new(x, 100, 0)
                p.CanCollide, p.CanTouch, p.CanQuery = visible, visible, visible
                p.Parent = workspace
                return p
            end
            local a, b = part("Left", -12, true, false), part("Right", 12, true, false)
            local root, limb = part("Carrier", 30, false, true), part("Tip", 34, false, false)
            root.RootPriority, limb.Massless = 127, true
            local weld = Instance.new("WeldConstraint")
            weld.Part0, weld.Part1, weld.Parent = root, limb, root
            a.AssemblyLinearVelocity, a.AssemblyAngularVelocity = Vector3.xAxis, Vector3.yAxis
            b.AssemblyLinearVelocity = -2 * Vector3.xAxis
        "#);
    let world = engine.world().workspace;
    let part = |name: &[u8]| engine.state.borrow().dom.find_child(world, name).unwrap();
    let (left, right, tip, carrier) = (part(b"Left"), part(b"Right"), part(b"Tip"), part(b"Carrier"));
    let advance = || scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
    let carrier_sleeps = || {
        let state = engine.state.borrow();
        let physics = state.physics.as_ref().unwrap();
        physics.sleep.sleeping(physics.bodies.find(carrier).unwrap())
    };
    for _ in 0..40 { advance(); }
    assert!(carrier_sleeps());
    assert!(engine.state.borrow().physics.as_ref().unwrap().bodies.endpoints.parts.is_empty());
    {
        let mut s = engine.state.borrow_mut();
        for p in [left, left, right, tip] { rows::retain_endpoint(&mut s, p); }
        let ends = &s.physics.as_ref().unwrap().bodies.endpoints;
        assert_eq!(ends.parts.len(), 3);
        assert_eq!(ends.pending, [left, right, tip]);
    }
    advance();
    assert!(!carrier_sleeps());
    for _ in 0..40 { advance(); }
    assert!(carrier_sleeps());
    rows::retain_endpoint(&mut engine.state.borrow_mut(), tip);
    advance();
    assert!(carrier_sleeps());
    rows::release_endpoint(&mut engine.state.borrow_mut(), tip);
    let inspect = |p| {
        let s = engine.state.borrow();
        let bodies = &s.physics.as_ref().unwrap().bodies;
        (bodies.find(p), bodies.endpoint_body(p), bodies.endpoint_pose(p))
    };
    let shared = inspect(left).1.unwrap();
    {
        let state = engine.state.borrow();
        assert_eq!(rows::retained_parts_at_root(&state, left), &[left]);
        assert_eq!(rows::retained_parts_at_root(&state, carrier), &[tip]);
    }
    assert_eq!(inspect(left).0, None);
    assert_eq!(inspect(right).0, None);
    assert_eq!(inspect(right).1, Some(shared));
    assert_eq!(inspect(tip).0, None);
    assert_eq!(inspect(tip).1, inspect(carrier).0);
    assert_ne!(inspect(tip).1, Some(shared));
    assert_eq!(inspect(tip).2.unwrap().pos, Vec3::new(34.0, 100.0, 0.0));
    assert!(samples.borrow().contains(&(left, shared, Some((Vec3::X - Vec3::Z, Vec3::Y)))));
    assert!(samples.borrow().contains(&(right, shared, Some((-2.0 * Vec3::X, Vec3::ZERO)))));
    {
        let s = engine.state.borrow();
        let bodies = &s.physics.as_ref().unwrap().bodies;
        assert_eq!(bodies.inv_mass[shared], 0.0);
        assert!(bodies.meta[shared].parts.is_empty() && bodies.meta[shared].shapes.is_empty());
        assert!(!bodies.awake.contains(&shared));
    }
    rows::release_endpoint(&mut engine.state.borrow_mut(), left);
    run(&vm, &engine, r#"
            workspace.Left.CFrame = CFrame.new(-7,100,0)
            workspace.Carrier.AssemblyLinearVelocity = Vector3.new(12,0,0)
        "#);
    advance();
    assert_eq!(inspect(left).2.unwrap().pos.x, -7.0);
    let root_x = inspect(carrier).2.unwrap().pos.x;
    assert!(root_x > 30.0);
    assert!((inspect(tip).2.unwrap().pos.x - root_x - 4.0).abs() < 1e-5);
    rows::release_endpoint(&mut engine.state.borrow_mut(), left);
    assert_eq!(inspect(left).1, None);
    run(&vm, &engine, r#"
            local w = Instance.new("WorldModel")
            w.Parent = workspace
            workspace.Right.Parent = w
        "#);
    advance();
    assert_eq!(inspect(right).1, None);
    run(&vm, &engine, r#"
            workspace.WorldModel.Right.Parent = workspace
            workspace.Carrier.WeldConstraint:Destroy()
        "#);
    advance();
    assert_eq!(inspect(right).1, Some(shared));
    assert_eq!(inspect(tip).1, inspect(tip).0);
    assert_ne!(inspect(tip).1, inspect(carrier).0);
}
