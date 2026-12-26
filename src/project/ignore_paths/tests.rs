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
