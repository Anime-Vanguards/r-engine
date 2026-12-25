use super::*;

fn block(pos: [f32; 3], size: [f32; 3]) -> Body {
    Body { rot: f32m::IDENTITY, pos, half: size.map(|x| x * 0.5), shape: Shape::Block }
}

/// The clip keeps a face wholly inside the window, cuts one that crosses its edge at the edge, carrying the heights.
#[test]
fn clipping_carries_heights() {
    let window = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let inside = [([-0.5, -0.5], 0.0), ([0.5, -0.5], 0.0), ([0.5, 0.5], 0.0), ([-0.5, 0.5], 0.0)];
    assert_eq!(clip(&inside, &window).len(), 4);
    let across = [([0.0, -0.5], 0.0), ([2.0, -0.5], 2.0), ([2.0, 0.5], 2.0), ([0.0, 0.5], 0.0)];
    let cut = clip(&across, &window);
    assert!(cut.iter().all(|&([x, _], height)| x <= 1.0 + 1e-6 && (height - x).abs() < 1e-6), "{cut:?}");
}

/// A 4 x 1 x 4 block on another joins by its bottom, and not across a 0.0101 gap, at 0.12 of overlap but not 0.1.
#[test]
fn flush_blocks_touch_by_the_rules() {
    let touching = |listed: &Body, other: &Body| touching_faces(listed, other).map(|(face, _)| face);
    let below = block([0.0, 0.5, 0.0], [4.0, 1.0, 4.0]);
    assert_eq!(touching(&block([0.0, 1.5, 0.0], [4.0, 1.0, 4.0]), &below), Some(Face { axis: 1, side: -1 }));
    assert_eq!(touching(&block([0.0, 1.5101, 0.0], [4.0, 1.0, 4.0]), &below), None);
    assert_eq!(touching(&block([3.88, 1.5, 0.0], [4.0, 1.0, 4.0]), &below), Some(Face { axis: 1, side: -1 }));
    assert_eq!(touching(&block([3.9, 1.5, 0.0], [4.0, 1.0, 4.0]), &below), None);
}
