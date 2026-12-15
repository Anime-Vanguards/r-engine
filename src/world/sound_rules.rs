//! Sound rules, for world/sound.rs, services/audio.rs and the recorder's sound log: what a SoundGroup does to a Sound, how a copy follows it, when a change is heard, and
//! where sounds are heard from.
//!
//! The source of each rule is beside it. "Docs" is Roblox's public documentation at create.roblox.com/docs, read on
//! 2026-12-15. Units: studs, seconds. Gains are linear factors, 1 = unchanged. Positions and axes are in world space.

pub type Vec3 = [f64; 3];

/// A frame: where it is, and its three axes as Roblox's CFrame names them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub position: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub look: Vec3,
}

impl From<&glam::Affine3A> for Frame {
    fn from(cframe: &glam::Affine3A) -> Frame {
        let vec = |v: glam::Vec3A| v.to_array().map(f64::from);
        let axes = cframe.matrix3;
        Frame { position: vec(cframe.translation), right: vec(axes.x_axis), up: vec(axes.y_axis), look: vec(-axes.z_axis) }
    }
}

impl From<Frame> for glam::Affine3A {
    fn from(frame: Frame) -> glam::Affine3A {
        let vec = |v: Vec3| glam::Vec3A::from_array(v.map(|c| c as f32));
        glam::Affine3A { matrix3: glam::Mat3A::from_cols(vec(frame.right), vec(frame.up), -vec(frame.look)), translation: vec(frame.position) }
    }
}

/// What the engine can tell about instances.
pub trait Tree {
    type Id: Copy + Eq;
    fn class_name(&self, id: Self::Id) -> &str;
    fn parent(&self, id: Self::Id) -> Option<Self::Id>;
    /// The Sound's SoundGroup property.
    fn sound_group(&self, sound: Self::Id) -> Option<Self::Id>;
    /// A Sound's or a SoundGroup's Volume.
    fn volume(&self, id: Self::Id) -> f64;
}

/// The factor a Sound's SoundGroup puts on its Volume (the Volume itself left out): the Volume of the group times the
/// Volume of each group it is nested in.
///
/// - One group. Docs: "Every sound in the sound group will have its volume adjusted by the group's Volume property which
///   acts as a multiplier, meaning a Sound with volume 0.5 assigned to a SoundGroup with a volume of 0.5 will have an
///   effective volume of 0.25." <https://create.roblox.com/docs/reference/engine/classes/SoundGroup>
/// - Only the property counts. Docs, same page: "a Sound must be added to a SoundGroup by setting its SoundGroup
///   property, not by simply parenting the Sound to the SoundGroup."
/// - Nested groups multiply. Docs: Volume "lets you apply a volume multiplier between 0 and 10 to each of its child audio
///   objects", with "every musical Sound object or SoundGroup" as the example; a nested group "displays as a child of the
///   sound group you nested it under." <https://create.roblox.com/docs/sound/groups>
/// - Where the groups are in the tree doesn't matter. Docs: SoundService is often used to store them, "although this is
///   not mandatory for groups to work." <https://create.roblox.com/docs/reference/engine/classes/SoundService>
/// - Each Volume is held to 0 to 10. Docs, SoundGroup.Volume: "Value can range from 0 to 10."
///
/// r-engine's own choice, the documentation doesn't say: nesting ends at the first parent that isn't a SoundGroup, so a
/// Folder between two groups separates them.
pub fn group_gain<T: Tree>(tree: &T, sound: T::Id) -> f64 {
    gain_from(tree, tree.sound_group(sound))
}

/// The Volume of `group` times that of each group it is nested in.
fn gain_from<T: Tree>(tree: &T, group: Option<T::Id>) -> f64 {
    let mut gain = 1.0;
    let mut next = group;
    while let Some(group) = next.filter(|&id| tree.class_name(id) == "SoundGroup") {
        // The upper limit only keeps hundreds of nested groups at Volume 10 from reaching infinity.
        gain = (gain * tree.volume(group).clamp(0.0, 10.0)).min(f64::MAX);
        next = tree.parent(group);
    }
    gain
}

/// The factor for a copy of a Sound that plays on its own (SoundService:PlayLocalSound, or PlayOnRemove): the gain of the group it
/// plays in at this moment, from that group up.
///
/// The copy is a sound in the group, and the group's Volume acts on every sound in it.
///
/// - Docs, SoundService:PlayLocalSound: the properties "carried over into the copy" include "any spatialization and effects
///   that are applied to it, including through SoundGroups."
///   <https://create.roblox.com/docs/reference/engine/classes/SoundService>
/// - Docs, SoundGroup: "Every sound in the sound group will have its volume adjusted by the group's Volume property."
///   <https://create.roblox.com/docs/reference/engine/classes/SoundGroup>
///
/// r-engine's own choice, the documentation doesn't say: a group that changes while the copy plays also changes the copy,
/// and a PlayOnRemove sound follows the same rule.
pub fn copy_group_gain<T: Tree>(tree: &T, group: T::Id) -> f64 {
    gain_from(tree, Some(group))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asset {
    Loaded,
    Loading,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    AtTheCall,
    WhenLoaded,
}

/// When a change a script makes to a Sound in the DataModel is heard: Play, Resume, Pause, Stop, or a write of TimePosition,
/// PlaybackRegion or LoopRegion.
///
/// - Loading: once the asset has loaded. Docs, Sound.IsLoaded: it is true "when the Sound has loaded from Roblox servers
///   and is ready to play." <https://create.roblox.com/docs/reference/engine/classes/Sound>
/// - Loaded: at the call. The same page describes each change as made by the call or the write itself ("This method plays
///   the Sound and sets TimePosition to the last value set by a script", "This method stops the Sound", TimePosition "can
///   be changed to move the playback position of the sound both before and during playback") and names no delay.
///
/// r-engine's own choices, the documentation doesn't say:
/// - a change is heard within the frame and doesn't wait for the next sound step;
/// - changes made while the asset loads are applied when it has loaded, in the order they were made, and the playhead
///   starts to move then. A Play followed by a Stop is silent.
///
/// The properties a script reads (Playing, TimePosition) change at the call either way. This is about what is heard.
pub fn heard(asset: Asset) -> When {
    match asset {
        Asset::Loaded => When::AtTheCall,
        Asset::Loading => When::WhenLoaded,
    }
}

/// SoundService:SetListener's choice. `target` is the given object's frame, None when the object can't be read any more.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Listener {
    Camera,
    CFrame(Frame),
    ObjectPosition { target: Option<Frame> },
    ObjectCFrame { target: Option<Frame> },
}

/// The frame sounds are heard from, or None while placed Sounds aren't heard at all.
///
/// Docs, ListenerType, <https://create.roblox.com/docs/reference/engine/enums/ListenerType>:
/// - Camera: "Uses the world CFrame of workspace.CurrentCamera."
/// - CFrame: "Uses a specified world CFrame."
/// - ObjectPosition: "Uses the world position of an instance and the rotation of workspace.CurrentCamera."
/// - ObjectCFrame: "Uses the world CFrame from an instance."
///
/// Without an object, None. Docs, SoundService.ListenerObject: "If it is set to nil, 3D Sounds will not be heard by the
/// player." <https://create.roblox.com/docs/reference/engine/classes/SoundService>
///
/// r-engine's own choice, the documentation doesn't say: an object that can't be read any more counts as no object.
pub fn listener_frame(listener: &Listener, camera: Frame) -> Option<Frame> {
    match *listener {
        Listener::Camera => Some(camera),
        Listener::CFrame(frame) => Some(frame),
        Listener::ObjectPosition { target } => target.map(|object| Frame { position: object.position, ..camera }),
        Listener::ObjectCFrame { target } => target,
    }
}

/// The share of a mono source each ear gets, (left, right), for an AudioEmitter heard by an AudioListener.
/// `audibility` is AudioEmitter:GetAudibilityFor(listener), 0 to 1.
///
/// Each ear gets `audibility` times its side of the panning law in `pan`.
///
/// - Docs, AudioEmitter:GetAudibilityFor: "The resulting volume, ranging from 0 to 1, accounts for distance and angle
///   attenuation on both the emitter and listener", so neither is applied again here.
///   <https://create.roblox.com/docs/reference/engine/classes/AudioEmitter>
/// - Docs, AudioListener: "the parent's world CFrame will be used for listening."
///   <https://create.roblox.com/docs/reference/engine/classes/AudioListener>
/// - The split between the ears is r-engine's own choice: the documentation doesn't say.
pub fn ear_shares(audibility: f64, emitter: Vec3, listener: &Frame) -> [f64; 2] {
    let audibility = audibility.clamp(0.0, 1.0);
    pan(emitter, listener).map(|share| audibility * share)
}

/// Equal-power panning, (left, right). With `p` from -1 (fully left) to 1 (fully right), the ears get `sqrt((1 - p) / 2)`
/// and `sqrt((1 + p) / 2)`. The squares add up to 1, and each ear gets 0.707 when the source is in the middle.
///
/// Source: W3C Web Audio API, section `PannerNode "equalpower" Panning`, <https://www.w3.org/TR/webaudio/>. It takes the
/// cosine and sine of `(azimuth + 90) / 180` of a quarter turn. `p` is the sine of that azimuth, which gives the form above.
///
/// r-engine's own choices: `p` is the part of the direction along the listener's right axis, so a source straight above or
/// below is in the middle (the W3C version leaves height out); front and back sound alike, as in the W3C version; a source
/// at the listener is in the middle.
fn pan(emitter: Vec3, listener: &Frame) -> [f64; 2] {
    let p = match direction(listener.position, emitter) {
        Some(d) => (d[0] * listener.right[0] + d[1] * listener.right[1] + d[2] * listener.right[2]).clamp(-1.0, 1.0),
        None => 0.0,
    };
    [((1.0 - p) / 2.0).sqrt(), ((1.0 + p) / 2.0).sqrt()]
}

/// The unit vector from one point to another, None when they are the same point. Halving and scaling first keeps points
/// that are very far apart from overflowing.
fn direction(from: Vec3, to: Vec3) -> Option<Vec3> {
    let d: Vec3 = std::array::from_fn(|i| to[i] / 2.0 - from[i] / 2.0);
    let largest = d.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
    if largest == 0.0 {
        return None;
    }
    let d = d.map(|c| c / largest);
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    Some(d.map(|c| c / length))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: f64 = std::f64::consts::FRAC_1_SQRT_2;
    const EXTREMES: [f64; 7] = [-f64::MAX, -1e200, -1.0, 0.0, f64::MIN_POSITIVE, 1.0, f64::MAX];

    fn near(a: [f64; 2], b: [f64; 2]) {
        assert!((a[0] - b[0]).abs() < 1e-12 && (a[1] - b[1]).abs() < 1e-12, "{a:?} is not {b:?}");
    }

    /// Looking along -Z with +X to the right, as an unturned CFrame does.
    fn unturned(position: Vec3) -> Frame {
        Frame { position, right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], look: [0.0, 0.0, -1.0] }
    }

    /// Turned a quarter to the left: looking along -X, with -Z to the right.
    fn turned_left(position: Vec3) -> Frame {
        Frame { position, right: [0.0, 0.0, -1.0], up: [0.0, 1.0, 0.0], look: [-1.0, 0.0, 0.0] }
    }

    struct Node {
        class: &'static str,
        parent: Option<usize>,
        group: Option<usize>,
        volume: f64,
    }

    struct Place(Vec<Node>);

    impl Place {
        fn add(&mut self, class: &'static str, parent: Option<usize>, volume: f64) -> usize {
            self.0.push(Node { class, parent, group: None, volume });
            self.0.len() - 1
        }
        fn sound(&mut self, parent: usize, group: Option<usize>) -> usize {
            let id = self.add("Sound", Some(parent), 0.5);
            self.0[id].group = group;
            id
        }
    }

    impl Tree for Place {
        type Id = usize;
        fn class_name(&self, id: usize) -> &str {
            self.0[id].class
        }
        fn parent(&self, id: usize) -> Option<usize> {
            self.0[id].parent
        }
        fn sound_group(&self, sound: usize) -> Option<usize> {
            self.0[sound].group
        }
        fn volume(&self, id: usize) -> f64 {
            self.0[id].volume
        }
    }

    /// A place with a DataModel (0) and a SoundService (1).
    fn place() -> Place {
        let mut place = Place(Vec::new());
        place.add("DataModel", None, 0.0);
        place.add("SoundService", Some(0), 0.0);
        place
    }

    #[test]
    fn no_group_changes_nothing() {
        let mut p = place();
        let sound = p.sound(1, None);
        assert_eq!(group_gain(&p, sound), 1.0);
    }

    #[test]
    fn one_group_multiplies() {
        let mut p = place();
        let group = p.add("SoundGroup", Some(1), 2.0);
        let sound = p.sound(0, Some(group));
        assert_eq!(group_gain(&p, sound), 2.0);
        p.0[group].volume = 0.0;
        assert_eq!(group_gain(&p, sound), 0.0);
    }

    #[test]
    fn the_documented_example_gives_a_quarter() {
        let mut p = place();
        let group = p.add("SoundGroup", Some(1), 0.5);
        let sound = p.sound(1, Some(group));
        assert_eq!(p.volume(sound) * group_gain(&p, sound), 0.25);
    }

    #[test]
    fn nested_groups_multiply() {
        let mut p = place();
        let master = p.add("SoundGroup", Some(1), 0.5);
        let music = p.add("SoundGroup", Some(master), 4.0);
        let battle = p.add("SoundGroup", Some(music), 0.25);
        let sound = p.sound(0, Some(battle));
        assert_eq!(group_gain(&p, sound), 0.5);
        let sound = p.sound(0, Some(music));
        assert_eq!(group_gain(&p, sound), 2.0);
    }

    #[test]
    fn parenting_a_sound_under_a_group_does_nothing() {
        let mut p = place();
        let group = p.add("SoundGroup", Some(1), 0.5);
        let other = p.add("SoundGroup", Some(1), 3.0);
        let sound = p.sound(group, None);
        assert_eq!(group_gain(&p, sound), 1.0);
        p.0[sound].group = Some(other);
        assert_eq!(group_gain(&p, sound), 3.0);
    }

    #[test]
    fn a_group_works_anywhere_in_the_tree() {
        let mut p = place();
        let folder = p.add("Folder", Some(0), 0.0);
        for parent in [Some(0), Some(1), Some(folder), None] {
            let group = p.add("SoundGroup", parent, 0.5);
            let sound = p.sound(folder, Some(group));
            assert_eq!(group_gain(&p, sound), 0.5);
        }
    }

    #[test]
    fn a_folder_between_groups_ends_the_nesting() {
        let mut p = place();
        let outer = p.add("SoundGroup", Some(1), 0.1);
        let folder = p.add("Folder", Some(outer), 0.0);
        let inner = p.add("SoundGroup", Some(folder), 0.5);
        let sound = p.sound(1, Some(inner));
        assert_eq!(group_gain(&p, sound), 0.5);
    }

    #[test]
    fn a_group_volume_is_held_to_its_range() {
        let mut p = place();
        let group = p.add("SoundGroup", Some(1), 25.0);
        let sound = p.sound(1, Some(group));
        assert_eq!(group_gain(&p, sound), 10.0);
        p.0[group].volume = -1.0;
        assert_eq!(group_gain(&p, sound), 0.0);
        for volume in EXTREMES {
            p.0[group].volume = volume;
            assert!(group_gain(&p, sound).is_finite());
        }
    }

    #[test]
    fn hundreds_of_nested_groups_stay_finite() {
        let mut p = place();
        let outermost = p.add("SoundGroup", Some(1), 0.0);
        let mut group = outermost;
        for _ in 0..400 {
            group = p.add("SoundGroup", Some(group), 10.0);
        }
        let sound = p.sound(1, Some(group));
        assert_eq!(group_gain(&p, sound), 0.0);
        p.0[outermost].volume = 10.0;
        assert!(group_gain(&p, sound).is_finite());
    }

    #[test]
    fn a_copy_follows_its_group() {
        let mut p = place();
        let outer = p.add("SoundGroup", Some(1), 2.0);
        let group = p.add("SoundGroup", Some(outer), 0.5);
        assert_eq!(copy_group_gain(&p, group), 1.0);
        for (volume, gain) in [(0.0, 0.0), (1.0, 2.0)] {
            p.0[group].volume = volume;
            assert_eq!(copy_group_gain(&p, group), gain);
        }
        for volume in EXTREMES {
            p.0[group].volume = volume;
            assert!(copy_group_gain(&p, group).is_finite());
        }
    }

    #[test]
    fn a_change_is_heard_at_the_call_or_once_loaded() {
        assert_eq!(heard(Asset::Loaded), When::AtTheCall);
        assert_eq!(heard(Asset::Loading), When::WhenLoaded);
    }

    #[test]
    fn the_camera_listener_moves_with_the_camera() {
        for camera in [unturned([0.0; 3]), turned_left([5.0, 6.0, 7.0])] {
            assert_eq!(listener_frame(&Listener::Camera, camera), Some(camera));
        }
    }

    #[test]
    fn a_cframe_listener_ignores_the_camera() {
        let fixed = turned_left([1.0, 2.0, 3.0]);
        for camera in [unturned([0.0; 3]), unturned([50.0, 0.0, 0.0])] {
            assert_eq!(listener_frame(&Listener::CFrame(fixed), camera), Some(fixed));
        }
    }

    #[test]
    fn an_object_position_listener_turns_with_the_camera() {
        for at in [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]] {
            let listener = Listener::ObjectPosition { target: Some(unturned(at)) };
            assert_eq!(listener_frame(&listener, turned_left([9.0; 3])), Some(turned_left(at)));
            assert_eq!(listener_frame(&listener, unturned([-9.0; 3])), Some(unturned(at)));
        }
    }

    #[test]
    fn an_object_cframe_listener_turns_with_the_object() {
        for object in [unturned([1.0, 2.0, 3.0]), turned_left([4.0, 5.0, 6.0])] {
            let listener = Listener::ObjectCFrame { target: Some(object) };
            for camera in [unturned([9.0; 3]), turned_left([-9.0; 3])] {
                assert_eq!(listener_frame(&listener, camera), Some(object));
            }
        }
    }

    #[test]
    fn without_its_object_a_listener_hears_no_placed_sound() {
        let camera = unturned([0.0; 3]);
        assert_eq!(listener_frame(&Listener::ObjectPosition { target: None }, camera), None);
        assert_eq!(listener_frame(&Listener::ObjectCFrame { target: None }, camera), None);
    }

    #[test]
    fn a_listener_frame_stays_finite() {
        for a in EXTREMES {
            for b in EXTREMES {
                let (object, camera) = (turned_left([a, b, a]), unturned([b, a, b]));
                for listener in [
                    Listener::Camera,
                    Listener::CFrame(object),
                    Listener::ObjectPosition { target: Some(object) },
                    Listener::ObjectCFrame { target: Some(object) },
                ] {
                    let frame = listener_frame(&listener, camera).unwrap();
                    for part in [frame.position, frame.right, frame.up, frame.look] {
                        assert!(part.iter().all(|c| c.is_finite()));
                    }
                }
            }
        }
    }

    #[test]
    fn ears_by_side() {
        let at = [10.0, 5.0, -3.0];
        let listener = unturned(at);
        let from = |x: f64, y: f64, z: f64| ear_shares(1.0, [at[0] + x, at[1] + y, at[2] + z], &listener);
        near(from(4.0, 0.0, 0.0), [0.0, 1.0]);
        near(from(-4.0, 0.0, 0.0), [1.0, 0.0]);
        let (ahead, behind) = (from(0.0, 0.0, -4.0), from(0.0, 0.0, 4.0));
        let (above, below) = (from(0.0, 4.0, 0.0), from(0.0, -4.0, 0.0));
        for middle in [ahead, behind, above, below, from(0.0, 0.0, 0.0)] {
            near(middle, [HALF, HALF]);
        }
        // 45 degrees to the right: cosine and sine of 67.5 degrees by the W3C formula.
        let a = 67.5_f64.to_radians();
        near(from(4.0, 0.0, -4.0), [a.cos(), a.sin()]);
        near(from(4.0, 0.0, 4.0), [a.cos(), a.sin()]);
    }

    #[test]
    fn turning_the_listener_turns_the_ears() {
        let listener = turned_left([0.0; 3]);
        near(ear_shares(1.0, [4.0, 0.0, 0.0], &listener), [HALF, HALF]);
        near(ear_shares(1.0, [0.0, 0.0, -4.0], &listener), [0.0, 1.0]);
        near(ear_shares(1.0, [0.0, 0.0, 4.0], &listener), [1.0, 0.0]);
    }

    #[test]
    fn audibility_scales_both_ears() {
        let listener = unturned([0.0; 3]);
        let emitter = [3.0, 1.0, -2.0];
        let full = ear_shares(1.0, emitter, &listener);
        assert!((full[0] * full[0] + full[1] * full[1] - 1.0).abs() < 1e-12);
        near(ear_shares(0.25, emitter, &listener), [full[0] / 4.0, full[1] / 4.0]);
        assert_eq!(ear_shares(0.0, emitter, &listener), [0.0, 0.0]);
        assert_eq!(ear_shares(7.0, emitter, &listener), full);
        assert_eq!(ear_shares(-7.0, emitter, &listener), [0.0, 0.0]);
    }

    #[test]
    fn ear_shares_stay_finite() {
        for a in EXTREMES {
            for b in EXTREMES {
                for audibility in EXTREMES {
                    let shares = ear_shares(audibility, [a, b, a], &unturned([b, a, -a]));
                    assert!(shares.iter().all(|s| (0.0..=1.0).contains(s)), "{shares:?}");
                }
            }
        }
    }
}
