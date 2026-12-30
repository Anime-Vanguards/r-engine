//! What the crate `services` has of `cost`, which itself is in `base`

use super::{DATA_MODEL_WRITE, Place, measured_whole, part_in_data_model};
use crate::{ClassId, Reflection};

/// A playing client's class search, before reading the class name and walking the parents. Stored
/// calls start here. A direct namecall took another 3 to 4 ns in Studio (docs/engine.md, walk670).
pub const ANCESTOR_CLASS: f64 = 35e-9;
pub const ANCESTOR_WHICH: f64 = ANCESTOR_CLASS + 1.5e-9;

/// Removing the attributes from three otherwise unchanged templates saved a median 0.592 us per
/// key in Studio, across first and repeated copies. Count the keys on the resulting instances.
pub const CLONE_ATTRIBUTE: f64 = 0.60e-6;

/// One Folder in a playing client's script clone. On 0.751, reading all 217 names just before
/// the copy changed its time by +3.7 and -3.1 us across two clients. Include the read here.
pub const CLONE_FOLDER: f64 = 1.13e-6;

/// Extra time copying one of the measured GUI classes in a playing client's script.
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
    47e-6 + source.len() as f64 * 0.417e-9 + module_tokens(source) as f64 * 169e-9
}

fn module_tokens(mut text: &[u8]) -> usize {
    // Both block comments and long literals use a matching number of equals signs.
    fn long(text: &[u8]) -> Option<&[u8]> {
        let body = text.strip_prefix(b"[")?;
        let equals = body.iter().take_while(|&&c| c == b'=').count();
        let mut rest = body[equals..].strip_prefix(b"[")?;
        while let Some(at) = rest.iter().position(|&c| c == b']') {
            rest = &rest[at + 1..];
            if rest.get(equals) == Some(&b']') && rest.starts_with(&body[..equals]) {
                return Some(&rest[equals + 1..]);
            }
        }
        Some(&[])
    }

    let mut count = 0;
    while let Some((&c, tail)) = text.split_first() {
        if c.is_ascii_whitespace() {
            text = tail;
            continue;
        }
        if let Some(comment) = text.strip_prefix(b"--") {
            text = long(comment).unwrap_or_else(|| comment.iter().position(|&b| b == b'\n').map_or(&[][..], |n| &comment[n + 1..]));
            continue;
        }
        count += 1;
        if let Some(rest) = long(text) {
            text = rest;
        } else if matches!(c, b'\'' | b'"' | b'`') {
            text = tail;
            while let Some((&next, rest)) = text.split_first() {
                text = rest;
                if next == c {
                    break;
                }
                if next == b'\\' && !text.is_empty() {
                    text = &text[1..];
                }
            }
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let n = tail.iter().take_while(|&&b| b.is_ascii_alphanumeric() || b == b'_').count();
            text = &tail[n..];
        } else if c.is_ascii_digit() || c == b'.' && tail.first().is_some_and(u8::is_ascii_digit) {
            // Valid input only, after compilation. A sign belongs to a decimal exponent.
            let decimal = !matches!(text, [b'0', b'x' | b'X' | b'b' | b'B', ..]);
            let mut n = 1;
            while let Some(&next) = text.get(n) {
                if !(next.is_ascii_alphanumeric() || matches!(next, b'.' | b'_')
                    || decimal && matches!(next, b'+' | b'-') && matches!(text[n - 1], b'e' | b'E'))
                {
                    break;
                }
                n += 1;
            }
            text = &text[n..];
        } else {
            let n = match text {
                [b'.', b'.', b'.' | b'=', ..] | [b'/', b'/', b'=', ..] => 3,
                [b'.', b'.', ..] | [b':', b':', ..] | [b'-', b'>', ..] | [b'/', b'/', ..] => 2,
                [b'~' | b'+' | b'*' | b'/' | b'%' | b'^' | b'<' | b'>' | b'=' | b'-', b'=', ..] => 2,
                _ => 1,
            };
            text = &text[n..];
        }
    }
    count
}
