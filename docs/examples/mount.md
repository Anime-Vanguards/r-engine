```no_run
use r_engine::{Emulator, Engine, Options, mount::{DomTemplate, ProjectSpec}};
let template = DomTemplate::new(ProjectSpec { roots: vec!["game/src".into()], ..Default::default() });
for _ in 0..8 {
    let emulator = Emulator::from_template(Engine::new(Options::default())?, &template)?;
    emulator.run("Job", "print(#game.ReplicatedStorage:GetChildren())")?;
}
# Ok::<(), String>(())
```
