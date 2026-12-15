use crate::{Engine, Options, RunContext, lua, scheduler, world::tests::run};

fn scene() -> (mlua::Lua, std::rc::Rc<Engine>) {
    let opts = Options { physics: true, mode: "play".into(),
        run_context: RunContext::Server, ..Options::default() };
    let engine = Engine::new(opts).unwrap();
    let vm = mlua::Lua::new();
    lua::start(&vm, &engine).unwrap();
    super::super::set_test_clock(&engine, Some(1), None);
    (vm, engine)
}

fn frame(vm: &mlua::Lua, engine: &std::rc::Rc<Engine>) {
    scheduler::step(vm, engine, Some(1.0 / 60.0)).unwrap();
}

/// r-engine public issue 102: the physics does not simulate a spring, rod, rope, torsion spring or plane constraint. The run's
/// unemulated report lists each one that would act, once however often it is edited; one that is disabled, out of the
/// Workspace or in a WorldModel is not listed
#[test]
fn a_run_lists_the_constraints_it_does_not_simulate() {
    let listed = || {
        let (vm, engine) = scene();
        run(&vm, &engine, r#"
            local function made(kind, x, enabled, parent)
                local p, a = Instance.new("Part"), Instance.new("Part")
                p.Size, p.Position, p.CanCollide = Vector3.one, Vector3.new(x, 100, 2), false
                a.Size, a.Position, a.Anchored, a.CanCollide = Vector3.one, Vector3.new(x, 100, 0), true, false
                local j = Instance.new(kind)
                j.Attachment0, j.Attachment1 = Instance.new("Attachment", a), Instance.new("Attachment", p)
                j.Enabled = enabled
                j.Parent = p
                a.Parent, p.Parent = parent or workspace, parent or workspace
                return j
            end
            for i, kind in { "SpringConstraint", "SpringConstraint", "RodConstraint", "RopeConstraint", "TorsionSpringConstraint", "PlaneConstraint" } do
                made(kind, 3 * i, true)
            end
            made("SpringConstraint", 30, false)
            made("SpringConstraint", 33, true, game:GetService("ReplicatedStorage"))
            made("SpringConstraint", 36, true, Instance.new("WorldModel", workspace))
            shared.spring = workspace:FindFirstChildWhichIsA("SpringConstraint", true)
        "#);
        frame(&vm, &engine);
        run(&vm, &engine, "shared.spring.Stiffness = 50");
        frame(&vm, &engine);
        let used = engine.state.borrow().output.unemulated();
        used.into_iter().map(|used| (used.member, used.count)).collect::<Vec<_>>()
    };
    let note = |class: &str, count| (format!("Constraint.Active (a {class}, which the physics does not simulate)"), count);
    assert_eq!(listed(), [note("SpringConstraint", 2), note("RodConstraint", 1), note("RopeConstraint", 1),
        note("TorsionSpringConstraint", 1), note("PlaneConstraint", 1)]);
}
