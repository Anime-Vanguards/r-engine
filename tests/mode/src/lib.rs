//! Turns `r_engine::testing` on before `main` in the tests of the engine that are crates of their own (crates/r-engine-tests-*). Each of them has
//! the static that calls [`start`] in its own root; a test harness has no start of its own to do it in.

/// Called before `main` by a test crate's `TESTS_ARE_ON`
pub extern "C" fn start() {
    r_engine::testing::turn_on();
}

#[cfg(test)]
mod tests {
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
    use std::path::Path;

    /// Members that use the library as people have it, with the switch off. Everything else that depends on r-engine and holds tests has it on.
    const AS_PEOPLE_HAVE_IT: &[&str] = &["profile-view", "tests/animation", "tests/host", "tests/mode", "tests/planted", "tests/vm", "crates/r-engine-test-help"];

    /// The three parts a test crate's root needs: without the static its checks are silent, and without the test nobody would see that
    const PARTS: &[&str] = &["\n#[used]\n", "\nstatic TESTS_ARE_ON: extern \"C\" fn() = r_engine_test_mode::start;\n", "\n#[test]\nfn the_switch_of_the_tests_is_on() {\n"];

    /// What a crate lacks, or nothing
    fn missing(member: &str, manifest: &str, root: &str) -> Vec<&'static str> {
        if AS_PEOPLE_HAVE_IT.contains(&member) || !manifest.lines().any(|line| line.trim_start().starts_with("r-engine =")) {
            return Vec::new();
        }
        let root = root.replace("\r\n", "\n");
        PARTS.iter().filter(|part| !root.contains(**part)).copied().collect()
    }

    /// Every crate of the workspace that tests the engine turns the switch on and has the test that says so
    #[test]
    fn every_test_crate_turns_the_switch_on() {
        let top = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let read = |path: &Path| std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let workspace = read(&top.join("Cargo.toml"));
        let members = workspace.split("\nmembers = [").nth(1).and_then(|rest| rest.split(']').next()).expect("the workspace's members");
        let (mut problems, mut marked) = (Vec::new(), 0);
        for member in members.split(',').map(|name| name.trim().trim_matches('"')).filter(|name| !name.is_empty()) {
            let folder = top.join(member);
            let manifest = read(&folder.join("Cargo.toml"));
            // (the library's root: `path` under [lib], else src/lib.rs; a crate of programs alone has none)
            let lib = manifest.split("\n[lib]").nth(1).map(|rest| rest.split("\n[").next().unwrap_or(rest));
            let named = lib.and_then(|lib| lib.lines().find_map(|line| line.strip_prefix("path = \"")?.strip_suffix('"')));
            let root = std::fs::read_to_string(folder.join(named.unwrap_or("src/lib.rs"))).unwrap_or_default();
            let lacks = missing(member, &manifest, &root);
            if root.contains("static TESTS_ARE_ON") && lacks.is_empty() {
                marked += 1;
            }
            for part in lacks {
                problems.push(format!("{member}: its root lacks `{}` (copy the lines of crates/r-engine-tests-sim's root, or name the crate in AS_PEOPLE_HAVE_IT)", part.trim()));
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
        assert!(marked > 0, "no test crate found: this check reads the workspace wrongly");
    }

    /// The files a root or test file declares: `mod x;` below the modules it stands in, `#[path = "x.rs"]` and `include!("x.rs")` beside it
    fn declared(file: &str, text: &str) -> Vec<String> {
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
        let name = file.rsplit('/').next().unwrap_or(file);
        let root = name.starts_with("crate_");
        let own = if root || name == "mod.rs" { folder.to_string() } else { file.trim_end_matches(".rs").to_string() };
        let join = |parts: &[&str]| parts.iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join("/");
        let (mut out, mut inside) = (Vec::new(), Vec::new());
        let mut lines = text.lines();
        while let Some(whole) = lines.next() {
            let line = whole.trim();
            let item = line.strip_prefix("pub(crate) ").or_else(|| line.strip_prefix("pub ")).unwrap_or(line);
            if let Some(name) = item.strip_prefix("mod ") {
                if let Some(name) = name.strip_suffix(';') {
                    out.push(join(&[&own, &inside.join("/"), &format!("{name}.rs")]));
                    out.push(join(&[&own, &inside.join("/"), name, "mod.rs"]));
                } else if let Some(name) = name.strip_suffix(" {").filter(|_| root) {
                    inside.push(name.to_string());
                }
            } else if line == "}" && root {
                inside.pop();
            } else if let Some(name) = ["include!(\"", "#[path = \""].iter().find_map(|start| line.strip_prefix(start)?.split('"').next()) {
                out.push(join(&[folder, name]));
            } else if root && line.ends_with('{') {
                // (a function in a root: on to the brace that closes it, at its own indent)
                let end = format!("{}}}", &whole[..whole.len() - whole.trim_start().len()]);
                lines.by_ref().find(|line| line.trim_end() == end);
            }
        }
        out
    }

    /// The library has no test program of its own: a test written into a product file, or in a file no test crate declares, would never run
    #[test]
    fn every_test_is_in_a_test_crate() {
        let src = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src"));
        let library = std::fs::read_to_string(src.join("lib.rs")).unwrap();
        assert!(library.lines().any(|line| line == "#![cfg(not(test))]"), "src/lib.rs lost its `#![cfg(not(test))]`: every `cargo test <name>` compiles the whole library a second time");
        let (mut files, mut folders) = (Vec::new(), vec![src.to_path_buf()]);
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|extension| extension == "rs") {
                    files.push(path.strip_prefix(src).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        files.sort();
        let read = |file: &str| std::fs::read_to_string(src.join(file)).unwrap();
        // (crate_tests_help.rs is a library for the test crates: a test in it has no program to run in)
        let mut found: Vec<String> = files.iter().filter(|file| file.starts_with("crate_tests_") && *file != "crate_tests_help.rs").cloned().collect();
        let mut next = 0;
        while let Some(file) = found.get(next).cloned() {
            next += 1;
            for other in declared(&file, &read(&file)) {
                if files.contains(&other) && !found.contains(&other) {
                    found.push(other);
                }
            }
        }
        let mut problems = Vec::new();
        // (src/main.rs is a program, which has its own few tests; testing.rs says why)
        for file in files.iter().filter(|file| !found.contains(file) && !["main.rs", "testing.rs"].contains(&file.as_str())) {
            for (index, line) in read(file).lines().enumerate() {
                let line = line.trim_start();
                if line.starts_with("#[test]") || line.starts_with("#[cfg(test)]") || (!line.starts_with("//") && line.contains("cfg!(test)")) {
                    problems.push(format!("src/{file}:{}: a test here never runs, because no test crate has this file: put it in a tests.rs that a root src/crate_tests_*.rs declares, and ask crate::testing::on() instead of cfg(test)", index + 1));
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
        assert!(found.len() > 100, "only {} test files found: this check reads the roots wrongly", found.len());
    }

    /// The script machine, the engine and the timeout know a C function by its address (cost.rs `mark_host_functions`,
    /// lua/cfunction.rs, watchdog.rs), and Rust gives a function one address only when it is neither generic nor `#[inline]`: else
    /// each compile unit may get a copy, and which one is marked and which one runs is luck
    fn many_addresses(file: &str, text: &str) -> Vec<String> {
        let lines: Vec<&str> = text.lines().map(str::trim_start).collect();
        let mut out = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            let Some((_, head)) = ["extern \"C-unwind\" fn ", "extern \"C\" fn "].iter().find_map(|start| line.split_once(start)) else { continue };
            if line.starts_with("//") {
                continue;
            }
            // (`<'a>` alone makes no copies)
            let kinds = head.split('(').next().and_then(|name| name.split_once('<')).map_or("", |(_, kinds)| kinds);
            let generic = kinds.split(',').any(|kind| !kind.trim().is_empty() && !kind.trim_start().starts_with('\''));
            let mut above = lines[..index].iter().rev().take_while(|line| line.starts_with("#[") || line.starts_with("//"));
            if generic || above.any(|line| line.starts_with("#[inline]") || line.starts_with("#[inline(always)]")) {
                out.push(format!("{file}:{}: a generic or #[inline] C function can have several addresses, and it is known by one: take that off", index + 1));
            }
        }
        out
    }

    #[test]
    fn every_c_function_has_one_address() {
        let top = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let (mut problems, mut with, mut folders) = (Vec::new(), 0, vec![top.join("src"), top.join("vendor/lune-roblox/src"), top.join("vendor/lune-utils/src")]);
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display())).flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|extension| extension == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    with += usize::from(text.contains("extern \"C-unwind\" fn "));
                    problems.extend(many_addresses(&path.strip_prefix(top).unwrap().to_string_lossy().replace('\\', "/"), &text));
                }
            }
        }
        problems.sort();
        assert!(problems.is_empty(), "{}", problems.join("\n"));
        assert!(with > 5, "only {with} files with C functions found: this check reads the sources wrongly");
    }

    #[test]
    fn a_c_function_with_many_addresses_is_found() {
        for bad in [
            "#[inline]\npub unsafe extern \"C-unwind\" fn index(state: *mut State) -> c_int {\n",
            "    #[inline(always)]\n    /// What it does\n    #[doc(hidden)]\n    unsafe extern \"C\" fn index() {\n",
            "unsafe extern \"C-unwind\" fn index<T: Kind>(state: *mut State) {\n",
        ] {
            assert_eq!(many_addresses("a.rs", bad).len(), 1, "{bad}");
        }
        for good in [
            "#[inline]\nfn near() {}\n\n#[inline(never)]\nunsafe extern \"C-unwind\" fn index(state: *mut State) {\n",
            "type Hook = unsafe extern \"C-unwind\" fn(*mut State);\n",
            "extern \"C\" fn index<'a>(at: &'a u8) {\n",
        ] {
            assert!(many_addresses("a.rs", good).is_empty(), "{good}");
        }
    }

    #[test]
    fn a_roots_modules_name_their_files() {
        let text = "pub mod world {\n    mod tests;\n#[test]\nfn stray() {\n    if true {\n    }\n}\n    pub mod physics {\n        mod tests;\n    }\n}\nmod tests;\n";
        let files = declared("crate_tests_new.rs", text);
        for file in ["world/tests.rs", "world/physics/tests.rs", "tests.rs"] {
            assert!(files.contains(&file.to_string()), "{file}: {files:?}");
        }
        assert!(declared("world/tests.rs", "mod soup;\n").contains(&"world/tests/soup.rs".to_string()));
        assert_eq!(declared("animation/curve_tests.rs", "include!(\"curve_value_tests.rs\");\n"), ["animation/curve_value_tests.rs"]);
        assert!(declared("collide/tests.rs", "#[path = \"verification.rs\"]\nmod verification;\n").contains(&"collide/verification.rs".to_string()));
    }

    #[test]
    fn a_crate_that_lacks_a_part_is_found() {
        let manifest = "[dev-dependencies]\nr-engine = { path = \"../..\" }\n";
        let whole: String = PARTS.concat();
        assert!(missing("crates/r-engine-tests-new", manifest, &whole).is_empty());
        assert!(missing("crates/r-engine-tests-new", manifest, &whole.replace('\n', "\r\n")).is_empty());
        for part in PARTS {
            assert_eq!(missing("crates/r-engine-tests-new", manifest, &whole.replace(part, "\n")), [*part]);
        }
        assert_eq!(missing("crates/r-engine-tests-new", manifest, "").len(), PARTS.len());
        assert!(missing("crates/other", "[dependencies]\nglam = \"0.30\"\n", "").is_empty());
    }
}
