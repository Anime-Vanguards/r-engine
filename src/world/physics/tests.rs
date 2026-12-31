#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use crate::{Options, RunContext, lua, world::tests::run};

/// A started server with physics and no player
fn server_engine() -> (Rc<Engine>, crate::luau::Lua) {
    let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    lua::start(&vm, &engine).unwrap();
    (engine, vm)
}

/// The last three drops in grid_limits.luau, plus a larger pair on a coarser level at the same distance.
#[test]
fn spatial_grid_limits_apply_to_contacts_and_touches() {
    let (engine, vm) = server_engine();
    run(&vm, &engine, r#"
        shared.Drops = {}
        for i, x in { 1e6, 5e7, 1e8, -1e8, 1e8 } do
            local side = if i == 5 then 32 else 2
            local floor = Instance.new("Part")
            floor.Anchored = true
            floor.Size = Vector3.new(8 * side, 1, 8 * side)
            floor.Position = Vector3.new(x, 1000, i * 500)
            floor.Parent = workspace
            local block = Instance.new("Part")
            block.Size = Vector3.one * side
            block.Position = floor.Position + Vector3.new(0, 2 + side / 2, 0)
            block.Parent = workspace
            local drop = { Block = block, Touched = false, Lands = i <= 2 or i == 5 }
            block.Touched:Connect(function(other)
                if other == floor then drop.Touched = true end
            end)
            shared.Drops[i] = drop
        end
    "#);
    for _ in 0..60 {
        crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
    }
    run(&vm, &engine, r#"
        for i, drop in shared.Drops do
            assert((drop.Block.Position.Y > 1000) == drop.Lands, "landing " .. i)
            assert(drop.Touched == drop.Lands, "touch " .. i)
        end
    "#);
}

#[test]
fn rigid_physics_free_spin_preserves_a_stationary_centre_of_mass() {
    let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Client, ..Options::default() }).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    lua::start(&vm, &engine).unwrap();
    set_test_clock(&engine, Some(2), None);
    run(&vm, &engine, r#"
            workspace.Gravity = 0
            local p = Instance.new("CornerWedgePart")
            p.Name, p.Size, p.Parent = "Spinning", Vector3.new(1, 1.5, .5), workspace
            p.AssemblyAngularVelocity = Vector3.new(-2, 4, 0)
            assert(p.AssemblyLinearVelocity == Vector3.zero)
            assert(p.Velocity == Vector3.new(.25, .125, -.25))
            local legacy = Instance.new("Part")
            legacy.Name, legacy.Position, legacy.Parent = "Saved", Vector3.new(0, 40, 0), workspace
        "#);
    // Serialized places can contain the deprecated Velocity property without a stored assembly velocity.
    let saved = engine.state.borrow().dom.find_child(engine.world().workspace, b"Saved").unwrap();
    let velocity = engine.reflection.name_id("Velocity").unwrap();
    engine.state.borrow_mut().dom.exchange(saved, velocity, crate::world::frame::vector_value(Vec3::X * 5.0));
    crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
    run(&vm, &engine, r#"
            assert(workspace.Spinning.AssemblyLinearVelocity.Magnitude < 1e-6, tostring(workspace.Spinning.AssemblyLinearVelocity))
            assert(workspace.Saved.AssemblyLinearVelocity == Vector3.xAxis * 5)
        "#);
}

#[test]
fn mobile_cargo_cadence_checks_relative_approach_and_support_footprint() {
    let world = InstanceId { index: 0, generation: 1 };
    let mut bodies = Bodies::default();
    let mut make_box = |index, half, pos| {
        let part = InstanceId { index, generation: 1 };
        let body = bodies.add(world, &[part], gravity::Body { mass: 8.0, centre: pos, inertia: Mat3::IDENTITY }, false);
        Collider { body, part, serial: index, entered: 0, shape: Shape::Box { half }, floor_geometry: body::FloorGeometry::Collider, local: Pose::IDENTITY, from_body: Pose::IDENTITY,
            pose: Pose { pos, rot: Mat3::IDENTITY }, part_index: 0, centre: Vec3::ZERO, half, group: 0, mask: 0,
            collidable: true, can_touch: true, interested: false, deferred_mesh: false, material: Material::from_properties([0.0; 6]) }
    };
    let mut base = make_box(1, Vec3::new(2.5, 0.3, 2.5), Vec3::ZERO);
    let mut cargo = make_box(2, Vec3::splat(0.9), Vec3::new(0.1, 1.22, 0.0));
    let supported = |b: &Bodies, c: &Collider, p: &Collider| on_mobile_support(b, c, p, Vec3::NEG_Y, Vec3::NEG_Y * 196.2);
    bodies.velocity.linear[base.body] = Vec3::Y * 90.0;
    bodies.velocity.linear[cargo.body] = Vec3::Y * 90.0;
    assert!(supported(&bodies, &cargo, &base));
    assert!(!supported(&bodies, &base, &cargo));
    base.pose.rot = Mat3::from_rotation_z(1.54_f32.to_radians());
    bodies.velocity.spin[base.body] = Vec3::Z * 0.24;
    assert!(supported(&bodies, &cargo, &base));
    bodies.velocity.linear[cargo.body] = Vec3::ZERO;
    assert!(!supported(&bodies, &cargo, &base));
    bodies.velocity.linear[cargo.body] = bodies.velocity.linear[base.body];
    cargo.pose.pos.y += 0.5;
    assert!(!supported(&bodies, &cargo, &base));
    cargo.pose.pos = Vec3::new(1.61, 1.22, 0.0);
    assert!(!supported(&bodies, &cargo, &base));
    cargo.pose.pos = Vec3::new(0.1, 1.22, 0.0);
    base.pose.rot = Mat3::from_rotation_z(0.5);
    assert!(!supported(&bodies, &cargo, &base));
}


#[test]
fn hidden_articulated_ends_keep_separate_mobile_bodies() {
    let (engine, vm) = server_engine();
    run(&vm, &engine, r#"
            game:GetService("Players").CharacterAutoLoads = false
            workspace.Gravity = 0
            local function endpoint(name, x, fixed)
                local part = Instance.new("Part")
                part.Name, part.Size, part.Anchored = name, Vector3.one, fixed
                part.CFrame = CFrame.new(x, 100, 0)
                part.CanCollide, part.CanTouch, part.CanQuery = false, false, false
                part.Parent = workspace
                return Instance.new("Attachment", part)
            end
            local a = endpoint("Anchor", 0, true)
            local p = endpoint("HingeEnd", 0, false)
            local b = endpoint("RopeEnd", 5, false)
            local hinge = Instance.new("HingeConstraint")
            hinge.Attachment0, hinge.Attachment1, hinge.Parent = a, p, a.Parent
            local rope = Instance.new("RopeConstraint")
            rope.Length = 40
            rope.Attachment0, rope.Attachment1, rope.Parent = p, b, b.Parent
            p.Parent.AssemblyAngularVelocity = 3 * Vector3.xAxis
            b.Parent.AssemblyLinearVelocity = 6 * Vector3.xAxis
        "#);
    let advance = || crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
    for _ in 0..3 { advance(); }
    let world = engine.world().workspace;
    let part = |name: &[u8]| engine.state.borrow().dom.find_child(world, name).unwrap();
    let (anchor, hinge, rope) = (part(b"Anchor"), part(b"HingeEnd"), part(b"RopeEnd"));
    {
        let state = engine.state.borrow();
        let bodies = &state.physics.as_ref().unwrap().bodies;
        assert!(bodies.find(anchor).is_none());
        let hinge_body = bodies.find(hinge).unwrap();
        let rope_body = bodies.find(rope).unwrap();
        assert_ne!(hinge_body, rope_body);
        for (id, root) in [(hinge_body, hinge), (rope_body, rope)] {
            assert_eq!(bodies.meta[id].root, root);
            assert!(bodies.inv_mass[id] > 0.0);
            assert!(bodies.meta[id].shapes.is_empty());
        }
    }
    run(&vm, &engine, r#"
            assert(workspace.HingeEnd.AssemblyRootPart == workspace.HingeEnd)
            assert(workspace.RopeEnd.AssemblyRootPart == workspace.RopeEnd)
            assert(workspace.HingeEnd.AssemblyAngularVelocity.X > 2.9)
            assert(workspace.RopeEnd.Position.X > 5.2)
            workspace.RopeEnd.Anchored = true
        "#);
    advance();
    assert!(engine.state.borrow().physics.as_ref().unwrap().bodies.find(rope).is_none());
    run(&vm, &engine, "workspace.RopeEnd.Anchored = false");
    advance();
    assert!(engine.state.borrow().physics.as_ref().unwrap().bodies.find(rope).is_some());
}

#[test]
fn rigid_physics_visual_parts_skip_edits_and_enter_when_any_physics_flag_turns_on() {
    struct Observer;
    impl rows::Source for Observer {
        fn active(&self) -> bool { false }
        fn emit(&mut self, _: &rows::Step<'_>, _: &mut Vec<rows::Row>) {}
    }
    let (engine, vm) = server_engine();
    rows::register(&engine, Observer);
    engine.state.borrow_mut().physics.as_mut().unwrap().timings = Some(Vec::new());
    let harness = include_str!("../../../tests/data/physics-visual-parts.luau");
    run(&vm, &engine, &format!("(function()\n{harness}\nend)()()"));
    let advance = || crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
    for _ in 0..19 { advance(); }
    let folder = engine.state.borrow().dom.find_child(engine.world().workspace, b"PhysicsVisuals").unwrap();
    {
        let state = engine.state.borrow();
        let scene = state.physics.as_ref().unwrap();
        let children = &state.dom.at(folder).children;
        assert_eq!(children.iter().count(), 1_000);
        assert!(children.iter().all(|&part| scene.bodies.find(part).is_none()));
        for body in &scene.bodies.meta {
            assert!(scene.bodies.parts[body.parts.clone()].iter().all(|&part| state.dom.at(part).parent != Some(folder)));
            assert!(scene.bodies.shapes[body.shapes.clone()].iter().all(|piece| state.dom.at(piece.part).parent != Some(folder)));
        }
        let samples = scene.timings.as_ref().unwrap();
        assert!(samples[1..].iter().all(|s| s.skipped), "a visual edit scheduled a physics step");
    }
    let present = |name: &str| {
        let state = engine.state.borrow();
        let part = state.dom.find_child(folder, name.as_bytes()).unwrap();
        state.physics.as_ref().unwrap().bodies.find(part).is_some()
    };
    for name in ["Probe", "VisualLimb"] {
        for flag in ["CanQuery", "CanTouch", "CanCollide"] {
            run(&vm, &engine, &format!("workspace.PhysicsVisuals.{name}.{flag} = true"));
            advance();
            assert!(present(name), "enabling {name}.{flag} did not register the part");
            assert!(!present("VisualRoot"));
            {
                let state = engine.state.borrow();
                let b = &state.physics.as_ref().unwrap().bodies;
                let part = state.dom.find_child(folder, name.as_bytes()).unwrap();
                let body = &b.meta[b.find(part).unwrap()];
                assert!(body.anchored);
                assert_eq!(body.shapes.len(), usize::from(flag == "CanCollide"));
                if name == "VisualLimb" {
                    assert_eq!(body.root, state.dom.find_child(folder, b"VisualRoot").unwrap());
                }
            }
            run(&vm, &engine, &format!("workspace.PhysicsVisuals.{name}.{flag} = false"));
            advance();
            assert!(!present(name), "disabling {name}.{flag} kept the visual part");
        }
    }
    run(&vm, &engine, "workspace.PhysicsVisuals.Probe.CanQuery = true");
    advance();
    run(&vm, &engine, r#"
            local probe = workspace.PhysicsVisuals.Probe
            local limb = Instance.new("Part")
            limb.Name = "Decoration"
            limb.CanCollide, limb.CanTouch, limb.CanQuery = false, false, false
            local joint = Instance.new("Motor6D")
            joint.Part0, joint.Part1, joint.Parent = probe, limb, limb
            limb.Parent = probe
        "#);
    advance();
    let skipped = || engine.state.borrow().physics.as_ref().unwrap().timings.as_ref().unwrap().last().unwrap().skipped;
    assert!(skipped(), "adding a visual limb rebuilt its participating anchor");
    run(&vm, &engine, "workspace.PhysicsVisuals.Probe.Decoration:Destroy()");
    advance();
    assert!(skipped(), "removing a visual limb rebuilt its participating anchor");
    run(&vm, &engine, "workspace.PhysicsVisuals.Probe.CanQuery = false");
    advance();
    run(&vm, &engine, "workspace.Gravity = 24; workspace.PhysicsVisuals.Probe.Anchored = false");
    advance();
    assert!(present("Probe"), "a free visual part still owns its flight");
    run(&vm, &engine, "assert(workspace.PhysicsVisuals.Probe.AssemblyLinearVelocity.Y < 0)");

    run(&vm, &engine, r#"
            local r = workspace.PhysicsVisuals.VisualRoot
            r.RootPriority = 127
            r.CanQuery = true
            r.Anchored = false
            workspace.Gravity = 0
        "#);
    advance();
    assert!(present("VisualRoot") && !present("VisualLimb"));
    run(&vm, &engine, r#"
            local r, l = workspace.PhysicsVisuals.VisualRoot, workspace.PhysicsVisuals.VisualLimb
            assert(l.AssemblyRootPart == r)
            l:ApplyImpulse(Vector3.new(12 * r.AssemblyMass, 0, 0))
        "#);
    advance();
    run(&vm, &engine, r#"
            local r, l = workspace.PhysicsVisuals.VisualRoot, workspace.PhysicsVisuals.VisualLimb
            assert(math.abs(r.AssemblyLinearVelocity.X - 12) < 0.0001)
            assert(math.abs(l.AssemblyLinearVelocity.X - 12) < 0.0001)
            assert(workspace:GetNumAwakeParts() == 3)
            assert((r.Position - l.Position).Magnitude < 0.0001)
            r.Motor6D.Enabled = false
        "#);
    advance();
    assert!(present("VisualLimb"), "a detached visual owns its free flight");
}

#[test]
fn a_saved_place_turns_on_fluid_forces_with_its_air() {
    // Workspace.FluidForces has no script access: only the place sets it (the scored fluid-forces scenes run so).
    let (engine, vm) = server_engine();
    let saved = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data/physics-fluid.rbxlx");
    crate::project::load_snapshot(&engine, &saved, engine.world().game).unwrap();
    run(&vm, &engine, r#"
            assert(math.abs(workspace.AirDensity - 0.0024) < 1e-9, tostring(workspace.AirDensity))
            assert(workspace.GlobalWind == Vector3.new(0, 0, 3), tostring(workspace.GlobalWind))
            local p = Instance.new("Part")
            p.Name, p.Size, p.Position = "Plate", Vector3.new(4, 0.2, 4), Vector3.new(0, 100, 0)
            p.CustomPhysicalProperties = PhysicalProperties.new(0.1, 0.3, 0.5, 1, 1)
            p.Parent = workspace
            p.AssemblyLinearVelocity = Vector3.new(40, 0, 0)
        "#);
    for _ in 0..3 { crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap(); }
    // A 4x0.2x4 plate of density 0.1 flat at 40 studs/s: edge drag slows it, the wind pushes it along z.
    run(&vm, &engine, r#"
            local v = workspace.Plate.AssemblyLinearVelocity
            assert(v.X < 39.99 and v.X > 30, tostring(v))
            assert(v.Z > 0, tostring(v))
        "#);
}

#[test]
fn fluid_drag_does_not_reverse_a_light_plate_in_still_air() {
    let (engine, vm) = server_engine();
    let saved = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data/physics-fluid.rbxlx");
    crate::project::load_snapshot(&engine, &saved, engine.world().game).unwrap();
    run(&vm, &engine, r#"
        workspace.Gravity, workspace.GlobalWind = 0, Vector3.zero
        for i, enabled in {true, false} do
            local p = Instance.new("Part")
            p.Name = enabled and "Light" or "Control"
            p.Size, p.Position = Vector3.new(4, 0.05, 4), Vector3.new(i * 10, 100, 0)
            p.CustomPhysicalProperties = PhysicalProperties.new(0.01, 0.3, 0.5)
            p.EnableFluidForces, p.Parent = enabled, workspace
            p.AssemblyLinearVelocity = Vector3.new(0, 400, 0)
        end
    "#);
    for _ in 0..3 { crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap(); }
    run(&vm, &engine, r#"
        local speed = workspace.Light.AssemblyLinearVelocity.Y
        assert(speed >= -0.0001 and speed < 400, tostring(speed))
        assert(workspace.Control.AssemblyLinearVelocity.Y == 400)
    "#);
}

#[test]
fn a_place_that_asks_for_the_other_solver_runs_on_the_standard_one_with_one_warning() {
    // physics-fluid.rbxlx saves Workspace.NextGenerationPhysicsSolver as Enabled; physics-fixed.rbxlx doesn't.
    for (place, warnings) in [("physics-fluid.rbxlx", 1), ("physics-fixed.rbxlx", 0)] {
        let (engine, vm) = server_engine();
        let saved = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data").join(place);
        crate::project::load_snapshot(&engine, &saved, engine.world().game).unwrap();
        run(&vm, &engine, r#"
                local function part(name, size, position, anchored)
                    local p = Instance.new("Part")
                    p.Name, p.Size, p.Position, p.Anchored, p.EnableFluidForces, p.Parent = name, size, position, anchored, false, workspace
                end
                part("Floor", Vector3.new(40, 2, 40), Vector3.new(0, -1, 0), true)
                part("Box", Vector3.new(2, 2, 2), Vector3.new(0, 3, 0), false)
            "#);
        for _ in 0..120 { crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap(); }
        run(&vm, &engine, r#"
                assert(math.abs(workspace.Box.Position.Y - 1) < 0.1, tostring(workspace.Box.Position))
            "#);
        let state = engine.state.borrow();
        assert_eq!(state.output.entries.iter().filter(|e| e.kind == "warn" && e.message == PLACE_SOLVER_WARNING).count(), warnings, "{place}");
    }
}

#[test]
fn rigid_physics_replays_each_measured_birth_phase_on_independent_free_cubes() {
    assert_eq!(birth_ticks("0"), Some(0));
    assert_eq!(birth_ticks("3"), Some(3));
    assert_eq!(birth_ticks("8"), None);
    for (ticks, fixed, y) in [(0, false, 0.0), (1, false, -0.00166667), (2, false, -0.005), (3, false, -0.01), (4, false, -0.01666667), (5, false, -0.035), (6, false, -0.045), (7, false, -0.05666667), (7, true, -0.01666667)] {
        let (engine, vm) = server_engine();
        if fixed {
            let saved = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data/physics-fixed.rbxlx");
            crate::project::load_snapshot(&engine, &saved, engine.world().game).unwrap();
        }
        let effective = if fixed { 4 } else { ticks };
        set_test_clock(&engine, None, Some(ticks));
        {
            let state = engine.state.borrow();
            let clock = state.physics.as_ref().unwrap().clock_summary(&state, engine.world().workspace);
            assert_eq!(clock["birthTicks"], effective);
            assert_eq!(clock["source"], if fixed { "fixed" } else { "override" });
        }
        run(&vm, &engine, r#"
                workspace.Gravity = 96
                for i, collidable in {true,false} do
                    local p = Instance.new("Part")
                    p.Name, p.Size, p.Position, p.CanCollide = "Cube"..i, Vector3.one, Vector3.new(10*i,0,0), collidable
                    p.Parent = workspace
                end
            "#);
        crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
        let vy = -0.4 * f64::from(effective);
        run(&vm, &engine, &format!(r#"
                for _,p in {{workspace.Cube1,workspace.Cube2}} do
                    assert(math.abs(p.Position.Y - ({y})) < 1e-6, tostring(p.Position.Y))
                    assert(math.abs(p.AssemblyLinearVelocity.Y - ({vy})) < 2e-6)
                end
            "#));
        let first_slots = engine.state.borrow().physics.as_ref().unwrap().clock.first_slots;
        assert_eq!(first_slots, Some(if fixed { 4 } else { usize::from(ticks.min(4)) }));
        crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
        let after_two = if fixed || effective <= 4 { -3.2 } else { vy - 1.6 };
        run(&vm, &engine, &format!("assert(math.abs(workspace.Cube1.AssemblyLinearVelocity.Y - ({after_two})) < 2e-6)"));
    }
}

#[test]
fn driven_speed_crossings_use_the_new_velocity_before_the_next_row() {
    use std::cell::RefCell;
    struct Force {
        part: InstanceId,
        acceleration: f32,
        starts: Rc<RefCell<Vec<usize>>>,
    }
    impl rows::Source for Force {
        fn active(&self) -> bool { true }
        fn connections(&mut self, step: &rows::Step<'_>, out: &mut Vec<rows::Connection>) {
            let body = step.body(self.part).unwrap();
            out.push(rows::Connection { owner: self.part, bodies: [body; 2] });
        }
        fn emit(&mut self, step: &rows::Step<'_>, out: &mut Vec<rows::Row>) {
            let body = step.body(self.part).unwrap();
            let cadence = step.cadence(body);
            if !cadence.first_slice { return; }
            self.starts.borrow_mut().push((240.0 * cadence.dt).round() as usize);
            let mass_dt = cadence.dt / step.inverse_mass(body);
            for (axis, acceleration) in [(Vec3::Y, self.acceleration), (Vec3::X, 1.0)] {
                let impulse = acceleration * mass_dt;
                out.push(rows::Row::single(body, rows::Jacobian { linear: axis, angular: Vec3::ZERO }, 0.0, [impulse; 2]));
            }
        }
    }

    // A transverse unit acceleration independently identifies time by velocity and
    // travel by position. The r3 half step overlaps two ticks of the preceding drift.
    for (residue, ball, acceleration, starts, travel) in [
        (0, false, 4000.0 / 0.7, &[1,1,1,1][..], 10),
        (1, false, 4000.0 / 0.7, &[1,1,1,2][..], 16),
        (2, false, 4000.0 / 0.7, &[1,1,4][..], 27),
        (3, false, 4000.0 / 0.7, &[1,4,2][..], 25),
        (1, false, 2674.0 / 0.7, &[1,1,1,4][..], 34),
        (1, false, 2688.0 / 0.7, &[1,1,1,2][..], 16),
        (0, true, 363.7827 * 240.0, &[1,1,1,1][..], 10),
        (3, true, 363.7827 * 240.0, &[1,1,1,1][..], 10),
    ] {
        let (engine, vm) = server_engine();
        set_test_clock(&engine, Some(residue), None);
        run(&vm, &engine, &format!(r#"
                workspace.Gravity = 0
                local p = Instance.new("Part")
                p.Name, p.Size, p.CanCollide = "Driven", Vector3.one * {}, false
                p.Shape = Enum.PartType.{}
                p.Parent = workspace
            "#, if ball { 0.5 } else { 1.0 }, if ball { "Ball" } else { "Block" }));
        let part = engine.state.borrow().dom.find_child(engine.world().workspace, b"Driven").unwrap();
        let sampled = Rc::new(RefCell::new(Vec::new()));
        rows::register(&engine, Force { part, acceleration, starts: sampled.clone() });
        crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
        assert_eq!(sampled.borrow().as_slice(), starts, "residue {residue}, acceleration {acceleration}");
        let ticks: usize = starts.iter().sum();
        run(&vm, &engine, &format!(r#"
                local p = workspace.Driven
                assert(math.abs(240 * p.AssemblyLinearVelocity.X - {ticks}) < 0.0001)
                assert(math.abs(240^2 * p.Position.X - {travel}) < 0.0001, tostring(p.Position.X))
            "#));
        if ball {
            sampled.borrow_mut().clear();
            crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
            assert_eq!(sampled.borrow().as_slice(), &[1,1,1,1]);
        }
    }
}

#[test]
fn touching_mobile_bodies_keep_the_world_birth_phase() {
    use std::cell::RefCell;
    struct Thrust {
        parts: [InstanceId; 2],
        starts: Rc<RefCell<Vec<usize>>>,
    }
    impl rows::Source for Thrust {
        fn active(&self) -> bool { true }
        fn emit(&mut self, step: &rows::Step<'_>, out: &mut Vec<rows::Row>) {
            let [a, b] = self.parts.map(|part| step.body(part).unwrap());
            let driven = step.cadence(a);
            let passive = step.cadence(b);
            assert_eq!((driven.first_slice, driven.dt), (passive.first_slice, passive.dt));
            if driven.first_slice {
                self.starts.borrow_mut().push((driven.dt * 240.0).round() as usize);
                let impulse = 16.0 * driven.dt;
                out.push(rows::Row::single(a, rows::Jacobian { linear: Vec3::X, angular: Vec3::ZERO }, 0.0, [impulse; 2]));
            }
        }
    }

    // Two equal mobile cubes share a face. Internal contact impulses cancel in their
    // summed velocity and displacement. Both measurements identify the native schedule.
    for (residue, starts, ticks, travel) in [(1, &[1,1,1,4][..], 7, 34), (2, &[1,1,4][..], 6, 27)] {
        let (engine, vm) = server_engine();
        set_test_clock(&engine, Some(residue), None);
        run(&vm, &engine, r#"
                workspace.Gravity = 0
                for i, name in {"Driven", "Passive"} do
                    local part = Instance.new("Part")
                    part.Name, part.Size, part.Position = name, Vector3.one, Vector3.new(i - 1, 0, 0)
                    part.Parent = workspace
                end
            "#);
        let parts = [b"Driven".as_slice(), b"Passive".as_slice()].map(|name| engine.state.borrow().dom.find_child(engine.world().workspace, name).unwrap());
        let sampled = Rc::new(RefCell::new(Vec::new()));
        rows::register(&engine, Thrust { parts, starts: sampled.clone() });
        crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
        assert_eq!(sampled.borrow().as_slice(), starts);
        run(&vm, &engine, &format!(r#"
                local a, b = workspace.Driven, workspace.Passive
                local perTick = 16 / a.AssemblyMass / 240
                assert(b.AssemblyLinearVelocity.X > 0, "the push reached the other cube")
                local ticks = (a.AssemblyLinearVelocity.X + b.AssemblyLinearVelocity.X) / perTick
                local travel = (a.Position.X + b.Position.X - 1) * 240 / perTick
                assert(math.abs(ticks - {ticks}) < 0.001, tostring(ticks))
                assert(math.abs(travel - {travel}) < 0.001, tostring(travel))
            "#));
    }
}

/// Studio 0.751, api_stepping_joint_start and api_hinge_extent_edges.
/// The first vertical impulse of a compact, free mechanism followed a falling cube.
#[test]
fn a_falling_hinge_keeps_the_free_body_clock_at_each_birth_phase() {
    for (phase, slots, coarse, half) in [(0, 4, 4, 4), (1, 4, 7, 5), (2, 4, 6, 4), (3, 4, 5, 5), (1, 3, 3, 3), (0, 5, 8, 6), (0, 3, 3, 4)] {
        let (engine, vm) = server_engine();
        set_test_clock(&engine, Some(phase), None);
        run(&vm, &engine, r#"
            local function block(x, edge)
                local p = Instance.new("Part")
                p.CanCollide, p.Size, p.Position = false, Vector3.one * (edge or 2), Vector3.new(x,400,0)
                p.Parent = workspace
                return p
            end
            shared.Falls = {block(0)}
            local cases = {
                {1,2}, {3,2}, {1,7}, {1,10},
                {1,5.6}, {1,5.8}, {1,8}, {1,8.25},
                {1,6.75,4}, {1,7,4}, {1,9.75,4}, {1,10,4}, {3,7},
                -- api_hinge_extent_cutoffs, relative moments 50.012, 50.025, 100.05 and 100.1.
                {1,math.sqrt(49.012*2/3)}, {1,math.sqrt(49.025*2/3)},
                {1,math.sqrt(99.05*2/3)}, {1,math.sqrt(99.1*2/3)},
            }
            for k,case in cases do
                local count, reach, edge = table.unpack(case)
                local a = block(60*k,edge)
                for i = 1,count do
                    local b = block(60*k + 2*reach*i,edge)
                    local first, second = Instance.new("Attachment",a), Instance.new("Attachment",b)
                    first.Position, second.Position = Vector3.xAxis*reach, Vector3.xAxis*-reach
                    local hinge = Instance.new("HingeConstraint")
                    hinge.Attachment0, hinge.Attachment1, hinge.Parent = first, second, a
                    a = b
                end
                table.insert(shared.Falls, a)
            end
        "#);
        crate::scheduler::step(&vm, &engine, Some(f64::from(slots) / 240.0)).unwrap();
        run(&vm, &engine, &format!(r#"
            local want = {{
                {coarse}, {coarse}, {coarse}, {half}, {slots},
                {coarse}, {half}, {half}, {slots},
                {coarse}, {half}, {half}, {slots}, {slots},
                {coarse}, {half}, {half}, {slots},
            }}
            for i,p in shared.Falls do
                local ticks = -p.AssemblyLinearVelocity.Y * 240 / workspace.Gravity
                assert(math.abs(ticks - want[i]) < 0.0001, i .. " gave " .. ticks .. " expected " .. want[i])
            end
        "#));
    }
}

#[test]
fn a_hinge_resting_on_a_floor_keeps_the_fine_start() {
    let (engine, vm) = server_engine();
    set_test_clock(&engine, Some(1), None);
    run(&vm, &engine, r#"
        local function cube(name, x)
            local p = Instance.new("Part")
            p.Name, p.Size, p.Position = name, Vector3.one * 2, Vector3.new(x,400,0)
            p.Parent = workspace
            return p
        end
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position = true, Vector3.new(20,2,20), Vector3.new(0,398,0)
        floor.Parent = workspace
        local a, b = cube("A", -2), cube("B", 2)
        local left, right = Instance.new("Attachment",a), Instance.new("Attachment",b)
        left.Position, right.Position = Vector3.xAxis*2, Vector3.xAxis*-2
        local hinge = Instance.new("HingeConstraint")
        hinge.Attachment0, hinge.Attachment1, hinge.Parent = left, right, a
    "#);
    crate::scheduler::step(&vm, &engine, Some(4.0 / 240.0)).unwrap();
    let world = engine.world().workspace;
    let state = engine.state.borrow();
    let b = &state.physics.as_ref().unwrap().bodies;
    for name in [b"A", b"B"] {
        let part = state.dom.find_child(world, name).unwrap();
        assert_eq!(b.meta[b.find(part).unwrap()].stride, 1);
    }
}

#[test]
fn a_spring_between_falling_pairs_keeps_the_fine_start_in_either_order() {
    let (engine, vm) = server_engine();
    set_test_clock(&engine, Some(1), None);
    run(&vm, &engine, r#"
        local function block(x,edge)
            local p = Instance.new("Part")
            p.CanCollide, p.Size, p.Position = false, Vector3.one * edge, Vector3.new(x,400,0)
            p.Parent = workspace
            return p
        end
        local function join(kind, a, b)
            local left, right = Instance.new("Attachment",a), Instance.new("Attachment",b)
            local joint = Instance.new(kind)
            if kind == "HingeConstraint" then
                left.Position, right.Position = Vector3.xAxis*3, Vector3.xAxis*-3
            else
                joint.FreeLength = 6
            end
            joint.Attachment0, joint.Attachment1, joint.Parent = left, right, a
        end
        shared.Pairs = {}
        for i,edge in {2,4} do
            local x = 40*i
            local a, b = block(x,edge), block(x+6,edge)
            local c, d = block(x+12,6-edge), block(x+18,6-edge)
            if i == 1 then join("SpringConstraint",b,c) end
            join("HingeConstraint",a,b)
            join("HingeConstraint",c,d)
            if i == 2 then join("SpringConstraint",b,c) end
            table.insert(shared.Pairs,a)
            table.insert(shared.Pairs,d)
        end
    "#);
    crate::scheduler::step(&vm, &engine, Some(4.0 / 240.0)).unwrap();
    run(&vm, &engine, r#"
        for i,p in shared.Pairs do
            local ticks = -p.AssemblyLinearVelocity.Y * 240 / workspace.Gravity
            assert(math.abs(ticks - 4) < 0.0001, i .. " gave " .. ticks)
        end
    "#);
}

#[test]
fn rigid_physics_spring_and_free_body_join_their_own_grid_from_one_world_phase() {
    use std::cell::RefCell;
    struct Spring(InstanceId, InstanceId, Rc<RefCell<Vec<usize>>>);
    impl rows::Source for Spring {
        fn active(&self) -> bool { true }
        fn connections(&mut self, step: &rows::Step<'_>, out: &mut Vec<rows::Connection>) {
            let body = step.body(self.1).unwrap();
            out.push(rows::Connection { owner: self.0, bodies: [body; 2] });
        }
        fn emit(&mut self, step: &rows::Step<'_>, _: &mut Vec<rows::Row>) {
            let cadence = step.cadence(step.body(self.1).unwrap());
            if cadence.first_slice { self.2.borrow_mut().push((240.0 * cadence.dt).round() as usize); }
        }
    }
    for (residue, slots, free_ticks, starts) in [(2, 4, 6, &[1,1,2][..]), (1, 3, 3, &[1,2][..])] {
        let (engine, vm) = server_engine();
        set_test_clock(&engine, Some(residue), None);
        run(&vm, &engine, r#"
                workspace.Gravity = 96
                for i, name in {"Free", "Load"} do
                    local part = Instance.new("Part")
                    part.Name, part.CanCollide, part.Position = name, false, Vector3.new(10*i,100,0)
                    part.Parent = workspace
                end
                Instance.new("SpringConstraint", workspace).Name = "Spring"
            "#);
        let find = |name| engine.state.borrow().dom.find_child(engine.world().workspace, name).unwrap();
        let sampled = Rc::new(RefCell::new(Vec::new()));
        rows::register(&engine, Spring(find(b"Spring"), find(b"Load"), sampled.clone()));
        crate::scheduler::step(&vm, &engine, Some(f64::from(slots) / 240.0)).unwrap();
        assert_eq!(sampled.borrow().as_slice(), starts);
        run(&vm, &engine, &format!("assert(math.abs(workspace.Free.AssemblyLinearVelocity.Y + {}) < 1e-5)", 0.4 * f64::from(free_ticks)));
    }
}

#[test]
fn rigid_physics_glider_birth_integrates_each_fine_step_and_catches_up_at_second_post() {
    for first_ticks in [3, 4] {
        let (engine, vm) = server_engine();
        set_test_clock(&engine, Some(0), None);
        run(&vm, &engine, r#"
                workspace.Gravity = 19.62
                local root = Instance.new("Part")
                root.Name, root.Size, root.CanCollide, root.Position = "Glider", Vector3.new(2,1,1), false, Vector3.new(0,17,0)
                root.Parent = workspace
                local wing = Instance.new("Part")
                wing.Size, wing.CanCollide, wing.Position, wing.Parent = Vector3.one, false, Vector3.new(0,17,2), workspace
                local weld = Instance.new("WeldConstraint")
                weld.Part0, weld.Part1, weld.Parent = root, wing, root
                root.AssemblyLinearVelocity = Vector3.new(31,0,0)
            "#);
        let first_dt = f64::from(first_ticks) / 240.0;
        crate::scheduler::step(&vm, &engine, Some(first_dt)).unwrap();
        let first_y = 17.0 - 19.62 / (240.0 * 240.0) * f64::from(first_ticks * (first_ticks + 1) / 2);
        run(&vm, &engine, &format!(r#"
                local p = workspace.Glider
                assert(math.abs(p.Position.Y - {first_y}) < 3e-6, tostring(p.Position.Y))
                assert(math.abs(p.Position.X - 31 * {first_dt}) < 1e-6)
                assert(math.abs(p.AssemblyLinearVelocity.Y + 19.62 * {first_dt}) < 1e-6)
            "#));
        crate::scheduler::step(&vm, &engine, Some(f64::from(8 - first_ticks) / 240.0)).unwrap();
        run(&vm, &engine, r#"
                local p = workspace.Glider
                assert(math.abs(p.Position.Y - (17 - 19.62 * 42 / (240 * 240))) < 3e-6, tostring(p.Position.Y))
                assert(math.abs(p.AssemblyLinearVelocity.Y + 19.62 / 30) < 1e-6)
            "#);
        let state = engine.state.borrow();
        let clock = &state.physics.as_ref().unwrap().clock;
        assert_eq!(clock.first_slots, Some(first_ticks as usize));
        assert_eq!(clock.next, 8);
    }
}

#[test]
fn rigid_physics_new_bodies_share_the_dgt_phase_across_simulation_callbacks() {
    for (residue, ticks) in [(0, 4), (3, 5)] {
        let (engine, vm) = server_engine();
        set_test_clock(&engine, Some(residue), None);
        run(&vm, &engine, &format!(r#"
                workspace.Gravity = 96
                local rs = game:GetService("RunService")
                for i, name in {{"PreSimulation","PostSimulation","Heartbeat"}} do
                    rs[name]:Once(function()
                        local p = Instance.new("Part")
                        p.Name, p.Size, p.CanCollide, p.Position = name, Vector3.one, false, Vector3.new(i*10,0,0)
                        p:SetAttribute("birthResidue", math.round(240 * workspace.DistributedGameTime) % 4)
                        p.Parent = workspace
                    end)
                end
                assert(math.round(240 * workspace.DistributedGameTime) % 4 == {residue})
            "#));
        crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
        let speed = 0.4 * f64::from(ticks);
        run(&vm, &engine, &format!(r#"
                for _,p in {{workspace.PreSimulation, workspace.PostSimulation, workspace.Heartbeat}} do
                    assert(p:GetAttribute("birthResidue") == {residue})
                end
                assert(math.abs(workspace.PreSimulation.AssemblyLinearVelocity.Y + {speed}) < 1e-6)
                assert(workspace.PostSimulation.Position.Y == 0 and workspace.Heartbeat.Position.Y == 0)
            "#));
        crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
        run(&vm, &engine, &format!(r#"
                for _,p in {{workspace.PostSimulation, workspace.Heartbeat}} do
                    assert(math.abs(p.AssemblyLinearVelocity.Y + {speed}) < 1e-6)
                end
                assert(math.abs(workspace.PreSimulation.AssemblyLinearVelocity.Y + {speed} + 1.6) < 2e-6)
            "#));
    }
}

#[test]
fn rigid_physics_fast_torsion_retains_its_fine_rate_through_reversals() {
    let world = InstanceId { index: 0, generation: 1 };
    let part = InstanceId { index: 1, generation: 1 };
    let mut bodies = Bodies::default();
    let body = gravity::Body { mass: 8.0, centre: Vec3::ZERO, inertia: Mat3::from_diagonal(Vec3::splat(16.0 / 3.0)) };
    let id = bodies.add(world, &[part], body, false);
    let m = &mut bodies.meta[id];
    m.min_edge = 2.0;
    m.radius = Vec3::ONE.length();
    m.rate_change = Some(rows::RateChange { tick: 3, before: 1 });
    let measured = [1.1583023_f32, 69.99034, -225.7695, 399.42487, -314.99905, 27.23149,
        277.87518, -403.2804, 268.15656, 40.017807, -322.08682, 395.92395, -214.02597,
        -105.92612, 357.20187, -377.59613, 154.13626, 168.66774];
    for (i, &spin) in measured.iter().enumerate() {
        let first = (i + 1) * 4;
        m.stride = angular_stride(m, spin * spin, true, first);
        let clock = m.clock();
        let starts: Vec<_> = (first..first + 4).filter_map(|tick| clock.starting(tick)).collect();
        let expected: &[usize] = match i { 0 | 1 => &[4], 17 => &[1, 1, 1, 4], _ => &[1, 1, 1, 1] };
        assert_eq!(starts, expected, "Studio interval ending at f{}", i + 2);
    }
}

#[test]
fn rigid_physics_two_resting_layers_skip_all_two_hundred_measured_steps() {
    let (engine, vm) = server_engine();
    engine.state.borrow_mut().physics.as_mut().unwrap().timings = Some(Vec::with_capacity(660));
    let prelude = include_str!("../../../tools/physics/prelude.luau");
    let scene = include_str!("../../../tools/physics/scenarios/perf/pile-1000-resting.luau");
    run(&vm, &engine, &format!("local PH = (function()\n{prelude}\nend)()(650, false, function() end, 451)\n{scene}"));
    let state = engine.state.borrow();
    let physics = state.physics.as_ref().unwrap();
    let samples = physics.timings.as_ref().unwrap();
    assert_eq!(physics.awake_parts, 0);
    assert!(samples.len() >= 650);
    assert!(samples[samples.len() - 200..].iter().all(|sample| sample.skipped));
}

/// Anchored MeshParts start as 1 deferred placeholder collider when `R_ENGINE_PHYSICS_LAZY_MESH_COLLIDERS`
/// is on, stay unexpanded when untouched, and lazily expand into exact hulls on first broadphase
/// overlap to produce bit-identical poses and velocities to eager hull construction.
#[test]
fn lazy_anchored_mesh_colliders_match_eager_bit_for_bit() {
    let simulate = |lazy: bool| -> (usize, usize, Vec<[u32; 6]>) {
        let job = crate::env_track::Job::new([(
            "R_ENGINE_PHYSICS_LAZY_MESH_COLLIDERS",
            Some(if lazy { "1" } else { "0" }),
        )])
        .unwrap();
        let _entered = crate::env_track::enter(Some(job));
        let (engine, vm) = server_engine();
        run(&vm, &engine, r#"
                local asset = game:GetService("AssetService")
                local edit = asset:CreateEditableMesh()
                local v0 = edit:AddVertex(Vector3.new(-4, -1, -4))
                local v1 = edit:AddVertex(Vector3.new( 4, -1, -4))
                local v2 = edit:AddVertex(Vector3.new( 4, -1,  4))
                local v3 = edit:AddVertex(Vector3.new(-4, -1,  4))
                local v4 = edit:AddVertex(Vector3.new( 0,  2,  0))
                edit:AddTriangle(v0, v1, v2)
                edit:AddTriangle(v0, v2, v3)
                edit:AddTriangle(v0, v1, v4)
                edit:AddTriangle(v1, v2, v4)
                edit:AddTriangle(v2, v3, v4)
                edit:AddTriangle(v3, v0, v4)
                local near = asset:CreateMeshPartAsync(Content.fromObject(edit), { CollisionFidelity = Enum.CollisionFidelity.PreciseConvexDecomposition })
                near.Name, near.Anchored, near.Size, near.CFrame, near.Parent = "NearMesh", true, Vector3.new(8, 3, 8), CFrame.new(0, 0, 0), workspace
                local far = asset:CreateMeshPartAsync(Content.fromObject(edit), { CollisionFidelity = Enum.CollisionFidelity.PreciseConvexDecomposition })
                far.Name, far.Anchored, far.Size, far.CFrame, far.Parent = "FarMesh", true, Vector3.new(8, 3, 8), CFrame.new(500, 0, 0), workspace
                local ball = Instance.new("Part")
                ball.Name, ball.Shape, ball.Size, ball.CFrame, ball.Parent = "Ball", Enum.PartType.Ball, Vector3.new(2, 2, 2), CFrame.new(0.8, 6, 0.4), workspace
            "#);
        let mut trace = Vec::new();
        let mut deferred_after_step0 = 0;
        let ball = {
            let state = engine.state.borrow();
            let ws = engine.world().workspace;
            state.dom.at(ws).children.iter().copied()
                .find(|&id| state.dom.at(id).name.as_bytes() == b"Ball")
                .expect("Ball in workspace")
        };
        let cframe_name = engine.reflection.name_id("CFrame").unwrap();
        let vel_name = engine.reflection.name_id("AssemblyLinearVelocity").unwrap();
        for step in 0..45 {
            crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
            let state = engine.state.borrow();
            if step == 0 {
                deferred_after_step0 = state.physics.as_ref().unwrap().bodies.deferred_count;
            }
            let pos = crate::world::frame::affine_of(state.dom.raw_get(ball, cframe_name)).translation;
            let vel = state.dom.raw_get(ball, vel_name).and_then(crate::world::frame::vector_of).unwrap_or(Vec3::ZERO);
            trace.push([
                pos.x.to_bits(), pos.y.to_bits(), pos.z.to_bits(),
                vel.x.to_bits(), vel.y.to_bits(), vel.z.to_bits(),
            ]);
        }
        let deferred_after_hit = engine.state.borrow().physics.as_ref().unwrap().bodies.deferred_count;
        (deferred_after_step0, deferred_after_hit, trace)
    };
    let (eager_0, eager_end, eager_trace) = simulate(false);
    let (lazy_0, lazy_end, lazy_trace) = simulate(true);
    assert_eq!((eager_0, eager_end), (0, 0), "eager mode never defers");
    assert_eq!(lazy_0, 2, "both anchored meshes start deferred before ball reaches near mesh");
    assert_eq!(lazy_end, 1, "near mesh expands on contact while far mesh stays deferred");
    assert_eq!(lazy_trace, eager_trace, "lazy mesh expansion must match eager physics bit-for-bit");
}

/// Runs `case` in a world with a floor (its top at 0) far under the top of the Terrain's empty box (126), then checks that the
/// Terrain has no body and no shape of its own.
fn terrain_case(case: &str) {
    let (engine, vm) = server_engine();
    run(&vm, &engine, &format!(r#"
            game:GetService("Players").CharacterAutoLoads = false
            local terrain = workspace.Terrain
            local post = game:GetService("RunService").PostSimulation
            local function frames(n) for _ = 1, n do post:Wait() end end
            local function part(name, position, anchored)
                local p = Instance.new("Part")
                p.Name, p.Size, p.Anchored, p.CFrame, p.Parent = name, Vector3.one * 2, anchored or false, CFrame.new(position), workspace
                return p
            end
            local floor = part("Floor", Vector3.new(0, -2, 0), true)
            floor.Size = Vector3.new(256, 4, 256)
            local function join(kind, p)
                local j = Instance.new(kind)
                if j:IsA("AnimationConstraint") then
                    local a0, a1 = Instance.new("Attachment"), Instance.new("Attachment")
                    a0.CFrame, a0.Parent, a1.Parent = p.CFrame, terrain, p
                    j.IsKinematic, j.Attachment0, j.Attachment1 = true, a0, a1
                else
                    j.Part0, j.Part1 = terrain, p
                    if j:IsA("JointInstance") then j.C0 = p.CFrame end
                end
                j.Parent = p
                return j
            end
            local KINDS = {{ "AnimationConstraint", "WeldConstraint", "Weld", "Motor6D" }}
            -- where it comes to rest: still for 15 frames on end, so never the top of a bounce
            local function settle(p)
                local still = 0
                for _ = 1, 900 do
                    frames(1)
                    still = if p.AssemblyLinearVelocity.Magnitude < 0.01 then still + 1 else 0
                    if still == 15 then return end
                end
                error(p.Name .. " never came to rest: " .. tostring(p.Position))
            end
            local function falls_through(label)
                local ball = part("Ball", Vector3.new(40, 135, 40))
                settle(ball)
                assert(math.abs(ball.Position.Y - 1) < 0.1, label .. ": the ball rests at " .. ball.Position.Y)
                ball:Destroy()
            end
            {case}
        "#));
    let terrain = engine.state.borrow_mut().dom.instances_of_class(engine.reflection.class_id("Terrain").unwrap());
    let state = engine.state.borrow();
    assert_eq!(terrain.len(), 1);
    let bodies = &state.physics.as_ref().unwrap().bodies;
    assert!(bodies.find(terrain[0]).is_none(), "the Terrain has a body");
    assert!(bodies.meta.iter().filter(|m| m.valid).all(|m| bodies.shapes[m.shapes.clone()].iter().all(|shape| shape.part != terrain[0])), "the Terrain has a shape");
}

#[test]
fn terrain_joined_before_the_first_step_gets_no_body() {
    terrain_case(r#"
            local held = {}
            for i, kind in KINDS do
                held[i] = part(kind, Vector3.new(8 * i, 60, 0))
                join(kind, held[i])
            end
            frames(30)
            for i, p in held do assert((p.Position - Vector3.new(8 * i, 60, 0)).Magnitude < 0.001, p.Name .. " moved to " .. tostring(p.Position)) end
            falls_through("joined before the first step")
        "#);
}

#[test]
fn terrain_joined_by_a_later_edit_gets_no_body() {
    terrain_case(r#"
            frames(5)
            for _, kind in KINDS do
                local p = part(kind, Vector3.new(0, 60, 0))
                local j = join(kind, p)
                frames(30)
                assert((p.Position - Vector3.new(0, 60, 0)).Magnitude < 0.001, kind .. " moved to " .. tostring(p.Position))
                falls_through(kind)
                j:Destroy()
                settle(p)
                assert(math.abs(p.Position.Y - 1) < 0.1, kind .. " let go rests at " .. p.Position.Y)
                p:Destroy()
            end
        "#);
}

#[test]
fn terrain_in_another_parts_assembly_gets_no_body() {
    terrain_case(r#"
            frames(5)
            local near, far = part("Near", Vector3.new(0, 60, 0)), part("Far", Vector3.new(4, 60, 0))
            far.RootPriority = 100
            local weld = Instance.new("WeldConstraint")
            weld.Part0, weld.Part1, weld.Parent = near, far, near
            frames(1)
            local held = near.Position
            join("AnimationConstraint", near)
            frames(30)
            -- an edit of the far part builds the whole assembly again from it, the Terrain in it
            far.Size = Vector3.new(2, 3, 2)
            frames(5)
            falls_through("through a welded part")
            far.CanCollide, far.CanTouch, far.CanQuery = false, false, false
            near.CanCollide, near.CanTouch, near.CanQuery = false, false, false
            frames(5)
            falls_through("every joined part left out")
            assert((near.Position - held).Magnitude < 0.001, "near moved to " .. tostring(near.Position))
        "#);
}

/// Recorded in Studio 0.751, a rotation of the kind studio_free_rotation_steps.luau reads: its smallest entry took several steps to
/// settle.
#[test]
fn rigid_physics_a_rotation_it_does_not_turn_settles() {
    let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
    let lua = crate::luau::Lua::new().expect("VM");
    lua::start(&lua, &engine).unwrap();
    run(&lua, &engine, r#"
            local post = game:GetService("RunService").PostSimulation
            local function frames(n) for _ = 1, n do post:Wait() end end
            local Given = { 0.722490549, 0.4314349, 0.540251195, -0.463976234, -0.276762396, 0.841503739, 0.512575269, -0.85864222, 0.000217319233 }
            local function made(x, anchored)
                local part = Instance.new("Part")
                part.Anchored, part.CFrame = anchored, CFrame.new(x, 500, 0, table.unpack(Given))
                part.Parent = workspace
                return function()
                    local out = {}
                    for i, value in { part.CFrame:GetComponents() } do
                        if i > 3 then table.insert(out, string.format("%.9g", value)) end
                    end
                    return table.concat(out, " ")
                end
            end
            local free, held = made(0, false), made(20, true)
            local was = held()
            assert(free() == was)
            frames(40)
            assert(held() == was, held())
            assert(free() == "0.722490549 0.4314349 0.540251195 -0.463976264 -0.276762396 0.841503799 0.512575328 -0.85864222 0.000217337321", free())
        "#);
}
