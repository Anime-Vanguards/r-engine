use super::*;

fn span(name: &'static str, start: f64, end: f64) -> Span {
    Span { name: name.into(), start, end }
}

/// A phase timed inside another is its child, its time counted once: the harness's start holds the recorder's first walk,
/// and the tree's own times add up to the command's
#[test]
fn phases_nest_and_their_own_times_add_up() {
    let spans = vec![span("harness start", 0.1, 0.4), span("recorder: first walk", 0.15, 0.35), span("frames", 0.4, 0.9), span("frames: sample", 0.5, 0.52), span("frames: sample", 0.6, 0.63), span("mount: x", 0.0, 0.05)];
    let nodes = tree(1.0, &spans);
    let find = |name: &str| nodes.iter().position(|node| node.name == name).unwrap();
    let (start, walk, frames, sample) = (find("harness start"), find("recorder: first walk"), find("frames"), find("frames: sample"));
    assert_eq!(nodes[walk].parent, Some(start));
    assert_eq!(nodes[sample].parent, Some(frames));
    assert_eq!(nodes[sample].count, 2);
    assert!((nodes[start].own - 0.1).abs() < 1e-9, "{:?}", nodes[start]);
    assert!((nodes[frames].own - 0.45).abs() < 1e-9, "{:?}", nodes[frames]);
    let own: f64 = nodes.iter().map(|node| node.own).sum();
    assert!((own - 1.0).abs() < 1e-9, "the own times add up to the command's: {own}");
    assert!((nodes[0].own - (1.0 - 0.3 - 0.5 - 0.05)).abs() < 1e-9, "{:?}", nodes[0]);
}

/// A stretch of no length timed right after another ended (within the clocks' slack) is not inside it: it is the command's,
/// as one that begins exactly at another's end is
#[test]
fn a_phase_of_no_length_after_another_is_not_its_child() {
    let spans = vec![span("load", 0.0, 0.5), span("mark", 0.5000005, 0.5000005), span("next", 0.5, 0.5), span("inner", 0.1, 0.1)];
    let nodes = tree(1.0, &spans);
    let find = |name: &str| nodes.iter().position(|node| node.name == name).unwrap();
    assert_eq!(nodes[find("mark")].parent, Some(0), "{nodes:?}");
    assert_eq!(nodes[find("next")].parent, Some(0), "{nodes:?}");
    assert_eq!(nodes[find("inner")].parent, Some(find("load")), "{nodes:?}");
}
