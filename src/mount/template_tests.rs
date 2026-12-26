#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
use super::*;
use crate::{Emulator, Options};

/// Every instance of a mounted engine, in slot order: its serial, class and full name
fn dump(emulator: &Emulator) -> Vec<String> {
    let engine = &emulator.engine;
    let state = engine.state.borrow();
    (0..state.dom.slot_count())
        .filter_map(|index| state.dom.id_at_slot(index as u32))
        .map(|id| {
            let instance = state.dom.at(id);
            format!("{} {} {}", instance.serial, engine.reflection.class(instance.class).name, state.dom.full_name(&engine.reflection, id))
        })
        .collect()
}

/// A project folder of its own: `<folder>/src` is a layout root (`dirs` directories of `files` modules each under
/// ReplicatedStorage/Shared, with a meta file, a text file and a server script)
fn project(tag: &str, dirs: usize, files: usize) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let folder = std::env::temp_dir().join(format!("r-engine-template-{tag}-{}-{nanos}", std::process::id()));
    let shared = folder.join("src/ReplicatedStorage/Shared");
    for dir in 0..dirs {
        let directory = shared.join(format!("Deep{dir}"));
        std::fs::create_dir_all(&directory).unwrap();
        for file in 0..files {
            std::fs::write(directory.join(format!("Inner{file}.luau")), format!("return {}", dir * 1000 + file)).unwrap();
        }
    }
    std::fs::write(shared.join("Value.luau"), "return 4").unwrap();
    std::fs::write(shared.join("Value.meta.json"), r#"{"ignoreUnknownInstances": true}"#).unwrap();
    std::fs::write(shared.join("Notes.txt"), "notes").unwrap();
    std::fs::create_dir_all(folder.join("src/ServerScriptService")).unwrap();
    std::fs::write(folder.join("src/ServerScriptService/Main.server.luau"), "print('main')").unwrap();
    folder
}

fn engine() -> Rc<Engine> {
    Engine::new(Options::default()).unwrap()
}

/// A template's mounts make the DataModel a plain mount makes (the same instances, in the same order, with the same
/// serials) from files listed and read once: the first mount takes them, a later one, on this thread or another,
/// takes nothing from the file system. The template is the project as it was then: a file added later is in a new
/// template's mounts, not in this one's.
#[test]
fn a_templates_mounts_make_what_a_plain_mount_makes_from_files_listed_once() {
    let folder = project("roots", 3, 4);
    let spec = ProjectSpec { roots: vec![folder.join("src").to_string_lossy().replace('\\', "/")], ..Default::default() };
    let plain = dump(&Emulator::start(engine(), &spec).unwrap());
    assert!(plain.iter().any(|line| line.ends_with("Shared.Deep2.Inner3")), "{plain:#?}");
    assert!(plain.iter().any(|line| line.contains("StringValue") && line.ends_with("Shared.Notes")), "{plain:#?}");

    let template = DomTemplate::new(spec.clone());
    assert_eq!((template.taken(), template.served()), (0, 0), "a template lists nothing before its first mount");
    assert_eq!(dump(&Emulator::from_template(engine(), &template).unwrap()), plain);
    let (taken, served) = (template.taken(), template.served());
    assert!(taken > 0, "the first mount lists the project");
    assert_eq!(dump(&Emulator::from_template(engine(), &template).unwrap()), plain);
    assert_eq!(template.taken(), taken, "the second mount took nothing from the file system");
    assert!(template.served() > served);
    // (the two steps a host with its own setup between them calls)
    {
        let (lua, engine) = (Lua::new(), engine());
        let mounting = template.begin(&lua, &engine, Instant::now()).unwrap();
        template.finish(mounting, &engine).unwrap();
        drop(lua);
        engine.teardown();
    }
    assert_eq!(template.taken(), taken);
    // another thread's engine
    let shared = template.clone();
    let other = std::thread::spawn(move || dump(&Emulator::from_template(engine(), &shared).unwrap())).join().unwrap();
    assert_eq!(other, plain);
    assert_eq!(template.taken(), taken, "another thread's mount took nothing either");

    // a file added now: not this template's, a new template's and a plain mount's
    std::fs::write(folder.join("src/ReplicatedStorage/Shared/Deep0/Added.luau"), "return 5").unwrap();
    assert_eq!(dump(&Emulator::from_template(engine(), &template).unwrap()), plain, "a template is the project as its first mount found it");
    let renewed = dump(&Emulator::from_template(engine(), &DomTemplate::new(spec.clone())).unwrap());
    assert!(renewed.iter().any(|line| line.ends_with("Shared.Deep0.Added")), "{renewed:#?}");
    assert_eq!(renewed, dump(&Emulator::start(engine(), &spec).unwrap()));
    let _ = std::fs::remove_dir_all(&folder);
}

/// A Rojo project file's template: the file is read when the template is made, its `$path`s are listed by the first
/// mount, and each mount makes what a plain mount of the project file makes.
#[test]
fn a_rojo_project_files_template_mounts_its_tree() {
    let folder = project("rojo", 2, 3);
    let file = folder.join("default.project.json");
    std::fs::write(
        &file,
        r#"{"name": "Templated", "tree": {"$className": "DataModel", "ReplicatedStorage": {"Shared": {"$path": "src/ReplicatedStorage/Shared"}}, "ServerScriptService": {"$path": "src/ServerScriptService"}}}"#,
    )
    .unwrap();
    let spec = ProjectSpec { rojo: Some(crate::rojo::Tree::read(&file, None).unwrap()), ..Default::default() };
    let plain = dump(&Emulator::start(engine(), &spec).unwrap());
    assert!(plain.iter().any(|line| line.ends_with("Shared.Deep1.Inner2")), "{plain:#?}");
    let template = DomTemplate::from_rojo(&file, None).unwrap();
    assert_eq!(template.spec().rojo, spec.rojo);
    assert_eq!(template.taken(), 0);
    assert_eq!(dump(&Emulator::from_template(engine(), &template).unwrap()), plain);
    let taken = template.taken();
    assert!(taken > 0);
    assert_eq!(dump(&Emulator::from_template(engine(), &template).unwrap()), plain);
    assert_eq!(template.taken(), taken, "the second mount took nothing from the file system");
    assert!(DomTemplate::from_rojo(&folder.join("missing.project.json"), None).is_err());
    let _ = std::fs::remove_dir_all(&folder);
}

/// What a mount costs with and without a template, over many engines of one thread
/// (`cargo test --release --lib template_mount_times -- --ignored --nocapture`).
#[test]
#[ignore]
fn template_mount_times() {
    let folder = project("bench", 150, 10);
    let spec = ProjectSpec { roots: vec![folder.join("src").to_string_lossy().replace('\\', "/")], ..Default::default() };
    let template = DomTemplate::new(spec.clone());
    let median = |times: &mut Vec<f64>| {
        crate::sort::by(times, f64::total_cmp);
        (times[0], times[times.len() / 2])
    };
    // (the process's first start, and the template's first mount)
    drop(Emulator::start(engine(), &spec).unwrap());
    let first = Instant::now();
    drop(Emulator::from_template(engine(), &template).unwrap());
    let first = first.elapsed().as_secs_f64() * 1000.0;
    let instances = dump(&Emulator::from_template(engine(), &template).unwrap()).len();
    let (mut plain, mut templated, mut bare) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..60 {
        let engine_plain = engine();
        let start = Instant::now();
        let emulator = Emulator::start(engine_plain, &spec).unwrap();
        plain.push(start.elapsed().as_secs_f64() * 1000.0);
        drop(emulator);
        let engine_templated = engine();
        let start = Instant::now();
        let emulator = Emulator::from_template(engine_templated, &template).unwrap();
        templated.push(start.elapsed().as_secs_f64() * 1000.0);
        drop(emulator);
        // (a start with nothing to mount: what both pay besides the mount)
        let engine_bare = engine();
        let start = Instant::now();
        let emulator = Emulator::start(engine_bare, &ProjectSpec::default()).unwrap();
        bare.push(start.elapsed().as_secs_f64() * 1000.0);
        drop(emulator);
    }
    let (plain, templated, bare) = (median(&mut plain), median(&mut templated), median(&mut bare));
    println!("template bench: {instances} instances; start + mount, ms (min, median): plain {:.2} {:.2}; template {:.2} {:.2} (first {first:.2}); no project {:.2} {:.2}; taken {} served {}", plain.0, plain.1, templated.0, templated.1, bare.0, bare.1, template.taken(), template.served());
    let _ = std::fs::remove_dir_all(&folder);
}
