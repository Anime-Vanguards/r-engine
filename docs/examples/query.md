```no_run
use r_engine::{Emulator, Engine, Options, mount::ProjectSpec, services::query::Query};
let engine = Engine::new(Options { mode: "play".into(), ..Options::default() })?;
let emulator = Emulator::start(engine, &ProjectSpec::default())?;
emulator.run("Make", "local Model = Instance.new('Model') Instance.new('Part', Model) Model.Parent = workspace")?;
let workspace = emulator.engine.world().workspace;
let query = Query::parse("Model > Part").map_err(|error| error.to_string())?;
let found = query.descendants(&emulator.lua, &emulator.engine, workspace).map_err(|error| error.to_string())?;
assert_eq!(found.len(), 1);
assert!(query.matches(&emulator.lua, &emulator.engine, workspace, found[0]).map_err(|error| error.to_string())?);
assert_eq!(Query::parse("Part)").unwrap_err().message(), "Unexpected trailing character: ')'");
# Ok::<(), String>(())
```
