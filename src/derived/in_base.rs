//! What the crate `base` has of `derived`, which itself is in `engine`

use super::*;
use rbx_dom_weak::types as dom;
use rbx_dom_weak::types::Variant;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewEvents {
    /// The view's events fire before the source's, where what it reads changed
    Before,
    After,
    /// At every change of the source, before its events: BackgroundColor, BorderColor and TextColor of their Color3s (Studio 0.751,
    /// a client and a server: tools/parity/probes/second_name_events.luau; a BodyColors' brick colours are [`ViewEvents::Before`])
    EveryBefore,
    /// The same after them: FontSize of TextSize
    EveryAfter,
    None,
}

pub type ReadFn = Rc<dyn Fn(Option<&Value>) -> Value>;

/// The Changed events (and property signals) a part fires beside a change of one of its properties, each whether or not
/// its own value changed, in this order around the source's own: measured in a playing client (Studio 0.744,
/// tools/parity/probes/derived_changed.luau), for a part outside the DataModel, in the Workspace, anchored or not, a
/// MeshPart and a WedgePart alike (a part welded to it hears nothing):
/// - CFrame (any write that moves the part: Position, Orientation, Rotation, PivotTo): then Position,
///   AssemblyCenterOfMass, Orientation and Rotation, even when only the position or only the rotation changed;
/// - Size: then AssemblyMass and Mass, even at the same volume;
/// - Color: BrickColor first, even when the nearest palette colour stays the same (a BrickColor write changes Color);
/// - Material: then CurrentPhysicalProperties, even at the same density;
/// - CustomPhysicalProperties: CurrentPhysicalProperties first, then AssemblyMass and AssemblyCenterOfMass;
/// - Massless: then AssemblyMass; Anchored: then AssemblyMass and AssemblyCenterOfMass.
pub struct Companions {
    pub before: Vec<NameId>,
    pub after: Vec<NameId>,
}

impl Companions {
    #[doc(hidden)]
    pub fn lists(&self, name: NameId) -> bool {
        self.before.contains(&name) || self.after.contains(&name)
    }
}

/// The events an Attachment's CFrame change fires, measured in a playing client and a server (Studio 0.747,
/// tools/parity/probes/cframe_writes.luau `events attachment-`), for a write of CFrame, Position, Orientation, Axis or WorldPosition
/// alike: Changed alone (no property signal) for Axis, WorldAxis, SecondaryAxis, WorldSecondaryAxis, Orientation and WorldOrientation
/// when the rotation changed, then for Position and WorldPosition when the position changed, then CFrame's Changed and its signal,
/// then WorldCFrame's Changed. Rotation and WorldRotation fire nothing, and a move of the parent part fires nothing here.
/// Which of the axes a turn names depends on the property written (Studio 0.751, a client and a server:
/// attachment_turn_events.luau, 75 turns by nine properties): Axis and WorldAxis name both pairs; a whole turn (CFrame, Orientation,
/// Rotation, WorldCFrame, or a reset by one of these) is an Axis write and a SecondaryAxis write with one set of events, which name
/// the second pair only where the second write still turned something; WorldOrientation is a WorldAxis write and then a
/// WorldSecondaryAxis write, each with its own events.
pub struct AttachmentEvents {
    pub class: ClassId,
    pub cframe: NameId,
    pub rotation: Vec<NameId>,
    /// Axis and WorldAxis, fired only when the first column changed (lua instance.rs notify_changed_events)
    pub axis: Vec<NameId>,
    /// SecondaryAxis and WorldSecondaryAxis, left out where the write took no Y column of its own (State::secondary_refused)
    pub secondary: Vec<NameId>,
    pub position: Vec<NameId>,
    pub world_cframe: NameId,
}

/// The names and classes [`material_variant_properties`] reads, resolved once by whoever calls it.
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct VariantNames {
    /// BasePart.MaterialVariant (a string) and Material.
    #[doc(hidden)]
    pub variant: NameId,
    #[doc(hidden)]
    pub material: NameId,
    /// MaterialVariant.BaseMaterial and CustomPhysicalProperties.
    #[doc(hidden)]
    pub base_material: NameId,
    #[doc(hidden)]
    pub custom: NameId,
    #[doc(hidden)]
    pub service: ClassId,
    #[doc(hidden)]
    pub variant_class: ClassId,
    #[doc(hidden)]
    pub plastic: crate::reflection::EnumItemId,
}

impl VariantNames {
    pub fn of(reflection: &Reflection) -> Option<Self> {
        Some(Self {
            variant: reflection.name_id("MaterialVariant")?,
            material: reflection.name_id("Material")?,
            base_material: reflection.name_id("BaseMaterial")?,
            custom: reflection.name_id("CustomPhysicalProperties")?,
            service: reflection.class_id("MaterialService")?,
            variant_class: reflection.class_id("MaterialVariant")?,
            plastic: reflection.enum_item("Material", "Plastic")?,
        })
    }
}

/// Kill switch for [`material_variant_properties`]: R_ENGINE_MATERIAL_VARIANT_PHYSICS=0 (a part then ignores its MaterialVariant, and a
/// write to it does not mark the part for a mass or physics refresh).
/// (A MaterialVariant write fires no CurrentPhysicalProperties Changed: Studio not measured yet.)
#[doc(hidden)]
pub fn material_variant_physics() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_MATERIAL_VARIANT_PHYSICS, &ON, |value| value != Some("0"))
}

/// Each Material's physical properties as PhysicalProperties.new(material) gives them in a playing client (density, friction,
/// elasticity, friction weight, elasticity weight, acoustic absorption: the table the vendored Lune datatype keeps,
/// vendor/lune-roblox physical_properties.rs MATERIAL_ENUM_MAP, which world/gravity.rs's densities follow); a material it does not
/// list reads Plastic's.
#[doc(hidden)]
pub const MATERIAL_PHYSICAL_PROPERTIES: &[(&str, [f32; 6])] = &[
    ("Plastic", [0.7, 0.3, 0.5, 1.0, 1.0, 0.3]), ("SmoothPlastic", [0.7, 0.2, 0.5, 1.0, 1.0, 0.2]), ("Neon", [0.7, 0.3, 0.2, 1.0, 1.0, 0.3]),
    ("Wood", [0.35, 0.48, 0.2, 1.0, 1.0, 0.25]), ("WoodPlanks", [0.35, 0.48, 0.2, 1.0, 1.0, 0.25]), ("Marble", [2.563, 0.2, 0.17, 1.0, 1.0, 0.01]),
    ("Basalt", [2.691, 0.7, 0.15, 0.3, 1.0, 0.2]), ("Slate", [2.691, 0.4, 0.2, 1.0, 1.0, 0.03]), ("CrackedLava", [2.691, 0.65, 0.15, 1.0, 1.0, 0.35]),
    ("Concrete", [2.403, 0.7, 0.2, 0.3, 1.0, 0.05]), ("Limestone", [2.691, 0.5, 0.15, 1.0, 1.0, 0.15]), ("Granite", [2.691, 0.4, 0.2, 1.0, 1.0, 0.2]),
    ("Pavement", [2.691, 0.5, 0.17, 0.3, 1.0, 0.6]), ("Brick", [1.922, 0.8, 0.15, 0.3, 1.0, 0.35]), ("Pebble", [2.403, 0.4, 0.17, 1.0, 1.5, 0.4]),
    ("Cobblestone", [2.691, 0.5, 0.17, 1.0, 1.0, 0.45]), ("Rock", [2.691, 0.5, 0.17, 1.0, 1.0, 0.15]), ("Sandstone", [2.691, 0.5, 0.15, 5.0, 1.0, 0.2]),
    ("CorrodedMetal", [7.85, 0.7, 0.2, 1.0, 1.0, 0.15]), ("DiamondPlate", [7.85, 0.35, 0.25, 1.0, 1.0, 0.05]), ("Foil", [2.7, 0.4, 0.25, 1.0, 1.0, 0.1]),
    ("Metal", [7.85, 0.4, 0.25, 1.0, 1.0, 0.1]), ("Grass", [0.9, 0.4, 0.1, 1.0, 1.5, 0.7]), ("LeafyGrass", [0.9, 0.4, 0.1, 2.0, 2.0, 0.75]),
    ("Sand", [1.602, 0.5, 0.05, 5.0, 2.5, 0.55]), ("Fabric", [0.7, 0.35, 0.05, 1.0, 1.0, 0.65]), ("Snow", [0.9, 0.3, 0.03, 3.0, 4.0, 0.8]),
    ("Mud", [0.9, 0.3, 0.07, 3.0, 4.0, 0.65]), ("Ground", [0.9, 0.45, 0.1, 1.0, 1.0, 0.6]), ("Asphalt", [2.36, 0.8, 0.2, 0.3, 1.0, 0.4]),
    ("Salt", [2.165, 0.5, 0.05, 1.0, 1.0, 0.15]), ("Ice", [0.919, 0.02, 0.15, 3.0, 1.0, 0.2]), ("Glacier", [0.919, 0.05, 0.15, 2.0, 1.0, 0.7]),
    ("Glass", [2.403, 0.25, 0.2, 1.0, 1.0, 0.1]), ("ForceField", [2.403, 0.25, 0.2, 1.0, 1.0, 0.0]), ("Air", [0.01, 0.01, 0.01, 1.0, 1.0, 0.01]),
    ("Water", [1.0, 0.005, 0.01, 1.0, 1.0, 0.01]), ("Cardboard", [0.7, 0.5, 0.05, 1.0, 2.0, 0.55]), ("Carpet", [1.1, 0.4, 0.25, 1.0, 2.0, 0.65]),
    ("CeramicTiles", [2.4, 0.51, 0.2, 1.0, 1.0, 0.04]), ("ClayRoofTiles", [2.0, 0.51, 0.2, 1.0, 1.0, 0.3]), ("RoofShingles", [2.36, 0.8, 0.2, 0.3, 1.0, 0.3]),
    ("Leather", [0.86, 0.35, 0.25, 1.0, 1.0, 0.65]), ("Plaster", [0.75, 0.6, 0.2, 0.3, 1.0, 0.3]), ("Rubber", [1.3, 1.5, 0.95, 3.0, 2.0, 0.5]),
];

#[doc(hidden)]
pub fn material_physical_properties(material: &str) -> Value {
    let [density, friction, elasticity, friction_weight, elasticity_weight, acoustic] =
        MATERIAL_PHYSICAL_PROPERTIES.iter().find(|(name, _)| *name == material).unwrap_or(&MATERIAL_PHYSICAL_PROPERTIES[0]).1;
    Value::Dom(Rc::new(Variant::PhysicalProperties(dom::PhysicalProperties::Custom(dom::CustomPhysicalProperties::new(
        density,
        friction,
        elasticity,
        friction_weight,
        elasticity_weight,
        acoustic,
    )))))
}

/// A GUI object's BrickColor view of a Color3 (BackgroundColor, BorderColor, TextColor): BrickColor.new(Color3)'s
/// nearest colour (lune-roblox's brick_color.rs: float32 L1 against each brick colour's Color, the lowest number on a
/// tie; not-a-number and infinite channels give Medium stone grey). Measured equal to BrickColor.new over 502 palette
/// midpoints in a 0.747 client and server (tools/parity/probes/brickcolor_views.luau).
#[doc(hidden)]
pub fn nearest_brick_color(value: Option<&Value>) -> Value {
    let brick = match value.and_then(Value::as_color3) {
        Some(color) => dom::BrickColor::from(lune_roblox::datatypes::types::BrickColor::from(lune_roblox::datatypes::types::Color3::from(color))),
        None => dom::BrickColor::from_number(194).unwrap_or(dom::BrickColor::MediumStoneGrey),
    };
    Value::Dom(Rc::new(Variant::BrickColor(brick)))
}

/// The byte a client stores for a part's colour channel: `uint8_t(int(channel * 255.0f))` with x86's conversion, so the
/// product wraps past a byte (1.5 is 126, -0.5 is 129) and is 0 when it is not-a-number, infinite or outside the int32
/// range (Studio 0.747: tools/parity/probes/tween_color.luau, brickcolor_views.luau `part-color`).
#[doc(hidden)]
pub fn color_byte(channel: f32) -> u8 {
    let whole = (channel * 255.0).trunc();
    if whole.abs() < 2_147_483_648.0 { whole as i32 as u8 } else { 0 }
}

/// A colour as a part's Color keeps it, in whole 1/255 steps ([`color_byte`])
#[doc(hidden)]
pub fn part_color(color: dom::Color3) -> dom::Color3 {
    let step = |channel: f32| f32::from(color_byte(channel)) / 255.0;
    dom::Color3::new(step(color.r), step(color.g), step(color.b))
}

/// A part's BrickColor read from its Color, as a client answers it: each channel as the byte a client stores for it
/// ([`color_byte`]), then the brick colour with the least sum of absolute byte differences, over every brick colour in number order and
/// the lowest number on a tie. Fitted with no miss over 988 palette midpoints and seven odd colours written to a part's
/// Color (Studio 0.747, tools/parity/probes/datatype_edges.luau `brickcolor-view`, brickcolor_views.luau `part-color`);
/// BrickColor.new(Color3) of the unrounded colour picks otherwise for 41 of them, the least squared distance for 202.
#[doc(hidden)]
pub fn part_brick_color(value: Option<&Value>) -> Value {
    let Some(color) = value.and_then(Value::as_color3) else {
        return Value::Dom(Rc::new(Variant::BrickColor(dom::BrickColor::from_number(194).unwrap_or(dom::BrickColor::MediumStoneGrey))));
    };
    let (r, g, b) = (i32::from(color_byte(color.r)), i32::from(color_byte(color.g)), i32::from(color_byte(color.b)));
    let mut best: Option<(i32, dom::BrickColor)> = None;
    for number in 1..=1032u16 {
        let Some(candidate) = dom::BrickColor::from_number(number) else { continue };
        let c = candidate.to_color3uint8();
        let distance = (r - i32::from(c.r)).abs() + (g - i32::from(c.g)).abs() + (b - i32::from(c.b)).abs();
        if best.is_none_or(|(d, _)| distance < d) {
            best = Some((distance, candidate));
        }
    }
    Value::Dom(Rc::new(Variant::BrickColor(best.map(|(_, b)| b).unwrap_or(dom::BrickColor::MediumStoneGrey))))
}

#[doc(hidden)]
pub fn brick_color3(value: &Value) -> Option<dom::Color3> {
    match value {
        Value::Dom(variant) => match &**variant {
            Variant::BrickColor(brick) => {
                let c = brick.to_color3uint8();
                Some(dom::Color3::new(c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0))
            }
            _ => None,
        },
        _ => None,
    }
}
