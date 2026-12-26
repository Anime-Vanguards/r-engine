use super::*;

fn test_process(exe: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    let mut command = std::process::Command::new(exe);
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    // Redirecting the streams still opens a console when the runner has none.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// A record whose process is gone, or whose pid another program has now, names no service.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
#[test]
fn a_dead_or_foreign_pid_is_no_service() {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    assert!(process_image(std::process::id()).is_some_and(|image| crate::files::same_file(&image, &std::env::current_exe().unwrap())), "a live process has an image");
    assert!(!alive(std::process::id()), "this test binary is not an r-engine binary");
    let mut child = test_process(std::env::current_exe().unwrap()).arg("--list").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    assert!(process_image(pid).is_none(), "a reaped child has no image");
    assert!(!alive(pid), "an exited process");
}

/// The service's binary is a copy of the running one, or with `link` a hard link to it; a build's
/// file is made once, and other builds' files go
#[cfg(feature = "bundles")]
#[test]
fn the_service_binary_is_a_copy_or_with_link_a_hard_link() {
    let state = std::env::temp_dir().join(format!("r-engine-service-binary-{}-{}", std::process::id(), SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let (copied, linked) = (state.join("copied"), state.join("linked"));
    std::fs::create_dir_all(linked.join("bin")).unwrap();
    std::fs::write(linked.join("bin").join("r-engine-old"), "an earlier build's").unwrap();
    // (a stand-in for the binary beside them, on their volume: a copy of this test's own would be a 100 MB one)
    let exe = state.join("r-engine.exe");
    std::fs::write(&exe, "the running binary").unwrap();
    let copy = service_binary(&exe, &copied, "b", false).unwrap();
    let link = service_binary(&exe, &linked, "b", true).unwrap();
    assert_eq!(copy, copied.join("bin").join("r-engine-b.exe"));
    assert_eq!(std::fs::read(&copy).unwrap(), b"the running binary");
    assert!(!crate::files::same_file(&copy, &exe), "a copy is a file of its own");
    assert!(crate::files::same_file(&link, &exe), "a link is the binary's own file");
    assert_eq!(service_binary(&exe, &linked, "b", true).unwrap(), link, "made once");
    let left: Vec<String> = std::fs::read_dir(linked.join("bin")).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, [link.file_name().unwrap().to_string_lossy().into_owned()], "no other build's file nor a temporary one");
    // Switching from link=true to link=false (R_ENGINE_SERVICE_LINK=0) must produce an independent copy rather than reusing the hard link.
    let copy_after_link = service_binary(&exe, &linked, "b", false).unwrap();
    assert!(!crate::files::same_file(&copy_after_link, &exe), "R_ENGINE_SERVICE_LINK=0 must not reuse an existing hard link");
    assert_eq!(std::fs::read(&copy_after_link).unwrap(), b"the running binary");
    // Cleanup must not delete another concurrent starter's fresh .tmp file.
    let fresh_tmp = linked.join("bin").join("r-engine-other.99999-0.tmp");
    std::fs::write(&fresh_tmp, "in-flight").unwrap();
    let _ = service_binary(&exe, &linked, "b", false).unwrap();
    assert!(fresh_tmp.exists(), "cleanup must preserve another starter's fresh temp file");
    // A rename failure when target does not exist must return Err, never silently succeed.
    let bad_target = linked.join("bin").join("missing-dir").join("r-engine-z.exe");
    assert!(publish_binary(&exe, &linked.join("bin"), "r-engine-z.exe", &bad_target, false).is_err());
    let _ = std::fs::remove_dir_all(&state);
}

/// A file that is already there under the build's name is the service's binary only when it is the binary as asked
/// for: a copy must be a file of its own with the binary's bytes, a link the binary's own file (or such a copy,
/// where no link can be made). Any other file of that name is replaced, not started.
#[test]
fn a_file_under_the_builds_name_is_used_only_when_it_is_the_binary() {
    let state = std::env::temp_dir().join(format!("r-engine-service-verify-{}-{}", std::process::id(), SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let bin = state.join("state").join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let exe = state.join("r-engine.exe");
    std::fs::write(&exe, "the running binary").unwrap();
    let target = bin.join("r-engine-b.exe");
    for link in [false, true] {
        // another file of the build's name: the same length and other bytes, then another length
        for other in ["the running binarx", "something else entirely"] {
            // (a file of its own: written through a link left by the round before, it would be the binary's own file)
            let _ = std::fs::remove_file(&target);
            std::fs::write(&target, other).unwrap();
            assert!(!usable(&target, &exe, link));
            let chosen = service_binary(&exe, &state.join("state"), "b", link).unwrap();
            assert_eq!(chosen, target, "replaced in place");
            assert_eq!(std::fs::read(&chosen).unwrap(), b"the running binary", "a file that only has the name is not started (link {link})");
            assert_eq!(crate::files::same_file(&chosen, &exe), link && crate::files::same_file(&chosen, &exe));
            assert!(usable(&chosen, &exe, link));
        }
    }
    // a copy that is the binary's bytes is kept as it is, for a copy and for a link alike
    std::fs::remove_file(&target).unwrap();
    std::fs::copy(&exe, &target).unwrap();
    let id = crate::files::file_id(&target);
    for link in [false, true] {
        assert_eq!(service_binary(&exe, &state.join("state"), "b", link).unwrap(), target);
        assert_eq!(crate::files::file_id(&target), id, "not made again (link {link})");
    }
    // a link is no independent copy
    std::fs::remove_file(&target).unwrap();
    std::fs::hard_link(&exe, &target).unwrap();
    assert!(usable(&target, &exe, true) && !usable(&target, &exe, false));
    assert!(!same_bytes(&target, &state.join("missing")) && same_bytes(&target, &exe));
    let _ = std::fs::remove_dir_all(&state);
}

/// A starter keeps the binaries' lock from the moment its binary is published until its service's process is
/// started, and another starter's cleanup leaves the files of a build that is being started (its start lock) or
/// has a service on record. Before, the lock was let go as soon as the file was published: another build's starter
/// then removed it, a file no record named yet, before the first one's process was made.
#[test]
fn a_binary_published_a_moment_ago_is_not_removed_by_another_builds_start() {
    let state = std::env::temp_dir().join(format!("r-engine-service-race-{}-{}", std::process::id(), SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let dir = state.join("state");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = state.join("r-engine.exe");
    std::fs::write(&exe, "the running binary").unwrap();
    // (build names hold `-`, as build_id's do)
    let (first_build, second_build) = ("0.1.0-18-1000", "0.1.0-18-2000");
    // the first starter publishes its binary and still holds the lock: its process is not started yet
    let (first, held) = service_binary_held(&exe, &dir, first_build, true).unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    let second = {
        let (exe, dir) = (exe.clone(), dir.clone());
        std::thread::spawn(move || {
            let published = service_binary(&exe, &dir, second_build, true).unwrap();
            sender.send(()).unwrap();
            published
        })
    };
    assert!(receiver.recv_timeout(Duration::from_millis(300)).is_err(), "another build's starter waits for the lock");
    assert!(first.exists(), "the binary is there while its starter holds the lock");
    // (a stand-in for the start: the first starter's process is made, then the lock is let go)
    drop(held);
    receiver.recv_timeout(Duration::from_secs(20)).expect("the second starter goes on once the lock is free");
    let second = second.join().unwrap();
    assert!(second.exists() && !first.exists(), "a build with no service and no start under way is removed, as before");
    // a build that is being started (its start lock) keeps its file through another build's start
    let (first, held) = service_binary_held(&exe, &dir, first_build, true).unwrap();
    drop(held);
    let start_lock = services_dir(&dir).join(format!("{first_build}-0123456789abcdef.lock"));
    std::fs::write(&start_lock, "").unwrap();
    assert_eq!(kept_builds(&dir), [first_build.to_string()]);
    let second = service_binary(&exe, &dir, second_build, true).unwrap();
    assert!(first.exists() && second.exists(), "the file of a build that is being started stays");
    std::fs::remove_file(&start_lock).unwrap();
    assert!(kept_builds(&dir).is_empty());
    let _ = service_binary(&exe, &dir, second_build, true).unwrap();
    assert!(!first.exists(), "and goes once its start is over and it has no service");
    // a lock that cannot be taken fails the start: nothing is published or removed without it
    let blocked = state.join("blocked");
    std::fs::create_dir_all(&blocked).unwrap();
    std::fs::write(blocked.join("services"), "a file where the folder of the lock should be").unwrap();
    assert!(lock_bin(&blocked).is_err());
    assert!(service_binary(&exe, &blocked, first_build, true).is_err(), "no binary without the lock");
    assert!(!blocked.join("bin").exists());
    let _ = std::fs::remove_dir_all(&state);
}

/// With no setting a service's binary costs no copy: the binary itself on Unix, a link on Windows. `R_ENGINE_SERVICE_LINK`
/// asks for a copy (0) or a link (1) on either.
#[test]
fn a_services_binary_is_no_copy_unless_one_is_asked_for() {
    for unix in [false, true] {
        assert_eq!(ServiceBinary::chosen(Some("0"), unix), ServiceBinary::Copy);
        assert_eq!(ServiceBinary::chosen(Some("1"), unix), ServiceBinary::Link);
    }
    for setting in [None, Some(""), Some("yes")] {
        assert_eq!(ServiceBinary::chosen(setting, true), ServiceBinary::Itself);
        assert_eq!(ServiceBinary::chosen(setting, false), ServiceBinary::Link);
    }
}

/// What lets a service run from a link to a binary that is rebuilt meanwhile (Windows): while a process runs from
/// the link, the binary's own name is removed and made again as a new file, as Cargo and an installer do, and the
/// process goes on with the old file, whose last name it keeps until it exits. Writing over the binary in place is
/// what the system refuses meanwhile.
#[cfg(all(windows, feature = "bundles"))]
#[test]
fn a_binary_is_removed_and_built_again_while_a_service_runs_from_its_link() {
    let state = std::env::temp_dir().join(format!("r-engine-service-link-{}-{}", std::process::id(), SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let install = state.join("install");
    std::fs::create_dir_all(&install).unwrap();
    // (a small program that runs a minute: the system's ping, as the binary)
    let ping = PathBuf::from(std::env::var_os("SystemRoot").expect("SystemRoot")).join("System32").join("ping.exe");
    let exe = install.join("r-engine.exe");
    std::fs::copy(ping, &exe).unwrap();
    let link = service_binary(&exe, &state.join("state"), "b", true).unwrap();
    assert!(crate::files::same_file(&link, &exe));
    let mut service = test_process(&link).args(["-n", "60", "127.0.0.1"]).spawn().unwrap();
    assert!(OpenOptions::new().write(true).open(&exe).is_err(), "a running program's file is not written over, under any of its names");
    std::fs::remove_file(&exe).expect("the binary's own name is removed while a service runs from the link");
    std::fs::write(&exe, "the next build").expect("and made again");
    assert!(!crate::files::same_file(&link, &exe), "the service keeps the file it started from");
    assert!(std::fs::remove_file(&link).is_err(), "whose last name stays while it runs");
    assert!(service.try_wait().unwrap().is_none(), "the service runs on");
    service.kill().unwrap();
    service.wait().unwrap();
    // (the system lets a program's file go a moment after its process ended)
    let deadline = Instant::now() + Duration::from_secs(5);
    let next = loop {
        let next = service_binary(&exe, &state.join("state"), "c", true).unwrap();
        if !link.exists() || Instant::now() > deadline {
            break next;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(next.exists() && !link.exists(), "once it exited its file goes, as another build's does");
    let _ = std::fs::remove_dir_all(&state);
}

/// A lone job runs in its client; one within [`BURST`] of the last (this build and environment)
/// starts a service.
#[test]
fn only_a_burst_of_jobs_starts_a_service() {
    let state = std::env::temp_dir().join(format!("r-engine-burst-{}-{}", std::process::id(), SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    assert!(!burst(&state, "b", "e"), "the first job");
    assert!(burst(&state, "b", "e"), "the next one at once");
    assert!(!burst(&state, "b", "other"), "another environment's first");
    let old = SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() - BURST.as_millis() - 1000;
    std::fs::write(services_dir(&state).join("b-e.last"), old.to_string()).unwrap();
    assert!(!burst(&state, "b", "e"), "a job long after the last");
    // a job that ran in its client longer than BURST, its start long ago: the next one right after its end is a burst
    std::fs::write(services_dir(&state).join("b-e.last"), old.to_string()).unwrap();
    assert!(jobs_came(&state, "b", "e").is_some());
    assert!(burst(&state, "b", "e"), "the next one right after a long job ended");
    let _ = std::fs::remove_dir_all(&state);
}

#[test]
fn paths_are_made_absolute_and_other_arguments_kept() {
    let args: Vec<String> = ["--harness", "h.luau", "--seconds", "2", "--context", "{\"A\":1}", "--roots", "a;b", "--mount", "ReplicatedStorage/X=dir", "--verbose", "--animations", "anims", "--out", "o", "--rojo", "game.project.json", "--rojo-at", "ServerStorage/Game", "--client-profile", "phone;me.json", "--client-profile", "{\"device\":{\"kind\":\"touch\"}}", "--client-profile", "console;{\"identity\":{\"name\":\"a;b\"}};you.json"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let converted = absolute_paths(&args);
    let at = |key: &str| converted[converted.iter().position(|a| a == key).unwrap() + 1].clone();
    assert!(Path::new(&at("--harness")).is_absolute());
    assert!(Path::new(&at("--out")).is_absolute());
    assert_eq!(at("--seconds"), "2");
    assert_eq!(at("--context"), "{\"A\":1}");
    assert!(at("--roots").split(';').all(|root| Path::new(root).is_absolute()));
    assert!(Path::new(&at("--animations")).is_absolute());
    assert!(at("--mount").starts_with("ReplicatedStorage/X=") && Path::new(at("--mount").split_once('=').unwrap().1).is_absolute());
    assert!(Path::new(&at("--rojo")).is_absolute());
    assert_eq!(at("--rojo-at"), "ServerStorage/Game");
    // (a client profile's file absolute, its presets and inline JSON kept)
    let profiles: Vec<&String> = converted.iter().enumerate().filter(|(_, a)| *a == "--client-profile").map(|(i, _)| &converted[i + 1]).collect();
    let (preset, file) = profiles[0].split_once(';').unwrap();
    assert!(preset == "phone" && Path::new(file).is_absolute(), "{}", profiles[0]);
    assert_eq!(profiles[1], "{\"device\":{\"kind\":\"touch\"}}");
    // (a preset and inline JSON beside a file: only the file made absolute, the JSON's own `;` kept)
    let (head, file) = profiles[2].rsplit_once(';').unwrap();
    assert_eq!(head, "console;{\"identity\":{\"name\":\"a;b\"}}");
    assert!(Path::new(file).is_absolute() && file.ends_with("you.json"), "{}", profiles[2]);
    assert!(converted.contains(&"--verbose".to_string()));
    assert_eq!(converted.len(), args.len());
}

/// A run of mounts alone reads its content's relative local paths from its client's directory,
/// which the service, in its state dir, is told as `--project`; one naming a project or roots is
/// sent as it is
#[test]
fn a_run_of_mounts_alone_names_its_project() {
    let words = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let here = std::env::current_dir().unwrap().to_string_lossy().into_owned();
    let mounted = named_project(words(&["--harness", "h.luau", "--mount", "ReplicatedStorage/X=x"]));
    assert_eq!(mounted[mounted.len() - 2..], [String::from("--project"), here]);
    // (a Rojo project file's folder is its project)
    for kept in [&["--harness", "h.luau"][..], &["--mount", "A/B=b", "--project", "p"], &["--instance", "A=A", "--roots", "r"], &["--mount", "A/B=b", "--rojo", "g.project.json"]] {
        assert_eq!(named_project(words(kept)), words(kept), "{kept:?}");
    }
}

/// Hosts keep the original presence checks, including an empty roots value.
#[test]
fn a_host_keeps_empty_roots_as_named() {
    let words = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for roots in [&["--roots", ""][..], &["--roots", ";;"], &["--roots", "r", "--roots", ""]] {
        let args = words(&[&["--mount", "A/B=b"][..], roots].concat());
        let named = named_project(args.clone());
        assert_eq!(named, args, "{roots:?}");
    }
}
