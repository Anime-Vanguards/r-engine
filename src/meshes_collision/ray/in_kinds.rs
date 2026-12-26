//! What the crate `kinds` has of `meshes_collision::ray`, which itself is in `physics`

use super::*;
use glam::DVec3;
use glam::Vec3;

/// The pieces' boxes in a tree ([`pieces_ray`]): a ray looks at the pieces under the nodes whose widened boxes it meets
/// (or whose widened boxes hold its start), a node's box the smallest holding its pieces' (each piece's centre less and
/// plus its half size, as [`reach`] takes it). A widened box ([`reach_box`]) only grows with the box, and the slab test
/// ([`meets`]) and the start's ([`holds`]) pass a box holding one they pass, rounding and all: every piece whose own box
/// passes lies under nodes that pass. The pieces found are tested as before, in their order. Made for more than twice
/// [`PieceTree::LEAF`] pieces whose boxes are all finite, for a finite ray and scale (a NaN passes a test a node's box
/// would not).
#[doc(hidden)]
pub struct PieceTree {
    /// Depth first: a node's first child right after it
    nodes: Vec<TreeNode>,
    /// The pieces' indices, a leaf's a run of them
    order: Vec<u32>,
}

struct TreeNode {
    low: Vec3,
    high: Vec3,
    /// A leaf's run of `order` (its first and its count); a node of two's second child (and a count of 0)
    first: u32,
    count: u32,
}

impl PieceTree {
    /// Pieces in a leaf at most
    const LEAF: usize = 4;

    #[doc(hidden)]
    pub fn new(pieces: &[Piece]) -> Option<Self> {
        if pieces.len() <= 2 * Self::LEAF {
            return None;
        }
        let boxes: Vec<(Vec3, Vec3)> = pieces.iter().map(|piece| (piece.centre - piece.half, piece.centre + piece.half)).collect();
        if !boxes.iter().all(|(low, high)| low.is_finite() && high.is_finite()) {
            return None;
        }
        let mut order: Vec<u32> = (0..pieces.len() as u32).collect();
        let mut nodes = Vec::with_capacity(pieces.len());
        Self::build(&boxes, &mut order, 0, &mut nodes);
        Some(Self { nodes, order })
    }

    /// The node over `order` (the tree's order from `first` on), its children after it: its index
    fn build(boxes: &[(Vec3, Vec3)], order: &mut [u32], first: usize, nodes: &mut Vec<TreeNode>) -> usize {
        let (low, high) = order.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), &index| {
            let (piece_low, piece_high) = boxes[index as usize];
            (low.min(piece_low), high.max(piece_high))
        });
        let at = nodes.len();
        nodes.push(TreeNode { low, high, first: first as u32, count: order.len() as u32 });
        if order.len() <= Self::LEAF {
            return at;
        }
        // (halved at the middle piece along the box's longest side, by the pieces' centres)
        let size = high - low;
        let axis = if size.x >= size.y && size.x >= size.z { 0 } else if size.y >= size.z { 1 } else { 2 };
        let centre = |index: u32| boxes[index as usize].0[axis] + boxes[index as usize].1[axis];
        order.sort_unstable_by(|&a, &b| centre(a).total_cmp(&centre(b)).then(a.cmp(&b)));
        let half = order.len() / 2;
        let (front, back) = order.split_at_mut(half);
        Self::build(boxes, front, first, nodes);
        let second = Self::build(boxes, back, first + half, nodes);
        nodes[at] = TreeNode { low, high, first: second as u32, count: 0 };
        at
    }

    /// The pieces under the leaves whose boxes `keep` keeps, with every node above them, in index order
    fn pieces(&self, keep: impl Fn(Vec3, Vec3) -> bool) -> Vec<u32> {
        let mut found = Vec::new();
        let mut stack = vec![0usize];
        while let Some(at) = stack.pop() {
            let node = &self.nodes[at];
            if !keep(node.low, node.high) {
                continue;
            }
            if node.count > 0 {
                found.extend_from_slice(&self.order[node.first as usize..(node.first + node.count) as usize]);
            } else {
                stack.push(node.first as usize);
                stack.push(at + 1);
            }
        }
        found.sort_unstable();
        found
    }

    /// The pieces under the nodes whose widened boxes the ray `start` + `path` meets, in index order
    #[doc(hidden)]
    pub fn met(&self, scale: DVec3, start: DVec3, path: DVec3) -> Vec<u32> {
        self.pieces(|low, high| {
            let (low, high) = reach_box(low, high, scale, start, path);
            meets(low, high, start, path)
        })
    }

    /// The pieces under the nodes whose widened boxes hold the ray's start, in index order
    #[doc(hidden)]
    pub fn holding(&self, scale: DVec3, start: DVec3, path: DVec3) -> Vec<u32> {
        self.pieces(|low, high| {
            let (low, high) = reach_box(low, high, scale, start, path);
            holds(low, high, start)
        })
    }
}

/// [`reach`] of the box `low`..`high` in the pieces' own coordinates (a tree node's: [`PieceTree`])
#[doc(hidden)]
pub fn reach_box(low: Vec3, high: Vec3, scale: DVec3, start: DVec3, path: DVec3) -> (DVec3, DVec3) {
    let a = low.as_dvec3() * scale;
    let b = high.as_dvec3() * scale;
    let (low, high) = (a.min(b), a.max(b));
    let largest = start.abs().max((start + path).abs()).max(low.abs()).max(high.abs()).max_element();
    let margin = DVec3::splat(0.01 + 1e-5 * largest);
    (low - margin, high + margin)
}

/// Whether the box `low`..`high` holds `point` (its faces too)
#[doc(hidden)]
pub fn holds(low: DVec3, high: DVec3, point: DVec3) -> bool {
    point.cmpge(low).all() && point.cmple(high).all()
}

/// Whether the segment `start` + `path` · [0, 1] meets the box `low`..`high` (a slab test; a ray of NaNs meets it).
#[doc(hidden)]
pub fn meets(low: DVec3, high: DVec3, start: DVec3, path: DVec3) -> bool {
    let (mut enter, mut exit) = (0.0_f64, 1.0_f64);
    for axis in 0..3 {
        let (from, along) = (start[axis], path[axis]);
        if along == 0.0 {
            if from < low[axis] || from > high[axis] {
                return false;
            }
            continue;
        }
        let (near, far) = ((low[axis] - from) / along, (high[axis] - from) / along);
        let (near, far) = if near <= far { (near, far) } else { (far, near) };
        enter = enter.max(near);
        exit = exit.min(far);
        if enter > exit {
            return false;
        }
    }
    true
}
