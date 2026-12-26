#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use super::*;

/// A profile file lists `stack weight` lines, the largest first and equal weights by stack, rounded,
/// without the ones that round to 0; the allocation profile writes both files from one map.
#[test]
fn folded_files_list_stacks_largest_first() {
    let mut stacks: FxHashMap<String, (f64, f64)> = FxHashMap::default();
    stacks.insert("b;c".into(), (10.4, 2.0));
    stacks.insert("a".into(), (9.6, 0.4));
    stacks.insert("z".into(), (3.5, 1.0));
    let path = std::env::temp_dir().join(format!("r-engine-folded-test-{}", std::process::id()));
    write_folded(&path, folded(stacks.iter().map(|(stack, (bytes, _))| (stack.as_str(), *bytes)))).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "a 10\nb;c 10\nz 4\n");
    write_folded(&path, folded(stacks.iter().map(|(stack, (_, counts))| (stack.as_str(), *counts)))).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "b;c 2\nz 1\n");
    let _ = std::fs::remove_file(&path);
}
