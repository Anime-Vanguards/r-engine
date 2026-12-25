#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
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
    fn is_group(&self, id: usize) -> bool {
        self.0[id].class == "SoundGroup"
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
