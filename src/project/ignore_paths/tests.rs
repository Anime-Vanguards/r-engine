#[allow(unused_imports)]
use r_engine::services::query::ClassFilterInWorld as _;
use super::*;

/// (globset 0.4.14's own answers, taken on Windows and Linux; a difference of 40 million random patterns and paths is none)
#[test]
fn globs_match_as_globset_matches_them() {
    let matches = |pattern: &str, path: &str| Glob::new(pattern).unwrap().matches(path.as_bytes());
    for (pattern, yes, no) in [
        ("**/*.spec.luau", &["a.spec.luau", "src/a.spec.luau", "a/b/.spec.luau"][..], &["a.luau", "a.spec.luaux"][..]),
        ("*.luau", &["a.luau", "src/a.luau"], &["a.lua"]),
        ("src/?.luau", &["src/a.luau", "src//.luau"], &["src/ab.luau", "src/é.luau"]),
        ("src/dir", &["src/dir"], &["src/dir/a", "src/dirs", "x/src/dir"]),
        ("src/dir/**", &["src/dir/a", "src/dir/a/b", "src/dir/"], &["src/dir", "src/dirs/a"]),
        ("**/dir/**", &["dir/a", "x/dir/a/b"], &["dir", "x/dir"]),
        ("a/**/b", &["a/b", "a/x/b", "a/x/y/b"], &["ab", "a/xb"]),
        ("**", &["", "a", "a/b"], &[]),
        ("a**b", &["ab", "a/x/b"], &["a/x"]),
        ("**a", &["a", "x/a", "xa"], &["ab"]),
        ("[!a-c]x", &["dx", "/x"], &["ax", "bx"]),
        ("[]a-]x", &["]x", "ax", "-x"], &["bx"]),
        ("[é]", &[], &["é", "e"]),
        ("[é][é]", &["é"], &["e"]),
        ("{a,b}.*", &["a.json", "b."], &["c.json", "a"]),
        ("a{,b}", &["ab"], &["a"]),
        ("a{}b", &["ab"], &["a{}b"]),
        ("a}b,c", &["ab,c"], &["a}b,c"]),
        ("{x/**,**/y}", &["x/a", "y", "q/y"], &["x"]),
        ("***/a", &["xx/a", "/a"], &["a"]),
        ("a/**/**/b", &["a/b", "a/x/b"], &[]),
        ("", &[""], &["a"]),
    ] {
        yes.iter().for_each(|path| assert!(matches(pattern, path), "{pattern} {path}"));
        no.iter().for_each(|path| assert!(!matches(pattern, path), "{pattern} {path}"));
    }
    assert_eq!(matches("src\\*.luau", "src/a.luau"), cfg!(windows));
    assert_eq!(matches("a\\*", "a*"), cfg!(not(windows)));
    let refused = |pattern: &str| Glob::new(pattern).unwrap_err();
    assert_eq!(refused("src/[a"), "unclosed character class; missing ']'");
    assert_eq!(refused("[z-a]"), "invalid range; 'z' > 'a'");
    assert_eq!(refused("{a,b"), "unclosed alternate group; missing '}' (maybe escape '{' with '[{]'?)");
    assert_eq!(refused("{a,{b,c}}"), "nested alternate groups are not allowed");
}

/// A rule's paths are spelled as the `$path`s that lead there spell them
#[test]
fn rules_follow_the_paths_spelling() {
    let glob = || Arc::new(Glob::new("**").unwrap());
    let prefix = |base: &str, folder: &str| IgnoreRule::spelled(glob(), Path::new(base), Path::new(folder)).map(|rule| rule.prefix);
    assert_eq!(prefix("/p", "/p/src").as_deref(), Some("src/"));
    assert_eq!(prefix("/p", "/p/./src/").as_deref(), Some("src/"));
    assert_eq!(prefix("/p", "/p/src/./lib").as_deref(), Some("src/./lib/"));
    assert_eq!(prefix("/p", "/p/../shared").as_deref(), Some("../shared/"));
    assert_eq!(prefix("/p", "/p/.").as_deref(), Some(""));
    assert_eq!(prefix("/p", "/shared"), None);
    let rule = IgnoreRule { glob: glob(), root: "C:/g/src".into(), prefix: "src/".into() };
    assert_eq!(rule.prefix_of("C:/g/src/a/b").as_deref(), Some("src/a/b/"));
    assert_eq!(rule.prefix_of("C:/g/src").as_deref(), Some("src/"));
    assert_eq!(rule.prefix_of("C:/g/srcs"), None);
    let moved = along(&[rule, IgnoreRule::of_project(glob(), "C:/g/src/pkg")], "C:/g/src/pkg", Path::new("./lib"), "C:/g/src/pkg/lib");
    assert_eq!(moved.iter().map(|rule| rule.prefix.as_str()).collect::<Vec<_>>(), ["src/pkg/./lib/", "lib/"]);
    assert!(moved.iter().all(|rule| rule.root == "C:/g/src/pkg/lib"));
}

/// Every compiled fast path, bitset NFA, large NFA and directory-level LeftOut optimization matches the reference
/// Thompson NFA across patterns, prefixes and entries.
#[test]
fn compiled_globs_and_left_out_match_reference_nfa() {
    let ref_match = |pattern: &str, path: &[u8]| -> bool {
        let mut parser = Parser { open: vec![Vec::new()], chars: pattern.chars().peekable(), last: None, before: None };
        parser.parse().unwrap();
        let parts = parser.open.pop().unwrap_or_default();
        let mut steps = Vec::new();
        match parts.as_slice() {
            [Part::Folders] => star(&mut steps),
            parts => emit(parts, &mut steps),
        }
        let mut scratch = MatchScratch::default();
        matches_nfa(&steps, path, &mut scratch)
    };
    let long_pattern = format!("{}?.spec.luau", "a/".repeat(40));
    let patterns: Vec<&str> = vec![
        "",
        "**",
        "*",
        "***",
        "src/dir",
        "src/dir/**",
        "src/dir/*",
        "**/dir/**",
        "**/dir/*",
        "**/README.md",
        "**/sub/README.md",
        "**/*.spec.luau",
        "**/*foo/bar.luau",
        "*.luau",
        "src/*.luau",
        "a**b",
        "**a",
        "**/a**",
        "/**/**",
        "a/**/b",
        "a/**/**/b",
        "src/?.luau",
        "[!a-c]*.luau",
        "{a,b}.*",
        "{x/**,**/y}",
        "**/[a-z]*.{luau,json}",
        &long_pattern,
    ];
    let dirs: &[(&str, &str)] = &[
        ("C:/p", ""),
        ("C:/p/src", "src/"),
        ("C:/p/src/dir", "src/dir/"),
        ("C:/p/src/dir/sub", "src/dir/sub/"),
        ("C:/p/src/dirs", "src/dirs/"),
        ("C:/p/a", "a/"),
        ("C:/p/a/x", "a/x/"),
        ("C:/p/x", "x/"),
        ("C:/p/sub", "sub/"),
        ("C:/other", ""),
    ];
    let entries = [
        "",
        "a",
        "b",
        "x",
        "y",
        "dir",
        "dirs",
        "README.md",
        "a.luau",
        "a.spec.luau",
        ".spec.luau",
        "foo.spec.luau",
        "a.json",
        "dx.luau",
        "é.luau",
    ];
    for &pattern in &patterns {
        let glob = Arc::new(Glob::new(pattern).unwrap());
        let rule = IgnoreRule::of_project(glob.clone(), "C:/p");
        for &(dir, prefix) in dirs {
            let mut left_out = LeftOut::new(std::slice::from_ref(&rule), dir);
            for &entry in &entries {
                let full = format!("{prefix}{entry}");
                let expected_glob = ref_match(pattern, full.as_bytes());
                assert_eq!(glob.matches(full.as_bytes()), expected_glob, "Glob::matches mismatch for pattern={pattern:?} path={full:?}");
                let expected_dir = dir == "C:/p" || dir.starts_with("C:/p/");
                let expected_left_out = expected_dir && expected_glob;
                assert_eq!(left_out.has(entry), expected_left_out, "LeftOut::has mismatch for pattern={pattern:?} dir={dir:?} entry={entry:?} full={full:?}");
            }
        }
    }
    // Verify all three tiers are exercised
    assert!(matches!(Glob::new("**/*.spec.luau").unwrap().compiled, Compiled::Suffix { entry_only: true, .. }));
    assert!(matches!(Glob::new("**/README.md").unwrap().compiled, Compiled::FolderExact { entry_only: true, .. }));
    assert!(matches!(Glob::new("src/dir/**").unwrap().compiled, Compiled::Prefix(_)));
    assert!(matches!(Glob::new("a/**/b").unwrap().compiled, Compiled::Bits { .. }));
    assert!(matches!(Glob::new(&long_pattern).unwrap().compiled, Compiled::Nfa(_)));
    let long_path = format!("{}x.spec.luau", "a/".repeat(40));
    assert!(Glob::new(&long_pattern).unwrap().matches(long_path.as_bytes()));
    assert!(!Glob::new(&long_pattern).unwrap().matches(format!("{}xy.spec.luau", "a/".repeat(40)).as_bytes()));
}

/// Multiple Tier-3 NFAs of varying lengths (shorter -> longer, longer -> shorter, up-down transitions) sharing one
/// `LeftOut` scratch buffer must never carry stale `seen` state between rules or entries.
#[test]
fn left_out_reuses_nfa_scratch_across_growing_and_shrinking_patterns() {
    let p64 = format!("src/{}.luau", "?".repeat(64));
    let p70 = format!("src/{}.luau", "?".repeat(70));
    let p66 = format!("src/{}.luau", "?".repeat(66));
    let p80 = format!("src/{}.luau", "?".repeat(80));
    for pattern in [&p64, &p70, &p66, &p80] {
        assert!(matches!(Glob::new(pattern).unwrap().compiled, Compiled::Nfa(_)));
    }
    // Order: 64 -> 70 (grow) -> 66 (shrink) -> 80 (grow again)
    let rules: Vec<IgnoreRule> = [&p64, &p70, &p66, &p80]
        .into_iter()
        .map(|p| IgnoreRule::of_project(Arc::new(Glob::new(p).unwrap()), "C:/p"))
        .collect();
    let mut left_out = LeftOut::new(&rules, "C:/p/src");
    let name = |len: usize| format!("{}.luau", "a".repeat(len));
    // Repeatedly test matching and non-matching lengths across every transition direction
    for _ in 0..3 {
        assert!(left_out.has(&name(70)), "70-char file must match after 64-char NFA");
        assert!(left_out.has(&name(64)), "64-char file must match after 70-char NFA");
        assert!(left_out.has(&name(80)), "80-char file must match after shorter NFAs");
        assert!(left_out.has(&name(66)), "66-char file must match after 80-char NFA");
        assert!(!left_out.has(&name(63)));
        assert!(!left_out.has(&name(65)));
        assert!(!left_out.has(&name(69)));
        assert!(!left_out.has(&name(71)));
        assert!(!left_out.has(&name(79)));
        assert!(!left_out.has(&name(81)));
        assert!(!left_out.has(""));
    }
    // Exact repro sequence: 64 '?' then 70 '?' alone on a sole 70-char file
    let repro_rules = vec![
        IgnoreRule::of_project(Arc::new(Glob::new(&p64).unwrap()), "C:/p"),
        IgnoreRule::of_project(Arc::new(Glob::new(&p70).unwrap()), "C:/p"),
    ];
    let mut repro = LeftOut::new(&repro_rules, "C:/p/src");
    assert!(repro.has(&name(70)), "sole 70-char file must be ignored after 64-char pattern fails");
}
