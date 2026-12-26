#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use super::*;
use crate::{Emulator, Options, mount::ProjectSpec};

/// This thread's spare tables: where their children's entries are kept and whether every table is empty
fn spare() -> Option<(*const (u32, u32, InstanceId), bool)> {
    let tables = SPARE_ROOT_LISTINGS.take()?;
    let seen = (tables.made.as_ptr(), tables.made.is_empty() && tables.runs.is_empty() && tables.listings.is_empty() && tables.spare.is_empty());
    SPARE_ROOT_LISTINGS.set(Some(tables));
    Some(seen)
}

/// A thread's mounts over several roots use the same tables one after another, emptied in between: a second mount of
/// two roots that share a directory orders its children as the first did (as one listing of both roots' entries
/// would), in the first mount's tables. Tables a mount grew far past their first size are freed, and the next mount
/// starts with new ones.
#[test]
fn a_threads_mounts_reuse_their_listing_tables_emptied() {
    let dir = std::env::temp_dir().join(format!("r-engine-root-listings-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    for (root, names) in [("a", ["Alpha", "Epsilon", "Gamma"]), ("b", ["Beta", "Delta", "Zeta"])] {
        let shared = dir.join(root).join("ReplicatedStorage/Shared");
        std::fs::create_dir_all(&shared).unwrap();
        for name in names {
            std::fs::write(shared.join(format!("{name}.luau")), "return 1").unwrap();
        }
    }
    let roots: Vec<String> = ["a", "b"].iter().map(|root| dir.join(root).to_string_lossy().replace('\\', "/")).collect();
    let mount = || {
        let spec = ProjectSpec { roots: roots.clone(), ..ProjectSpec::default() };
        let emulator = Emulator::start(Engine::new(Options::default()).unwrap(), &spec).unwrap();
        emulator
            .run(
                "Check",
                r#"
                    local Names = {}
                    for _, Child in game:GetService("ReplicatedStorage").Shared:GetChildren() do
                        table.insert(Names, Child.Name)
                    end
                    assert(table.concat(Names, " ") == "Alpha Beta Delta Epsilon Gamma Zeta", table.concat(Names, " "))
                    "#,
            )
            .unwrap();
    };
    assert!(spare().is_none(), "a thread has no tables before its first mount");
    mount();
    let (first, emptied) = spare().expect("the first mount's tables stay with its thread");
    assert!(emptied);
    mount();
    let (second, emptied) = spare().expect("and the second's");
    assert!(emptied);
    assert_eq!(first, second, "the second mount filled the first's tables");

    let engine = Engine::new(Options::default()).unwrap();
    begin_root_listings(&engine);
    engine.state.borrow_mut().project.listed.as_mut().unwrap().made.reserve(RootListings::KEPT_GROWTH * RootListings::CHILDREN + 1);
    end_root_listings(&engine);
    assert!(spare().is_none(), "tables grown that far are not kept");
    mount();
    assert!(spare().is_some_and(|(_, emptied)| emptied));
    let _ = std::fs::remove_dir_all(&dir);
}
