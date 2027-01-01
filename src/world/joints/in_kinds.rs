//! What the crate `kinds` has of `world::joints`, which itself is in `physics`

use super::*;
use glam::Affine3A;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// What a class is to the assembly code.
#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum Kind {
    Other,
    Rotate,
    Solver(listed::Ends),
    /// A rigid JointInstance: C0, C1 (and a Motor6D's Transform)
    Joint,
    WeldConstraint,
    /// A kinematic AnimationConstraint or a RigidConstraint: its parts are the parts its attachments hang from (their parents, or
    /// through Bones), its C0 and C1 their frames there, and an AnimationConstraint's Transform poses it as a Motor6D's does
    /// ([`attached_parts`])
    Attached,
}

impl Kind {
    #[doc(hidden)]
    pub fn attachments(self) -> bool { matches!(self, Self::Attached | Self::Solver(_)) }

    /// Whether it links parts into an assembly.
    #[doc(hidden)]
    pub fn rigid(self) -> bool {
        matches!(self, Kind::Joint | Kind::WeldConstraint | Kind::Attached)
    }

    /// Whether it is a JointInstance Workspace:UnjoinFromOutsiders takes out, which a part keeps in its list of active joints
    /// ([`Joints::attached`]): every one but Rotate, RotateP, RotateV and VelocityMotor (Studio 0.748).
    #[doc(hidden)]
    pub fn unjoined(self) -> bool {
        self == Kind::Joint
    }
}

/// What a class is to an attached joint's attachment hanging from its part ([`hung`]).
#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum Hang {
    /// Not an attachment: a chain of them stops here
    None,
    /// An Attachment: its CFrame
    Attachment,
    /// A Bone: its CFrame times its Transform, where its animation puts it
    Bone,
}

/// The joints indexed under one part (the rigid ones and WeldConstraints: [`link_in`]), in the order
/// they were indexed under it. A joint taken out leaves a hole at its
/// place (kept with the joint: [`Indexed`]), so the others keep their order and indexing or taking out a joint costs the same
/// however many joints name the part; the holes close up once they outnumber the joints. A bit for each place says whether
/// its joint is in a world or JointsService (has a home: dom.rs Dom::home), and the walks look at those alone, in order, as a
/// client looks only at a part's joints that are in one: 4,096 joints outside every world cost a walk one look.
#[derive(Default)]
#[doc(hidden)]
pub struct PartJoints {
    /// Zero until an anchored member is released. Dropped with the part's joint list.
    #[doc(hidden)]
    pub released: u64,
    #[doc(hidden)]
    pub slots: Vec<Option<InstanceId>>,
    /// The places whose joint has a home, in blocks of 4,096: a word saying which of the block's words hold any, then its words,
    /// 64 places a word ([`BLOCK`])
    bits: Vec<u64>,
    /// The places whose joint links the part to another now (the checks [`link_in`] makes, worked out again whenever the joint,
    /// its parts or their worlds change: [`relink`]), in the same blocks: the walks take up these alone, so a part's joints that
    /// cannot link (disabled, Part1 nil, its other part in another world) cost a walk nothing
    #[doc(hidden)]
    pub links: Vec<u64>,
    /// How many places are marked as in a world, and as linking
    #[doc(hidden)]
    pub homed: usize,
    #[doc(hidden)]
    pub linking: usize,
    #[doc(hidden)]
    pub live: usize,
}

/// The words of a block of [`PartJoints::bits`]: its summary and its 64 words
const BLOCK: usize = 65;

/// The word of [`PartJoints::bits`] that holds `place`'s bit, and its block's summary word.
fn word_of(place: usize) -> (usize, usize) {
    let block = place / 4096 * BLOCK;
    (block + 1 + place % 4096 / 64, block)
}

/// The places of the bits set in `bits`, from `base`, lowest first.
fn ones(bits: u64, base: usize) -> impl Iterator<Item = usize> {
    let mut bits = bits;
    std::iter::from_fn(move || {
        if bits == 0 {
            return None;
        }
        let bit = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        Some(base + bit)
    })
}

/// Sets or clears `place`'s bit in `bits` (blocks of [`BLOCK`] words), keeping its block's summary word; whether it changed.
fn put_bit(bits: &mut [u64], place: usize, on: bool) -> bool {
    let ((word, summary), bit) = (word_of(place), 1u64 << (place % 64));
    let was = bits[word] & bit != 0;
    if was == on {
        return false;
    }
    if on {
        bits[word] |= bit;
    } else {
        bits[word] &= !bit;
    }
    let bit = 1u64 << (place % 4096 / 64);
    if bits[word] != 0 {
        bits[summary] |= bit;
    } else {
        bits[summary] &= !bit;
    }
    true
}

/// The places whose bit is set in `bits` (blocks of [`BLOCK`] words), lowest first.
fn places_of(bits: &[u64]) -> impl Iterator<Item = usize> + '_ {
    (0..bits.len().div_ceil(BLOCK))
        .flat_map(move |block| ones(bits[block * BLOCK], 0).map(move |word| (block, word)))
        .flat_map(move |(block, word)| ones(bits[block * BLOCK + 1 + word], block * 4096 + word * 64))
}

impl PartJoints {
    /// Puts `joint` after the others, not linking yet; its place.
    #[doc(hidden)]
    pub fn push(&mut self, joint: InstanceId, homed: bool) -> u32 {
        step();
        let place = self.slots.len();
        self.slots.push(Some(joint));
        if place.is_multiple_of(4096) {
            self.bits.push(0);
            self.links.push(0);
        }
        if place.is_multiple_of(64) {
            self.bits.push(0);
            self.links.push(0);
        }
        self.live += 1;
        self.mark(place, homed);
        place as u32
    }

    /// Marks whether the joint at `place` has a home.
    #[doc(hidden)]
    pub fn mark(&mut self, place: usize, homed: bool) {
        if put_bit(&mut self.bits, place, homed) {
            if homed {
                self.homed += 1;
            } else {
                self.homed -= 1;
            }
        }
    }

    /// Marks whether the joint at `place` links the part now; whether that changed.
    #[doc(hidden)]
    pub fn link(&mut self, place: usize, on: bool) -> bool {
        let changed = put_bit(&mut self.links, place, on);
        if changed {
            if on {
                self.linking += 1;
            } else {
                self.linking -= 1;
            }
        }
        changed
    }

    /// Whether the joint at `place` has a home.
    #[doc(hidden)]
    pub fn is_homed(&self, place: usize) -> bool {
        self.bits[word_of(place).0] >> (place % 64) & 1 != 0
    }

    /// Whether the joint at `place` links the part.
    #[doc(hidden)]
    pub fn is_linking(&self, place: usize) -> bool {
        self.links[word_of(place).0] >> (place % 64) & 1 != 0
    }

    /// Takes the joint at `place` out, leaving a hole; whether it linked the part.
    #[doc(hidden)]
    pub fn remove_at(&mut self, place: usize) -> bool {
        step();
        self.slots[place] = None;
        self.mark(place, false);
        self.live -= 1;
        self.link(place, false)
    }

    /// The joints, in the order they were indexed
    #[doc(hidden)]
    #[doc(hidden)]
    pub fn iter(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.slots.iter().flatten().copied()
    }

    /// The joints that have a home, in the order they were indexed
    #[doc(hidden)]
    pub fn homed(&self) -> impl Iterator<Item = InstanceId> + '_ {
        places_of(&self.bits).filter_map(|place| self.slots[place])
    }

    /// The joints that link the part now, in the order they were indexed
    #[doc(hidden)]
    pub fn linking(&self) -> impl Iterator<Item = InstanceId> + '_ {
        places_of(&self.links).filter_map(|place| self.slots[place])
    }

    /// Closes the holes, keeping the joints' order, and gives each joint its new place under `part`.
    #[doc(hidden)]
    pub fn close_holes(&mut self, part: InstanceId, indexed: &mut FxHashMap<InstanceId, Indexed>) {
        let old = std::mem::take(self);
        for (place, slot) in old.slots.iter().enumerate() {
            let Some(joint) = *slot else { continue };
            let moved = self.push(joint, old.is_homed(place));
            self.link(moved as usize, old.is_linking(place));
            if let Some(entry) = indexed.get_mut(&joint) {
                for side in 0..2 {
                    if entry.parts[side] == Some(part) {
                        entry.places[side] = moved;
                    }
                }
            }
        }
    }
}

/// Where a joint is indexed: the parts it named when last indexed and its place in each one's list (a joint naming one part
/// as both is listed once, at the first's place).
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Indexed {
    #[doc(hidden)]
    pub parts: [Option<InstanceId>; 2],
    #[doc(hidden)]
    pub places: [u32; 2],
    /// The last take of the dom's log of homes that marked it ([`take_homes`]: a joint the log names twice is marked once)
    #[doc(hidden)]
    pub taken: u64,
    /// When each side last named its part ([`Joints::naming`]): a side named anew when that side's part changes, not when the
    /// other side's does, as a client orders a part's joints (Studio 0.748: x1 of a part's joints x1 and x3, its other part
    /// re-pointed and back, still counts as named before x3; its own side re-pointed and back, or the two sides swapped, after)
    #[doc(hidden)]
    pub named: [u64; 2],
    /// The last walk of a Parent write's subtree that took it up ([`Joints::walks`]): [`list_logged`] passes it by right after
    #[doc(hidden)]
    pub listed: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum EdgeKind {
    Motor6D,
    LegacyMotor,
    RigidJoint,
    WeldConstraint,
    Attached,
}

#[derive(Clone, Copy)]
#[doc(hidden)]
pub enum EdgeCache {
    Empty,
    /// Cached `(c0, inverse(c1))` for a JointInstance (a Weld's kind taken from its Part1: `(c1, inverse(c0))`), valid while `c01_version` and `direct_version` match
    Joint {
        c0: Affine3A,
        inv_c1: Affine3A,
        c01_ver: u64,
        direct_ver: u64,
    },
    /// Cached attachment CFrames `(c0, inverse(c1))` for an AnimationConstraint, valid while attachment versions and `c01_version`/`direct_version` match
    Attached {
        att0: Option<(InstanceId, u32)>,
        att1: Option<(InstanceId, u32)>,
        c01_ver: u64,
        direct_ver: u64,
        c0: Affine3A,
        inv_c1: Affine3A,
    },
}

#[doc(hidden)]
pub struct Edge {
    #[doc(hidden)]
    pub parent: usize,
    #[doc(hidden)]
    pub joint: InstanceId,
    #[doc(hidden)]
    pub kind: EdgeKind,
    /// True when `Part0 == parent_part` (or `Attachment0.Parent == parent_part` for `Attached`)
    #[doc(hidden)]
    pub forward: bool,
    #[doc(hidden)]
    pub cache: Cell<EdgeCache>,
}

/// Each part's place in the walk of its assembly's tree from the root, and the count they were worked out at
#[doc(hidden)]
pub type Places = ((u64, u64), Rc<FxHashMap<InstanceId, u32>>);

/// What the gravity step and the assembly reads work out from a component's parts, from each part asked: linked_parts' answer, the
/// parts of its assembly ([`members`]), and AssemblyMass and AssemblyCenterOfMass ([`kept_body`]), kept for each part
/// of the assembly at once. The masses are forgotten when a part's Size, Massless, Material, CustomPhysicalProperties, Shape or
/// Anchored changes (an Anchored write the assemblies with them); a part placed makes the centres stale ([`stored`]), and a move
/// works out again those read since the last one ([`refresh_centres`]).
#[derive(Default)]
#[doc(hidden)]
pub struct Memo {
    #[doc(hidden)]
    pub linked: FxHashMap<InstanceId, Rc<[InstanceId]>>,
    /// Each part's assembly: its parts, the root first, each after its parent ([`members`])
    #[doc(hidden)]
    pub members: FxHashMap<InstanceId, Rc<[InstanceId]>>,
    /// (world/parts.rs walk_places)
    #[doc(hidden)]
    pub places: Option<Places>,
    /// The root it shows while a constraint holds it to another assembly, and the count it was worked out at (mechanism.rs step_root)
    #[doc(hidden)]
    pub shown_root: Option<((u64, u64), InstanceId)>,
    #[doc(hidden)]
    pub mass: FxHashMap<InstanceId, f32>,
    #[doc(hidden)]
    pub centre: FxHashMap<InstanceId, Centre>,
    /// Each part's mass as its assembly counts it (none for a Massless part but its root), as the centres were worked out from them
    #[doc(hidden)]
    pub masses: FxHashMap<InstanceId, f32>,
    /// How many times one of its parts was placed: a centre worked out at another count is stale
    #[doc(hidden)]
    pub placed: u64,
    /// The parts whose centre was read since the last move ([`Centre::read`]), which the next move works out again
    /// ([`refresh_centres`]), so a move looks at those alone however many parts' centres are kept
    #[doc(hidden)]
    pub reads: Vec<InstanceId>,
    /// A part's centre of mass is not its position (a wedge's: world/gravity.rs part_point): a move leaves the centres to the next
    /// read, which works them out from the points ([`refresh_centres`] works from positions)
    #[doc(hidden)]
    pub centred: bool,
    /// The walks free assemblies' AssemblyMass reads summed the masses over, by the root walked from ([`Body`]), up to
    /// [`KEPT_BODIES`]: kept through the link changes whose walk is the same order with parts gone or after it ([`Joints::unlink`],
    /// [`Joints::join`])
    #[doc(hidden)]
    pub bodies: FxHashMap<InstanceId, Body>,
}

/// What a free assembly's AssemblyMass read summed ([`assembly_body`], kept by its root: an assembly with an anchored part reads inf and
/// sums nothing): the parts in the order a walk from the root takes them up ([`walk_order`]), each with the part that took it up (its
/// index in the order) and by which joint (none for the first), its mass as the assembly counts it and its RootPriority once worked
/// out, and the sum of those masses up the walk's tree ([`Body::mass`]). Kept through the link changes
/// after which a walk from the part takes the same parts up in the same order but for some gone and some after them: a
/// side split off is marked gone where it was ([`Body::cut`]: a walk of the parts left takes them up in the order they had); a side
/// joined by a joint the walk takes up after every part of the order follows it ([`Body::extend`]); a side split off comes back where
/// it was when the joint it left by links it again at the same place and nothing followed the order since ([`Body::restore`]); a side
/// of one part joined anywhere else goes where the walk takes it up, the later parts' places moving up by one ([`Body::insert_one`]).
/// The sum is worked out again at the next read from the masses kept, a few ns a part, where a client's mass read after a link change
/// stays flat (Studio 0.747: 0.3 to 1.1 us at 1,000 to 10,000 parts, an anchored assembly's; a free chain's too but for a join in its
/// middle).
/// A body with more parts gone than kept is dropped, and worked out again at the next read.
#[derive(Default)]
#[doc(hidden)]
pub struct Body {
    order: Vec<InstanceId>,
    by: Vec<(u32, Option<InstanceId>)>,
    own: Vec<Option<(f32, i64)>>,
    gone: Vec<bool>,
    /// Each part's index in `order` (the one where it is, for a part that left and came back after it)
    at: FxHashMap<InstanceId, u32>,
    /// The mass of the parts not gone, unless one changed since
    total: Option<f32>,
    #[doc(hidden)]
    pub live: usize,
    /// The sides split off that may come back where they were: the part at their end, the joint and its place under the part it
    /// linked them to, and the order's length then
    cuts: Vec<(InstanceId, InstanceId, u32, usize)>,
}

impl Body {
    /// A walk's parts ([`walk_order`]), their own masses and RootPriorities, and the mass they were read to have
    #[doc(hidden)]
    pub fn new(walk: Vec<(InstanceId, u32, Option<InstanceId>)>, own: Vec<(f32, i64)>, total: f32) -> Self {
        let live = own.len();
        let at = walk.iter().enumerate().map(|(index, &(part, ..))| (part, index as u32)).collect();
        let (order, by) = walk.into_iter().map(|(part, by, link)| (part, (by, link))).unzip();
        Body { order, by, own: own.into_iter().map(Some).collect(), gone: vec![false; live], at, total: Some(total), live, cuts: Vec::new() }
    }

    /// The parts of `gone` split off, the side whose end `end` was linked by `joint` at `place` under the other end: each is marked
    /// gone where it is (false when one is not there, or when more are gone than kept: the body is no longer kept).
    #[doc(hidden)]
    pub fn cut<T>(&mut self, gone: &FxHashMap<InstanceId, T>, end: InstanceId, joint: InstanceId, place: u32) -> bool {
        for part in gone.keys() {
            let Some(&index) = self.at.get(part) else { return false };
            let index = index as usize;
            if self.gone[index] {
                return false;
            }
            self.gone[index] = true;
        }
        self.live -= gone.len();
        self.total = None;
        self.cuts.push((end, joint, place, self.order.len()));
        2 * self.live >= self.order.len()
    }

    /// Where the walk takes up `joint` at `end` (one of its parts, the joint's place in its list `place`, `places` giving another
    /// joint's place under it): when after every part of the order not gone (`end` the last, or the part that took up the last, by a
    /// joint before this one), the index of `end`, so the other side's parts follow the order's in a walk of the joined parts.
    #[doc(hidden)]
    pub fn joins_after(&self, end: InstanceId, place: u32, places: impl Fn(InstanceId) -> u32) -> Option<u32> {
        let last = (0..self.order.len()).rev().find(|&index| !self.gone[index])?;
        if self.order[last] == end {
            return Some(last as u32);
        }
        let (by, link) = self.by[last];
        (self.order[by as usize] == end && link.is_some_and(|link| places(link) < place)).then_some(by)
    }

    /// The other side's parts, in the order a walk from its end of the joint takes them up (`side`, with the part that took up each
    /// one there and by which joint), follow the order's, the first taken up by `end` at index `at`.
    #[doc(hidden)]
    pub fn extend(&mut self, at: u32, joint: InstanceId, side: &[(InstanceId, u32, Option<InstanceId>)]) {
        let base = self.order.len() as u32;
        for (index, &(part, by, link)) in side.iter().enumerate() {
            self.at.insert(part, self.order.len() as u32);
            self.order.push(part);
            self.by.push(if index == 0 { (at, Some(joint)) } else { (base + by, link) });
            self.own.push(None);
            self.gone.push(false);
        }
        self.live += side.len();
        self.total = None;
    }

    /// The side `side` (as [`extend`](Body::extend) takes it) linked by `joint` at `place` under `end` comes back where it was: when it
    /// left by that joint at that place, nothing followed the order since, and each of its parts is gone and was taken up by the part
    /// and joint that take it up now. Whether it came back.
    #[doc(hidden)]
    pub fn restore(&mut self, end: InstanceId, joint: InstanceId, place: u32, side: &[(InstanceId, u32, Option<InstanceId>)]) -> bool {
        let length = self.order.len();
        let Some(cut) = self.cuts.iter().rposition(|&(at, link, under, then)| at == side[0].0 && link == joint && under == place && then == length) else {
            return false;
        };
        let mut indices = Vec::with_capacity(side.len());
        for (index, &(part, by, link)) in side.iter().enumerate() {
            let Some(&at) = self.at.get(&part) else { return false };
            let want = if index == 0 { self.at.get(&end).map(|&at| (at, Some(joint))) } else { Some((indices[by as usize], link)) };
            if !self.gone[at as usize] || Some(self.by[at as usize]) != want {
                return false;
            }
            indices.push(at);
        }
        for &at in &indices {
            self.gone[at as usize] = false;
        }
        self.live += indices.len();
        self.total = None;
        self.cuts.remove(cut);
        true
    }

    /// A side of one part (`side`, as [`extend`](Body::extend) takes it) linked by `joint` at `place` under `end` (`places` giving
    /// a joint's place under a part) joins where a walk of the joined parts takes it up: after the parts not gone that parts before
    /// `end` took up, and those `end` took up by joints before this one; before the rest, whose indices move up by one. The masses are
    /// added again at the next read; the sides split off no longer come back where they were ([`restore`](Body::restore)).
    /// Whether it joined (`end` in the order, not gone).
    #[doc(hidden)]
    pub fn insert_one(&mut self, end: InstanceId, joint: InstanceId, place: u32, side: &[(InstanceId, u32, Option<InstanceId>)], places: impl Fn(InstanceId, InstanceId) -> u32) -> bool {
        let &[(part, ..)] = side else { return false };
        let Some(&from) = self.at.get(&end).filter(|&&from| !self.gone[from as usize]) else { return false };
        // (the walk's order is by the index of the part that took each up, then by the joint's place under it)
        let after = |index: usize| {
            let (by, link) = self.by[index];
            by > from || by == from && link.is_some_and(|link| places(link, end) > place)
        };
        let at = (from as usize + 1..self.order.len()).find(|&index| !self.gone[index] && after(index)).unwrap_or(self.order.len());
        let Body { order, by, own, gone, at: index_of, total, live, cuts } = self;
        order.insert(at, part);
        by.insert(at, (from, Some(joint)));
        own.insert(at, None);
        gone.insert(at, false);
        for entry in &mut by[at + 1..] {
            if entry.0 >= at as u32 {
                entry.0 += 1;
            }
        }
        for (index, other) in order.iter().enumerate().skip(at + 1) {
            if let Some(kept) = index_of.get_mut(other)
                && *kept == index as u32 - 1
            {
                *kept = index as u32;
            }
        }
        index_of.insert(part, at as u32);
        *live += 1;
        *total = None;
        cuts.clear();
        true
    }

    /// The mass of the parts not gone, added up as the assembly's centre adds it (gravity/compound.rs `reduce`): each part's own after
    /// those of the parts it took up, the lowest RootPriority's first and of equal ones the first taken up. Each part's own mass and
    /// RootPriority are worked out by `own_of` once.
    #[doc(hidden)]
    pub fn mass(&mut self, own_of: impl Fn(InstanceId) -> (f32, i64)) -> f32 {
        if let Some(total) = self.total {
            return total;
        }
        let live: Vec<usize> = (0..self.order.len()).filter(|&index| !self.gone[index]).collect();
        let own: Vec<(f32, i64)> = live
            .iter()
            .map(|&index| {
                let part = self.order[index];
                *self.own[index].get_or_insert_with(|| {
                    step();
                    own_of(part)
                })
            })
            .collect();
        // (each part's mass with those it took up; the parts one part took up stand together, after it)
        let mut sums = vec![0.0f32; self.order.len()];
        let mut end = live.len();
        while end > 1 {
            let by = self.by[live[end - 1]].0;
            let mut start = end - 1;
            while start > 1 && self.by[live[start - 1]].0 == by {
                start -= 1;
            }
            let mut sum = 0.0f32;
            let mut add = |place: usize| sum += sums[live[place]] + own[place].0;
            if own[start..end].iter().all(|&(_, priority)| priority == own[start].1) {
                (start..end).for_each(&mut add);
            } else {
                let mut taken: Vec<usize> = (start..end).collect();
                taken.sort_by_key(|&place| own[place].1);
                taken.into_iter().for_each(&mut add);
            }
            sums[by as usize] = sum;
            end = start;
        }
        let total = live.first().map_or(0.0, |&root| sums[root] + own[0].0);
        self.total = Some(total);
        total
    }

    /// The parts not gone, in order
    #[doc(hidden)]
    pub fn parts(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.order.iter().zip(&self.gone).filter(|(_, gone)| !**gone).map(|(&part, _)| part)
    }
}

/// A part's AssemblyCenterOfMass as worked out at a count of placings ([`Memo::placed`]), its offset from the assembly's root (what
/// a velocity write converts through: world/gravity.rs assign), and whether it was read since.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Centre {
    #[doc(hidden)]
    pub at: glam::Vec3,
    #[doc(hidden)]
    pub offset: glam::Vec3,
    #[doc(hidden)]
    pub placed: u64,
    #[doc(hidden)]
    pub read: bool,
}

/// How many stale centres of mass a move of an assembly works out again ([`refresh_centres`]): those read since the last move, up to
/// this many; the others are worked out when read.
#[doc(hidden)]
pub const REFRESHED_CENTRES: usize = 8;

/// A joint offset computed from world frames has the same rotation tolerance as a C0 or C1 write.
/// For a WeldConstraint it applies in the direction the part hangs (weld_writes_steps.luau).
#[doc(hidden)]
pub fn joint_offset(offset: Affine3A) -> Affine3A {
    use crate::world::frame::in_project::{JOINT_TOLERANCE, orthonormalized_within};
    let m = offset.matrix3;
    let rows = [[m.x_axis.x, m.y_axis.x, m.z_axis.x], [m.x_axis.y, m.y_axis.y, m.z_axis.y], [m.x_axis.z, m.y_axis.z, m.z_axis.z]];
    let r = orthonormalized_within(rows, JOINT_TOLERANCE);
    let column = |c: usize| glam::Vec3A::new(r[0][c], r[1][c], r[2][c]);
    Affine3A { matrix3: glam::Mat3A::from_cols(column(0), column(1), column(2)), ..offset }
}

/// The inverse of a rigid transform (rotation transposed, as Roblox inverts CFrames).
#[doc(hidden)]
pub fn inverse(transform: &Affine3A) -> Affine3A {
    let rotation = transform.matrix3.transpose();
    Affine3A { matrix3: rotation, translation: -(rotation * transform.translation) }
}

/// The joints [`Joints::join`] leaves for [`Joints::insert_later`]: each part's, with its place in the part's list and its link.
#[doc(hidden)]
pub type Later = FxHashMap<InstanceId, Vec<(u32, (InstanceId, InstanceId))>>;

/// The links of one write that ended and already left their parts' kept lists, but are not unlinked yet ([`Joints::unlink_all`]):
/// each part's, each joint with the part it linked it to, in the order they will be unlinked. Until then they still link their parts
/// for the splits ([`sides`]).
#[derive(Default)]
#[doc(hidden)]
pub struct Pending {
    /// Each part's links in `links`: from the next to be unlinked to its last
    #[doc(hidden)]
    pub ranges: FxHashMap<InstanceId, (u32, u32)>,
    #[doc(hidden)]
    pub links: Vec<(InstanceId, InstanceId)>,
}

impl Pending {
    /// `part`'s links still to be unlinked
    #[doc(hidden)]
    pub fn of(&self, part: InstanceId) -> &[(InstanceId, InstanceId)] {
        self.ranges.get(&part).map_or(&[], |&(next, last)| &self.links[next as usize..last as usize])
    }

    /// `part`'s next link to be unlinked is unlinked now
    #[doc(hidden)]
    pub fn pop(&mut self, part: InstanceId) {
        if let Some((next, _)) = self.ranges.get_mut(&part) {
            *next += 1;
        }
    }
}

/// The two sides of a component after a link between `parts` ended: None while something else still links them, else the side
/// whose walk ended first, in its walk's order from its end of the link. Each side is walked one link at a time in turn, so the
/// answer costs about twice the smaller side, however large the other. `pending`: links still linking parts beyond their lists,
/// each part's taken up after its list's (which side ends first follows how many links each side holds, not their order).
#[doc(hidden)]
pub fn sides(links: &FxHashMap<InstanceId, Vec<(InstanceId, InstanceId)>>, pending: &Pending, parts: [InstanceId; 2]) -> Option<Vec<InstanceId>> {
    struct Side {
        order: Vec<InstanceId>,
        seen: FxHashSet<InstanceId>,
        node: usize,
        link: usize,
    }
    let start = |part: InstanceId| {
        let mut seen = FxHashSet::default();
        seen.insert(part);
        Side { order: vec![part], seen, node: 0, link: 0 }
    };
    let mut sides = [start(parts[0]), start(parts[1])];
    loop {
        for turn in 0..2 {
            let (first, second) = sides.split_at_mut(1);
            let (side, other) = if turn == 0 { (&mut first[0], &second[0]) } else { (&mut second[0], &first[0]) };
            loop {
                let Some(&at) = side.order.get(side.node) else {
                    return Some(std::mem::take(&mut side.order));
                };
                let list = links.get(&at).map(Vec::as_slice).unwrap_or_default();
                let link = if side.link < list.len() { list.get(side.link) } else { pending.of(at).get(side.link - list.len()) };
                if let Some(&(_, next)) = link {
                    step();
                    side.link += 1;
                    if other.seen.contains(&next) {
                        return None;
                    }
                    if side.seen.insert(next) {
                        side.order.push(next);
                    }
                    break;
                }
                side.node += 1;
                side.link = 0;
            }
        }
    }
}

/// A part whose mark for a joint changed ([`relink`]), with whether the joint links it now.
#[doc(hidden)]
pub type Flip = Option<(InstanceId, bool)>;

/// The order a joint first named its pair of parts in, among the joints of that pair ([`Joints::pairs`]): the earlier of its two
/// sides' namings (a side keeps its naming while its part stays: [`reindex`]). A client keeps the order its joints between two parts
/// were made in, a weld re-pointed away and back keeping its place (Studio 0.747, 2026-11-25: the first made of 1,001 welds between
/// a hub and a leaf, its Part1 set to nil and back, then disabled, costs what it cost before, 2.5 to 2.9 us).
#[doc(hidden)]
pub fn pair_order(entry: &Indexed) -> u64 {
    entry.named[0].min(entry.named[1])
}

/// The key of a pair of parts in [`Joints::pairs`].
#[doc(hidden)]
pub fn pair_key(parts: [InstanceId; 2]) -> [InstanceId; 2] {
    if parts[0] <= parts[1] { parts } else { [parts[1], parts[0]] }
}

/// The joints that link one pair of parts ([`Joints::pairs`]), by [`pair_order`]: one, or several in order.
#[doc(hidden)]
pub enum PairLinks {
    One(u64, InstanceId),
    Many(BTreeMap<u64, InstanceId>),
}

/// A joint's link between two parts that started or stopped (`flips` of both, alike): the parts, Part0's first, and whether it links
/// them now.
#[doc(hidden)]
pub fn clean_flip(flips: &[Flip; 2]) -> Option<(InstanceId, InstanceId, bool)> {
    match *flips {
        [Some((first, on)), Some((second, also))] if on == also && first != second => Some((first, second, on)),
        _ => None,
    }
}

/// A subtree that a Parent write moved into a world (or from one world into another), as a client takes it up there
/// ([`reparented`]): an instance at a time, in [`taken_up`]'s order, so an instance of it that the walk has not reached yet still
/// counts as where it was (Studio 0.748: a joint below a part that comes back joins the lists when the walk reaches it, after the
/// joints the part brings back, tools/parity/probes/unjoin_from_outsiders.luau section 6).
#[doc(hidden)]
pub struct Moving {
    /// Each instance of the subtree, with its place in the walk
    #[doc(hidden)]
    pub places: FxHashMap<InstanceId, usize>,
    /// The place of the instance being taken up
    #[doc(hidden)]
    pub at: usize,
    /// The subtree's home and WorldRoot before the move (those of an instance not reached yet, unless one inside the subtree
    /// holds it)
    #[doc(hidden)]
    pub old_home: Option<InstanceId>,
    #[doc(hidden)]
    pub old_world: Option<InstanceId>,
    #[doc(hidden)]
    pub returning_part: Option<InstanceId>,
}

impl Moving {
    /// Where `id`, at `now` (its home or its world, as the dom keeps them), counts as being: where it was while the walk has not
    /// reached it, unless a home inside the subtree holds it (which moved along with it).
    #[doc(hidden)]
    pub fn place(&self, id: InstanceId, now: Option<InstanceId>, before: Option<InstanceId>) -> Option<InstanceId> {
        let waiting = self.places.get(&id).is_some_and(|&place| place > self.at);
        if waiting && !now.is_some_and(|home| self.places.contains_key(&home)) { before } else { now }
    }
}

#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct SiblingOrder {
    #[doc(hidden)]
    pub priority: i64,
    #[doc(hidden)]
    pub released: u64,
}

thread_local! {
    #[doc(hidden)]
    pub static KEEPING: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    #[doc(hidden)]
    pub static STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// One step: a part a walk takes up or a link it follows, a node an assembly's tree or settling goes through, an instance a
/// listed folder's walk reads, a place a part's list of joints fills or gives up (and the joint that moves into a freed place),
/// a part whose own mass an assembly's mass or centre is worked out from (kept masses added up again are not), or a player's body
/// that a write or an update of ownership goes through (world/ownership.rs). Tests count
/// them on their thread ([`steps`]) to check that a change in a large assembly, and a mass read after it, goes through none of
/// it and that a joint leaves a long list for what it leaves a short one, which host time can only suggest (a loaded host's
/// caches stretch a large assembly's rounds far more than a small one's); elsewhere a step is nothing.
#[inline(always)]
#[doc(hidden)]
pub fn step() {
    if crate::testing::on() {
        STEPS.with(|steps| steps.set(steps.get() + 1));
    }
}

/// Whether the walks keep the components they find ([`keep`]); tests turn it off on their thread, so every walk is made afresh, to
/// check that what is kept answers as a fresh walk does.
#[inline]
#[doc(hidden)]
pub fn keeping() -> bool {
    !crate::testing::on() || KEEPING.with(std::cell::Cell::get)
}

/// What the mass reads take from a part (world/gravity.rs part_point): where it is, its mass, and whether it is Massless (it then
/// weighs nothing in its assembly unless it is the root).
pub type Point = (glam::Vec3, f32, bool);

/// A part's mass as its assembly counts it: none for a Massless part but the root (`root`: whether it is).
#[doc(hidden)]
pub fn counted((_, mass, massless): Point, root: bool) -> f32 {
    if massless && !root { 0.0 } else { mass }
}

/// A turn about Z by `angle`, its sine and cosine worked out in double and stored as floats (a client's: sin 0.1 reads 0.099833414).
#[doc(hidden)]
pub fn turn_z(angle: f32) -> Affine3A {
    let (sin, cos) = f64::from(angle).sin_cos();
    let (sin, cos) = (sin as f32, cos as f32);
    Affine3A::from_mat3(glam::Mat3::from_cols(glam::Vec3::new(cos, sin, 0.0), glam::Vec3::new(-sin, cos, 0.0), glam::Vec3::Z))
}

/// A Motor6D's stored Transform as its joint turns by it: the rotation taken through the engine's quaternion and back
/// (project/received.rs through_quaternion), the position as stored. Studio 0.751, a play test's client and server alike
/// (tools/parity/probes/part_rules.luau, part_tree_kinds.luau): a Transform of CFrame.Angles(0.3, 0, 0) turns Part1 by cosine
/// 0.955336452 where the CFrame holds 0.955336511, and after a C0 turned by 0.2 a turn of 0.5 reads cos 0.87758255, not the matrix
/// product's 0.87758261.
#[doc(hidden)]
pub fn pose_through_quaternion(transform: Affine3A) -> Affine3A {
    if transform.matrix3 == glam::Mat3A::IDENTITY {
        return transform;
    }
    let m = transform.matrix3;
    let rows = [[m.x_axis.x, m.y_axis.x, m.z_axis.x], [m.x_axis.y, m.y_axis.y, m.z_axis.y], [m.x_axis.z, m.y_axis.z, m.z_axis.z]];
    let r = crate::project::received::through_quaternion(rows);
    let column = |c: usize| glam::Vec3A::new(r[0][c], r[1][c], r[2][c]);
    Affine3A { matrix3: glam::Mat3A::from_cols(column(0), column(1), column(2)), translation: transform.translation }
}
