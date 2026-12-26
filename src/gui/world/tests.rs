use super::*;

#[test]
fn only_the_two_class_names_are_world_kinds() {
    assert_eq!(WorldGui::named(b"BillboardGui"), Some(WorldGui::Billboard));
    assert_eq!(WorldGui::named(b"SurfaceGui"), Some(WorldGui::Surface));
    for other in [&b"ScreenGui"[..], b"billboard", b"", b"BillboardGui "] {
        assert_eq!(WorldGui::named(other), None);
    }
    assert_eq!(WorldGui::Billboard.name(), "BillboardGui");
}
