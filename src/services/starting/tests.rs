use super::*;

/// Every section of stats_items.txt is there, its items one level below the last at most, with a class each.
#[test]
fn stats_items_parse() {
    for section in ["[session]", "[studio]", "[network]", "[rendering]", "[connection]", "[client]", "[server]"] {
        let mut depth_before = 0;
        let mut count = 0;
        for line in Items::of(section).0.lines().filter(|line| !line.is_empty()) {
            let depth = line.bytes().take_while(|&byte| byte == b'\t').count();
            assert!(depth <= depth_before + 1 && (count > 0 || depth == 0), "{section}: {line}");
            let (letter, name) = line[depth..].split_once(' ').expect("a letter and a name");
            assert!(["s", "i", "d", "t"].contains(&letter) && !name.is_empty(), "{section}: {line}");
            (depth_before, count) = (depth, count + 1);
        }
        assert!(count > 0, "{section}");
    }
}
