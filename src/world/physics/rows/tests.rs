#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use std::rc::Rc;
use crate::{NameId, Options, RunContext, world::frame};

#[derive(Default)]
struct Observed {
    impulses: Vec3,
    published: Vec3,
    frames: usize,
}

struct OffsetDrive {
    part: InstanceId,
    cframe: NameId,
    dimensions: usize,
    speed: f32,
    observed: Rc<RefCell<Observed>>,
}

impl Source for OffsetDrive {
    fn active(&self) -> bool { true }

    fn connections(&mut self, step: &Step<'_>, out: &mut Vec<Connection>) {
        if let Some(body) = step.body(self.part) { out.push(Connection { owner: self.part, bodies: [body; 2] }); }
    }

    fn emit(&mut self, step: &Step<'_>, out: &mut Vec<Row>) {
        let body = step.body(self.part).unwrap();
        let cadence = step.cadence(body);
        if !cadence.first_slice { return; }
        assert_eq!(step.frame_dt, 1.0 / 60.0);
        let first = out.len();
        let offset = Vec3::new(1.0, 1.0, 0.0);
        for &axis in &[Vec3::X, Vec3::Y, Vec3::Z][..self.dimensions] {
            let jacobian = Jacobian { linear: axis, angular: offset.cross(axis) };
            let mut row = Row::single(body, jacobian, self.speed * axis.x, [-1.0, 1.0]);
            row.mechanism = Some(self.part);
            out.push(row);
        }
        step.limit_magnitude(out, first, 16.0 * cadence.dt);
    }

    fn solved(&mut self, rows: &[Row]) {
        let mut observed = self.observed.borrow_mut();
        for (i, row) in rows.iter().enumerate() { observed.impulses[i] = row.impulse; }
    }

    fn end_frame(&mut self, state: &mut State) {
        let mut observed = self.observed.borrow_mut();
        observed.published = frame::affine_of(state.dom.raw_get(self.part, self.cframe)).translation.into();
        observed.frames += 1;
    }
}

#[test]
fn rigid_physics_offset_disk_and_sphere_publish_free_and_limited_impulses() {
    for (dimensions, speed) in [(2, 100.0), (3, 100.0), (2, 1.0), (3, 1.0), (2, 0.02), (3, 0.02)] {
        let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, ..Options::default() }).unwrap();
        let lua = crate::luau::Lua::new().expect("VM");
        crate::lua::start(&lua, &engine).unwrap();
        crate::world::tests::run(&lua, &engine, r#"
                workspace.Gravity = 0
                local p = Instance.new("Part")
                p.Name, p.Size, p.CanCollide = "Driven", Vector3.one * 2, false
                p.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0)
                p.Position, p.Parent = Vector3.zero, workspace
            "#);
        let part = engine.state.borrow().dom.find_child(engine.world().workspace, b"Driven").unwrap();
        // This projection covers one coarse physical interval on an already-live body.
        crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
        let observed = Rc::new(RefCell::new(Observed::default()));
        register(&engine, OffsetDrive { part, cframe: engine.reflection.name_id("CFrame").unwrap(), dimensions, speed, observed: observed.clone() });
        crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();

        let sample = observed.borrow();
        let impulse = sample.impulses;
        let radius = 16.0 / 60.0;
        // The point's XY inverse effective mass is [[5,-3],[-3,5]] / 16.
        let free = Vec3::new(5.0, 3.0, 0.0) * speed;
        if free.length() <= radius {
            assert!(impulse.distance(free) < 1e-6, "{impulse:?}");
        } else {
            // Both 0.747 offset-cube-limits takes distinguish a bounded point
            // solve from normalizing the free impulse. With equal XY diagonals
            // the remaining point-speed error is normal to the impulse circle.
            let point_speed = Vec3::new(5.0 * impulse.x - 3.0 * impulse.y,
                5.0 * impulse.y - 3.0 * impulse.x, 0.0) / 16.0;
            let remaining = Vec3::X * speed - point_speed;
            assert!((impulse.length() - radius).abs() < 1e-6);
            assert!(impulse.normalize().distance(remaining.normalize()) < 1e-6, "{impulse:?}");
            if speed == 1.0 {
                // planeLate and vectorLate have the same measured one-start
                // momentum change on their 8-unit mass at PH4.
                let measured = Vec3::new(0.03329604, 0.001658812, 0.0) * 8.0;
                assert!(impulse.distance(measured) < 0.00004, "{impulse:?}");
            }
        }
        assert!(sample.published.distance(impulse / (8.0 * 60.0)) < 1e-7);
        assert_eq!(sample.frames, 1);
    }
}
