//! The `cost` operations compiled in `r-engine-engine`.

use super::{ColdKind, FIRST_READ, PlacePrices, REPARENTED_INSTANCE, REPARENTED_KEPT, measured_whole, part_changes};
use crate::dispatch::{ClassId, Reflection};
use crate::members::cost::in_anim::READ_VECTOR2_EXTRA;

/// A child read by name on an instance touched alone (Studio 0.751, 0.30 us for one child and 0.50 for ten).
pub const CHILD_ALONE: f64 = 0.35e-6;

/// What a read of `value` adds to [`READ`](super::READ): the engine makes a new value for most types on each read (the same bench: a CFrame
/// 45.8-53.6 ns in all, a Color3 40.5-42.5, a NumberSequence or ColorSequence 61.4-66.1, a UDim2 41.0, a Vector2 40.3, a string 37.5-40.3,
/// an Instance 35.1-46.9, an EnumItem 40.0; a Vector3 is the VM's own value and costs nothing more).
pub fn read_value(value: Option<&crate::dispatch::Value>) -> f64 {
    use crate::dispatch::Value;
    match value {
        None | Some(Value::Nil | Value::Bool(_) | Value::Number(_) | Value::Vector3(_) | Value::Lua(_)) => 0.0,
        Some(Value::String(_)) => READ_STRING_EXTRA,
        Some(Value::EnumItem(_)) => 11.0e-9,
        Some(Value::Instance(_) | Value::NoInstance) => READ_INSTANCE_EXTRA,
        Some(Value::Vector2(_)) => READ_VECTOR2_EXTRA,
        Some(Value::Color3(_)) => 19.0e-9,
        Some(Value::UDim(_) | Value::UDim2(_) | Value::Rect(_) | Value::NumberRange(_) | Value::Font(_) | Value::Content(_)) => 12.0e-9,
        Some(Value::NumberSequence(_) | Value::ColorSequence(_)) => 40.0e-9,
        // (an attribute's TweenInfo, a new userdata at each read: not measured, priced as a Font)
        Some(Value::TweenInfo(_)) => 12.0e-9,
        // (a CFrame, BrickColor, PhysicalProperties and the other rbx-dom datatypes)
        Some(Value::Dom(_)) => 26.0e-9,
    }
}

/// What a string read adds (Name, ClassName, Text, Image: 37.5-40.3 ns in all) and an Instance read (Parent, PrimaryPart,
/// LocalPlayer: 35.1-46.9): [`read_value`]'s, and the Name, ClassName and Parent reads the Instance API serves itself
pub const READ_STRING_EXTRA: f64 = 12.0e-9;
pub const READ_INSTANCE_EXTRA: f64 = 13.0e-9;
/// A child found by name as a member (`part.Attachment`: 40.0 ns in all)
pub const READ_CHILD_EXTRA: f64 = 11.0e-9;

/// A playing client's class search, before reading the class name and walking the parents. Stored
/// calls start here. A direct namecall took another 3 to 4 ns in Studio (docs/engine.md, walk670).
pub const ANCESTOR_CLASS: f64 = 35e-9;
pub const ANCESTOR_WHICH: f64 = ANCESTOR_CLASS + 1.5e-9;

/// Removing the attributes from three otherwise unchanged templates saved a median 0.592 us per
/// key in Studio, across first and repeated copies. Count the keys on the resulting instances.
pub const CLONE_ATTRIBUTE: f64 = 0.60e-6;

/// Extra storage on a playing client's script copies. Studio 0.751, equal-size trees with
/// independent property, attribute and tag changes. Scale the loaded contrasts by the ratio
/// of flat warm list times (14.05 / 24.35). The existing per-key rate is within 6%.
pub const CLONE_PROPERTY: f64 = 42e-9;
pub const CLONE_TAG: f64 = 0.62e-6;

/// One Folder in a playing client's script clone. On 0.751, reading all 217 names just before
/// the copy changed its time by +3.7 and -3.1 us across two clients. Include the read here.
pub const CLONE_FOLDER: f64 = 1.13e-6;

/// A playing client's script cloning a ScreenGui outside the DataModel. Three Studio 0.751
/// runs gave 2.293 us per copy including 0.075 us of loop and call work. Storage is separate.
pub const CLONE_SCREEN_GUI: f64 = 2.218e-6;

/// Extra time copying a widget in a playing client's script. A detached leaf Frame or ImageLabel
/// took only 2.34 or 2.54 us in a 0.751 client, already covered by its class price.
pub const CLONE_WIDGET: f64 = 2.00e-6;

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

/// Moving up one level or between sibling containers outside the DataModel. Three Studio
/// 0.751 client runs gave 250 and 278 ns, against 158 and 186 with the chain walk included.
pub const PARENT_LOOSE_RELINK: f64 = 92e-9;

/// A playing client's Parent write from nil for a childless UICorner, UIStroke or UIPadding onto a GuiObject outside the
/// DataModel, beyond what any loose instance pays. Studio 0.751, rows of 200 and 400 Frames with the three less the same
/// rows without them. Creating them is not short (0.68 to 0.72 us in Studio against 0.76).
pub const PARENT_LOOSE_COMPONENT: f64 = 548.67e-9;

/// Extra work when a server script parents an unparented Model or Folder into Workspace.
/// The crossing and first-entry charges already cover its root.
pub const SERVER_TREE_DESCENDANT: f64 = 0.60e-6;

/// What ContentProvider:PreloadAsync spends before it waits for anything (animation/in_services.rs preload_items): the call beyond its own
/// Luau here, each instance it looks at (the listed ones and all below them), each image and each mesh they hold. A rendered client
/// (0.751, three sessions; os.clock around calls whose assets were in or known to fail, the second call of a frame, at the speed of
/// the session's own loops; medians): a Folder 2.8 us, with 10, 100 and 1,000 Folders under it 3.6, 9.3 and 68, as many Parts the same;
/// a Decal of one image 6.7, 10 and 100 of them 26 and 202, so whatever is fetched adds once to its call; 10 ParticleEmitters of one
/// image 32, 10 SpecialMeshes 209; a Sound 160 to 254, 170 in the middle, 10 of them 1,047 to 1,983, 1,166 in the middle. A list of 1,
/// 10 and 100 ids 8.5, 29 and 208: images too.
pub const PRELOAD_CALL: f64 = 1.5e-6;
pub const PRELOAD_LOOKED: f64 = 0.066e-6;
pub const PRELOAD_FETCH: f64 = 2.0e-6;
pub const PRELOAD_IMAGE: f64 = 1.97e-6;
pub const PRELOAD_EMITTER: f64 = 0.6e-6;
pub const PRELOAD_MESH: f64 = 20.0e-6;
pub const PRELOAD_SOUND: f64 = 111.0e-6;
pub const PRELOAD_FIRST_SOUND: f64 = 54.0e-6;

/// Studio 0.751.0.7511587, three client takes of RegisterKeyframeSequence with distinct
/// content. Median excess over the ordinary call, including the root poses of each key.
#[doc(hidden)]
pub fn register_sequence(poses: usize, integers: usize, markers: usize) -> f64 {
    (301.71143947598796 + 1.1922123749374687 * poses as f64 + 0.8947991071428572 * integers as f64 + 1.933078125 * markers as f64) * 1e-6
}

/// Studio 0.751 clients, repeated PreloadAsync inside task.spawn. One, three and six
/// prepared sequences added a median 35, 52 and 78 us beyond the ordinary caller.
pub const SEQUENCE_DISPATCH: f64 = 26.0e-6;
pub const SEQUENCE_REQUEST: f64 = 9.0e-6;
/// The first request's dispatch was already covered by the fresh batch estimate.
pub const PREPARE_SEQUENCE_BATCH: f64 = 258.681e-6 - SEQUENCE_DISPATCH - SEQUENCE_REQUEST;

#[doc(hidden)]
pub fn prepare_sequence(keys: usize, poses: usize) -> f64 {
    (113.8 + 2.664583 * keys as f64 + 1.282677 * poses as f64) * 1e-6
}

/// What a later batch of fresh sequences in the same step saves, for the batch and for each new
/// sequence. Studio 0.751.0.7511587, three playing client sessions, one to six sequences a call.
/// Fitted on calls of one grid and checked on 46 calls of another.
pub const LATER_SEQUENCE_BATCH: f64 = 201.6016e-6;
pub const LATER_SEQUENCE: f64 = 15.22e-6;

/// Studio 0.751 playing client, ordered by stopped then playing. Three sessions, 32 ready tracks,
/// 16 to 64 passes against a reference call. Pool both fades per session, then take
/// the median. Extras exclude the 69.14 ns interpreted one-argument dispatch.
pub const TRACK_PLAY: [f64; 2] = [786.703e-9, 764.079e-9];
pub const TRACK_STOP: [f64; 2] = [-9.033e-9, 687.338e-9];
pub const TRACK_SPEED_CHANGED: [f64; 2] = [533.562e-9, 556.576e-9];
pub const TRACK_SPEED_SAME: [f64; 2] = [-9.667e-9, -10.839e-9];

/// Studio 0.751 playing client, three sessions of 32 tracks, 16 to 64 passes. Median within
/// each session then across sessions, less dispatch (69.62 ns for weight, 69.14 for a signal).
/// Stopped calls and repeated targets cost alike. Signal names were warm, with and without markers.
pub const TRACK_WEIGHT_QUIET: f64 = -8.162e-9;
pub const TRACK_WEIGHT_CHANGED: f64 = 558.310e-9;
pub const TRACK_MARKER_SIGNAL: f64 = 170.215e-9;

/// Studio 0.751 client, a prepared sequence took 44 us once per frame, then 8 us.
/// Joining an outstanding load instead took 21 us. Path::SequenceTrack covers the difference
/// between a frame's first and subsequent uses of the ready path.
pub const SEQUENCE_TRACK: f64 = 8.0e-6;
pub const JOIN_SEQUENCE: f64 = 13.0e-6;

/// Preparation beyond track creation. Median residual per pose over 2 to 224 keyframes,
/// excluding time waiting for a positive Length.
#[doc(hidden)]
pub fn first_sequence_track(keys: usize, poses: usize) -> f64 {
    (396.611 + 1.098607 * keys as f64 + 1.45 * poses as f64) * 1e-6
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
    use crate::dispatch::reflection::class_flags as cf;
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
        // Changing either transparency on a client's ImageButton under a layer in the DataModel.
        // Matched changing and repeated writes, Studio 0.751. ImageLabel did not share this cost.
        if !server && &*info.name == "ImageButton" && matches!(property, "ImageTransparency" | "BackgroundTransparency") {
            prices[3] += 0.060e-6;
        }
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
    Some(if info.flags & crate::dispatch::reflection::class_flags::GUI_OBJECT != 0 {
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
/// the same plus what a replicated write costs it ([`replicated_write`]), and a GUI object by where it is ([`GUI_NAME`]).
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

/// A ModuleScript's first require, which loads its chunk (lua/modules/in_services.rs require_begin), beyond the chunk's own run, in seconds: by the
/// run context ([`REQUIRE_LOADED`]: a client, a server) and a byte of the module's source ([`REQUIRE_LOADED_BYTE`]). A playing client
/// and a server (Studio 0.747, two client sessions and one of the server, at identity 4; os.clock around single requires
/// of new ModuleScripts, the median of 9 less the empty call, beside part writes in the same sample) whose source the engine had
/// compiled before (another ModuleScript of the same source, or a Clone of a required one: the bytecode a client is sent for a game's
/// modules, which it never compiles): a module of 21 bytes 3.0 to 15.7 us on the client (three sessions) and 3.7 to 7.6 on the
/// server (two), 904 bytes (10 functions) 6.0 to 13.1 and 6.3 to 8.6, 9 KB (100 functions) 23 to 36 and 25 to 35, 94 KB (1,000) 131
/// to 181 and 175 to 214, 17 KB (1,000 assignments) 52 to 81 and 60 to 72, of which r-engine's chunk counts 0.1 to 9.4
/// (fitted on the sessions' geometric means, within x0.83 to x1.17 past 1 KB). A source the engine had not compiled cost a client 42 to 48 us at 21 bytes and 6.9 to 8.7 ms at 94 KB (the server
/// 20 us and 7.3 ms, about 70 ns a byte). See [`prepare_module`] for a playing Studio client's first use of a source.
pub const REQUIRE_LOADED: [f64; 2] = [9.0e-6, 6.0e-6];
pub const REQUIRE_LOADED_BYTE: f64 = 1.7e-9;
/// What a module's first require of `bytes` of source costs ([`REQUIRE_LOADED`]), on a server or not
pub fn required(bytes: usize, server: bool) -> f64 {
    REQUIRE_LOADED[usize::from(server)] + bytes as f64 * REQUIRE_LOADED_BYTE
}

/// Preparation beyond loading a distinct in-memory ModuleScript source in Studio play.
/// In three 0.751 clients the first require of 64 KiB of functions took 3.9 ms to enter the chunk,
/// whitespace or a comment 0.17 to 0.20 ms, an identical sibling or clone about 0.10 ms either way.
/// Three Studio servers gave a similar gap of 4.0 to 4.6 ms between uncalled functions and a comment
/// after subtracting the sibling and clone times (docs/engine.md, server671).
/// First less sibling and clone, at 128 and 65536 bytes, in seconds. The token count approximates
/// the amount of code, without charging for the contents of strings as if they were instructions.
pub fn prepare_module(source: &[u8]) -> f64 {
    47e-6 + source.len() as f64 * 0.417e-9 + tokens::tokens(source).count() as f64 * 169e-9
}

#[path = "../lua/tokens.rs"]
mod tokens;

/// What reading where a part is or its size adds to its lone first touch: a second miss, which parts made together do not show. Size
/// 0.31 us in all in five sessions (0.24 to 0.36), CFrame 0.31 in three. Position and the orientations, read from the same place, not
/// measured apart. A GUI object's rect ([`COLD_RECT`]): AbsolutePosition of a lone Frame 0.48 us, its Visible 0.24 ([`COLD_TOUCH_GUI`](super::COLD_TOUCH_GUI)).
pub const COLD_PLACE: f64 = 0.14e-6;
pub const COLD_RECT: f64 = 0.22e-6;
/// The second miss a read of `property` pays on an instance touched alone ([`COLD_PLACE`], [`COLD_RECT`])
pub fn read_alone(reflection: &Reflection, class: ClassId, property: &str) -> f64 {
    match (ColdKind::of(reflection, class), property) {
        (ColdKind::Part, "Size" | "CFrame" | "Position" | "Orientation" | "Rotation") => COLD_PLACE,
        (ColdKind::Gui, "AbsolutePosition" | "AbsoluteSize") => COLD_RECT,
        _ => 0.0,
    }
}

/// A playing Studio 0.751 client, beyond the first touch of a part or model made alone. GetPivot read 0.6 us on a part or a model of five,
/// GetExtentsSize 0.32 us regardless of size.
pub const PIVOT_ALONE: f64 = 0.45e-6;
pub const EXTENTS_ALONE: f64 = 0.3e-6;

/// What calling `method` reads of an instance touched alone whatever it holds ([`PIVOT_ALONE`], [`EXTENTS_ALONE`])
pub fn method_alone(method: &str) -> f64 {
    match method {
        "GetPivot" => PIVOT_ALONE,
        "GetExtentsSize" => EXTENTS_ALONE,
        _ => 0.0,
    }
}

/// What moving a part no code touched in this frame or the one before adds, by PivotTo (castprobe: a second PivotTo on another kept
/// copy, untouched for about 20 frames, less the first again: a part 0.9-1.4 us, a part with 4 emitters 3.35, a model of 5 parts 7.0,
/// of 5 parts with 15 attachments and emitters 16.4) and by BulkMoveTo (a second call's 8 parts less the first's again: 1.29 us a part,
/// 2.41 with 4 emitters): a part, and each emitter under it (PivotTo every attachment or effect under it). A part a script moves every
/// frame pays less ([`PIVOT_AGAIN_PART`], `BULK_AGAIN_MOVED`): a game's attack cast that moves 35 rocks a frame by BulkMoveTo, timed
/// in a client, pays about 1.4 us a part-move in all.
pub const PIVOT_COLD_PART: f64 = 1.2e-6;
pub const PIVOT_COLD_ATTACHED: f64 = 0.6e-6;

/// What the frame's first PivotTo or BulkMoveTo of parts the frame before touched too adds (a script that places them every frame): the
/// call, and each part it looks at. The sessions of `PIVOT_KEPT`: the frame's first call less a second right after it, at the speed
/// of cold data in that session (coldprobe's rows against those on record, 1.38 times slower): PivotTo to the pivot a model has 2.55
/// us and 0.28 a part, a stud away 2.9 and 0.61;
/// BulkMoveTo 1.4 and 0.24 where they are, 2.2 and 0.51 a stud away. The model's own first touch pays 0.4 of a
/// PivotTo's.
/// Four more sessions (each at the speed of cold data in it), models of 1, 5 and 20 anchored parts a stud away: 1.15, 1.55 and 1.12 us
/// a part beyond the call's 2.2, and with the sessions above 1.1 at the mean (60 parts 0.2 a part: their second call finds its own
/// parts out of the caches again, and pays for it there). Parts welded to the model's first 0.94, 0.55 and 0.31 a part in models of 5,
/// 20 and 60: 0.6. The parts are priced before any moves, so what a moved one pays beyond a kept one's 0.28 is charged after the move
/// ([`Touched::pivot_again`](super::Touched::pivot_again)).
pub const PIVOT_AGAIN_CALL: f64 = 2.2e-6;
pub const PIVOT_AGAIN_PART: f64 = 0.28e-6;

pub const QUERY_COLD: f64 = 4.6e-6;

pub const FIRST_LAYOUT_READ: f64 = 1.35e-6;

/// What the frame's first read of `property` costs beyond [`FIRST_READ`](super::FIRST_READ): a rect's ([`FIRST_LAYOUT_READ`]), and a Mouse's UnitRay, made
/// from the camera and the viewport at the read (client 0.751, two to three sessions at the speed of cold code in each, a read by
/// itself after other work and in a row of other first uses: 2.84 and 2.61 us, where r-engine charged 0.55 in all).
pub fn first_read_extra(property: &str) -> f64 {
    match property {
        "AbsolutePosition" | "AbsoluteSize" | "TextBounds" => FIRST_LAYOUT_READ - FIRST_READ,
        "UnitRay" => 2.2e-6,
        _ => 0.0,
    }
}

/// What the frame's first call of `method` costs beyond [`FIRST_CALL`](super::FIRST_CALL), for the few that run much more code than the rest (the same
/// sessions, each call's first less its second in a frame): GetGuiObjectsAtPosition 5.6 us by itself and 3.7 among other first
/// uses (r-engine 1.2 and 0.85), GetPropertyChangedSignal 3.0 and GetTagged 2.05 (r-engine 0.8).
pub fn first_call_extra(method: &str) -> f64 {
    match method {
        "GetGuiObjectsAtPosition" => 3.6e-6,
        "GetPropertyChangedSignal" => 2.2e-6,
        "GetTagged" => 1.25e-6,
        _ => 0.0,
    }
}

/// A property or member read: a number, bool or Vector3 property of a part, a frame or an effect, 25.5-30.4 ns (median 29.4) beyond the
/// Luau that reads it, in the parity bench. What the value is adds to it (`read_value`).
pub const READ: f64 = 0.0315e-6;

/// What reaching a member by its name with the first letter lower-cased (`part.anchored`, `part:getFullName()`) adds to
/// the member's own price: the engine looks the key up, finds no member and no child, and looks again (a headless client,
/// Studio 0.744, the minimum of 7 rounds of 200,000, less the exact name's: reads of a property, an event and a
/// method and a method call +33 to +47 ns on a part without children; a read pays 2.4 ns more for each child the failed
/// child lookup passes, not charged, as no child lookup is charged by its children)
pub const LOWER_FIRST: f64 = 40.0e-9;

/// HttpService:JSONEncode and JSONDecode by what they handle, beyond [`method`](super::method)'s price for the call ([`JSON_CALL`](super::JSON_CALL)), in seconds: a byte
/// of the JSON text written or parsed and a value written or made (each table, string, number and boolean of the document). What a
/// decode makes and an encode's text are the engine's own allocations (a host function's: lua_sethostcfunction), so these prices carry
/// them, and the VM's library counts leave them out. The parity bench's `json` rows, lists of 10 to 10,000 records (about 105 bytes and
/// 9 values a record), fitted the prices (tools/cost-parity/fit.py sizes): a flat 0.69 us read 413 bytes and 468 KB alike.
pub fn json(bytes: usize, values: u64, decode: bool) -> f64 {
    let (byte, value) = if decode { (JSON_DECODE_BYTE, JSON_DECODE_VALUE) } else { (JSON_ENCODE_BYTE, JSON_ENCODE_VALUE) };
    1e-9 * (bytes as f64 * byte + values as f64 * value)
}

/// Nanoseconds a byte and a value cost an encode and a decode
pub const JSON_ENCODE_BYTE: f64 = 0.0;
pub const JSON_ENCODE_VALUE: f64 = 55.5;
pub const JSON_DECODE_BYTE: f64 = 8.15;
pub const JSON_DECODE_VALUE: f64 = 1.50;

/// What a GUI object in the DataModel adds when destroyed (the same bench: a Frame under a ScreenGui 2.51 us, of which leaving 1.17), and a
/// part (a Part in the workspace 2.14, leaving 1.47)
pub const DESTROYED_GUI: f64 = 0.89e-6;
pub const DESTROYED_PART: f64 = 0.22e-6;

/// ReflectionService: a class's entry GetClass or GetClasses makes ([`REFLECTED_CLASS`]), what its Display table adds, and a class
/// GetClasses tests against its filter. A playing client (Studio 0.744, a headless client of an empty place; os.clock
/// around single calls, the median of 15; the parity bench's ReflectionService rows are newer than its reference sessions):
/// GetClasses() of its 656 classes 1.235 ms, with ExcludeDisplay 0.866 ms, with IsA = "BasePart" (19 entries) 39.5 us;
/// GetClass("Part") 2.22 us, of which 0.28 is the lookup ([`method`](super::method)).
pub const REFLECTED_CLASS: f64 = 1.55e-6;
pub const REFLECTED_CLASS_DISPLAY: f64 = 0.56e-6;
pub const REFLECTED_CLASS_TESTED: f64 = 0.006e-6;
/// ReflectionService:GetClass beyond its call ([`method`](super::method) 0.033 us) and its filter's read ([`REFLECTED_FILTER`]): each byte of the name
/// looked up [`REFLECTED_NAME_BYTE`]; a class the name names [`REFLECTED_CLASS_FOUND`] (its capabilities tested against the set), and
/// when it has subclasses [`REFLECTED_SUBCLASS_LIST`] and [`REFLECTED_SUBCLASS`] for each its Subclasses list names, whether the set
/// gives it or not; the entry of a class the set gives [`GETCLASS_ENTRY`] and [`REFLECTED_CLASS_DISPLAY`] for its Display table. A playing 0.747 client (Roblox, headless, four sessions
/// of 15-sample medians of 50 to 200 calls beside an unchanged CastShadow write, gauge-scaled): a name no class has 0.055 us with an
/// empty name, 0.068 with 13 bytes, 0.142 with 60; a class the default set refuses 0.46 to 0.48 (CoreGui, Player, StudioService,
/// NetworkClient, Plugin; UserGameSettings 0.29); Part refused by an empty or one-capability set 1.41 to 1.44 with the filter's 0.52,
/// Players 0.97; answered, Workspace 1.78, Humanoid 1.70 (no subclasses), Folder (1) 2.10, Part (5) 2.66, Model (5) 2.40, GuiObject (11)
/// 2.79, ValueBase (13) 3.12, Constraint (18) 4.23, Instance (614) 39.9 (62.0 with an empty set).
pub const REFLECTED_NAME_BYTE: f64 = 1.4e-9;
pub const REFLECTED_CLASS_FOUND: f64 = 0.40e-6;
pub const REFLECTED_SUBCLASS_LIST: f64 = 0.35e-6;
pub const REFLECTED_SUBCLASS: f64 = 0.064e-6;
pub const GETCLASS_ENTRY: f64 = 0.71e-6;
/// ReflectionService's member queries (GetPropertiesOfClass, GetMethodsOfClass, GetEventsOfClass): an answer's list, each entry of
/// each kind, each parameter, permit value and Display table in it, and a property the filter's capabilities leave out; a class
/// they may not query ([`REFLECTED_MEMBERS_REFUSED`]). Fitted on a playing 0.747 client (Roblox, headless; os.clock around
/// single calls, the median of 15 samples less an empty call's, the faster of two sessions; 44 calls from 1 to 133 entries, every
/// one within 15 % of the fit): GetPropertiesOfClass("Part") 209 us (94 entries), with ExcludeDisplay 173, Workspace's
/// GetMethodsOfClass 402 us (119 entries, 144 parameters), Part's GetEventsOfClass 36 us (16); a name no class has 0.06 us in all
/// (the method's [`method`](super::method) price), a class the set may not query 0.24 (`GetPropertiesOfClass("CoreGui")`).
pub const REFLECTED_MEMBER_LIST: f64 = 0.65e-6;
pub const REFLECTED_PROPERTY: f64 = 1.61e-6;
pub const REFLECTED_METHOD: f64 = 1.58e-6;
pub const REFLECTED_EVENT: f64 = 0.93e-6;
pub const REFLECTED_PARAMETER: f64 = 0.97e-6;
pub const REFLECTED_PERMIT: f64 = 0.185e-6;
pub const REFLECTED_MEMBER_DISPLAY: f64 = 0.23e-6;
pub const REFLECTED_PROPERTY_HIDDEN: f64 = 0.435e-6;
pub const REFLECTED_MEMBERS_REFUSED: f64 = 0.18e-6;
/// A filter given to ReflectionService (a ReflectionClassFilter or ReflectionMemberFilter dictionary) is read into the engine at the
/// call, whatever the class named (one no class has too) and whether the query answers or is refused: the table
/// [`REFLECTED_FILTER`], each SecurityCapabilities value in it [`REFLECTED_FILTER_CAPS`], each string [`REFLECTED_FILTER_TEXT`], each
/// other value [`REFLECTED_FILTER_FIELD`]. A playing 0.747 client (Roblox, headless, six sessions of 15-sample medians of 200
/// calls, the gauge-scaled figures): GetPropertiesOfClass("CoreGui") refused 0.228 us, with `{}` 0.578, `{ExcludeInherited = true}`
/// 0.687, both flags 0.750, `{Other = "x"}` 0.602, `{Security = SecurityCapabilities.new()}` 0.752 (the empty set's refusal r-engine
/// charged 0.264), that and both flags 0.960; a name no class has 0.071, with the empty set 0.591; GetClass("Part") 2.57, with `{}`
/// 2.91, with `{Security = fromCurrent()}` 2.96.
pub const REFLECTED_FILTER: f64 = 0.35e-6;
pub const REFLECTED_FILTER_CAPS: f64 = 0.17e-6;
pub const REFLECTED_FILTER_FIELD: f64 = 0.10e-6;
pub const REFLECTED_FILTER_TEXT: f64 = 0.025e-6;

/// PathfindingService and Path calls (services/pathfinding.rs) beyond their prices in [`method`](super::method) (Roblox 0.747, a headless playing
/// client and its server, three sessions of 21-sample medians less an empty loop, on a loaded machine: the calm session's figures,
/// IsA 0.043 beside them): CreatePath() 0.53 to 0.72 us, of {} 0.96 to 1.06 (past the copy of a table as BindableEvent's:
/// [`PATH_PARAMETERS`]; an entry 0.08, 10 unknown ones 1.8 to 2.0, 100 8.5 to 9.1), a PathSettings table 1.34 to 1.76
/// ([`PATH_SETTINGS`]), a Costs table 15.1 to 16.6 empty and 33.0 to 39.3 with 100 ([`PATH_COSTS`], [`PATH_COST`]); GetWaypoints and
/// GetPointCoordinates of no waypoints 0.09 to 0.12, CheckOcclusionAsync of none 0.13, whatever it is given; ComputeAsync until it
/// waits 28.9 to 39 past task.spawn, the service's calls 29 to 35 ([`PATH_REQUEST`]). A request too long raises 5.4 to 6.0
/// ([`PATH_TOO_LONG`] past [`RAISED`](super::RAISED)), a bad float among the parameters 7.6 to 9.3, a bad bool 6.0 to 6.6
/// ([`PATH_FLOAT_REFUSED`], [`PATH_BOOL_REFUSED`]), the others as RAISED.
pub const PATH_PARAMETERS: f64 = 0.325e-6;
pub const PATH_SETTINGS: f64 = 0.3e-6;
pub const PATH_COSTS: f64 = 14.6e-6;
pub const PATH_COST: f64 = 0.13e-6;
pub const PATH_REQUEST: f64 = 28.0e-6;
pub const PATH_TOO_LONG: f64 = 2.0e-6;
pub const PATH_FLOAT_REFUSED: f64 = 3.3e-6;
pub const PATH_BOOL_REFUSED: f64 = 1.6e-6;
/// The text filter's calls (services/text_filter.rs) beyond their prices in [`method`](super::method) (Roblox 0.747, a headless playing client and
/// its server, three sessions of 31-sample medians less an empty loop on a loaded machine: the calm session's figures, IsA 0.035 to
/// 0.043 beside them and FindFirstChild(nil) 3.86, which the raises are scaled by to its 3.45): TextService:FilterStringAsync of "hello"
/// 1.25 to 1.38 us ([`TEXT_FILTER_RESULT`] past Chat's method of the name; 600 bytes 1.9 to 2.3 and 12,000 4.2 to 6.1, not followed),
/// Chat:FilterStringAsync 0.26, FilterStringForBroadcast 0.21, GetNonChatStringForBroadcastAsync 0.09, GetNonChatStringForUserAsync
/// 0.16 (GetChatForUserAsync, whose answer the sim's player cannot get, alike: unmeasured). A client's call, a sender or both users not
/// there raise 5.2 to 5.5 ([`TEXT_FILTER_REFUSED`] past [`RAISED`](super::RAISED)), a target not there 4.95 ([`TEXT_FILTER_TARGET_REFUSED`]), a client's
/// FilterStringForPlayerAsync 5.3 with the error it logs; a server's costs 23 before it waits ([`TEXT_FILTER_FOR_PLAYER`]). The casts as
/// any method's (`ARGUMENT_REFUSED_YIELDING`).
pub const TEXT_FILTER_RESULT: f64 = 1.0e-6;
pub const TEXT_FILTER_REFUSED: f64 = 1.7e-6;
pub const TEXT_FILTER_TARGET_REFUSED: f64 = 1.3e-6;
pub const TEXT_FILTER_FOR_PLAYER: f64 = 22.8e-6;
/// ContextActionService calls (services/context_actions.rs) beyond their prices in [`method`](super::method) (Roblox 0.747, a headless playing
/// client, three sessions of 21-sample medians less an empty loop; IsA 0.036 beside them): BindAction without an input 2.9 to 3.1 us,
/// whatever is bound ([`ACTION_BOUND`]); with a key 4.1, two more 0.8 each ([`ACTION_INPUT`]), and 31 ns for each bound input it is
/// compared with (100 others bound to another key 3.1 more, to none nothing: [`ACTION_INPUT_COMPARED`]); UnbindAction of a bound name
/// 1.9 of no function and 3.3 to 3.9 of a handler ([`ACTION_UNBOUND`], and the Cancel's [`ACTION_CANCELLED`] beside the handler's own
/// run), of none 0.05; a bind of a bound name 6.0 to 6.6, with its key 9.5 to 9.9; UnbindAllActions 0.035, of 100 36
/// ([`ACTION_CLEARED`]); GetBoundActionInfo 0.21 of none, 0.9 of one with a key, 0.06 for each more input and 0.12 for each text
/// ([`ACTION_INFO`] and the next two), GetAllBoundActionInfo 0.18, of 100 89 to 136 ([`ACTION_INFO_LISTED`] more each); SetPosition 0.70
/// (its name's price is an EditableMesh's: [`ACTION_POSITION`]), of a string 0.89 ([`ACTION_POSITION_TEXT`]); BindActivate 0.08, of a key
/// 0.7 ([`ACTION_ACTIVATE_KEY`]). Raised: a missing argument 3.5 (as IsA's), an empty name 5.7 to 6.1 and an invalid hotkey 8.0 to 8.2, an
/// invalid keyCode 4.9 to 5.1 (the three _REFUSED beyond RAISED).
pub const ACTION_BOUND: f64 = 2.85e-6;
pub const ACTION_INPUT: f64 = 0.9e-6;
pub const ACTION_INPUT_COMPARED: f64 = 31e-9;
pub const ACTION_CANCELLED: f64 = 1.75e-6;
pub const ACTION_UNBOUND: f64 = 1.85e-6;
pub const ACTION_CLEARED: f64 = 0.355e-6;
pub const ACTION_INFO: f64 = 0.63e-6;
pub const ACTION_INFO_INPUT: f64 = 0.06e-6;
pub const ACTION_INFO_TEXT: f64 = 0.12e-6;
pub const ACTION_INFO_LISTED: f64 = 0.23e-6;
pub const ACTION_POSITION: f64 = 0.55e-6;
pub const ACTION_POSITION_TEXT: f64 = 0.18e-6;
pub const ACTION_ACTIVATE_KEY: f64 = 0.62e-6;
pub const ACTION_EMPTY_NAME_REFUSED: f64 = 2.3e-6;
pub const ACTION_HOTKEY_REFUSED: f64 = 4.6e-6;
pub const ACTION_KEY_CODE_REFUSED: f64 = 1.5e-6;
/// StarterGui:SetCore (services/core_settings.rs) beyond its price in [`method`](super::method) (Roblox 0.747, rendered clients running their core
/// scripts, two sessions, the median of 15 samples of two calls; a switch set warm 2.1 to 3.3, cold 6 to 10): a notification with a
/// Title and a Text 397 to 412 us, ChatActive 97 to 124, AvatarContextMenuTarget 29 to 37, ResetButtonCallback 30 to 40,
/// DevConsoleVisible 42 to 56, a value refused 80 to 134 (its two logged lines).
pub const NOTIFICATION_SENT: f64 = 390.0e-6;
pub const CHAT_ACTIVE_SET: f64 = 90.0e-6;
pub const MENU_TARGET_SET: f64 = 21.0e-6;
pub const RESET_BUTTON_SET: f64 = 22.0e-6;
pub const DEV_CONSOLE_SET: f64 = 35.0e-6;
pub const SET_CORE_REFUSED: f64 = 80.0e-6;
/// LocalizationTable and Translator calls (services/localization.rs) beyond their prices in [`method`](super::method), measured in a headless 0.747
/// playing client (the median of 15 samples less an empty loop; two sessions, one on a loaded machine): SetEntries of 1, 10 and 100
/// entries with no values 3.9, 20.7 and 201 us, 295 and 364 with two and four values each (and 3,009 for 1,000 entries with two);
/// GetEntries 1.8, 16.7 and 146 us, 175 and 227 with two and four values (1,497 for 1,000 with two); GetContents 0.19 us for one
/// entry and 2.06 for 100 (about 8,500 bytes of JSON).
pub const LOCALIZATION_ENTRY_SET: f64 = 1.9e-6;
pub const LOCALIZATION_VALUE_SET: f64 = 0.43e-6;
pub const LOCALIZATION_ENTRY_LISTED: f64 = 1.4e-6;
pub const LOCALIZATION_VALUE_LISTED: f64 = 0.18e-6;
pub const LOCALIZATION_CONTENTS_BYTE: f64 = 0.22e-9;
/// FormatByKey (the same client): a key with no parameters 0.36-0.64 us, one of 200 characters 0.77-1.03 (its text's bytes,
/// [`LOCALIZATION_TEXT_BYTE`]); with arguments (a table read once, [`LOCALIZATION_ARGUMENTS`]) one, two and four positional
/// strings 1.16, 1.28 and 1.43 us, one, two and four named 1.44, 1.61 and 1.99, a number written 0.6-0.8 more than a string;
/// a missing key raised in a pcall 7.1-7.7 us, of which [`RAISED`](super::RAISED) is the raise (the rest the lookup's failure)
pub const LOCALIZATION_TEXT_BYTE: f64 = 2.0e-9;
pub const LOCALIZATION_ARGUMENTS: f64 = 0.55e-6;
pub const LOCALIZATION_POSITIONAL: f64 = 0.09e-6;
pub const LOCALIZATION_NAMED: f64 = 0.25e-6;
pub const LOCALIZATION_NUMBER: f64 = 0.7e-6;
pub const LOCALIZATION_NOT_FOUND: f64 = 3.3e-6;
/// A Translator's LocaleId read 0.17-0.24 us in the same client and LocalizationService.RobloxLocaleId 0.08-0.10, beyond what a
/// string property's read costs here (0.046 and 0.040)
pub const LOCALIZATION_LOCALE_READ: f64 = 0.14e-6;
pub const LOCALIZATION_SERVICE_LOCALE_READ: f64 = 0.05e-6;
/// A PhysicsService group change that works out every part's CollisionGroupId in the Workspace again (Register, Create, Unregister,
/// Remove, Rename: services/physics.rs), beyond the call: a part it looks at, and one whose id it changes. A server (Roblox,
/// Studio 0.747, a Script of a headless play session; os.clock around single calls, the median of 15, two passes of each scene):
/// with 0, 1,000, 5,000 and 20,000 parts whose id stays, a register 0.5, 2.2, 8.7-8.8 and 34.7-34.9 us (unregister and rename
/// alike), so 1.7 ns a part, in models or not; with parts of the group, whose id changes each time, 360-364 us at 1,000 and
/// 1,866-1,910 at 5,000 (0.36-0.38 us a part more; 0.43-0.44 at 20,000, 0.45 in models). CollisionGroupSetCollidable costs a
/// server 1.7 ns a part too, and more for its groups' parts (`COLLISION_MASK_PART`).
/// The Workspace's other instances cost a change next to nothing (a register and an unregister 4.0-6.8 us beside 100,000
/// Folders, 1.8-3.4 beside none), and r-engine looks at none of them.
pub const COLLISION_GROUP_PART: f64 = 1.7e-9;
pub const COLLISION_GROUP_CHANGED: f64 = 0.38e-6;

/// What a client spends taking in a snapshot of its server's groups that works out its parts' ids again (services/physics.rs
/// apply): a part it looks at, and one whose id it changes. A playing client of a loopback session (Studio 0.747,
/// headless, its server in a process of its own; every frame kept busy for 20 ms in Heartbeat and the rest of each frame timed,
/// six rounds a scene): with 2,000, 5,000, 10,000 and 20,000 parts in the Workspace named a group the server registers and
/// unregisters, the frame that took the change in (and the next) spent 3.1 to 61 ms more, 1.0 to 3.1 us a part (median 1.89,
/// 1.1 to 2.4 from the 10th to the 90th percentile of ten); a group no part names registered or unregistered 0.08 to 0.7 ms,
/// about 30 ns a part. A snapshot that changes masks alone costs a client about 45 ns a part of the groups it changed (0.9 ms at
/// 20,000: [`CLIENT_GROUP_MASK_PART`]).
pub const CLIENT_GROUP_PART: f64 = 30e-9;
pub const CLIENT_GROUP_CHANGED: f64 = 1.86e-6;

/// What a loopback client spends taking in a snapshot of its server's groups whose masks alone changed, for each part of its
/// Workspace in a group whose mask changed: about 45 ns (the busy-frame measurement of [`CLIENT_GROUP_PART`], 2026-11-25); it
/// changes no id.
pub const CLIENT_GROUP_MASK_PART: f64 = 45e-9;

/// A property access a client refuses for a capability the script lacks (reflection.rs CAPABILITY_PROPERTIES), past [`RAISED`](super::RAISED): a
/// read 3.68 us in all past an empty pcall ([`CAPABILITY_READ_REFUSED`]), a write 3.91 ([`CAPABILITY_WRITE_REFUSED`]), whatever the
/// capability, the value written or a child of the property's name (measured in Roblox 0.747, two sessions of a client and two of
/// a server on a loaded machine, each row a ratio to FindFirstChild(nil) timed in the same sample, 3.45 calm: reads of DataCost,
/// RobloxLocked, UniqueId, AudioEmitter.AngleAttenuation, a shadowed DataCost and Model.LevelOfDetail 1.047-1.093; writes of
/// RobloxLocked, UniqueId ({}), DataCost, Decal.MetalnessMapContent, AudioPlayer.IsPlaying (true and {}), Humanoid.CollisionType and
/// Script.RunContext 1.106-1.167; an unknown member's read 0.90 in the same samples).
pub const CAPABILITY_READ_REFUSED: f64 = 0.28e-6;
pub const CAPABILITY_WRITE_REFUSED: f64 = 0.51e-6;
/// A write a property's own setter refuses a game script, past [`RAISED`](super::RAISED) (services/mod.rs install_refused_writes): Debris.MaxItems and a
/// Player's UserId 4.4-4.6 us in all past an empty pcall ([`OWN_WRITE_REFUSED`]), its DisplayName 5.2-5.3 ([`DISPLAY_NAME_REFUSED`]), and
/// on a client its movement, camera and mouse-lock modes, with the line each logs, 7.7-8.2 ([`PLAYER_MODE_REFUSED`]): measured in Roblox
/// 0.747, three sessions of a client and three of a server, each row the median of 41 samples as a ratio to a FindFirstChild that raises
/// timed beside it, 3.45 calm (1.28-1.33, 1.32-1.34, 1.51-1.54, 2.22-2.37). A method call refused for a capability costs what any error
/// does (0.97-1.00 through its value, 1.00-1.04 with `:`, where a `:FindFirstChild()` that raises costs 0.99-1.01).
pub const OWN_WRITE_REFUSED: f64 = 1.15e-6;
pub const DISPLAY_NAME_REFUSED: f64 = 1.85e-6;
pub const PLAYER_MODE_REFUSED: f64 = 4.7e-6;

/// GetTagged: an instance it lists (the parity bench: 10 tagged parts 0.92 us beyond the Luau around the call; the first fit read 1.89,
/// in a client holding three earlier jobs' tagged parts too)
pub const TAGGED_LISTED: f64 = 0.086e-6;

/// QueryDescendants: a node it looks at and a node it returns (client: ">>Part" over 100 descendants 3.6 us,
/// ">>Model > Part#Part3" 1.0 us for 10 matches, edit 2.3 and 1.2)
pub const QUERIED: f64 = 0.008e-6;
pub const QUERY_FOUND: f64 = 0.015e-6;

/// One more handler of a frame event (PreSimulation, Heartbeat, PreRender, ...), charged for each handler after the first (the first
/// one's dispatch is the frame's) and booked to it: 100 handlers on one event, the span from the first handler's first line to the last,
/// over 99 (a match place's client, three runs: PreSimulation 0.73, Heartbeat 0.63, PreRender 0.71 us).
/// The parity bench (tools/cost-parity, a rendered client of a game's match place in Roblox): 100 Heartbeat handlers 0.49-0.51 us apart.
pub const FRAME_HANDLER: f64 = 0.50e-6;

pub const UNJOIN_PART: f64 = 0.35e-6;
pub const UNJOIN_BELOW: f64 = 0.017e-6;
pub const UNJOIN_NAMED: f64 = 0.07e-6;
pub const UNJOIN_REMOVED: f64 = 1.7e-6;

pub const JOIN_CALL: f64 = 12e-6;
pub const JOIN_PART: f64 = 2.0e-6;
pub const JOIN_CANDIDATE: f64 = 1.1e-6;
pub const JOIN_OUTSIDER: f64 = 3.5e-6;
pub const JOIN_WELDING: f64 = 50e-6;

/// A Parent change that neither enters nor leaves the DataModel, beyond its two ancestor chains ([`reparent_chains`]) and the instances
/// it carries, the written one included ([`reparented`](super::reparented), `WORLD_WORKSPACE_PART`, `PLACED_PART`): the parity bench's Part into
/// another Folder of the workspace and back, 0.51 us a move, less what its chains (4 ancestors each, 3 of them shared) and the Part
/// cost at those prices. One between two places outside the DataModel: the bench's 0.15 us (chains of one ancestor each, none
/// shared), less the same, at [`REPARENTED_LOOSE_INSTANCE`] an instance.
pub const REPARENTED: f64 = 0.51e-6 - reparent_chains(4, 4, 3) - REPARENTED_INSTANCE - REPARENTED_KEPT;
pub const REPARENTED_LOOSE: f64 = 0.15e-6 - reparent_chains(1, 1, 0) - REPARENTED_LOOSE_INSTANCE;
/// What every Parent change spends on the ancestor chains of the old parent and the new one (`old` and `new` ancestors each, the
/// DataModel or a parentless root included, `kept` of them in both): a playing client (Studio 0.747, a headless client;
/// os.clock around single moves of a Part, the median of 15; docs/engine.md "Moves and ancestor reads") moved it between two
/// Folders at the bottom of one chain of D Folders in ReplicatedStorage or the Workspace (D = 1 to 5,000: 0.6 us at 1, 3.0 at 100,
/// 30.6 at 1,000, 170 at 5,000), between the bottoms of two such chains (0.45 us at 1, 20.7 at 100, 2,853 at 1,000, 92,900 at
/// 5,000), and between a branch of Do Folders and a Folder beside it, below a chain of Ds (Ds and Do 1 to 2,000, both ways, and
/// between two branches). Its walks grow with each shared ancestor, each it leaves and each it joins, and with each ancestor it
/// leaves times the new chain's length and each it joins times the old chain's ([`REPARENT_LEFT_PAIR`], [`REPARENT_JOINED_PAIR`]:
/// a move between two chains 1,000 deep costs a client 2.9 ms). Fitted for the least relative error over the 35 cases: within
/// x0.62 to x1.54 of each, x0.97 at the median.
pub const fn reparent_chains(old: usize, new: usize, kept: usize) -> f64 {
    let (left, joined) = ((old - kept) as f64, (new - kept) as f64);
    kept as f64 * REPARENT_KEPT_LEVEL
        + left * REPARENT_LEFT_LEVEL
        + joined * REPARENT_JOINED_LEVEL
        + left * new as f64 * REPARENT_LEFT_PAIR
        + joined * old as f64 * REPARENT_JOINED_PAIR
}
pub const REPARENT_KEPT_LEVEL: f64 = 26.5e-9;
pub const REPARENT_LEFT_LEVEL: f64 = 5.2e-9;
pub const REPARENT_JOINED_LEVEL: f64 = 23.0e-9;
pub const REPARENT_LEFT_PAIR: f64 = 0.95e-9;
pub const REPARENT_JOINED_PAIR: f64 = 1.85e-9;
/// A place a client's search for a child passes to take it out of its parent's list (a Parent write, a Remove or a Destroy), in the
/// order the client keeps the list in: it looks at the last child first, then from the start (dom.rs ClientOrder, Dom::reparent).
/// A playing client (Studio 0.747, a headless client; os.clock around single removals of Folders from one parentless
/// Folder of 1,000, 100,000 or 1,000,000, the median of 9 to 15) took one out at the start or the end in 0.2-0.4 us however long the
/// list (Destroy 0.6-1.0), and one 50,000 places in 9.4 (1,000,000 lists: 499,999 places 96, 999,000 places 187), as much after a
/// removal moved the last child 50,000 places in (9.6-10.1 each of 40 last children after it), and 100,000 taken out first to last
/// in 323 ms (a Destroy of their Folder the same): 0.20 ns a place, within x0.69 to x1.41 of each of 44 such rows, x1.07 at the median.
pub const CHILD_SEARCHED: f64 = 0.2e-9;

pub const REPARENTED_LOOSE_INSTANCE: f64 = 0.047e-6;

pub const REPARENTED_LOOSE_NESTED: [f64; 2] = [1.5e-9, 6.4e-9];
pub const MOVED_NESTED: [f64; 2] = [7.8e-9, 10.8e-9];
/// A part a Parent change takes into or out of the Workspace, for each level it sits below the moved instance past the first, beyond
/// the move's own prices ([`MOVED_NESTED`] and the others): the same client (three sessions, beside part writes) took a chain of N Parts
/// (each in the one before) into the Workspace from nil in 17 to 22 us at N = 10, 226 to 267 at 100, 1,281 to 1,583 at 300, 11.2 to
/// 14.6 ms at 1,000 and 39 to 56 at 2,000, out of it 420 to 477 at 100, 2.2 to 2.9 ms at 300, 15.8 to 20.5 at 1,000 and 67 to 73 at
/// 2,000; a chain of N Folders each holding a Part in 376 us at 100, 1.8 ms at 300, 13.2 at 1,000 and 65.5 at 2,000 (one session).
/// Only moves from and to nil were measured.
pub const PLACED_NESTED_PART: [f64; 2] = [13e-9, 22e-9];

/// What a client spends working a part out again at a placed read (where it is or how it moves: world/gravity.rs placed_read), for the
/// parts above it on its path from the root that were not worked out since its assembly moved: each of the first 9 [`PLACED_WALK_NEAR`],
/// of the next 90 [`PLACED_WALK_MID`], of the rest [`PLACED_WALK_FAR`]. A headless 0.747 playing client (Roblox), a chain of N
/// welded parts flying free, the first read of the last part's Velocity, RotVelocity, AssemblyAngularVelocity, Position, CFrame,
/// Orientation or GetPivot in a frame after the step, each row the median of 11 frames, five sessions (the median over them, and the
/// range): 1.1 us (0.7 to 1.7) at N = 1, a cold part's first read (r-engine's first-touch prices), 3.1 (2.4 to 3.7) at 10, 8.9 (7.0 to 19.1)
/// at 100, 64.7 (43 to 90) at 1,000, 174.5 (138 to 298) at 3,000; read part way first, the rest of the path after it (a chain of
/// 1,000 read at its middle 38 to 44 us, then its end 26 to 34). The read after it 0.0 to 0.8 us; AssemblyLinearVelocity,
/// AssemblyCenterOfMass, Size and the root's CFrame walk nothing.
pub const PLACED_WALK_NEAR: f64 = 0.22e-6;
pub const PLACED_WALK_MID: f64 = 0.064e-6;
pub const PLACED_WALK_FAR: f64 = 0.058e-6;
/// The walk after a velocity write to the root changed the assembly's motion alone (its places already worked out in the frame), of
/// [`placed_walk`]'s: a free chain's 0.4 (a chain of 100 read after its first read and a write 3.0 to 3.4 us, of 1,000 22.4 to 22.7),
/// an anchored chain's 1.3 (14 to 19, 72 to 73; one moving already 8 to 10, 58 to 73).
pub const MOTION_WALK_FREE: f64 = 0.4;
pub const MOTION_WALK_ANCHORED: f64 = 1.3;

/// [`PLACED_WALK_NEAR`]'s walk over `ancestors` parts above the one read.
pub fn placed_walk(ancestors: usize) -> f64 {
    let near = ancestors.min(9);
    let mid = ancestors.saturating_sub(9).min(90);
    let far = ancestors.saturating_sub(99);
    near as f64 * PLACED_WALK_NEAR + mid as f64 * PLACED_WALK_MID + far as f64 * PLACED_WALK_FAR
}

/// How many changes a client counts of a MeshPart when `property` changes, each paying [`MESH_SIBLING`](super::MESH_SIBLING) for every child beside it.
/// The same client with 600 children, a write's extra over the same write under a Folder, in changes of 18.3 ns a child: CFrame,
/// Position, Orientation and Rotation 5, Size 4, Anchored, Color and BrickColor 3 and CollisionGroup 2, as [`part_changes`](super::part_changes) has them;
/// MaterialVariant and CustomPhysicalProperties 3.9 to 4.3; Material, PivotOffset, Massless, TextureID and AssemblyLinearVelocity 1.9 to
/// 2.3; and 0.95 to 1.16 for an attribute, Transparency, LocalTransparencyModifier, Reflectance, CastShadow, CanCollide, CanQuery,
/// CanTouch, Locked, Name, EnableFluidForces, AudioCanCollide, RootPriority and DoubleSided (Archivable to 1.4). A property not
/// measured counts 1, the least any did. A write of the value it has counts none.
pub fn sibling_changes(property: &str) -> u32 {
    match property {
        "MaterialVariant" | "CustomPhysicalProperties" => 4,
        "Material" | "PivotOffset" | "Massless" | "TextureID" | "AssemblyLinearVelocity" => 2,
        _ => part_changes(property, false),
    }
}

/// EncodingService's members by what they handle, beyond the price of a call the cost table does not name ([`CALL`](super::CALL)) and the Luau
/// around it (services/encoding.rs), in seconds. A playing client (Studio 0.747, a headless client, three sessions;
/// os.clock around 1 to 200 calls on inputs of 3 bytes to 1 MB, the median of 15 less an empty loop, each sample beside a part's
/// unchanged CastShadow write; a text of a repeated 44-byte pattern and a pseudo-random one, which Zstd squeezes to 62-150 and to
/// 1,034-15,396 bytes), each fitted for the least relative error over the sessions' geometric means:
/// - ComputeBufferHash, the call and a byte by algorithm ([`hash_algorithm_prices`]): Blake2b 0.39 us + 0.62 ns a byte, Blake3 0.38 +
///   0.73 ns a byte up to 1 KB and 0.08 past it (within x0.89 to x1.18 but x0.38 at 1 KB without the first kilobyte's price), Md5 0.67 +
///   1.19, Sha1 0.63 + 0.78, Sha256 0.44 + 2.02 (within x0.90 to x1.14); ComputeStringHash 0.15 us less (Sha256 0.30 + 2.01, Blake3
///   0.22 + 0.08), as its digest is a string and no new buffer.
/// - Base64Encode by its input's bytes and Base64Decode by its output's ([`base64`]): 0.10 us at 3 bytes, 1.6 to 2.3 at 1 KB, 9.2 to
///   14 at 16 KB, 36 to 48 at 64 KB, 100 to 166 at 256 KB, 430 to 576 at 1 MB: its first kilobyte 1.7 ns a byte, 0.65 to 64 KB and
///   0.45 past it.
/// - CompressBuffer ([`compressed`]): 1.5 us + 0.06 ns an input byte + 0.55 ns an output byte at level 1 (a 1 KB text 1.75 to 2.2
///   us, the same of noise 3.6 to 3.8, 16 KB of noise 9.4 to 11.5, 1 MB of text 50 and of noise 76 to 82), each byte's price times
///   [`compression_level`]'s for the level (64 KB: text 6.7 / 6.3 / 12.2 / 34.3 us at levels -7 / 3 / 10 / 19, noise 12.2 / 13.9 /
///   78.4 / 268: a level's search costs most where the data compresses least).
/// - DecompressBuffer by its output's bytes ([`decompressed`]): 0.44 us + 1.35 ns a byte of its first kilobyte + 0.3 past it (1 KB 1.6
///   to 1.9, 64 KB 15 to 28, 1 MB 117 to 303, text dearer than noise).
/// - GetDecompressedBufferSize 0.045 to 0.05 us in all: [`method`](super::method)'s price.
/// The digests, the codecs and the copies run on the host; a client pays for its input's copy too, which these include.
///
/// This: what a ComputeBufferHash or ComputeStringHash of `bytes` bytes with `algorithm` costs (HashAlgorithm's item name; an item this
/// does not know, which answers nil, costs the call alone).
pub fn hash_algorithm_prices(algorithm: &str, bytes: usize, string: bool) -> f64 {
    let n = bytes as f64;
    let (call, per_byte) = match algorithm {
        "Blake2b" => (0.39e-6, 0.62e-9 * n),
        "Blake3" => (0.38e-6, if bytes <= 1024 { 0.73e-9 * n } else { (0.73e-9_f64 * 1024.0).max(0.08e-9 * n) }),
        "Md5" => (0.67e-6, 1.19e-9 * n),
        "Sha1" => (0.63e-6, 0.78e-9 * n),
        "Sha256" => (0.44e-6, 2.02e-9 * n),
        _ => return 0.0,
    };
    // (the call measured with its own Luau, which r-engine counts apart: 0.07 us in all with CALL)
    (call - ENCODING_COUNTED).max(0.0) + per_byte - if string { HASH_STRING_LESS } else { 0.0 }
}
/// The part of each EncodingService call r-engine counts already (CALL and the Luau around a call in a loop, 0.07 us), which the fitted calls
/// above include, and what ComputeStringHash spends less than ComputeBufferHash
pub const ENCODING_COUNTED: f64 = 0.07e-6;
pub const HASH_STRING_LESS: f64 = 0.15e-6;
/// Base64Encode of `bytes` input bytes or Base64Decode of `bytes` output bytes
pub fn base64(bytes: usize) -> f64 {
    let (first, next) = (bytes.min(1024) as f64, bytes.clamp(1024, 65536) as f64 - 1024.0);
    (0.10e-6 - ENCODING_COUNTED) + first * 1.7e-9 + next * 0.65e-9 + bytes.saturating_sub(65536) as f64 * 0.45e-9
}
/// CompressBuffer of `input` bytes to `output` bytes at `level`
pub fn compressed(input: usize, output: usize, level: f64) -> f64 {
    let (per_input, per_output) = compression_level(level);
    (1.5e-6 - ENCODING_COUNTED) + input as f64 * 0.06e-9 * per_input + output as f64 * 0.55e-9 * per_output
}
/// How much more a Zstd level costs an input byte and an output byte than level 1, fitted on the text (the input's) and the noise
/// (the output's) at -7, 1, 3, 10 and 19: 1 and 1 up to level 1, 1.25 and 1.3 at 3, 2.7 and 11 at 10, 8.4 and 40 at 19, straight
/// between them, 19's past it (20 to 22 not measured)
pub fn compression_level(level: f64) -> (f64, f64) {
    const POINTS: [(f64, f64, f64); 4] = [(1.0, 1.0, 1.0), (3.0, 1.25, 1.3), (10.0, 2.7, 11.0), (19.0, 8.4, 40.0)];
    if level <= 1.0 {
        return (1.0, 1.0);
    }
    for pair in POINTS.windows(2) {
        let ((l0, i0, o0), (l1, i1, o1)) = (pair[0], pair[1]);
        if level <= l1 {
            let t = (level - l0) / (l1 - l0);
            return (i0 + (i1 - i0) * t, o0 + (o1 - o0) * t);
        }
    }
    (8.4, 40.0)
}
/// DecompressBuffer to `output` bytes
pub fn decompressed(output: usize) -> f64 {
    (0.44e-6 - ENCODING_COUNTED) + output.min(1024) as f64 * 1.35e-9 + output.saturating_sub(1024) as f64 * 0.3e-9
}

/// The client lookup price on an active label. Edit and server writes have no lookup.
pub fn text_localization_in(prices: &PlacePrices, place_id: f64, characters: usize, client: bool) -> Option<f64> {
    text_localization_at(prices, place_id, characters, client, true)
}

/// Extra time for a changed lettered Text with AutoLocalize on. In three rendered 0.751 clients, 4,000 writes below
/// PlayerGui gave a median 1.38 us for five letters and 1.65 for forty above matched digit and AutoLocalize-off controls.
/// Workspace counts too, with or without a layer. Explicit place prices keep their original scope and length term.
#[doc(hidden)]
pub fn text_localization_at(prices: &PlacePrices, place_id: f64, characters: usize, client: bool, active: bool) -> Option<f64> {
    if !client {
        return None;
    }
    if let Some((_, one_letter)) = prices.localized.iter().find(|(place, _)| *place == place_id && place_id != 0.0) {
        return Some((one_letter + 0.4286 * (characters as f64 - 1.0)) * 1e-6);
    }
    active.then_some(1.5e-6)
}

/// What a match place's client adds to a part's geometry write in the workspace ([`PlacePrices::matched`](super::PlacePrices::matched)): a
/// place_size_writes probe in an empty test place's and a match place's playtest clients, 14 sessions of 7 repeats each:
/// `Part.CFrame = ...` 1.69-1.83 us in both at every part count from 0 to 20,000 (and the same with 6,000 Frames in a ScreenGui),
/// where an op_cost run read 1.67 in a match place and 1.10-1.15 in a lobby's and the test place's Edit DataModel; the same write
/// out of the DataModel is 0.16 in all of them, r-engine's price. A place's size does not move a price; its kind of DataModel does: a
/// playtest client pays 1.5x the Edit DataModel for a part that is in the workspace. A lobby's client reads 1.10 (an op_cost run)
/// and keeps r-engine's price, as does every place not listed. Position, Orientation and Rotation share CFrame's write path and are
/// scaled with it (not measured apart).
///
/// The parity bench measures the default prices in a match place's rendered client, and a headless client of that match place paid what
/// one of an empty place paid (CFrame 0.93 us against 0.88): no place is listed by default; `R_ENGINE_MATCH_PLACES` still scales one.
pub const MATCH_GEOMETRY_SCALE: f64 = 1.55;

/// The factor a place puts on [`write`](super::write)'s price for `property` on a part in the workspace.
#[inline]
pub fn place_write_scale(prices: &PlacePrices, place_id: f64, property: &str, placed: bool) -> f64 {
    if placed && matches!(property, "CFrame" | "Position" | "Orientation" | "Rotation") && place_id != 0.0 && prices.matched.contains(&place_id) {
        MATCH_GEOMETRY_SCALE
    } else {
        1.0
    }
}

/// What a server spends more on a script's write that changes a property its clients get: the instance in the replicated
/// containers and the property one that replicates (loopback/replicate.rs replication), `[no client, clients]`. Measured in
/// Roblox 0.747 server (four sessions of a server and its client, two of a server and two clients, and the server's first
/// frame before any client joined, twice; the least of 15 or 9 samples), each write in ReplicatedStorage against the same in
/// ServerStorage, which costs what a client's does: a part's Transparency, Reflectance, CanCollide, CastShadow and Material, a
/// Value's Value (numbers, bools, strings, Vector3s, CFrames), Name, a GUI object's BackgroundTransparency, Size, Position, Visible
/// and ZIndex, a Sound's Volume, an Attachment's Position, a joint's C0, a light's, a ParticleEmitter's and a Humanoid's numbers
/// 0.10-0.135 us more with no client, 0.17-0.22 with one and 0.18-0.25 with two (the same in a player's PlayerGui). A part's
/// CFrame, Position and Orientation cost 0.49-0.63 more and its Size 0.38-0.48 ([`REPLICATED_PLACEMENT`], [`REPLICATED_SIZE`]), an
/// attribute 0.22-0.32 (`REPLICATED_ATTRIBUTE`), with clients or none. Some members cost more ([`REPLICATED_DEARER`]); a GUI
/// object's write under a layer collector costs `REPLICATED_UNDER_LAYER` of what it would out of one.
pub const REPLICATED_WRITE: [f64; 2] = [0.115e-6, 0.19e-6];
pub const REPLICATED_PLACEMENT: f64 = 0.58e-6;
pub const REPLICATED_SIZE: f64 = 0.45e-6;

/// The members whose replicated write costs a server more than [`REPLICATED_WRITE`], `(class, property, [no client, clients])`,
/// measured as it was in drained sessions (four with a client, the first frame before a client joined in two, twice each), beside a
/// part's Transparency and CanCollide, a Value's Value, a light's Color, a TextLabel's TextStrokeColor3 and an ImageLabel's
/// ImageColor3 at 0.10-0.135 and 0.165-0.19: a part's Color 0.305-0.317 with no client and 0.34-0.38 with one, BrickColor
/// 0.30-0.31 and 0.36-0.38, Anchored 0.33 and 0.375-0.40, Massless 0.22-0.23 and 0.26-0.28; a GUI object's BackgroundColor3 and
/// BorderColor3 and a text object's TextColor3 0.175-0.19 and 0.24-0.28; a text object's Text 0.21-0.225 and 0.28-0.355; an image's
/// Image 0.205-0.225 and 0.275-0.31; an ObjectValue's Value 0.165 and 0.31-0.345.
pub const REPLICATED_DEARER: &[(&str, &str, [f64; 2])] = &[
    ("BasePart", "Color", [0.31e-6, 0.36e-6]),
    ("BasePart", "BrickColor", [0.30e-6, 0.365e-6]),
    ("BasePart", "Anchored", [0.33e-6, 0.385e-6]),
    ("BasePart", "Massless", [0.225e-6, 0.27e-6]),
    ("GuiObject", "BackgroundColor3", [0.183e-6, 0.26e-6]),
    ("GuiObject", "BorderColor3", [0.183e-6, 0.26e-6]),
    ("GuiObject", "TextColor3", [0.183e-6, 0.26e-6]),
    ("GuiObject", "Text", [0.215e-6, 0.31e-6]),
    ("GuiObject", "Image", [0.215e-6, 0.29e-6]),
    ("ObjectValue", "Value", [0.165e-6, 0.32e-6]),
];

/// [`REPLICATED_WRITE`] by property (`clients`: a client is connected); nothing for a member whose server price was measured whole
/// ([`measured_whole`](super::measured_whole))
pub fn replicated_write(reflection: &Reflection, class: ClassId, property: &str, clients: bool) -> f64 {
    if reflection.class(class).flags & crate::dispatch::reflection::class_flags::BASE_PART != 0 {
        match property {
            "CFrame" | "Position" | "Orientation" | "Rotation" => return REPLICATED_PLACEMENT,
            "Size" => return REPLICATED_SIZE,
            _ => {}
        }
    }
    if let Some((.., prices)) = REPLICATED_DEARER.iter().find(|(owner, member, _)| *member == property && reflection.is_a(class, owner)) {
        return prices[usize::from(clients)];
    }
    if measured_whole(&reflection.class(class).name, property) { 0.0 } else { REPLICATED_WRITE[usize::from(clients)] }
}

/// How a write's price moves with where its instance is (`r_engine::cost::write_by_place`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// One price anywhere (a part's and a Camera's by whether they are in the Workspace)
    Anywhere,
    /// By whether the instance is in the DataModel
    DataModel,
    /// A GUI object's: by whether it is in the DataModel and whether a layer collector is above it
    Gui,
}

/// What a changed write costs in the DataModel more than out of it, on a client and a server alike (Roblox 0.747, a headless
/// client and its server, two sessions of each; the instance in a fresh Folder of ReplicatedStorage, ServerStorage or the Workspace
/// against one with no parent or in a parentless Folder, the least of 15 samples): a NumberValue's, StringValue's and ObjectValue's
/// Value, an Attachment's Position, a PointLight's Brightness, a ParticleEmitter's Rate, a Motor6D's C0, a Humanoid's WalkSpeed and a
/// part's Transparency and CanCollide 0.021-0.048 us, in the Workspace or ReplicatedStorage alike. [`write`](super::write)'s prices are the
/// DataModel's (a part's out of the Workspace: [`part_in_data_model`]), so this comes off them out of it.
pub const DATA_MODEL_WRITE: f64 = 0.031e-6;

/// What a part's changed write out of the Workspace costs in the DataModel more than out of it ([`write`](super::write)'s prices are a part's out
/// of the DataModel), measured as [`DATA_MODEL_WRITE`]: CFrame 0.12-0.14 us, Size 0.105-0.14, Color 0.075-0.08 (a server's
/// BrickColor 0.07), Anchored 0.085-0.115, Massless 0.05-0.06 (a server's), the others [`DATA_MODEL_WRITE`]. Position, Orientation
/// and Rotation share CFrame's write path and are taken with it.
pub fn part_in_data_model(property: &str) -> f64 {
    match property {
        "CFrame" | "Position" | "Orientation" | "Rotation" => 0.13e-6,
        "Size" => 0.117e-6,
        "Color" | "BrickColor" => 0.078e-6,
        "Anchored" => 0.10e-6,
        "Massless" => 0.054e-6,
        _ => DATA_MODEL_WRITE,
    }
}

pub const MOVE_BASE: f64 = 0.50e-6 - (reparent_chains(0, 4, 0) + reparent_chains(4, 0, 0)) / 2.0;

/// An InstanceHandle's `new`, `:Get()` of an instance and `==` (lua/types.rs LInstanceHandle) beyond what their calls count, fitted on
/// the parity bench's fit rows (a rendered 0.747 client of a game's match place, six sessions; each row's fastest, as these rows
/// read up to twice as dear in some sessions, as allocating rows do with the collector's phase): `Get` of a parented part 30.2
/// ns whole, where the namecall's call counts 15.3 here, and of none 12.2 (24.2-24.7 in the other sessions, never more than
/// half the part's in a session: none is not charged); `==` of two handles of one instance 25.2 and of two instances 26.3,
/// where the metamethod counts 1.6. Held out: `Get` of a loose folder 23.9 (r-engine 26.3). `new(instance)` took 45.7 ns.
/// Rooting the instance in the payload leaves only the served call and instructions (19.6 ns). An empty handle
/// (27.6 ns, held out) keeps the call's price alone.
pub const HANDLE_NEW_INSTANCE: f64 = 26.1e-9;
pub const HANDLE_GET: f64 = 15.0e-9;
pub const HANDLE_EQ: f64 = 24.0e-9;
/// A User (lua/users.rs) beyond what its calls count: its text (`ToString`, tostring), the text `fromString` reads (a refused one
/// too, past its prefix), `==` and DomainType. Measured in headless 0.747 clients and servers (four sessions each of a calm
/// machine, the median of 41 samples of 300 calls less an empty loop; FindFirstChild(nil) 3.66-3.94 us beside them): ToString 385-429
/// ns (r-engine counted 11), tostring 445-533 (32), fromString 449-495 (33), `==` 14-17 (2), DomainType 28-43 (18), and as they count
/// fromId(id, type, domain) 24-26 (34), fromId(id) 32-37 (33), Id and DomainId 13-18 (18), a read of ToString 37-43 (44),
/// Player.User 54-59 (49), Players:GetPlayerByUserId of a User 66-71 (73); a payload fromString refuses 4.02-4.51 us.
pub const USER_TEXT: f64 = 0.41e-6;
pub const USER_READ: f64 = 0.435e-6;
pub const USER_EQ: f64 = 13.0e-9;
pub const USER_DOMAIN_TYPE: f64 = 19.0e-9;
