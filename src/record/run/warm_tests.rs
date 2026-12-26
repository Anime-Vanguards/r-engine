#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
/// A warm-up reads its project's lists, leaves another live checkout's alone and deletes a removed checkout's
#[test]
fn a_warm_up_reads_its_projects_lists_and_drops_those_of_removed_checkouts() {
    let root = std::env::temp_dir().join(format!("r-engine-warm-lists-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let slash = |path: &std::path::Path| path.to_string_lossy().replace('\\', "/");
    let project = root.join("Project");
    let other = root.join("Other");
    let lists = root.join("record");
    for dir in [project.join("shared"), project.join("src"), project.join("external/Data/src"), other.join("src"), lists.clone()] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let ours = [slash(&project.join("src/A.luau")), slash(&project.join("shared/B.luau")), slash(&project.join("external/Data/src/C.json"))];
    let theirs = slash(&other.join("src/D.luau"));
    let gone = slash(&root.join("Removed/src/E.luau"));
    std::fs::write(lists.join("ours.txt"), format!("{}\n{}\n", ours[0], ours[1])).unwrap();
    std::fs::write(lists.join("ours-too.txt"), format!("{}\r\n{}\r\n", ours[2], ours[0])).unwrap();
    std::fs::write(lists.join("theirs.txt"), format!("{theirs}\n")).unwrap();
    std::fs::write(lists.join("gone.txt"), format!("{gone}\n")).unwrap();
    std::fs::write(lists.join("empty.txt"), "").unwrap();
    let roots = [project.join("shared"), project.join("src")].map(|dir| dir.to_string_lossy().into_owned());
    let files = super::project_module_lists(&lists, &roots);
    assert_eq!(files, { let mut sorted = ours.to_vec(); crate::sort::ord(&mut sorted); sorted });
    assert!(lists.join("theirs.txt").exists(), "another live checkout's list stays");
    assert!(!lists.join("gone.txt").exists(), "a removed checkout's list goes");
    assert!(lists.join("ours.txt").exists() && lists.join("empty.txt").exists());
    let _ = std::fs::remove_dir_all(&root);
}
