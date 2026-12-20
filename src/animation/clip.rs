//! An animation clip as an AnimationTrack plays it: each joint's keys, the named keyframes and the
//! markers. Read from a model file (a downloaded animation asset, rbx-dom) or from the engine's own
//! instances (KeyframeSequenceProvider:RegisterKeyframeSequence), through [`Tree`]: a
//! KeyframeSequence here, a CurveAnimation in [`super::curve_clip`].
//!
//! A Pose names the joint it moves by its own name and its parent Pose's: a Motor6D whose Part0 and
//! Part1 have those names, else a Bone of the Pose's name whose parent has the parent Pose's name
//! (a bone under a renamed part is not posed). A Pose of weight 0 only holds the
//! hierarchy together (the Animation Editor writes them for parents without a key of their own).
//! Between two keys of a joint the value moves by the earlier key's easing; after the last key it
//! holds, and before the first a sequence that is not packed leaves the joint at rest ([`sample`]).
//! The easing (legacy Cubic, Elastic and Bounce run In and Out the other way round from
//! TweenService's; CubicV2 fixed it for Cubic) is [`ease`], every style and direction as a Studio 0.751 play test has it (studio_anim_easings).

use std::sync::atomic::{AtomicU64, Ordering};

use glam::{Affine3A, Quat, Vec3A};

use super::turns;

static NEXT_CLIP_ID: AtomicU64 = AtomicU64::new(1);

pub(super) fn next_clip_id() -> u64 {
    NEXT_CLIP_ID.fetch_add(1, Ordering::Relaxed)
}

/// Enum.AnimationPriority values (Core is the lowest priority despite its value).
pub const PRIORITY_ACTION: u32 = 2;
/// Enum.AnimationPriority.Core
pub const PRIORITY_CORE: u32 = 1000;

/// A priority's rank, lowest first: Core, Idle, Movement, Action, Action2, Action3, Action4.
pub fn priority_rank(value: u32) -> u32 {
    match value {
        1000 => 0,
        value => value + 1,
    }
}

// Enum.PoseEasingStyle
const LINEAR: u32 = 0;
const CONSTANT: u32 = 1;
const ELASTIC: u32 = 2;
const CUBIC: u32 = 3;
const BOUNCE: u32 = 4;
const CUBIC_V2: u32 = 5;
/// Not a PoseEasingStyle: a key sampled from a CurveAnimation's curves ([`super::curve_clip`]), one of 30 a second
/// from 0 s, found by its index ([`sampled`]).
pub const SAMPLED: u32 = u32::MAX;
/// A sample of a clip too long for 30 a second: found by its time, the translation moving in a line to the next
/// and the rotation as the normalized mix of the two quaternions.
pub const SAMPLED_COARSE: u32 = u32::MAX - 1;
/// A key of a packed KeyframeSequence ([`pack`]): it goes to the next in a line.
pub const PACKED: u32 = u32::MAX - 2;
// Enum.PoseEasingDirection
const IN: u32 = 0;
const OUT: u32 = 1;

#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub time: f32,
    pub translation: Vec3A,
    /// A packed or sampled key's rotation. A key kept as posed has its axis times its angle in x, y and z instead
    /// ([`turns::vector`]), w 0: that is what Studio mixes there (studio_anim_sequence_keys, studio_anim_weights).
    pub rotation: Quat,
    pub style: u32,
    pub direction: u32,
}

/// One joint's keys, sorted by time.
#[derive(Clone, Debug)]
pub struct JointTrack {
    /// The parent Pose's name ("" for a top-level Pose)
    pub parent: String,
    pub name: String,
    pub keys: Vec<Key>,
    /// Whether the track turns the joint. A CurveAnimation's joint without a Rotation curve does
    /// not: it leaves the joint's rotation to the other tracks (its translation counts all the same).
    pub rotation: bool,
}

/// A number a clip drives that is no joint's: a FaceControls property, by its name.
#[derive(Clone, Debug)]
pub struct ValueTrack {
    pub name: String,
    pub keys: Vec<ValueKey>,
}

#[derive(Clone, Copy, Debug)]
pub struct ValueKey {
    pub time: f32,
    /// A NumberPose's Value as it is (a double), a FloatCurve's sample
    pub value: f64,
    pub style: u32,
    pub direction: u32,
}

/// A KeyframeMarker: its Keyframe's time, its name and Value.
#[derive(Clone, Debug)]
pub struct Marker {
    pub time: f32,
    pub name: String,
    /// The Value's bytes (Studio keeps any, a zero byte too)
    pub value: Vec<u8>,
    /// Which MarkerCurve of a CurveAnimation it is in, in the order the clip holds them (0 for a KeyframeMarker): a
    /// step fires one curve's markers before the next curve's
    pub curve: u32,
}

/// How many of a KeyframeSequence's markers are its first Keyframe's, at the head of [`Clip::markers`], and its last one's, at the
/// tail, and whether the two are named ([`Clip::keyframes`]). Of Keyframes at one time the first and the last are by their order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ends {
    pub first_markers: usize,
    pub first_named: bool,
    pub last_markers: usize,
    pub last_named: bool,
}

#[derive(Clone, Debug)]
pub struct Clip {
    /// Unique id of this decoded clip (for rig bindings and pose/sample caches)
    pub id: u64,
    /// Every joint track shares identical key count and times (so [`ClipBracket`] computes the bracket once per clip)
    pub uniform_times: bool,
    /// The last keyframe's time
    pub length: f32,
    /// KeyframeSequence.Loop
    pub looped: bool,
    /// KeyframeSequence.Priority (an Enum.AnimationPriority value)
    pub priority: u32,
    pub joints: Vec<JointTrack>,
    /// Keyframes not named "Keyframe" (KeyframeReached), by time
    pub keyframes: Vec<(f32, String)>,
    /// Every keyframe by name and time (GetTimeOfKeyframe)
    pub names: Vec<(f32, String)>,
    pub markers: Vec<Marker>,
    /// Read from a CurveAnimation: a joint is found by its own name alone, and the track knows no
    /// keyframe names (GetTimeOfKeyframe refuses)
    pub curve: bool,
    /// A KeyframeSequence that plays from its packed form ([`evenly_keyed`], [`pack`])
    pub even: bool,
    /// The first Keyframe's time in a KeyframeSequence that isn't packed ([`Clip::drives`])
    pub starts: f32,
    /// What the first and the last Keyframe of a KeyframeSequence fire ([`super::advance`])
    pub ends: Ends,
    /// The FaceControls properties it drives: a CurveAnimation's FloatCurves in a Folder named FaceControls, wherever
    /// that is in the clip, each named after its property; a KeyframeSequence's NumberPoses in such a Folder in a
    /// Pose (measured, Studio 0.747: the rig's FaceControls instance, the one of that name, takes them)
    pub face: Vec<ValueTrack>,
}

impl Default for Clip {
    fn default() -> Self {
        Clip {
            id: next_clip_id(),
            uniform_times: false,
            length: 0.0,
            looped: false,
            priority: 0,
            joints: Vec::new(),
            keyframes: Vec::new(),
            names: Vec::new(),
            markers: Vec::new(),
            curve: false,
            even: false,
            starts: 0.0,
            ends: Ends::default(),
            face: Vec::new(),
        }
    }
}

/// What a clip is read from: a model file's instances or the engine's.
pub trait Tree {
    type Node: Copy;
    fn class(&self, node: Self::Node) -> &str;
    fn name(&self, node: Self::Node) -> String;
    fn children(&self, node: Self::Node) -> Vec<Self::Node>;
    fn number(&self, node: Self::Node, property: &str) -> Option<f64>;
    fn boolean(&self, node: Self::Node, property: &str) -> Option<bool>;
    fn cframe(&self, node: Self::Node, property: &str) -> Option<Affine3A>;
    /// An enum property's value
    fn enumeration(&self, node: Self::Node, property: &str) -> Option<u32>;
    fn string(&self, node: Self::Node, property: &str) -> Option<String>;
    /// A string property's bytes as they are
    fn text(&self, node: Self::Node, property: &str) -> Option<Vec<u8>> {
        self.string(node, property).map(String::into_bytes)
    }
    /// A binary string property's bytes (a curve's `ValuesAndTimes`)
    fn bytes(&self, _node: Self::Node, _property: &str) -> Option<Vec<u8>> {
        None
    }
}

/// The first animation clip at or below `root`, a KeyframeSequence or a CurveAnimation (true).
pub fn clip_node<T: Tree>(tree: &T, root: T::Node) -> Result<(T::Node, bool), String> {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match tree.class(node) {
            "KeyframeSequence" => return Ok((node, false)),
            "CurveAnimation" => return Ok((node, true)),
            _ => stack.extend(tree.children(node).into_iter().rev()),
        }
    }
    Err("the asset holds no KeyframeSequence or CurveAnimation".into())
}

/// The first animation clip at or below `root` when it is a KeyframeSequence; an error names what
/// was found instead.
pub fn sequence_node<T: Tree>(tree: &T, root: T::Node) -> Result<T::Node, String> {
    match clip_node(tree, root)? {
        (node, false) => Ok(node),
        (node, true) => Err(format!("{:?} is a CurveAnimation, not a KeyframeSequence", tree.name(node))),
    }
}

impl Clip {
    /// The clip of the first KeyframeSequence or CurveAnimation at or below `root` ([`clip_node`]).
    pub fn find<T: Tree>(tree: &T, root: T::Node) -> Result<Clip, String> {
        clip_node(tree, root).map(|(node, curve)| Self::of(tree, node, curve))
    }

    /// The clip of `node`, a CurveAnimation (`curve`) or a KeyframeSequence.
    pub fn of<T: Tree>(tree: &T, node: T::Node, curve: bool) -> Clip {
        if curve { super::curve_clip::clip(tree, node) } else { Self::from_sequence(tree, node) }
    }

    pub fn from_sequence<T: Tree>(tree: &T, sequence: T::Node) -> Clip {
        let mut clip = Clip {
            looped: tree.boolean(sequence, "Loop").unwrap_or(true),
            priority: tree.enumeration(sequence, "Priority").unwrap_or(PRIORITY_ACTION),
            ..Clip::default()
        };
        let mut joints: Vec<JointTrack> = Vec::new();
        // beside each joint: its keys' vectors, and the Keyframe its last key came from
        let mut vectors: Vec<(Vec<glam::Vec3>, usize)> = Vec::new();

        // The keyframe (by its place in the sequence) each named keyframe and marker is of: packing moves them with it
        let (mut named_of, mut marker_of) = (Vec::new(), Vec::new());
        // Whether every NumberPose eases Linear, whatever its Weight and the name of the Folder it is in: one that does not keeps the
        // sequence from being packed (studio_anim_sequence_edges: beside, number)
        let mut numbers_linear = true;
        for keyframe in tree.children(sequence) {
            if tree.class(keyframe) != "Keyframe" {
                continue;
            }
            let ordinal = clip.names.len();
            let time = tree.number(keyframe, "Time").unwrap_or(0.0) as f32;
            clip.length = clip.length.max(time);
            let name = tree.name(keyframe);
            if name != "Keyframe" {
                clip.keyframes.push((time, name.clone()));
                named_of.push(ordinal);
            }
            clip.names.push((time, name));
            let mut stack: Vec<(T::Node, String)> = Vec::new();
            for child in tree.children(keyframe) {
                match tree.class(child) {
                    "Pose" => stack.push((child, String::new())),
                    "KeyframeMarker" => {
                        clip.markers.push(Marker { time, name: tree.name(child), value: tree.text(child, "Value").unwrap_or_default(), curve: 0 });
                        marker_of.push(ordinal);
                    }
                    _ => {}
                }
            }
            // (a NumberPose of Weight 0 drives nothing, as a Pose of Weight 0 moves nothing: a Studio 0.751 play test,
            // tools/parity/probes/studio_anim_number_poses.luau)
            let number_poses = |clip: &mut Clip, numbers_linear: &mut bool, folder: T::Node| {
                for number in tree.children(folder) {
                    if tree.class(number) != "NumberPose" {
                        continue;
                    }
                    let style = tree.enumeration(number, "EasingStyle").unwrap_or(LINEAR);
                    *numbers_linear &= style == LINEAR;
                    if tree.number(number, "Weight").unwrap_or(1.0) <= 0.0 {
                        continue;
                    }
                    let key = ValueKey {
                        time,
                        // held to 0..1 on the key, before the mix (studio_anim_number_poses: value 2, 3 and 4)
                        value: tree.number(number, "Value").unwrap_or(0.0).clamp(0.0, 1.0),
                        style,
                        direction: tree.enumeration(number, "EasingDirection").unwrap_or(IN),
                    };
                    let name = tree.name(number);
                    match clip.face.iter_mut().find(|track| track.name == name) {
                        Some(track) => track.keys.push(key),
                        None => clip.face.push(ValueTrack { name, keys: vec![key] }),
                    }
                }
            };
            for child in tree.children(keyframe) {
                if tree.class(child) == "Folder" && tree.name(child) == "FaceControls" {
                    number_poses(&mut clip, &mut numbers_linear, child);
                }
            }
            while let Some((pose, parent)) = stack.pop() {
                let name = tree.name(pose);
                for child in tree.children(pose) {
                    match tree.class(child) {
                        "Pose" => stack.push((child, name.clone())),
                        "Folder" if tree.name(child) == "FaceControls" => number_poses(&mut clip, &mut numbers_linear, child),
                        "Folder" => {
                            let eased = |&number: &T::Node| tree.class(number) == "NumberPose" && tree.enumeration(number, "EasingStyle").unwrap_or(LINEAR) != LINEAR;
                            numbers_linear &= !tree.children(child).iter().any(eased);
                        }
                        _ => {}
                    }
                }
                if tree.number(pose, "Weight").unwrap_or(1.0) <= 0.0 {
                    continue;
                }
                let cframe = tree.cframe(pose, "CFrame").unwrap_or(Affine3A::IDENTITY);
                let vector = turns::vector(&cframe.matrix3);
                let key = Key {
                    time,
                    translation: cframe.translation,
                    rotation: turns::from_matrix(&cframe.matrix3),
                    style: tree.enumeration(pose, "EasingStyle").unwrap_or(LINEAR),
                    direction: tree.enumeration(pose, "EasingDirection").unwrap_or(IN),
                };
                match joints.iter().position(|joint| joint.name == name && joint.parent == parent) {
                    // Of two Poses of one name under one parent in a Keyframe the last counts (studio_anim_joint_names: twice), which
                    // this walk, from the last child to the first, meets first.
                    Some(index) if vectors[index].1 == ordinal => {}
                    Some(index) => {
                        joints[index].keys.push(key);
                        vectors[index].0.push(vector);
                        vectors[index].1 = ordinal;
                    }
                    None => {
                        joints.push(JointTrack { parent, name, keys: vec![key], rotation: true });
                        vectors.push((vec![vector], ordinal));
                    }
                }
            }
        }
        clip.even = evenly_keyed(&clip.names, &joints, &clip.face, numbers_linear);
        clip.joints = joints;
        clip.starts = starts(&clip.names);
        clip.ends = ends(&clip.names, &named_of, &marker_of);
        // (packed before the sort: a packed joint has a key in every keyframe, in the sequence's order)
        if clip.even {
            pack(&mut clip, &named_of, &marker_of);
        } else {
            for (joint, (vectors, _)) in clip.joints.iter_mut().zip(&vectors) {
                for (key, vector) in joint.keys.iter_mut().zip(vectors) {
                    key.rotation = Quat::from_xyzw(vector.x, vector.y, vector.z, 0.0);
                }
            }
        }
        for joint in &mut clip.joints {
            crate::sort::by(&mut joint.keys, |a, b| a.time.total_cmp(&b.time));
        }
        for track in &mut clip.face {
            crate::sort::by(&mut track.keys, |a, b| a.time.total_cmp(&b.time));
        }
        crate::sort::by(&mut clip.keyframes, |a, b| a.0.total_cmp(&b.0));
        crate::sort::by(&mut clip.markers, |a, b| a.time.total_cmp(&b.time));
        clip.uniform_times = clip.even
            && clip.joints.first().is_some_and(|first| {
                !first.keys.is_empty()
                    && first.keys.iter().all(|key| key.style == PACKED)
                    && clip.joints[1..].iter().all(|joint| {
                        joint.keys.len() == first.keys.len()
                            && joint.keys.iter().zip(&first.keys).all(|(a, b)| a.time.to_bits() == b.time.to_bits() && a.style == PACKED)
                    })
            });
        clip
    }

    /// Precomputed keyframe bracket for `self` at `time` when all joints share identical key times.
    #[inline]
    pub fn bracket(&self, time: f32) -> ClipBracket {
        if !self.uniform_times {
            return ClipBracket::General;
        }
        let Some(first) = self.joints.first() else { return ClipBracket::General };
        let keys = &first.keys;
        if keys.is_empty() {
            return ClipBracket::General;
        }
        if keys[0].style == SAMPLED {
            let place = time * super::curve_clip::SAMPLE_RATE;
            let whole = place.floor();
            let last = keys.len() - 1;
            if !(whole >= 0.0) {
                return ClipBracket::Sampled { a: 0, b: 0, mix: 0.0, hold_first: true };
            }
            let mut mix = place - whole;
            if mix < 1e-5 {
                mix = 0.0;
            }
            let index = (whole as usize).min(last);
            return ClipBracket::Sampled { a: index, b: (index + 1).min(last), mix, hold_first: false };
        }
        if !self.even {
            return ClipBracket::General;
        }
        if time.is_nan() {
            return ClipBracket::EvenHold { idx: keys.len() - 1 };
        }
        let next = keys.partition_point(|key| key.time <= time);
        if next == 0 {
            return ClipBracket::EvenHold { idx: 0 };
        }
        if next == keys.len() {
            return ClipBracket::EvenHold { idx: keys.len() - 1 };
        }
        let (a, b) = (&keys[next - 1], &keys[next]);
        let span = b.time - a.time;
        if span <= 0.0 {
            return ClipBracket::EvenHold { idx: next };
        }
        let alpha = ((time - a.time) / span).clamp(0.0, 1.0);
        ClipBracket::EvenMix { a: next - 1, b: next, alpha }
    }

    /// Whether this clip moves `joint` at `time`. In a sequence that isn't packed a joint with one key at the first Keyframe's time holds
    /// it before that. A joint that gets its first key later isn't moved until then, so a track of lower priority shows
    /// (studio_anim_sequence_edges: first). Neither is one that two Keyframes at that first time pose: recorded for two Keyframes at 0.5 s
    /// and none after them (keys, two-later eased). That it also holds with later keys, or over a lower track, is r-engine's own extension.
    pub fn drives(&self, joint: &JointTrack, time: f32) -> bool {
        if self.even || self.curve {
            return true;
        }
        let Some(first) = joint.keys.first() else { return true };
        let before = time < first.time;
        !before || first.time <= self.starts && joint.keys.get(1).is_none_or(|second| second.time > first.time)
    }

    /// The earliest keyframe named `name` (one whose time is no number is never found: [`pack`]).
    pub fn time_of(&self, name: &str) -> Option<f32> {
        self.names.iter().filter(|(t, n)| n == name && !t.is_nan()).map(|(t, _)| *t).reduce(f32::min)
    }
}

/// Whether Studio plays a KeyframeSequence from a packed form ([`pack`]) and not from its keys as they are: when its keyframes are
/// evenly spaced, every posed joint has a Pose with a Weight in every keyframe, and each of those Poses eases Linear. A Studio 0.751
/// play test, client and server (studio_anim_sequence_keys: even keys at several spacings, keys at uneven times, one key left out,
/// joints keyed only in every third keyframe, eased Poses among them; NumberPoses beside evenly keyed Poses change nothing).
///
/// studio_anim_sequence_edges, a Studio 0.751 play test's client and server, shows the rest:
/// - Each gap after the first is less than a tenth of the first gap away from it. 224 clips step one odd gap at the start, in the middle
///   or at the end, gaps that take turns and gaps that grow, from 0.5 to 50 %: the mean gap, the gap before and seconds don't count.
/// - One keyframe is packed, and two at one time, which have one gap; three at one time aren't (keys).
/// - A NumberPose counts as a Pose does: one missing from a keyframe or of Weight 0 in it keeps the sequence unpacked, and so does one
///   that eases otherwise, whatever its Weight, its name or its Folder's name (beside).
fn evenly_keyed(keyframes: &[(f32, String)], joints: &[JointTrack], face: &[ValueTrack], numbers_linear: bool) -> bool {
    let mut times: Vec<f32> = keyframes.iter().map(|(time, _)| *time).collect();
    crate::sort::by(&mut times, f32::total_cmp);
    let first = times.get(1).map_or(0.0, |second| second - times[0]);
    times.windows(2).skip(1).all(|pair| (pair[1] - pair[0] - first).abs() < first * 0.1)
        && joints.iter().all(|joint| joint.keys.len() == times.len() && joint.keys.iter().all(|key| key.style == LINEAR))
        && numbers_linear
        && face.iter().all(|track| track.keys.len() == times.len())
}

fn starts(names: &[(f32, String)]) -> f32 {
    names.iter().map(|(time, _)| *time).reduce(f32::min).unwrap_or(0.0)
}

fn ends(names: &[(f32, String)], named_of: &[usize], marker_of: &[usize]) -> Ends {
    let mut order: Vec<usize> = (0..names.len()).collect();
    crate::sort::by(&mut order, |&a, &b| names[a].0.total_cmp(&names[b].0));
    let (Some(first), Some(last)) = (order.first(), order.last()) else { return Ends::default() };
    let markers = |keyframe: &usize| marker_of.iter().filter(|&of| of == keyframe).count();
    Ends { first_markers: markers(first), first_named: named_of.contains(first), last_markers: markers(last), last_named: named_of.contains(last) }
}

/// How many steps a packed translation has each side of 0, and a packed quaternion component.
const PACKED_TRANSLATION: f32 = 32767.0;

/// Makes `clip` the packed form Studio plays an evenly keyed KeyframeSequence from:
/// - keyframe `i` of `n` moves to `i * Length / (n - 1)` s, its name and markers with it;
/// - a joint's translations are rounded down to steps of `M / 32767`, `M` the largest size of any of its translations'
///   components in the clip;
/// - a rotation keeps its three smaller quaternion components, each cut towards 0 to steps of `sqrt(2) / 32766`, and
///   takes the largest from them.
///
/// Between two keys such a clip mixes the quaternions and normalizes ([`sample`]). The steps and the mix are a Studio 0.751 play
/// test's, client and server (studio_anim_sequence_keys, studio_anim_rotations and studio_anim_limits).
///
/// What follows is a Studio 0.751 play test's too (studio_anim_sequence_edges: ladder for where slightly uneven keyframes move to, keys
/// for the rest). Two keyframes at one time take their places in the
/// sequence's order (two at 0.5 s play at 0 and 0.5 s). Keys before 0 s move too (-0.5, 0, 0.5 and 1 s play at 0, 1/3, 2/3 and 1 s, the
/// Length being the last key's time), so a sequence whose keys all lie at or before 0 s has Length 0 and every keyframe
/// at 0 s: it plays the first keyframe's pose, and its first step fires that keyframe's markers and name once, nothing
/// of the others ([`super::advance`]). The one keyframe of a sequence of one is at `0 * Length / 0` s, no number:
/// GetTimeOfKeyframe finds no keyframe of its name, while its pose holds everywhere and its name and markers fire where
/// they did. `named_of` and `marker_of` say which keyframe, by its place in the sequence, each of `clip.keyframes` and
/// `clip.markers` is of; every joint and FaceControls value has one key in each keyframe, in that order.
fn pack(clip: &mut Clip, named_of: &[usize], marker_of: &[usize]) {
    let count = clip.names.len();
    let mut order: Vec<usize> = (0..count).collect();
    crate::sort::by(&mut order, |&a, &b| clip.names[a].0.total_cmp(&clip.names[b].0));
    let mut place = vec![0f32; count];
    for (index, &ordinal) in order.iter().enumerate() {
        place[ordinal] = index as f32;
    }
    if count > 1 {
        let step = clip.length / (count - 1) as f32;
        let at = |ordinal: usize| place[ordinal] * step;
        // a pose's time is worked out in the other order (studio_anim_sequence_keys: plain, step and long, between keys)
        let length = clip.length;
        let keyed = |ordinal: usize| place[ordinal] * length / (count - 1) as f32;
        for joint in &mut clip.joints {
            joint.keys.iter_mut().enumerate().for_each(|(ordinal, key)| key.time = keyed(ordinal));
        }
        for track in &mut clip.face {
            track.keys.iter_mut().enumerate().for_each(|(ordinal, key)| key.time = keyed(ordinal));
        }
        clip.names.iter_mut().enumerate().for_each(|(ordinal, entry)| entry.0 = at(ordinal));
        clip.keyframes.iter_mut().zip(named_of).for_each(|(entry, &ordinal)| entry.0 = at(ordinal));
        clip.markers.iter_mut().zip(marker_of).for_each(|(marker, &ordinal)| marker.time = at(ordinal));
    } else if let Some(only) = clip.names.first_mut() {
        only.0 = f32::NAN;
    }
    for joint in &mut clip.joints {
        let most = joint.keys.iter().fold(0f32, |most, key| most.max(key.translation.abs().max_element()));
        for key in &mut joint.keys {
            key.style = PACKED;
            if most > 0.0 {
                // (5000 studs come back as 5000.00049: the step count times M, then over 32767, in float32)
                key.translation = (key.translation / most * PACKED_TRANSLATION).floor() * most / PACKED_TRANSLATION;
            }
            key.rotation = turns::packed(key.rotation);
        }
    }
    if count > 1 && clip.length <= 0.0 {
        // (every keyframe at 0 s: the first one's alone)
        let first = order[0];
        for joint in &mut clip.joints {
            let kept = joint.keys[first];
            joint.keys = vec![kept];
        }
        for track in &mut clip.face {
            let kept = track.keys[first];
            track.keys = vec![kept];
        }
        let mut named = named_of.iter();
        clip.keyframes.retain(|_| named.next() == Some(&first));
        let mut marked = marker_of.iter();
        clip.markers.retain(|_| marked.next() == Some(&first));
    }
}

/// A sampled rotation as Animator:StepAnimations gives it to the joint (measured only in Studio 0.747's edit session, 2026-11, and
/// not recorded again since): turned into an
/// axis and an angle and back, the angle by [`turns::rough_arc_cosine`] and the axis by dividing through `sqrt(1 - w^2)`. So a
/// constant 0.6 rad about X plays as 0.60000138 rad and 2.85 rad as 2.850123 rad, for an EulerRotationCurve and a
/// RotationCurve alike, and a Pose of 1 rad in a KeyframeSequence as 1.0000431 rad; the curves' own members do not
/// show it. 120 measured
/// rotations about several axes agree with this within 4e-7 per matrix entry (the last one or two digits follow
/// Studio's own float32 sine and cosine, which this does not copy). A running game's frame step does not (a 0.747 playing
/// client and server: 0.6 rad of a curve reads 0.599999964, a Pose of 1 rad 1, packed or not, and studio_anim_rotations agrees in Studio 0.751). An
/// AnimationConstraint's turn takes the same arccosine there ([`turns::constraint`]).
pub fn through_angle(rotation: Quat) -> Quat {
    let q = if rotation.w < 0.0 { -rotation } else { rotation };
    let w = q.w.min(1.0);
    let sine = (1.0 - w * w).sqrt();
    if !(sine > 0.0) {
        return q;
    }
    let half = turns::rough_arc_cosine(w);
    let (turned, cosine) = (half.sin(), half.cos());
    Quat::from_xyzw(q.x / sine * turned, q.y / sine * turned, q.z / sine * turned, cosine)
}

/// A CurveAnimation's joint at `time` seconds from its 30 samples a second, as a Studio 0.751 play test's
/// client and server play one (studio_anim_curve_clips, studio_anim_limits): sample `k` is the curves' value at
/// float32(k * float32(1/30)) s, held at the clip's Length; the place between two is float32(time * 30), whose
/// whole part is the earlier sample and whose fraction `s`, taken as 0 below 1e-5, mixes the two as
/// `a * (1 - s) + b * s`. Rotations mix in a straight line as quaternions
/// ([`turns::straight`]), then go through [`through_angle`] when `turn` (Animator:StepAnimations).
fn sampled(keys: &[Key], time: f32, turn: bool) -> (Quat, Vec3A) {
    let place = time * super::curve_clip::SAMPLE_RATE;
    let whole = place.floor();
    let last = keys.len() - 1;
    let turned = |rotation: Quat| if turn { through_angle(rotation) } else { rotation };
    if !(whole >= 0.0) {
        return (turned(keys[0].rotation), keys[0].translation);
    }
    let mut mix = place - whole;
    if mix < 1e-5 {
        mix = 0.0;
    }
    let index = (whole as usize).min(last);
    let (a, b) = (&keys[index], &keys[(index + 1).min(last)]);
    let translation = a.translation * (1.0 - mix) + b.translation * mix;
    (turned(turns::straight(a.rotation, b.rotation, mix)), translation)
}

/// A [`ValueTrack`]'s value at `time` seconds, found as a joint's translation is ([`sample`], [`sampled`]). A sequence that is
/// not packed mixes its NumberPoses' values in double and rounds the result (measured, a 0.747 playing client: 0.2 to 0.8 at a
/// quarter reads 0.349999994, where float32 gives 0.350000024; a Constant one's later 0.2 reads 0.200000003, not 0.199999988);
/// a packed one and a curve's samples mix in float32.
pub fn sample_value(keys: &[ValueKey], time: f32, even: bool) -> f32 {
    let last = keys.len() - 1;
    if keys[0].style == SAMPLED {
        let place = time * super::curve_clip::SAMPLE_RATE;
        let whole = place.floor();
        if !(whole >= 0.0) {
            return keys[0].value as f32;
        }
        let mut mix = place - whole;
        if mix < 1e-5 {
            mix = 0.0;
        }
        let index = (whole as usize).min(last);
        return keys[index].value as f32 * (1.0 - mix) + keys[(index + 1).min(last)].value as f32 * mix;
    }
    let next = keys.partition_point(|key| key.time <= time);
    if next == 0 {
        return keys[0].value as f32;
    }
    if next == keys.len() || time.is_nan() {
        return keys[last].value as f32;
    }
    let (a, b) = (&keys[next - 1], &keys[next]);
    let span = b.time - a.time;
    if span <= 0.0 {
        return b.value as f32;
    }
    if even || a.style == SAMPLED_COARSE {
        let (from, to) = (a.value as f32, b.value as f32);
        return from + (to - from) * ((time - a.time) / span).clamp(0.0, 1.0);
    }
    // in double precision, with both shares in single (studio_anim_number_poses: value)
    let kept = kept(a.style, a.direction, left(a.time, b.time, time));
    (a.value * kept as f64 + b.value * (1.0 - kept) as f64) as f32
}

/// Precomputed keyframe bracket for a clip at one time ([`Clip::bracket`]).
#[derive(Clone, Copy)]
pub enum ClipBracket {
    Sampled { a: usize, b: usize, mix: f32, hold_first: bool },
    EvenHold { idx: usize },
    EvenMix { a: usize, b: usize, alpha: f32 },
    General,
}

/// [`sample`] using a [`ClipBracket`] computed once for the clip (bit-identical to [`sample`]).
#[inline]
pub fn sample_bracketed(keys: &[Key], time: f32, even: bool, bracket: ClipBracket, turn: bool) -> (Quat, Vec3A) {
    let turned = |rotation: Quat| if turn { through_angle(rotation) } else { rotation };
    match bracket {
        ClipBracket::Sampled { a, b, mix, hold_first } => {
            if hold_first {
                return (turned(keys[0].rotation), keys[0].translation);
            }
            let (a, b) = (&keys[a], &keys[b]);
            let translation = a.translation * (1.0 - mix) + b.translation * mix;
            (turned(turns::straight(a.rotation, b.rotation, mix)), translation)
        }
        ClipBracket::EvenHold { idx } => (turned(turns::unit(keys[idx].rotation)), keys[idx].translation),
        ClipBracket::EvenMix { a, b, alpha } => {
            let (a, b) = (&keys[a], &keys[b]);
            (turned(turns::straight(a.rotation, b.rotation, alpha)), turns::place(a.translation, b.translation, alpha))
        }
        ClipBracket::General => sample(keys, time, even, turn),
    }
}

/// A joint's offset (rotation, translation) at `time` seconds; `even` is the clip's ([`Clip::even`]), `turn` whether
/// rotations go through [`through_angle`] (Animator:StepAnimations; a running game's frame step does not). A time that
/// is no number gives a KeyframeSequence's last key (measured).
pub fn sample(keys: &[Key], time: f32, even: bool, turn: bool) -> (Quat, Vec3A) {
    if keys[0].style == SAMPLED {
        return sampled(keys, time, turn);
    }
    let coarse = keys[0].style == SAMPLED_COARSE;
    let turned = |rotation: Quat| if coarse || !turn { rotation } else { through_angle(rotation) };
    let held = |key: &Key| match key.style {
        SAMPLED_COARSE => key.rotation,
        PACKED => turns::unit(key.rotation),
        _ => turns::from_vector(key.rotation.xyz()),
    };
    if time.is_nan() {
        let last = &keys[keys.len() - 1];
        return (turned(held(last)), last.translation);
    }
    let next = keys.partition_point(|key| key.time <= time);
    if next == 0 {
        // (held before the first key, packed or not; a joint that starts later than its clip isn't asked for: [`Clip::drives`])
        return (turned(held(&keys[0])), keys[0].translation);
    }
    if next == keys.len() {
        let last = &keys[keys.len() - 1];
        return (turned(held(last)), last.translation);
    }
    let (a, b) = (&keys[next - 1], &keys[next]);
    let span = b.time - a.time;
    if span <= 0.0 {
        return (turned(held(b)), b.translation);
    }
    if a.style == SAMPLED_COARSE {
        let alpha = ((time - a.time) / span).clamp(0.0, 1.0);
        let towards = if a.rotation.dot(b.rotation) < 0.0 { -b.rotation } else { b.rotation };
        return ((a.rotation * (1.0 - alpha) + towards * alpha).normalize(), a.translation.lerp(b.translation, alpha));
    }
    // The place is mixed in float32 ([`turns::place`]). In a clip that is not evenly keyed the earlier key's share is eased and the
    // turn is the mix of the two keys' axis times angle, the nearest way round ([`turns::mixed`]); a packed clip mixes the two
    // quaternions and normalizes ([`turns::straight`]). A Studio 0.751 play test, client and server: studio_anim_sequence_keys,
    // studio_anim_rotations, studio_anim_easings and studio_anim_limits. Then through [`through_angle`] as a curve's when `turn`.
    if even {
        let alpha = ((time - a.time) / span).clamp(0.0, 1.0);
        return (turned(turns::straight(a.rotation, b.rotation, alpha)), turns::place(a.translation, b.translation, alpha));
    }
    let kept = kept(a.style, a.direction, left(a.time, b.time, time));
    (turned(turns::mixed(a.rotation.xyz(), b.rotation.xyz(), kept)), turns::place(a.translation, b.translation, 1.0 - kept))
}

/// The part of the way from `from` to `to` still left at `time` (studio_anim_sequence_keys and studio_anim_easings, later).
fn left(from: f32, to: f32, time: f32) -> f32 {
    let span = to - from;
    ((span - (time - from)) / span).clamp(0.0, 1.0)
}

/// The later key's share after `alpha` of the way. Cubic's directions are the other way round: its In starts fast. Constant holds
/// the later key's pose from the start with In, the earlier key's to the end with Out, and changes half way with InOut.
pub fn ease(style: u32, direction: u32, alpha: f32) -> f32 {
    1.0 - kept(style, direction, 1.0 - alpha)
}

/// The earlier key's share with `left` of the way still to go. Studio eases this share and gives the later key the rest, which
/// decides the last digits (studio_anim_easings: every style and direction, from 0 to 1 s and from 0.4 to 1.9 s).
fn kept(style: u32, direction: u32, left: f32) -> f32 {
    let wide = |x: f32| (x as f64).powi(3);
    // rounded once (studio_anim_limits: share, CubicV2-InOut)
    let cube = |x: f32| wide(x) as f32;
    match (style, direction) {
        (CONSTANT, IN) => (left >= 1.0) as u32 as f32,
        (CONSTANT, OUT) => (left > 0.0) as u32 as f32,
        (CONSTANT, _) => (left > 0.5) as u32 as f32,
        (CUBIC, IN) | (CUBIC_V2, OUT) => cube(left),
        (CUBIC, OUT) => (1.0 - wide(1.0 - left)) as f32,
        (CUBIC_V2, IN) => 1.0 - wide(1.0 - left) as f32,
        (CUBIC | CUBIC_V2, _) if left < 0.5 => 0.5 * cube(2.0 * left),
        (CUBIC, _) => (1.0 - 4.0 * (1.0 - left as f64).powi(3)) as f32,
        (CUBIC_V2, _) => 0.5 * (1.0 - cube(2.0 - 2.0 * left)) + 0.5,
        (ELASTIC, IN) => elastic_out(left),
        (ELASTIC, OUT) => 1.0 - elastic_out(1.0 - left),
        (ELASTIC, _) => elastic_in_out(left),
        (BOUNCE, IN) => bounce_out(left),
        (BOUNCE, OUT) => 1.0 - bounce_out(1.0 - left),
        (BOUNCE, _) if left < 0.5 => 0.5 * bounce_out(2.0 * left),
        (BOUNCE, _) => 0.5 * bounce_out(2.0 * left - 1.0) + 0.5,
        _ => left,
    }
}

fn power_of_two(power: f32) -> f32 {
    (power as f64).exp2() as f32
}

fn elastic_out(u: f32) -> f32 {
    if u <= 0.0 || u >= 1.0 {
        return u.clamp(0.0, 1.0);
    }
    let period = 0.3f32;
    power_of_two(-10.0 * u) * turns::sine((u - period / 4.0) * std::f32::consts::TAU / period) + 1.0
}

/// Penner's Elastic InOut of period 0.45, in float32.
fn elastic_in_out(u: f32) -> f32 {
    if u <= 0.0 || u >= 1.0 {
        return u.clamp(0.0, 1.0);
    }
    let (period, along) = (0.45f32, u * 2.0 - 1.0);
    let wave = turns::sine((along - period / 4.0) * std::f32::consts::TAU / period);
    if along < 0.0 { -0.5 * power_of_two(10.0 * along) * wave } else { power_of_two(-10.0 * along) * wave * 0.5 + 1.0 }
}

fn bounce_out(alpha: f32) -> f32 {
    let (n, d) = (7.5625, 2.75);
    if alpha < 1.0 / d {
        n * alpha * alpha
    } else if alpha < 2.0 / d {
        let x = alpha - 1.5 / d;
        n * x * x + 0.75
    } else if alpha < 2.5 / d {
        let x = alpha - 2.25 / d;
        n * x * x + 0.9375
    } else {
        let x = alpha - 2.625 / d;
        n * x * x + 0.984375
    }
}

// Model files (rbx-dom)

pub struct FileTree<'a>(pub &'a rbx_dom_weak::WeakDom);

impl<'a> FileTree<'a> {
    fn property(&self, node: rbx_dom_weak::types::Ref, property: &str) -> Option<&'a rbx_dom_weak::types::Variant> {
        self.0.get_by_ref(node)?.properties.get(&rbx_dom_weak::ustr(property))
    }
}

impl Tree for FileTree<'_> {
    type Node = rbx_dom_weak::types::Ref;

    fn class(&self, node: Self::Node) -> &str {
        self.0.get_by_ref(node).map_or("", |instance| instance.class.as_str())
    }

    fn name(&self, node: Self::Node) -> String {
        self.0.get_by_ref(node).map_or_else(String::new, |instance| instance.name.clone())
    }

    fn children(&self, node: Self::Node) -> Vec<Self::Node> {
        self.0.get_by_ref(node).map_or_else(Vec::new, |instance| instance.children().to_vec())
    }

    fn number(&self, node: Self::Node, property: &str) -> Option<f64> {
        use rbx_dom_weak::types::Variant;
        match self.property(node, property)? {
            Variant::Float32(value) => Some(*value as f64),
            Variant::Float64(value) => Some(*value),
            Variant::Int32(value) => Some(*value as f64),
            Variant::Int64(value) => Some(*value as f64),
            _ => None,
        }
    }

    fn boolean(&self, node: Self::Node, property: &str) -> Option<bool> {
        match self.property(node, property)? {
            rbx_dom_weak::types::Variant::Bool(value) => Some(*value),
            _ => None,
        }
    }

    fn cframe(&self, node: Self::Node, property: &str) -> Option<Affine3A> {
        match self.property(node, property)? {
            rbx_dom_weak::types::Variant::CFrame(cframe) => Some(crate::world::frame::to_affine(cframe)),
            _ => None,
        }
    }

    fn enumeration(&self, node: Self::Node, property: &str) -> Option<u32> {
        match self.property(node, property)? {
            rbx_dom_weak::types::Variant::Enum(item) => Some(item.to_u32()),
            _ => None,
        }
    }

    fn string(&self, node: Self::Node, property: &str) -> Option<String> {
        match self.property(node, property)? {
            rbx_dom_weak::types::Variant::String(value) => Some(value.clone()),
            _ => None,
        }
    }

    fn bytes(&self, node: Self::Node, property: &str) -> Option<Vec<u8>> {
        use rbx_dom_weak::types::Variant;
        match self.property(node, property)? {
            Variant::BinaryString(value) => Some(AsRef::<[u8]>::as_ref(value).to_vec()),
            Variant::SharedString(value) => Some(value.data().to_vec()),
            Variant::String(value) => Some(value.as_bytes().to_vec()),
            _ => None,
        }
    }
}

/// How long a clip is, whether it loops and its priority, without reading its poses.
pub fn header<T: Tree>(tree: &T, node: T::Node, curve: bool) -> (f32, bool, u32) {
    let length = if curve {
        super::curve_clip::length(tree, node)
    } else {
        tree.children(node).into_iter().filter(|&child| tree.class(child) == "Keyframe").map(|child| tree.number(child, "Time").unwrap_or(0.0) as f32).fold(0.0, f32::max)
    };
    (length, tree.boolean(node, "Loop").unwrap_or(true), tree.enumeration(node, "Priority").unwrap_or(PRIORITY_ACTION))
}

// An instance tree kept as data (a clip as it was when registered)

pub struct KeptView<'a> {
    pub tree: &'a crate::instance::KeptTree,
    pub reflection: &'a crate::Reflection,
}

impl KeptView<'_> {
    fn value(&self, node: u32, property: &str) -> Option<&crate::value::Value> {
        let name = self.reflection.name_id(property)?;
        self.tree.nodes()[node as usize].props.get(name)
    }
}

impl Tree for KeptView<'_> {
    type Node = u32;

    fn class(&self, node: Self::Node) -> &str {
        self.reflection.class(self.tree.nodes()[node as usize].class).name.as_ref()
    }

    fn name(&self, node: Self::Node) -> String {
        self.tree.nodes()[node as usize].name.to_str_lossy().into_owned()
    }

    fn children(&self, node: Self::Node) -> Vec<Self::Node> {
        self.tree.nodes()[node as usize].children.clone()
    }

    fn number(&self, node: Self::Node, property: &str) -> Option<f64> {
        self.value(node, property)?.as_number()
    }

    fn boolean(&self, node: Self::Node, property: &str) -> Option<bool> {
        self.value(node, property)?.as_bool()
    }

    fn cframe(&self, node: Self::Node, property: &str) -> Option<Affine3A> {
        Some(crate::world::frame::affine_of(Some(self.value(node, property)?)))
    }

    fn enumeration(&self, node: Self::Node, property: &str) -> Option<u32> {
        let item = self.value(node, property)?.as_enum()?;
        Some(self.reflection.enum_item_info(item).value as u32)
    }

    fn string(&self, node: Self::Node, property: &str) -> Option<String> {
        Some(self.value(node, property)?.as_str()?.to_str_lossy().into_owned())
    }

    fn text(&self, node: Self::Node, property: &str) -> Option<Vec<u8>> {
        Some(self.value(node, property)?.as_str()?.as_bytes().to_vec())
    }

    fn bytes(&self, node: Self::Node, property: &str) -> Option<Vec<u8>> {
        Some(self.value(node, property)?.as_str()?.as_bytes().to_vec())
    }
}

// The engine's instances

pub struct EngineTree<'a> {
    pub state: &'a crate::State,
    pub reflection: &'a crate::Reflection,
}

impl EngineTree<'_> {
    fn value(&self, node: crate::InstanceId, property: &str) -> Option<&crate::value::Value> {
        let name = self.reflection.name_id(property)?;
        self.state.dom.raw_get(node, name)
    }
}

impl Tree for EngineTree<'_> {
    type Node = crate::InstanceId;

    fn class(&self, node: Self::Node) -> &str {
        self.state.dom.get(node).map_or("", |instance| self.reflection.class(instance.class).name.as_ref())
    }

    fn name(&self, node: Self::Node) -> String {
        self.state.dom.get(node).map_or_else(String::new, |instance| instance.name.to_str_lossy().into_owned())
    }

    fn children(&self, node: Self::Node) -> Vec<Self::Node> {
        self.state.dom.children_of(node).to_vec()
    }

    fn number(&self, node: Self::Node, property: &str) -> Option<f64> {
        self.value(node, property)?.as_number()
    }

    fn boolean(&self, node: Self::Node, property: &str) -> Option<bool> {
        self.value(node, property)?.as_bool()
    }

    fn cframe(&self, node: Self::Node, property: &str) -> Option<Affine3A> {
        let value = self.value(node, property)?;
        Some(crate::world::frame::affine_of(Some(value)))
    }

    fn enumeration(&self, node: Self::Node, property: &str) -> Option<u32> {
        let item = self.value(node, property)?.as_enum()?;
        Some(self.reflection.enum_item_info(item).value as u32)
    }

    fn string(&self, node: Self::Node, property: &str) -> Option<String> {
        Some(self.value(node, property)?.as_str()?.to_str_lossy().into_owned())
    }

    fn text(&self, node: Self::Node, property: &str) -> Option<Vec<u8>> {
        Some(self.value(node, property)?.as_str()?.as_bytes().to_vec())
    }

    fn bytes(&self, node: Self::Node, property: &str) -> Option<Vec<u8>> {
        Some(self.value(node, property)?.as_str()?.as_bytes().to_vec())
    }
}
