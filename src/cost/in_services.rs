//! What the crate `services` has of `cost`, which itself is in `base`

use super::{DATA_MODEL_WRITE, Place, measured_whole, part_in_data_model};
use crate::{ClassId, Reflection};

/// A playing client's class search, before reading the class name and walking the parents. Stored
/// calls start here. A direct namecall took another 3 to 4 ns in Studio (docs/engine.md, walk670).
pub const ANCESTOR_CLASS: f64 = 35e-9;
pub const ANCESTOR_WHICH: f64 = ANCESTOR_CLASS + 1.5e-9;

/// A playing client's direct Clone of a leaf emitter. Between 80 and 990 copies Studio 0.751
/// took 3.92 us each against 3.11 here. The gap held across parents and for unparented emitters.
pub const CLONE_LEAF_EMITTER: f64 = 0.80e-6;

/// A leaf emitter from nil to a loose Attachment, timed separately from Clone in the same clients
/// as CLONE_LEAF_EMITTER (0.365 us per placement against 0.167).
pub const PARENT_LOOSE_EMITTER: f64 = 0.20e-6;

/// A playing client's Parent write from nil for a childless GuiObject outside the DataModel.
/// Each child already there counts, including Folders. Moving a tree has a separate internal
/// sibling count in LooseGui.
pub const PARENT_LOOSE_GUI_SIBLING: f64 = 1.25e-9;

/// First PreloadAsync of an Animation with a locally registered KeyframeSequence.
/// Studio 0.751 clients, measured inside task.spawn before the preload yields.
#[doc(hidden)]
pub fn prepare_sequence(keys: usize, poses: usize) -> f64 {
    (144.483072 + 2.846875 * keys as f64 + 1.362778 * poses as f64) * 1e-6
}

/// Caller time for a client's first LoadAnimation of an unprepared registered sequence.
/// Studio 0.751, 2 to 224 keyframes. This does not include waiting for a positive Length.
#[doc(hidden)]
pub fn first_sequence_track(keys: usize, poses: usize) -> f64 {
    (359.873 + 1.80 * keys as f64 + 1.8234 * poses as f64) * 1e-6
}

/// A GUI object's changed write by where it is, as shares of [`write`](super::write)'s price (a client's under a layer collector in the DataModel,
/// as in a PlayerGui), `[client, server]`, each `[out of the DataModel, in it, out of it under a layer collector, in it under one]`.
/// Measured in Roblox 0.747 headless client and its server (four sessions, the least of 15 samples; a Frame's
/// BackgroundTransparency, Size, Visible, Position, ZIndex and Rotation and a TextLabel's TextStrokeColor3 and Text here, a Frame's
/// BackgroundColor3 and a TextLabel's TextColor3 in [`GUI_COLOUR`], an ImageLabel's Image in [`GUI_IMAGE`]). A layer collector above
/// the object (a ScreenGui, SurfaceGui or BillboardGui, enabled or not, in a PlayerGui, StarterGui, ReplicatedStorage or the Workspace
/// alike; 0.01-0.015 us more for each Frame between, up to three) costs a client what a PlayerGui's does; with none above it in the
/// DataModel (in a Folder of ReplicatedStorage or of the PlayerGui, or a Frame there) 0.51-0.64 of it, out of the DataModel 0.35-0.45
/// (a colour 0.29-0.30) and 0.59-0.72 under a layer collector there. A server pays a client's out of the DataModel, and in it 1.16-1.22
/// (a colour 1.22-1.26) with none above the object and 1.46-1.53 (1.62-1.69) under one, replicated or not. An Image's shares are of a
/// headless client's 0.61-0.66 us under a layer collector, which [`write`](super::write)'s 0.78 (a rendered client's) is 1.22x.
pub const GUI_PLAIN: [[f64; 4]; 2] = [[0.38, 0.55, 0.64, 1.0], [0.38, 1.18, 0.64, 1.48]];
pub const GUI_COLOUR: [[f64; 4]; 2] = [[0.30, 0.50, 0.63, 1.0], [0.30, 1.24, 0.63, 1.66]];
pub const GUI_IMAGE: [[f64; 4]; 2] = [[0.205, 0.58, 0.37, 1.0], [0.205, 0.91, 0.37, 1.09]];
/// A GUI object's Name write by where it is ([`GUI_PLAIN`]'s places), as shares of [`name_write`]'s out of the DataModel and in it,
/// measured as [`GUI_PLAIN`] (two sessions): a Frame's 0.17 out of the DataModel and 0.22-0.23 in it, 0.24 and 0.30-0.33 under a layer
/// collector; a server's 0.37 in the DataModel and 0.45 under a layer collector there.
pub const GUI_NAME: [[f64; 4]; 2] = [[1.0, 1.0, 1.41, 1.41], [1.0, 1.65, 1.41, 2.0]];

/// A changed write's price by where its instance is (lua/instance.rs write_plan), `[out of the DataModel, in it, out of it under a
/// layer collector, in it under one]` (a part's and a Camera's third is its price in the Workspace), from [`write`](super::write)'s out of the
/// Workspace and in it (`unplaced`, `placed`, a place's own scale taken): every class's in the DataModel and out of it
/// ([`DATA_MODEL_WRITE`], [`part_in_data_model`]), a GUI object's by place ([`GUI_PLAIN`]); a member measured whole
/// ([`measured_whole`]), a Camera's and the rest of the GUI family's (a layer collector's and a 3D adornment's own members, a UI
/// component's: only GUI objects were measured), a Parent's (a reparenting is priced by its move: lua/instance.rs set_parent) and a
/// Name's ([`name_by_place`]'s, or 0.30 anywhere for a class not measured) by neither.
pub fn write_by_place(reflection: &Reflection, class: ClassId, property: &str, server: bool, [unplaced, placed]: [f64; 2]) -> (Place, [f64; 4]) {
    use crate::reflection::class_flags as cf;
    let info = reflection.class(class);
    if info.flags & cf::CAMERA != 0 || matches!(property, "Parent" | "Name") || measured_whole(&info.name, property) {
        return (Place::Anywhere, [unplaced, unplaced, placed, placed]);
    }
    if info.flags & cf::GUI_OBJECT != 0 {
        let shares = match property {
            "BackgroundColor3" | "BorderColor3" | "TextColor3" => &GUI_COLOUR,
            "Image" => &GUI_IMAGE,
            _ => &GUI_PLAIN,
        };
        let mut prices = shares[usize::from(server)].map(|share| share * placed);
        // Changing a detached button's input flags, above the ordinary GUI write. Matched
        // assignment loops on a playing client (0.751), changing one flag at a time.
        // Assigning the existing value takes the separate WRITE_QUIET path.
        if !server && matches!(&*info.name, "ImageButton" | "TextButton") {
            prices[0] += match property {
                "Active" | "Selectable" => 0.025e-6,
                "Interactable" => 0.100e-6,
                _ => 0.0,
            };
        }
        return (Place::Gui, prices);
    }
    if info.flags & (cf::UI_COMPONENT | cf::LAYER_COLLECTOR) != 0 || reflection.is_a(class, "GuiBase") {
        return (Place::Anywhere, [unplaced, unplaced, placed, placed]);
    }
    if info.flags & cf::BASE_PART != 0 {
        return (Place::DataModel, [unplaced, unplaced + part_in_data_model(property), placed, placed]);
    }
    (Place::DataModel, [unplaced - DATA_MODEL_WRITE, unplaced, unplaced, unplaced])
}

/// A Name write's price by where the instance is ([`write_by_place`]'s places), for a class [`name_write`] prices
pub fn name_by_place(reflection: &Reflection, class: ClassId, server: bool) -> Option<(Place, [f64; 4])> {
    let info = reflection.class(class);
    let (outside, inside) = (name_write(&info.name, false)?, name_write(&info.name, true)?);
    Some(if info.flags & crate::reflection::class_flags::GUI_OBJECT != 0 {
        let [out, within, out_layer, within_layer] = GUI_NAME[usize::from(server)];
        (Place::Gui, [outside * out, inside * within, outside * out_layer, inside * within_layer])
    } else {
        // (a part in the Workspace reads the third)
        (Place::DataModel, [outside, inside, inside, inside])
    })
}

/// A script's Name write that changes it, by class and whether the instance is in the DataModel, `[in, out]` in us (lua/instance.rs
/// name_price); None for a class not measured, which keeps [`write`](super::write)'s 0.30. Measured in Roblox 0.747 headless client (three
/// sessions; each instance in a fresh Folder of the Workspace, in a fresh parentless Folder, or with no parent; the least of 15
/// samples): most classes 0.21-0.23 in the DataModel and 0.10-0.12 out of it (Model, Folder, Configuration, the Values, Attachment,
/// Sound, Tool, the joints, ParticleEmitter, Beam, Highlight, PointLight, UICorner, RemoteEvent, BindableEvent, Animation); GUI
/// objects 0.235-0.25 and 0.125-0.15 (a TextButton 0.26-0.27), the layer collectors 0.23-0.25 and 0.11-0.12; a Part 0.23-0.25 and
/// 0.107 (in the Workspace, anchored or not; 0.215-0.22 in ReplicatedStorage: four drained sessions timing it in turn with a
/// Folder's, which it costs 0.02-0.04 more, where the three before had read 0.30-0.31 on a first, cold row), a MeshPart 0.24-0.25;
/// an Accessory, a UIListLayout and a Humanoid 0.25, a Decal 0.26-0.28. Siblings change nothing (0 to 1,000 beside it); a server pays
/// the same plus what a replicated write costs it ([`replicated_write`](super::replicated_write)), and a GUI object by where it is ([`GUI_NAME`]).
pub fn name_write(class: &str, in_data_model: bool) -> Option<f64> {
    let [inside, outside] = match class {
        "Part" => [0.235, 0.107],
        "MeshPart" => [0.245, 0.108],
        "Frame" | "ImageLabel" | "TextLabel" => [0.24, 0.128],
        "ScrollingFrame" => [0.25, 0.128],
        "TextButton" => [0.265, 0.145],
        "ScreenGui" | "BillboardGui" | "SurfaceGui" => [0.237, 0.113],
        "Accessory" | "UIListLayout" | "Humanoid" => [0.25, 0.105],
        "Decal" => [0.27, 0.105],
        "Model" | "Folder" | "Configuration" | "NumberValue" | "StringValue" | "IntValue" | "BoolValue" | "ObjectValue" | "CFrameValue" | "Attachment"
        | "Sound" | "Tool" | "Motor6D" | "Weld" | "WeldConstraint" | "ParticleEmitter" | "Beam" | "Highlight" | "PointLight" | "UICorner"
        | "RemoteEvent" | "BindableEvent" | "Animation" => [0.215, 0.105],
        _ => return None,
    };
    Some(1e-6 * if in_data_model { inside } else { outside })
}
