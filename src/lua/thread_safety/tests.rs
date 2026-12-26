use super::*;

/// The table is sorted by its lookup's key and holds the reference's Safe members a parallel script leans on
#[test]
fn the_safe_members_are_sorted_and_hold_the_readers() {
    assert!(SAFE.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(UNSAFE_PROPERTIES.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(UNSAFE_PROPERTIES.contains(&("GuiBase2d", "AbsoluteSize")) && !UNSAFE_PROPERTIES.contains(&("GuiObject", "Size")));
    for method in [("Instance", "FindFirstChild"), ("Instance", "GetAttribute"), ("Object", "IsA"), ("WorldRoot", "Raycast"), ("Actor", "SendMessage"), ("Animator", "EvaluationThrottled")] {
        assert!(SAFE.contains(&method), "{method:?}");
    }
    for method in [("Instance", "Destroy"), ("Instance", "SetAttribute"), ("AssetService", "CreateEditableMeshAsync"), ("ServiceProvider", "GetService"), ("Instance", "Name"), ("Object", "Changed")] {
        assert!(!SAFE.contains(&method), "{method:?}");
    }
}
