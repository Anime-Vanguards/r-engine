```no_run
use r_engine::{Emulator, Engine, Options, mount::ProjectSpec};
let engine = Engine::new(Options { mode: "play".into(), ..Options::default() })?;
let spec = ProjectSpec { roots: vec!["C:/game/shared".into(), "C:/game/src".into()], ..Default::default() };
let emulator = Emulator::start(engine, &spec)?;
let call = emulator.run("Probe", "print(workspace.Gravity) task.wait(1) print('a second later')")?;
emulator.run_until(2.0)?;
assert!(call.is_finished()?);
for line in emulator.output() {
    println!("{} {}", line.kind, line.message);
}
# Ok::<(), String>(())
```
