#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("r-engine-rojo-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A DataModel tree mounts its `$path`s at their instance paths in Rojo's order (a node's children by name, byte by
/// byte), `$className` nodes without a path as instances, nested projects in place; missing paths are skipped (reported
/// unless optional)
#[test]
fn a_datamodel_tree_becomes_mounts_in_rojos_order() {
    let dir = temp_dir("datamodel");
    write(&dir.join("src/shared/init.luau"), "return {}");
    write(&dir.join("Packages/Fusion.luau"), "return {}");
    write(&dir.join("nested/inner.project.json"), r#"{"name":"inner","tree":{"$path":"lib"}}"#);
    write(&dir.join("nested/lib/a.luau"), "return 1");
    write(
        &dir.join("default.project.json"),
        r#"{"name":"game","tree":{"$className":"DataModel",
                "ReplicatedStorage":{"$className":"ReplicatedStorage","Shared":{"$path":"src/shared"},"Packages":{"$path":"Packages"},
                    "Inner":{"$path":"nested/inner.project.json"},"Remotes":{"$className":"Folder"}},
                "ServerStorage":{"Gone":{"$path":"missing"},"Maybe":{"$path":{"optional":"missing-too"}}}}}"#,
    );
    let mut warnings = Vec::new();
    let mounts = mounts(&dir.join("default.project.json"), None, &mut warnings).unwrap();
    let listed: Vec<(bool, &str, String)> = mounts
        .iter()
        .map(|mount| (mount.instance, mount.path.as_str(), if mount.instance { mount.value.clone() } else { Path::new(&mount.value).strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/") }))
        .collect();
    assert_eq!(
        listed,
        vec![
            (false, "ReplicatedStorage/Inner", "nested/lib".into()),
            (false, "ReplicatedStorage/Packages", "Packages".into()),
            (true, "ReplicatedStorage/Remotes", "Folder".into()),
            (false, "ReplicatedStorage/Shared", "src/shared".into()),
        ]
    );
    assert_eq!(warnings, ["default.project.json maps ServerStorage.Gone to missing, which doesn't exist"]);
    assert_eq!(mounted_list(&mounts), "ReplicatedStorage.Inner, ReplicatedStorage.Packages, ReplicatedStorage.Shared");
    assert_eq!(mounts[2].arguments(), [String::from("--instance"), "ReplicatedStorage/Remotes=Folder".into()]);
    // Every $path, also the missing ones (optional too), with whether it exists
    let mapped: Vec<(String, bool)> = mappings(&dir.join("default.project.json")).unwrap().into_iter().map(|(at, _, exists)| (at, exists)).collect();
    assert_eq!(mapped.iter().filter(|(_, exists)| !exists).map(|(at, _)| at.as_str()).collect::<Vec<_>>(), ["ServerStorage/Gone"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A project file is read as `rojo build` 7.6.1 reads it, as lenient JSONC (comments, unquoted keys, single quotes,
/// trailing commas), its node children then in Rojo's order; one jsonc-parser refuses says why
#[test]
fn a_project_file_reads_as_jsonc() {
    let dir = temp_dir("jsonc");
    write(&dir.join("src/b.luau"), "return 1");
    write(&dir.join("src/a.luau"), "return 2");
    write(
        &dir.join("default.project.json"),
        "{\n\t// a project with comments\n\tname: 'game',\n\ttree: {\"$className\": 'DataModel',\n\t\tReplicatedStorage: {\"Zed\": {\"$path\": 'src/b.luau',}, Alpha: {\"$path\": \"src/a.luau\"},},\n\t},\n}",
    );
    let made = mounts(&dir.join("default.project.json"), None, &mut Vec::new()).unwrap();
    assert_eq!(made.iter().map(|mount| mount.path.as_str()).collect::<Vec<_>>(), ["ReplicatedStorage/Alpha", "ReplicatedStorage/Zed"]);
    write(&dir.join("bad.project.json"), "{\"name\": \"bad\", \"tree\": {\"a\": NaN}}");
    let error = mounts(&dir.join("bad.project.json"), None, &mut Vec::new()).unwrap_err();
    assert!(error.ends_with("bad.project.json: not a valid Rojo project (JSONC parse error (Unexpected token on line 1 column 31))"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A `$path` to a Roblox archive (.rbx) makes nothing, as in Rojo, which reads none; a model file's mounts
#[test]
fn a_path_to_an_archive_makes_nothing() {
    let dir = temp_dir("archive");
    write(&dir.join("Map.rbx"), "PK");
    write(&dir.join("Map.rbxm"), "<roblox!");
    write(&dir.join("default.project.json"), r#"{"name":"game","tree":{"$className":"DataModel","Workspace":{"Archive":{"$path":"Map.rbx"},"Model":{"$path":"Map.rbxm"}}}}"#);
    let mut warnings = Vec::new();
    let mounts = mounts(&dir.join("default.project.json"), None, &mut warnings).unwrap();
    assert_eq!(mounts.iter().map(|mount| mount.path.as_str()).collect::<Vec<_>>(), ["Workspace/Model"]);
    assert!(warnings.is_empty(), "{warnings:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A tree that is not a DataModel mounts at ReplicatedStorage/<name>, or at --rojo-at
#[test]
fn a_plugin_tree_mounts_under_its_name_or_rojo_at() {
    let dir = temp_dir("plugin");
    write(&dir.join("src/init.luau"), "return {}");
    write(&dir.join("plugin.project.json"), r#"{"name":"MyPlugin","tree":{"$path":"src"}}"#);
    let file = dir.join("plugin.project.json");
    let mut warnings = Vec::new();
    assert_eq!(mounts(&file, None, &mut warnings).unwrap()[0].path, "ReplicatedStorage/MyPlugin");
    assert_eq!(mounts(&file, Some("ServerStorage/Tools"), &mut warnings).unwrap()[0].path, "ServerStorage/Tools");
    assert!(mounts(&file, Some("ServerStorage"), &mut warnings).unwrap_err().contains("needs Service/Name"));
    write(&dir.join("bad.project.json"), r#"{"name":"x","tree":{"$className":"DataModel","lower":{}}}"#);
    assert!(mounts(&dir.join("bad.project.json"), None, &mut warnings).unwrap_err().contains("is not a service"));
    write(&dir.join("treeless.project.json"), r#"{"name":"x"}"#);
    assert!(mounts(&dir.join("treeless.project.json"), None, &mut warnings).unwrap_err().contains("not a Rojo project (no \"tree\")"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A folder's project file is its default.project.json, else its only *.project.json; several others are named
#[test]
fn a_folder_names_its_project_file_by_itself_unless_it_has_several() {
    let dir = temp_dir("project-file");
    assert_eq!(project_file_in(&dir), Ok(None));
    write(&dir.join("place.project.json"), "{}");
    assert_eq!(project_file_in(&dir), Ok(Some(dir.join("place.project.json"))));
    write(&dir.join("dev.project.json"), "{}");
    assert_eq!(project_file_in(&dir), Err(vec![dir.join("dev.project.json"), dir.join("place.project.json")]));
    assert_eq!(
        several_projects(&project_files_in(&dir)),
        format!("{} has several Rojo projects (dev.project.json, place.project.json), so none was mounted: pass --rojo <file> to mount one", dir.display())
    );
    write(&dir.join("default.project.json"), "{}");
    assert_eq!(project_file_in(&dir), Ok(Some(dir.join("default.project.json"))));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A Wally folder that doesn't exist yet says how to make it
#[test]
fn a_missing_wally_folder_says_to_run_wally_install() {
    let dir = temp_dir("wally");
    write(&dir.join("game.project.json"), r#"{"name":"g","tree":{"$className":"DataModel","ReplicatedStorage":{"Packages":{"$path":"Packages"}}}}"#);
    let mut warnings = Vec::new();
    mounts(&dir.join("game.project.json"), None, &mut warnings).unwrap();
    assert_eq!(warnings, ["game.project.json maps ReplicatedStorage.Packages to Packages, which doesn't exist"]);
    write(&dir.join("wally.toml"), "[package]");
    warnings.clear();
    mounts(&dir.join("game.project.json"), None, &mut warnings).unwrap();
    assert_eq!(warnings, [format!("game.project.json maps ReplicatedStorage.Packages to Packages, which doesn't exist: run `wally install` in {}", dir.display())]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A run's tree: the engine's mounts (absolute paths, the project's instance names), the missing paths' lines, the
/// project's folder; a file that isn't there is refused
#[test]
fn a_run_reads_a_project_file_into_engine_mounts() {
    let dir = temp_dir("tree");
    write(&dir.join("src/server/main.server.luau"), "print('server')");
    write(&dir.join("game.project.json"), r#"{"name":"g","tree":{"$className":"DataModel","ServerScriptService":{"Server":{"$path":"src/server"},"Gone":{"$path":"gone"}},"Workspace":{"Spawn":{"$className":"SpawnLocation"}}}}"#);
    let tree = Tree::read(&dir.join("game.project.json"), None).unwrap();
    use crate::project::{Mount as EngineMount, MountTarget};
    assert_eq!(
        tree.mounts,
        vec![
            EngineMount { segments: vec!["ServerScriptService".into(), "Server".into()], target: MountTarget::Path(dir.join("src").join("server").to_string_lossy().into_owned()), ignored: Vec::new(), emit_legacy_scripts: true, node: crate::project::RojoNode { in_tree: true, ..Default::default() } },
            EngineMount { segments: vec!["Workspace".into(), "Spawn".into()], target: MountTarget::Class("SpawnLocation".into()), ignored: Vec::new(), emit_legacy_scripts: true, node: crate::project::RojoNode { in_tree: true, ..Default::default() } },
        ]
    );
    assert_eq!(tree.missing, ["game.project.json maps ServerScriptService.Gone to gone, which doesn't exist"]);
    assert_eq!(Path::new(&tree.folder()), dir.as_path());
    assert!(Tree::read(&dir.join("none.project.json"), None).unwrap_err().contains("no such file"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The mounts of project file `file` as (instance, path, class or file relative to `dir`)
fn listed(file: &Path, dir: &Path) -> Vec<(bool, String, String)> {
    let mut warnings = Vec::new();
    let mounts = mounts(file, None, &mut warnings).unwrap();
    assert_eq!(warnings, Vec::<String>::new());
    mounts
        .into_iter()
        .map(|mount| {
            let value = if mount.instance { mount.value } else { Path::new(&mount.value).strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/") };
            (mount.instance, mount.path, value)
        })
        .collect()
}

/// A tree whose root is a `$path` to a DataModel project, with a service beside it (a code project and a world synced
/// on its own, combined by a root project), is that DataModel tree with the service added, as `rojo build` makes it:
/// the referenced project's nodes first (each node's children by name), their paths relative to its file, then the root's
/// own, a nested project's tree mounting at its node
#[test]
fn a_root_path_to_a_datamodel_project_is_a_datamodel_tree() {
    let dir = temp_dir("root-path");
    write(&dir.join("src/shared/init.luau"), "return {}");
    write(&dir.join("src/server/Main.server.luau"), "print('server')");
    write(
        &dir.join("default.project.json"),
        r#"{"name":"code","tree":{"$className":"DataModel",
                "ReplicatedStorage":{"Shared":{"$path":"src/shared"},"Remotes":{"$className":"Folder"}},
                "ServerScriptService":{"Server":{"$path":"src/server"}}}}"#,
    );
    write(&dir.join("world/map/Spawn.model.json"), r#"{"className":"SpawnLocation"}"#);
    write(&dir.join("world/workspace.project.json"), r#"{"name":"world","tree":{"$className":"Workspace","Map":{"$path":"map"}}}"#);
    write(&dir.join("game.project.json"), r#"{"name":"game","tree":{"$path":"default.project.json","Workspace":{"$path":"world/workspace.project.json"}}}"#);
    assert_eq!(
        listed(&dir.join("game.project.json"), &dir),
        [
            (true, "ReplicatedStorage/Remotes".into(), "Folder".into()),
            (false, "ReplicatedStorage/Shared".into(), "src/shared".into()),
            (false, "ServerScriptService/Server".into(), "src/server".into()),
            (false, "Workspace/Map".into(), "world/map".into()),
        ]
    );
    // The same tree written out in full mounts the same
    write(
        &dir.join("full.project.json"),
        r#"{"name":"game","tree":{"$className":"DataModel",
                "ReplicatedStorage":{"Shared":{"$path":"src/shared"},"Remotes":{"$className":"Folder"}},
                "ServerScriptService":{"Server":{"$path":"src/server"}},
                "Workspace":{"$path":"world/workspace.project.json"}}}"#,
    );
    assert_eq!(listed(&dir.join("full.project.json"), &dir), listed(&dir.join("game.project.json"), &dir));
    // A child beside the root's $path must be a service, as in a DataModel tree written out
    write(&dir.join("bad.project.json"), r#"{"name":"bad","tree":{"$path":"default.project.json","lower":{}}}"#);
    assert!(mounts(&dir.join("bad.project.json"), None, &mut Vec::new()).unwrap_err().contains("lower at the top of a DataModel tree is not a service"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A `$path` chain (a project file whose tree is a `$path` to another) is followed to its end, at the root and below
/// it: each file's paths relative to that file, each file's own nodes after the ones it references. A tree that isn't
/// a DataModel at the end of the chain stays a model project.
#[test]
fn a_path_chain_is_followed_to_its_end() {
    let dir = temp_dir("chain");
    write(&dir.join("code/src/init.luau"), "return {}");
    write(&dir.join("code/default.project.json"), r#"{"name":"code","tree":{"$className":"DataModel","ReplicatedStorage":{"Shared":{"$path":"src"}}}}"#);
    write(&dir.join("mid/tools/Hammer.luau"), "return {}");
    write(&dir.join("mid/mid.project.json"), r#"{"name":"mid","tree":{"$path":"../code/default.project.json","ServerStorage":{"Tools":{"$path":"tools"}}}}"#);
    write(&dir.join("lib/inner/a.luau"), "return 1");
    write(&dir.join("lib/outer.project.json"), r#"{"name":"outer","tree":{"$path":"inner.project.json"}}"#);
    write(&dir.join("lib/inner.project.json"), r#"{"name":"inner","tree":{"$path":"inner"}}"#);
    write(&dir.join("extra/b.luau"), "return 2");
    write(&dir.join("top.project.json"), r#"{"name":"top","tree":{"$path":"mid/mid.project.json","ReplicatedStorage":{"Extra":{"$path":"extra"},"Lib":{"$path":"lib/outer.project.json"}}}}"#);
    assert_eq!(
        listed(&dir.join("top.project.json"), &dir),
        [
            (false, "ReplicatedStorage/Shared".into(), "code/src".into()),
            (false, "ServerStorage/Tools".into(), "mid/tools".into()),
            (false, "ReplicatedStorage/Extra".into(), "extra".into()),
            (false, "ReplicatedStorage/Lib".into(), "lib/inner".into()),
        ]
    );
    write(&dir.join("plugin.project.json"), r#"{"name":"Plugin","tree":{"$path":"lib/outer.project.json"}}"#);
    assert_eq!(listed(&dir.join("plugin.project.json"), &dir), [(false, "ReplicatedStorage/Plugin".into(), "lib/inner".into())]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A node's `$className` and the class of the project its `$path` names combine as Rojo combines them: the project
/// root's class, the node's over a Folder, and both with another class refused
#[test]
fn a_path_to_a_project_takes_its_class_by_rojos_rule() {
    let dir = temp_dir("class");
    write(&dir.join("kit.project.json"), r#"{"name":"kit","tree":{"$className":"Folder","Handle":{"$className":"Part"}}}"#);
    write(&dir.join("tool.project.json"), r#"{"name":"tool","tree":{"$className":"Tool"}}"#);
    write(&dir.join("game.project.json"), r#"{"name":"g","tree":{"$className":"DataModel","ReplicatedStorage":{"Kit":{"$className":"Model","$path":"kit.project.json"},"Tool":{"$path":"tool.project.json"}}}}"#);
    assert_eq!(
        listed(&dir.join("game.project.json"), &dir),
        [(true, "ReplicatedStorage/Kit".into(), "Model".into()), (true, "ReplicatedStorage/Kit/Handle".into(), "Part".into()), (true, "ReplicatedStorage/Tool".into(), "Tool".into())]
    );
    write(&dir.join("bad.project.json"), r#"{"name":"g","tree":{"$className":"DataModel","ReplicatedStorage":{"Kit":{"$className":"Model","$path":"tool.project.json"}}}}"#);
    let error = mounts(&dir.join("bad.project.json"), None, &mut Vec::new()).unwrap_err();
    assert!(error.ends_with("bad.project.json: Kit has \"$className\": \"Model\" and a $path to tool.project.json, whose tree is a Tool: Rojo takes both only when the $path is a Folder"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Project files whose `$path`s come back to one of them are refused, naming the cycle, at the root and below it
#[test]
fn a_path_cycle_is_refused() {
    let dir = temp_dir("cycle");
    write(&dir.join("a.project.json"), r#"{"name":"a","tree":{"$className":"DataModel","ReplicatedStorage":{"B":{"$path":"b/b.project.json"}}}}"#);
    write(&dir.join("b/b.project.json"), r#"{"name":"b","tree":{"$path":"../a.project.json"}}"#);
    let error = mounts(&dir.join("a.project.json"), None, &mut Vec::new()).unwrap_err().replace('\\', "/");
    assert!(error.ends_with("a.project.json: the project files' $paths form a cycle (a.project.json -> b/b.project.json -> a.project.json): a project can't include itself"), "{error}");
    write(&dir.join("self.project.json"), r#"{"name":"self","tree":{"$path":"self.project.json","Workspace":{}}}"#);
    assert!(mounts(&dir.join("self.project.json"), None, &mut Vec::new()).unwrap_err().contains("form a cycle (self.project.json -> self.project.json)"));
    // A project referenced twice side by side is no cycle
    write(&dir.join("lib/x.luau"), "return 1");
    write(&dir.join("lib.project.json"), r#"{"name":"lib","tree":{"$path":"lib"}}"#);
    write(&dir.join("twice.project.json"), r#"{"name":"t","tree":{"$className":"DataModel","ReplicatedStorage":{"One":{"$path":"lib.project.json"},"Two":{"$path":"lib.project.json"}}}}"#);
    assert_eq!(listed(&dir.join("twice.project.json"), &dir), [(false, "ReplicatedStorage/One".into(), "lib".into()), (false, "ReplicatedStorage/Two".into(), "lib".into())]);
    let _ = std::fs::remove_dir_all(&dir);
}
