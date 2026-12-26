use super::clearance_of;

/// The narrowest door each radius passes, as a Studio 0.751 play test answers (tools/parity/probes/studio_pathfinding_door_fine.luau
/// and studio_pathfinding_door_widths.luau): twice the clearance, a door of an odd width passing as the even one below it
#[test]
fn a_radius_passes_doors_twice_its_clearance_wide() {
    for (radius, door) in [(0.5, 1.0), (2.0, 2.0), (6.0, 2.0), (7.5, 2.0), (8.0, 4.0), (8.5, 6.0), (9.0, 8.0), (9.5, 8.0), (10.0, 10.0), (10.5, 12.0), (11.0, 14.0), (11.5, 14.0), (12.0, 16.0)] {
        assert_eq!(clearance_of(radius) * 2.0, door, "radius {radius}");
    }
}
