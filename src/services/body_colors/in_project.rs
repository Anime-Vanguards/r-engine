//! What the crate `project` has of `services::body_colors`, which itself is in `world`: the parts and colours by name, and a file's colours

use rbx_dom_weak::types as dom;

use crate::reflection::{K, KNOWN_NAMES};

/// The BodyColors colours, as [`R6`] and [`R15`] number them
#[doc(hidden)]
pub const COLORS: [K; 6] = [K::HeadColor3, K::TorsoColor3, K::LeftArmColor3, K::RightArmColor3, K::LeftLegColor3, K::RightLegColor3];

// (services/body_colors.rs property_changed tells a colour's name by its distance from the first)
const _: () = {
    let mut color = 1;
    while color < COLORS.len() {
        assert!(COLORS[color] as usize == COLORS[0] as usize + color, "the BodyColors colours are neighbours in reflection.rs known_names!, in this order");
        color += 1;
    }
};

/// The body parts of a rig in the order Studio writes them, whatever the children's: each one's name and its colour of [`COLORS`].
const R6: &[(&[u8], usize)] = &[(b"Head", 0), (b"Left Leg", 4), (b"Right Leg", 5), (b"Torso", 1), (b"Left Arm", 2), (b"Right Arm", 3)];
const R15: &[(&[u8], usize)] = &[
    (b"LowerTorso", 1),
    (b"UpperTorso", 1),
    (b"Head", 0),
    (b"RightUpperArm", 3),
    (b"RightLowerArm", 3),
    (b"RightHand", 3),
    (b"LeftUpperArm", 2),
    (b"LeftLowerArm", 2),
    (b"LeftHand", 2),
    (b"RightUpperLeg", 5),
    (b"RightLowerLeg", 5),
    (b"RightFoot", 5),
    (b"LeftUpperLeg", 4),
    (b"LeftLowerLeg", 4),
    (b"LeftFoot", 4),
];

/// The body parts among a model's children, in the order they are written: the first child of each name of the rig, as
/// `(child, index into COLORS)`.
#[doc(hidden)]
pub fn limbs<'a, T: Copy>(children: impl Iterator<Item = (T, &'a [u8])>, r15: bool) -> impl Iterator<Item = (T, usize)> {
    let names = if r15 { R15 } else { R6 };
    let mut found = [None; 15];
    for (child, name) in children {
        if let Some(place) = names.iter().position(|&(known, _)| known == name) {
            found[place].get_or_insert((child, names[place].1));
        }
    }
    found.into_iter().flatten()
}

/// A BodyColors colour as a file holds it: the Color3, else the brick colour of older files, which Studio loads into the Color3
/// (0.751, SerializationService in an edit session)
#[doc(hidden)]
pub fn held(instance: &rbx_dom_weak::Instance, color: usize) -> Option<dom::Color3> {
    let name = KNOWN_NAMES[COLORS[color] as usize];
    let brick = name.strip_suffix('3').unwrap_or(name);
    let property = |name: &str| instance.properties.get(&rbx_dom_weak::ustr(name)).and_then(color_of);
    property(name).or_else(|| property(brick))
}

/// The colour a load writes to the parts: the file's ([`held`]), else the class default
#[doc(hidden)]
pub fn stored(instance: &rbx_dom_weak::Instance, color: usize) -> Option<dom::Color3> {
    held(instance, color).or_else(|| {
        let database = rbx_reflection_database::get().ok()?;
        database.classes.get("BodyColors")?.default_properties.get(KNOWN_NAMES[COLORS[color] as usize]).and_then(color_of)
    })
}

fn color_of(value: &dom::Variant) -> Option<dom::Color3> {
    match value {
        dom::Variant::Color3(color) => Some(*color),
        dom::Variant::Color3uint8(color) => Some(dom::Color3::from(*color)),
        dom::Variant::BrickColor(brick) => Some(brick_color(*brick)),
        // (an XML file's brick colour)
        dom::Variant::Int32(number) => dom::BrickColor::from_number(u16::try_from(*number).ok()?).map(brick_color),
        _ => None,
    }
}

/// A brick colour as Studio gives it to the Color3, in a file's load as in a write: n * (1 / 255) in float32, so writing the brick
/// colour a loaded BodyColors holds changes nothing (0.751, SerializationService in an edit session)
#[doc(hidden)]
pub fn brick_color(brick: dom::BrickColor) -> dom::Color3 {
    use lune_roblox::datatypes::types::{BrickColor, Color3};
    dom::Color3::from(Color3::from(BrickColor::from(brick)))
}
