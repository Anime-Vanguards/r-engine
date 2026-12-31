#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use crate::{Engine, Options, lua, world::tests::run};

#[test]
fn humanoid_translation_pairs_respect_the_birth_deadline_and_callback_end() {
    let change = Some(RateChange { tick: 4, before: 1 });
    let starts = |first, count| (0..count).map(|slice|
        Schedule { first, count, slice, frame_dt: count as f32 / 240.0 }.starts_translation_pair(change)
    ).collect::<Vec<_>>();
    assert_eq!(starts(2, 4), [false, false, true, false]);
    assert_eq!(starts(3, 3), [false, true, false]);
    assert_eq!(starts(6, 3), [true, false, false]);
    assert_eq!(starts(9, 1), [false]);
}

struct Suspension {
    rider: InstanceId,
    links: Vec<(BodyId, BodyId)>,
}

impl Source for Suspension {
    fn active(&self) -> bool { true }

    fn connections(&mut self, step: &Step<'_>, out: &mut Vec<Connection>) {
        if let Some(body) = step.body(self.rider).filter(|&id| step.awake(id)) {
            out.push(Connection { owner: self.rider, bodies: [body; 2] });
        }
    }

    fn emit(&mut self, step: &Step<'_>, rows: &mut Vec<Row>) {
        self.links.clear();
        let Some(rider) = step.body(self.rider).filter(|&id| step.awake(id)) else { return };
        let pos = step.centre(rider);
        let mut floor = None;
        step.visit_geometry(rider, pos - Vec3::new(0.1, 3.1, 0.1), pos - Vec3::new(-0.1, 2.9, -0.1), |piece| {
            assert_ne!(piece.body, rider);
            if step.inverse_mass(piece.body) == 0.0 { floor = Some(piece.body); }
        });
        if let Some(floor) = floor {
            rows.push(Row::point([floor, rider], [Vec3::ZERO; 2], Vec3::Y, 0.0, [0.0, f32::INFINITY]));
            self.links.push((rider, floor));
        }
    }

    fn supports(&self) -> &[(BodyId, BodyId)] { &self.links }
}

#[test]
fn rigid_physics_source_support_survives_reindex_and_wakes_across_a_gap() {
    let engine = Engine::new(Options { physics: true, mode: "play".into(), ..Options::default() }).unwrap();
    let lua = crate::luau::Lua::new().expect("VM");
    lua::start(&lua, &engine).unwrap();
    run(&lua, &engine, r#"
            local floor = Instance.new("Part")
            floor.Name, floor.Size, floor.Position, floor.Anchored = "Support", Vector3.new(12, 1, 12), Vector3.new(0, -0.5, 0), true
            floor.Parent = workspace
            local rider = Instance.new("Part")
            rider.Name, rider.Size, rider.Position, rider.Parent = "Rider", Vector3.one, Vector3.new(0, 3, 0), workspace
        "#);
    let rider = engine.state.borrow().dom.find_child(engine.world().workspace, b"Rider").unwrap();
    register(&engine, Suspension { rider, links: Vec::with_capacity(1) });
    run(&lua, &engine, r#"
            local step = game:GetService("RunService").PostSimulation
            local rider, floor = workspace.Rider, workspace.Support
            for i = 1, 90 do step:Wait() end
            assert(workspace:GetNumAwakeParts() == 0 and math.abs(rider.Position.Y - 3) < 0.05, "rider did not sleep over the gap")
            local far = Instance.new("Part")
            far.Anchored, far.Position, far.Parent = true, Vector3.new(80, 80, 80), workspace
            step:Wait()
            assert(workspace:GetNumAwakeParts() == 0, "an unrelated part woke the rider")
            floor.Position += Vector3.new(30, 0, 0)
            for i = 1, 5 do step:Wait() end
            assert(rider.AssemblyLinearVelocity.Y < -1 and rider.Position.Y < 2.9, "support moved without waking the rider")
            rider.Position, rider.AssemblyLinearVelocity = Vector3.new(30, 3, 0), Vector3.zero
            for i = 1, 90 do step:Wait() end
            assert(workspace:GetNumAwakeParts() == 0, "rider did not sleep on the moved floor")
            floor:Destroy()
            for i = 1, 5 do step:Wait() end
            assert(rider.AssemblyLinearVelocity.Y < -1 and rider.Position.Y < 2.9, "support removed without waking the rider")
        "#);
}
