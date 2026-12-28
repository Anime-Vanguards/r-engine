use super::*;

/// An empty entry is the client's folder on Unix and stays empty on Windows, wherever it sits in the list.
#[test]
fn path_lists_resolve_relative_and_empty_entries() {
    let current = std::env::current_dir().unwrap();
    for entries in [["", "helpers", "tools"], ["helpers", "", "tools"], ["helpers", "tools", ""]] {
        let list = std::env::join_paths(entries).unwrap();
        let resolved = absolute_path_list(&list, !cfg!(windows)).unwrap();
        let actual: Vec<_> = std::env::split_paths(&resolved).collect();
        let expected: Vec<_> = entries
            .iter()
            .map(|entry| if cfg!(windows) && entry.is_empty() { PathBuf::new() } else { current.join(entry) })
            .collect();
        assert_eq!(actual, expected);
    }
}

#[test]
fn node_path_lists_keep_empty_entries_ignored_on_every_platform() {
    let list = std::env::join_paths(["", "modules", ""]).unwrap();
    let resolved = absolute_path_list(&list, false).unwrap();
    assert_eq!(std::env::split_paths(&resolved).collect::<Vec<_>>(), [PathBuf::new(), std::path::absolute("modules").unwrap(), PathBuf::new()]);
}

#[test]
fn engine_options_are_taken_and_other_arguments_skipped() {
    let argv: Vec<String> = ["--story", "x.luau", "--verbose", "--viewport", "800x600", "--mount", "ReplicatedStorage/Lib=lib", "--mode", "play", "--physics", "on", "--headless"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let args = parse(&argv).unwrap();
    assert!(args.verbose);
    assert_eq!(args.viewport, Some((800.0, 600.0)));
    assert_eq!(args.mode.as_deref(), Some("play"));
    assert_eq!(args.mounts.len(), 1);
    assert!(parse(&["--scale".to_string()]).unwrap_err().contains("needs a value"));
    let prepared = prepare(&args, Path::new("C:/somewhere")).unwrap();
    assert!(prepared.options.physics);
    assert_eq!(parse(&split_equals(&["--physics=off".into()])).unwrap().physics, Some(false));
    assert!(parse(&["--physics".into(), "invalid".into()]).unwrap_err().contains("--physics must be on or off"));
    assert_eq!(parse(&["--unemulated".into(), "error".into()]).unwrap().unemulated, Some(crate::UnemulatedMode::Error));
    assert_eq!(parse(&split_equals(&["--unemulated=report".into()])).unwrap().unemulated, Some(crate::UnemulatedMode::Report));
    assert!(parse(&["--unemulated".into(), "throw".into()]).unwrap_err().contains("--unemulated must be report or error"));
    assert_eq!(unemulated_variable(None), Ok(crate::UnemulatedMode::Report));
    assert_eq!(unemulated_variable(Some("")), Ok(crate::UnemulatedMode::Report));
    assert_eq!(unemulated_variable(Some("error")), Ok(crate::UnemulatedMode::Error));
    assert!(unemulated_variable(Some("eror")).unwrap_err().contains("R_ENGINE_UNEMULATED must be report or error"));
    assert_eq!(prepared.options.profile.device.viewport(), (800.0, 600.0));
    assert!(prepared.roots.is_empty(), "mounts without roots: no implicit project");
    assert!(matches!(&prepared.mounts[0].target, project::MountTarget::Path(path) if Path::new(path).is_absolute()));
}

#[test]
fn a_server_run_context_has_no_local_player_and_plays() {
    let args = |words: &[&str]| parse(&words.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap();
    let client = prepare(&args(&["--mount", "ReplicatedStorage/Lib=lib", "--mode", "play"]), Path::new("C:/somewhere")).unwrap();
    assert_eq!((client.options.run_context, client.options.local_player), (RunContext::Client, true));
    let server = prepare(&args(&["--mount", "ReplicatedStorage/Lib=lib", "--mode", "play", "--run-context", "server"]), Path::new("C:/somewhere")).unwrap();
    assert!(server.options.server() && !server.options.local_player && server.options.studio);
    let live = prepare(&args(&["--mode", "play", "--run-context", "server", "--studio", "false"]), Path::new("C:/somewhere")).unwrap();
    assert!(live.options.server() && !live.options.studio);
    assert!(parse(&["--studio".to_string(), "no".to_string()]).unwrap_err().contains("true or false"));
    assert!(parse(&["--http-enabled".to_string(), "yes".to_string()]).unwrap_err().contains("--http-enabled must be true or false"));
    // (the harness's own code at the command bar's identity 4 or a plugin's 5; 2 is the default, and nothing else is measured)
    assert_eq!(live.options.identity, 2);
    assert_eq!(prepare(&args(&["--mode", "play", "--identity", "4"]), Path::new("C:/somewhere")).unwrap().options.identity, 4);
    assert_eq!(prepare(&args(&["--mode", "play", "--identity", "5"]), Path::new("C:/somewhere")).unwrap().options.identity, 5);
    // (an edit run's code is a plugin's unless the command line gives 2: omitted and given are told apart)
    let edit = |words: &[&str]| prepare(&args(words), Path::new("C:/somewhere")).unwrap().options;
    assert!(edit(&["--mode", "edit"]).edit_plugin() && !edit(&["--mode", "edit"]).explicit_identity);
    assert!(!edit(&["--mode", "edit", "--identity", "2"]).edit_plugin() && edit(&["--mode", "edit", "--identity", "2"]).explicit_identity);
    assert!(edit(&["--mode", "edit", "--identity", "4"]).edit_plugin() && edit(&["--mode", "edit", "--identity", "5"]).edit_plugin());
    assert!(!edit(&["--mode", "play", "--identity", "5"]).edit_plugin() && !crate::Options::default().explicit_identity);
    assert!(parse(&["--identity".to_string(), "8".to_string()]).unwrap_err().contains("2 (a game script's, the default), 4 (the command bar's) or 5"));
    let refused = |words: &[&str]| prepare(&args(words), Path::new("C:/somewhere")).err().unwrap_or_default();
    assert!(refused(&["--run-context", "server"]).contains("needs --mode play"));
    assert!(refused(&["--run-context", "server", "--mode", "play", "--player", "Someone"]).contains("a server has none"));
    assert!(refused(&["--run-context", "both", "--mode", "play"]).contains("client, server, edit or loopback"));
    assert!(refused(&["--run-context", "loopback"]).contains("needs --mode play"));
    let pair = prepare(&args(&["--mode", "play", "--run-context", "loopback", "--player", "Someone"]), Path::new("C:/somewhere")).unwrap();
    assert!(pair.options.run_context == RunContext::Loopback && !pair.options.server());
    assert!(pair.options.local_player && pair.options.profile.identity.name() == "Someone");
    let edit = prepare(&args(&["--mount", "ReplicatedStorage/Lib=lib", "--run-context", "edit"]), Path::new("C:/somewhere")).unwrap();
    assert!(edit.options.run_context == RunContext::Edit && !edit.options.server() && !edit.options.local_player);
    let edit_player = prepare(&args(&["--run-context", "edit", "--player", "Someone"]), Path::new("C:/somewhere")).unwrap();
    assert!(edit_player.options.local_player && edit_player.options.profile.identity.name() == "Someone");
    assert!(refused(&["--run-context", "edit", "--mode", "play"]).contains("needs --mode edit"));
}

#[test]
fn content_paths_are_read_from_the_project() {
    let args = |words: &[String]| parse(words).unwrap();
    let base = std::env::temp_dir().join("r-engine-launch-project");
    let (game, repo) = (base.join("game"), base.join("tools").join("r-engine"));
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let project = |words: &[String]| prepare(&args(words), &repo).unwrap().options.project;
    let named = [String::from("--project"), text(&game), "--mount".into(), "ReplicatedStorage/Lib=lib".into()];
    assert_eq!(project(&named), Some(std::path::absolute(&game).unwrap()), "the project named");
    assert_eq!(project(&[]), std::env::current_dir().ok(), "no roots and no mounts: here");
    let roots = format!("{};{}", text(&game.join("shared")), text(&base.join("other").join("src")));
    assert_eq!(project(&["--roots".into(), roots]), Some(std::path::absolute(&game).unwrap()), "the first root's folder");
    assert_eq!(project(&["--mount".into(), "ReplicatedStorage/Lib=lib".into()]), std::env::current_dir().ok(), "mounts alone: here");
}

/// `--rojo <file>`: the project file's tree, read into the mounts the roots' place takes, ahead of the command line's
/// own; no roots (nor an implicit project); the project's folder is the run's (unless `--project` names one) and the
/// place's root (r-interface.json's place id for it). Refused: with `--roots`, `--rojo-at` alone, a file that isn't there.
#[test]
fn a_rojo_project_file_is_the_runs_project() {
    let base = crate::test_temp::Temp::new("launch-rojo");
    let game = base.join("game");
    std::fs::create_dir_all(game.join("src").join("shared")).unwrap();
    std::fs::write(game.join("default.project.json"), r#"{"name":"g","tree":{"$className":"DataModel","ReplicatedStorage":{"Shared":{"$path":"src/shared"},"Gone":{"$path":"gone"}}}}"#).unwrap();
    std::fs::write(base.join("r-interface.json"), r#"{"placeIds":{"game":42}}"#).unwrap();
    let words = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let file = game.join("default.project.json").to_string_lossy().into_owned();
    let prepare_words = |list: &[&str]| prepare(&parse(&split_equals(&words(list))).unwrap(), Path::new("C:/somewhere"));
    let jsonc = game.join("game.project.jsonc");
    std::fs::copy(&file, &jsonc).unwrap();
    assert_eq!(prepare_words(&["--rojo", &jsonc.to_string_lossy()]).unwrap().rojo.unwrap().mounts.len(), 1);
    for spelled in [&["--rojo", &file, "--mount", "Workspace/X=x"][..], &[&format!("--rojo={file}"), "--mount", "Workspace/X=x"]] {
        let prepared = prepare_words(spelled).unwrap();
        assert!(prepared.roots.is_empty(), "no roots and no implicit project");
        let tree = prepared.rojo.as_ref().unwrap();
        assert_eq!(tree.mounts.len(), 1);
        assert_eq!(tree.mounts[0].segments, ["ReplicatedStorage", "Shared"]);
        assert!(matches!(&tree.mounts[0].target, project::MountTarget::Path(path) if Path::new(path) == game.join("src").join("shared")));
        assert_eq!(tree.missing, ["default.project.json maps ReplicatedStorage.Gone to gone, which doesn't exist"]);
        assert_eq!(prepared.mounts.len(), 1, "the command line's mounts, after the tree");
        assert_eq!(prepared.options.project.as_deref(), Some(game.as_path()), "the project file's folder");
        assert_eq!(prepared.place_roots(), [tree.folder()]);
        if std::env::var_os("R_INTERFACE_PLACE_ID").is_none() {
            assert_eq!(prepared.options.profile.game.place_id(), 42.0, "the place's root is the project file's folder");
        }
    }
    let place_name = |list: &[&str]| prepare_words(list).unwrap().options.place_name;
    assert_eq!(place_name(&["--rojo", &file, "--place", "Arena"]), "Arena");
    assert_eq!(place_name(&["--mount", "Workspace/X=x", "--place", "Arena"]), "Arena");
    assert_eq!(place_name(&["--rojo", &file]), "Place1");
    let run = crate::record::run::parse(&words(&["--harness", "h.luau", "--rojo", &file]), false).unwrap();
    assert_eq!(prepare(&run.engine, Path::new("C:/somewhere")).unwrap().options.place_name, "Place1", "a run's default place names nothing");
    let named = prepare_words(&["--rojo", &file, "--project", &base.to_string_lossy()]).unwrap();
    assert_eq!(named.options.project.as_deref(), Some(std::path::absolute(&base).unwrap().as_path()), "--project names another folder");
    let refused = |list: &[&str]| prepare_words(list).err().unwrap_or_default();
    assert!(refused(&["--rojo", &file, "--roots", &game.to_string_lossy()]).contains("--rojo and --roots"));
    assert!(refused(&["--rojo-at", "ServerStorage/Game"]).contains("needs --rojo"));
    assert!(refused(&["--rojo", &game.join("none.project.json").to_string_lossy()]).contains("no such file"));
    // (an empty --roots is no roots: the two go together)
    assert!(prepare_words(&["--rojo", &file, "--roots", ""]).is_ok());
}

#[test]
fn key_equals_value_is_two_arguments() {
    let argv: Vec<String> = ["--place-id=-5", "--mount=ReplicatedStorage/Lib=lib", "--verbose", "x=y", "--=z"].iter().map(|s| s.to_string()).collect();
    assert_eq!(split_equals(&argv), ["--place-id", "-5", "--mount", "ReplicatedStorage/Lib=lib", "--verbose", "x=y", "--=z"]);
    let args = parse(&split_equals(&argv)).unwrap();
    assert_eq!(args.place_id, Some(-5.0));
    assert_eq!(args.mounts[0].segments, ["ReplicatedStorage", "Lib"]);
}

/// R_ENGINE_CLIENT_PROFILE reaches a service and its key with its files absolute from the client's folder (a service runs in
/// its state dir), its presets and inline JSON as they are; two clients whose relative file names name other files get
/// other services
#[test]
fn the_default_client_profile_reaches_a_service_with_its_files_absolute() {
    if std::env::var_os("R_ENGINE_LAUNCH_PROFILE_CHILD").is_none() {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child.args(["--exact", "launch::tests::the_default_client_profile_reaches_a_service_with_its_files_absolute", "--nocapture"]);
        child.env("R_ENGINE_LAUNCH_PROFILE_CHILD", "1").env(crate::client_profile::ENV, "phone;mine.json");
        let output = child.output().unwrap();
        assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        return;
    }
    let expected = format!("phone;{}", absolute("mine.json"));
    let forwarded = path_variables().into_iter().find(|(name, _)| *name == crate::client_profile::ENV).map(|(_, value)| value.to_string_lossy().into_owned());
    assert_eq!(forwarded.as_deref(), Some(expected.as_str()));
    let environment = worker_environment();
    let keyed = environment.iter().find(|(name, _)| environment_name(name.clone()) == environment_name(crate::client_profile::ENV.into()));
    assert_eq!(keyed.map(|(_, value)| value.to_string_lossy().into_owned()), Some(expected));
}

/// The command line's layers go over the environment's, its flags over its layers, and a flag that disagrees with a
/// --client-profile layer is refused; the project fills only what stays unset
#[test]
fn profile_layers_and_flags_come_in_one_order() {
    let args = |words: &[&str]| parse(&words.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap();
    let profile = |words: &[&str]| client_profile(&args(words), &[]).map(|(profile, names)| (profile.to_json(), names));
    let (json, names) = profile(&["--client-profile", "phone", "--client-profile", r#"{"device":{"viewport":[100,50]},"identity":{"userId":4}}"#, "--camera", "10x20"]).unwrap();
    // (the environment's shorthands may sit below: this test checks what the command line sets)
    assert_eq!(json["device"]["kind"], "phone");
    assert_eq!(json["device"]["viewport"], serde_json::json!([100.0, 50.0]));
    assert_eq!(json["device"]["camera"], serde_json::json!([10.0, 20.0]));
    assert_eq!(json["identity"]["userId"], 4);
    assert!(!names || std::env::var_os("R_INTERFACE_PLAYER").is_some());
    assert!(profile(&["--client-profile", r#"{"identity":{"name":"A"}}"#]).unwrap().1, "a profile with a name names the player");
    assert_eq!(
        profile(&["--client-profile", r#"{"game":{"placeId":5}}"#, "--place-id", "6"]).unwrap_err(),
        "--place-id 6 and --client-profile (which sets game.placeId to 5) both set game.placeId: pass one"
    );
    assert_eq!(
        profile(&["--client-profile", r#"{"device":{"viewport":"100x50"}}"#, "--viewport", "200x50"]).unwrap_err(),
        "--viewport 200x50 and --client-profile (which sets device.viewport to \"100x50\") both set device.viewport: pass one"
    );
    assert!(profile(&["--client-profile", r#"{"device":{"viewport":"100x50"}}"#, "--viewport", "100x50"]).is_ok(), "the same size in two spellings agrees");
    assert_eq!(profile(&["--device", "tablet"]).unwrap_err(), "--device must be desktop, touch, gamepad or phone, not tablet");
}

/// A library host never calls `init_binary`, so even an empty repo is not standalone and its cache is relative
#[test]
fn an_empty_host_repo_keeps_checkout_defaults() {
    // Either override wins over the host default checked below, so a caller that sets one would fail this test.
    // Rerun it in a child without them rather than removing them here, which would change the other tests' environment.
    let overrides = ["R_INTERFACE_STATE_DIR", "R_INTERFACE_CACHE_DIR"];
    if overrides.iter().any(|name| std::env::var_os(name).is_some()) {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child.args(["--exact", "launch::tests::an_empty_host_repo_keeps_checkout_defaults", "--nocapture"]);
        for name in overrides {
            child.env_remove(name);
        }
        let output = child.output().unwrap();
        assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        return;
    }
    let prepared = prepare(&Args::default(), Path::new("")).unwrap();
    assert!(!crate::is_standalone(&prepared.options.repo));
    assert_eq!(crate::state_dir(&prepared.options.repo), PathBuf::from(".cache"));
}
