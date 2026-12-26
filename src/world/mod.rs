//! The 3D world: what scripts see of parts, attachments, effects and the Workspace beyond stored
//! properties. Part and attachment CFrame views (Position, Orientation, Rotation, Axis, World*),
//! Workspace.Terrain, BulkMoveTo, the spatial queries (query.rs: Raycast, Blockcast, Spherecast,
//! Shapecast, GetPartBoundsInBox / InRadius, GetPartsInPart, FindPartOnRay*; region.rs: the Region3
//! queries, ArePartsTouchingOthers), the Camera's
//! projections (camera.rs: WorldTo*Point, *PointToRay), and the calls that
//! leave nothing in a property (ParticleEmitter:Emit / Clear, Trail:Clear, Sound:Play / Stop,
//! SoundService:PlayLocalSound), reported to observers as [`WorldEvent`]s (engine::record keeps
//! them). Part of the engine core: no layout, text, export, input or session dependency.
//!
//! Rigid assemblies (joints.rs): parts joined by Welds, Motor6Ds, WeldConstraints and the other rigid
//! joints move together when one of them moves, as Roblox's kinematics move them.
//!
//! Entry point: [`install`] (behaviours, from Engine.Start after the derived views).
//!
//! Fidelity (none of this is Studio-measured yet): the views follow Roblox's documented
//! definitions (Position = CFrame.Position, Orientation = CFrame:ToOrientation() in degrees,
//! Rotation = CFrame:ToEulerAnglesXYZ() in degrees, an attachment's World* = its parent part's
//! CFrame times its own); their change events fire after the CFrame's.

pub use r_engine_kinds::world::aero;
#[doc(hidden)]
pub use r_engine_physics::world::box_cast;
pub mod broadphase {
    pub use r_engine_physics::world::broadphase::*;
}
pub mod camera;
#[doc(hidden)]
pub mod character_mood {
    pub use r_engine_engine::world::character_mood::in_engine;
    pub use r_engine_kinds::world::character_mood::in_kinds;
    #[doc(hidden)]
    pub mod in_world;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::world::character_mood::in_kinds::Bound;
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::world::character_mood::in_engine::Names;
}
#[doc(hidden)]
pub mod default_listener {
    pub use r_engine_kinds::world::default_listener::in_kinds;
    #[doc(hidden)]
    pub mod in_world;
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::in_engine::Engine;
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::value::Value;
}
#[doc(hidden)]
pub mod character_sounds {
    pub use r_engine_engine::world::character_sounds::in_engine;
    pub use r_engine_kinds::world::character_sounds::in_kinds;
}
#[doc(hidden)]
pub mod convex {
    pub use r_engine_solver::world::convex::*;
    pub use r_engine_kinds::world::convex::in_kinds;
    pub use r_engine_kinds::world::convex::in_kinds::sweep_sphere_triangle;
}
#[doc(hidden)]
pub mod camera_fov;
#[doc(hidden)]
pub mod camera_moves;
#[doc(hidden)]
pub mod camera_state;
#[doc(hidden)]
pub mod faces;
pub mod frame;
pub mod gravity {
    #[doc(hidden)]
    pub use r_engine_kinds::world::gravity::compound;
    #[doc(hidden)]
    pub use r_engine_engine::world::gravity::in_engine;
    #[doc(hidden)]
    pub use r_engine_kinds::world::gravity::in_kinds;
    #[doc(hidden)]
    pub use r_engine_physics::world::gravity::in_physics;
    #[doc(hidden)]
    pub use r_engine_solver::world::gravity::in_solver;
    #[doc(hidden)]
    pub mod in_world;
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::reflection::Reflection;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::world::gravity::in_kinds::Setup;
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::in_engine::State;
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::value::Value;
    #[allow(unused_imports)]
    pub(crate) use crate::world::gravity::in_world::{assemblies_changed, part_point};
    #[allow(unused_imports)]
    pub(crate) use crate::world::{frame, joints};
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::world::gravity::in_engine::{part_body, part_local_point};
}
pub use r_engine_solver::world::grid;
pub mod humanoid {
    #[doc(hidden)]
    pub use r_engine_engine::world::humanoid::in_engine;
    #[doc(hidden)]
    pub use r_engine_kinds::world::humanoid::in_kinds;
}
pub mod interact {
    #[doc(hidden)]
    pub use r_engine_kinds::world::interact::in_kinds;
}
pub mod joints {
    pub use r_engine_physics::world::joints::*;
    #[doc(hidden)]
    pub mod in_world;
    #[doc(hidden)]
    pub mod listed {
        pub use r_engine_engine::world::joints::listed::*;
        pub use r_engine_physics::world::joints::listed::in_physics;
        #[allow(unused_imports)]
        pub(crate) use r_engine_physics::world::joints::listed::in_physics::{kind, moved_descendants};
    }
    #[doc(hidden)]
    pub mod unread {
        pub use r_engine_physics::world::joints::unread::*;
        #[allow(unused_imports)]
        pub(crate) use r_engine_engine::world::joints::unread::in_engine::{read_up, read_within};
    }
    pub use crate::world::joints::in_world::{install, property_changed, reparented, move_alone};
    #[allow(unused_imports)]
    pub(crate) use crate::world::joints::in_world::{solver_mass, end_batch, Surfaces, aim, place_written, take_up_at, move_roots, joins_again};
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::world::joints::listed::{CONSTRAINT, Link, inner_links, tree_links};
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::reflection::{ClassId, NameId, Reflection};
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::in_engine::{Engine, Hooks, State};
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::world::joints::in_kinds::{Hang, Kind, step};
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::world::joints::in_engine::{Moves, Setup, Standing, SurfaceJoint, Written, alive, assemblies_of, cframe_of, component, derive_weld, edges, ensure_scanned, held_transform, hold_transform, is_anchored, is_part, note_turning, parts_of, refresh_attached, refresh_centres, setup_of, touches, world_of, world_root};
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::value::Value;
    #[allow(unused_imports)]
    pub(crate) use crate::instance as core;
    #[allow(unused_imports)]
    pub(crate) use crate::world::frame;
}
#[doc(hidden)]
pub mod lift;
#[doc(hidden)]
pub use r_engine_physics::world::round;
#[doc(hidden)]
pub mod model_bounds;
pub mod mouse;
#[doc(hidden)]
pub mod navigation {
    pub use r_engine_kinds::world::navigation::in_kinds;
}
#[doc(hidden)]
pub mod ownership {
    pub use r_engine_engine::world::ownership::in_engine;
    pub use r_engine_kinds::world::ownership::in_kinds;
}
#[doc(hidden)]
pub mod part_sensor;
#[doc(hidden)]
pub mod parts;
pub mod physics {
    pub use r_engine_engine::world::physics::*;
    #[doc(hidden)]
    pub mod body {
        pub use r_engine_solver::world::physics::body::*;
        pub use r_engine_engine::world::physics::body::in_engine;
        pub use r_engine_engine::world::physics::body::in_engine::{MeshFloorInEngine, BodiesInEngine};
    }
    #[doc(hidden)]
    pub mod constraints {
        pub mod animation {
            pub use r_engine_engine::world::physics::constraints::animation::*;
        }
        pub mod articulated {
            pub use r_engine_engine::world::physics::constraints::articulated::*;
            #[doc(hidden)]
            pub mod in_world;
            #[allow(unused_imports)]
            pub(crate) use crate::world::physics::constraints::articulated::in_world::install;
            #[allow(unused_imports)]
            pub(crate) use r_engine_solver::world::physics::constraints::articulated::in_solver::{CLASSES, Kind, rotate_hinge};
            #[allow(unused_imports)]
            pub(crate) use r_engine_engine::in_engine::Engine;
            #[allow(unused_imports)]
            pub(crate) use r_engine_engine::world::physics::constraints::inputs::Keys;
            #[allow(unused_imports)]
            pub(crate) use crate::world::physics::rows;
        }
        pub use r_engine_engine::world::physics::constraints::ball_socket;
        pub mod cylindrical {
            pub use r_engine_engine::world::physics::constraints::cylindrical::*;
        }
        pub mod distance {
            pub use r_engine_engine::world::physics::constraints::distance::*;
            #[doc(hidden)]
            pub mod in_world;
            #[allow(unused_imports)]
            pub(crate) use crate::world::physics::constraints::distance::in_world::reel;
            #[allow(unused_imports)]
            pub(crate) use r_engine_engine::in_engine::Engine;
            #[allow(unused_imports)]
            pub(crate) use r_engine_engine::world::physics::constraints::inputs::Inputs;
            #[allow(unused_imports)]
            pub(crate) use r_engine_solver::world::physics::constraints::distance::in_solver::{REEL, closing};
        }
        pub mod drive {
            pub use r_engine_engine::world::physics::constraints::drive::*;
        }
        pub mod geometry {
            pub use r_engine_engine::world::physics::constraints::geometry::*;
        }
        pub use r_engine_engine::world::physics::constraints::hinge;
        pub mod inputs {
            pub use r_engine_engine::world::physics::constraints::inputs::*;
        }
        pub use r_engine_solver::world::physics::constraints::pivot_pairs;
        pub use r_engine_engine::world::physics::constraints::prismatic;
        pub mod torsion {
            pub use r_engine_engine::world::physics::constraints::torsion::*;
        }
        pub use r_engine_engine::world::physics::constraints::universal;
    }
    #[doc(hidden)]
    pub mod controllers {
        pub use r_engine_engine::world::physics::controllers::in_engine;
        pub use r_engine_kinds::world::physics::controllers::in_kinds;
    }
    #[doc(hidden)]
    pub mod endpoint {
        pub use r_engine_solver::world::physics::endpoint::*;
        pub use r_engine_engine::world::physics::endpoint::in_engine;
    }
    #[doc(hidden)]
    pub mod events {
        pub use r_engine_engine::world::physics::events::in_engine;
        pub use r_engine_kinds::world::physics::events::in_kinds;
        pub use r_engine_physics::world::physics::events::in_physics;
        pub mod reports {
            pub use r_engine_engine::world::physics::events::reports::in_engine;
            pub use r_engine_kinds::world::physics::events::reports::in_kinds;
        }
    }
    #[doc(hidden)]
    pub mod humanoid {
        pub mod activity {
            pub use r_engine_engine::world::physics::humanoid::activity::*;
        }
        pub mod climb {
            pub use r_engine_kinds::world::physics::humanoid::climb::in_kinds;
        }
        pub mod floor {
            pub use r_engine_engine::world::physics::humanoid::floor::in_engine;
            pub use r_engine_kinds::world::physics::humanoid::floor::in_kinds;
        }
        pub use r_engine_engine::world::physics::humanoid::in_engine;
        pub use r_engine_kinds::world::physics::humanoid::in_kinds;
        pub use r_engine_kinds::world::physics::humanoid::motion;
        pub mod scale {
            pub use r_engine_kinds::world::physics::humanoid::scale::in_kinds;
        }
        pub mod seat {
            pub use r_engine_kinds::world::physics::humanoid::seat::in_kinds;
        }
        pub use r_engine_kinds::world::physics::humanoid::steady;
        pub mod translation {
            pub use r_engine_engine::world::physics::humanoid::translation::*;
        }
        pub mod walk {
            pub mod flight {
                pub use r_engine_engine::world::physics::humanoid::walk::flight::*;
            }
            pub use r_engine_engine::world::physics::humanoid::walk::in_engine;
            pub use r_engine_kinds::world::physics::humanoid::walk::in_kinds;
            pub mod mixed {
                pub use r_engine_engine::world::physics::humanoid::walk::mixed::in_engine;
                pub use r_engine_kinds::world::physics::humanoid::walk::mixed::in_kinds;
            }
            pub mod slice {
                pub use r_engine_engine::world::physics::humanoid::walk::slice::*;
            }
            pub use r_engine_kinds::world::physics::humanoid::walk::tick;
        }
    }
    #[doc(hidden)]
    pub use r_engine_physics::world::physics::in_physics;
    pub mod rows {
        pub use r_engine_solver::world::physics::rows::*;
        #[doc(hidden)]
        pub use r_engine_engine::world::physics::rows::in_engine;
        pub use r_engine_engine::world::physics::rows::in_engine::{Step, Source, register, retain_endpoint, retained_parts_at_root, release_endpoint, wake};
        #[doc(hidden)]
        pub use r_engine_engine::world::physics::rows::in_engine::Sources;
    }
    #[doc(hidden)]
    pub mod skateboard {
        pub use r_engine_solver::world::physics::skateboard::*;
        pub use r_engine_engine::world::physics::skateboard::in_engine;
        pub use r_engine_kinds::world::physics::skateboard::in_kinds;
        pub use r_engine_kinds::world::physics::skateboard::in_kinds::Names;
        pub use r_engine_engine::world::physics::skateboard::in_engine::BoardInEngine;
    }
    #[doc(hidden)]
    pub mod summaries {
        pub use r_engine_engine::world::physics::summaries::in_engine;
        pub use r_engine_kinds::world::physics::summaries::in_kinds;
    }
    #[doc(hidden)]
    pub mod terrain {
        pub use r_engine_engine::world::physics::terrain::*;
        #[doc(hidden)]
        pub mod in_world;
        pub use crate::world::physics::terrain::in_world::GroundInWorld;
    }
}
pub mod query {
    pub use r_engine_physics::world::query::*;
}
pub mod sound {
    #[doc(hidden)]
    pub use r_engine_engine::world::sound::in_engine;
    #[doc(hidden)]
    pub use r_engine_kinds::world::sound::in_kinds;
}
#[doc(hidden)]
pub mod sound_rules;
pub mod terrain {
    pub use r_engine_kinds::world::terrain::*;
    #[doc(hidden)]
    pub use r_engine_physics::world::terrain::in_physics;
    #[doc(hidden)]
    pub use r_engine_physics::world::terrain::in_physics::MATERIALS;
    #[allow(unused_imports)]
    pub(crate) use r_engine_physics::world::terrain::in_physics::ray;
}
#[doc(hidden)]
pub mod terrain_saved;
#[doc(hidden)]
pub mod terrain_cells;
#[doc(hidden)]
pub mod terrain_colors;
#[doc(hidden)]
pub mod terrain_surface {
    pub use r_engine_physics::world::terrain_surface::*;
    #[doc(hidden)]
    pub mod in_world;
    pub use crate::world::terrain_surface::in_world::{centre, faces};
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::world::terrain::{CELL, Voxels};
}
pub mod wireframe {
    pub use r_engine_kinds::world::wireframe::*;
    #[doc(hidden)]
    pub mod in_world;
    pub use crate::world::wireframe::in_world::encoded;
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::dom::in_base::InstanceId;
}


use std::rc::Rc;

use glam::{Affine3A, Vec3};
use mlua::prelude::*;

use super::{
    Engine, InstanceId, NameId, State, instance as core, lua::{Args, Flow, convert, raise}, services::MethodFn,
    value::Value,
};

#[doc(hidden)]
pub use r_engine_kinds::world::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::world::in_engine;
#[doc(hidden)]
pub use r_engine_physics::world::in_physics;
pub use in_kinds::{Emission, WorldEvent};
pub(crate) use in_engine::world_root_of;
use in_engine::{hung_from, transformed_cframe};
pub use in_engine::{cframe_name, world_cframe};
pub(crate) use in_physics::objects_arg;
pub use in_physics::{cframe_arg, cframe_of, terrain, vector_arg};

/// Where `emitter` emits from now; None when it is on neither a part nor an attachment (r-object holds
/// such an emitter at the world's origin, as Studio draws one).
pub fn emission(state: &State, engine: &Engine, emitter: InstanceId) -> Option<Emission> {
    let parent = state.dom.parent_of(emitter)?;
    let class = state.dom.at(parent).class;
    if engine.reflection.is_a(class, "BasePart") {
        let part_size = match state.dom.raw_get(parent, crate::K::Size as NameId) {
            Some(Value::Vector3(size)) => Some(Vec3::new(size.x, size.y, size.z)),
            _ => None,
        };
        return Some(Emission { cframe: world_cframe(state, engine, parent), part_size });
    }
    if engine.reflection.is_a(class, "Bone") {
        return Some(Emission { cframe: transformed_world_cframe(state, engine, parent), part_size: None });
    }
    if engine.reflection.is_a(class, "Attachment") {
        return Some(Emission { cframe: world_cframe(state, engine, parent), part_size: None });
    }
    None
}

/// Whether anything observes the world's events (a recorder): what only they read is worked out then.
#[doc(hidden)]
pub fn observed(engine: &Engine) -> bool {
    !engine.hooks.borrow().world_events.is_empty()
}

/// Reports `event` to every observer (Hooks.world_events).
pub fn report(engine: &Engine, event: WorldEvent) {
    let hooks = engine.hooks.borrow();
    if hooks.world_events.is_empty() {
        return;
    }
    let mut state = engine.state.borrow_mut();
    for observer in &hooks.world_events {
        observer(&mut state, &event);
    }
}

/// BulkMoveTo's arguments, checked as a Studio 0.746 playing client checks them before any part moves, from the last to the first
/// (each message measured; the mode, the part list's checks and the names in the casts on 0.748):
/// - The mode, a BulkMoveMode (an item, its name or its value; nil takes FireAllEvents): "Unable to cast string to BulkMoveMode",
///   "Unable to cast KeyCode to BulkMoveMode".
/// - The frame list, an Array: "Argument 2 missing or nil", "Unable to cast CoordinateFrame to Array".
/// - The part list, a list of Instances (objects_arg: "Expected table argument, got userdata" for an Instance; a dictionary is an
///   empty list), each entry cast before the lengths are compared: "Unable to cast value to Object" (each entry before it costs
///   cost.rs LIST_CAST_FAILED).
/// - The lengths: "Length of part list (2) and length of CFrame list (1) do not match."
/// - Each part: "Can only call BulkMoveTo on BaseParts, partList[1] is a Folder."
/// - Each frame: "CFrame list must only contain CFrames, cframeList[1] is a Vector3." (a number "double", as casts name it).
///
/// A nil in the part list leaves its frame unused, and the lists still pair by index. Destroyed parts, parts with no parent
/// and parts outside the Workspace move. The list is read once, its Instances kept with their places and its holes counted, not
/// kept; a call that raises past the casts costs each entry's read (cost.rs BULK_LISTED), and one that moves its holes'
/// (BULK_HOLE), as a client spends them.
#[doc(hidden)]
pub fn bulk_moves(lua: &Lua, engine: &Engine, args: &Args, base_part: Option<crate::ClassId>) -> Result<BulkMoves, Flow> {
    let mode = match args.get(3) {
        LuaValue::Nil => None,
        value => match engine.reflection.enum_id("BulkMoveMode").and_then(|id| convert::coerce_enum_arg(lua, engine, id, value)) {
            Some(item) => Some(item),
            None => return raise(format!("Unable to cast {} to BulkMoveMode", camera::cast_name(engine, value))),
        },
    };
    let cframes = array_arg(engine, args.get(2), 2)?;
    let parts = objects_arg(args, 1)?;
    let count = parts.raw_len();
    let mut listed: Vec<(usize, InstanceId)> = Vec::new();
    for index in 1..=count {
        let part: LuaValue = parts.raw_get(index).map_err(Flow::from)?;
        if part.is_nil() {
            continue;
        }
        match super::lua::instance_id(&part) {
            Some(id) => listed.push((index, id)),
            None => {
                query::charge_query(engine, (index - 1) as f64 * crate::cost::LIST_CAST_FAILED);
                return raise("Unable to cast value to Object");
            }
        }
    }
    let (read, holes) = (count as f64 * crate::cost::BULK_LISTED, count - listed.len());
    let frames = cframes.raw_len();
    if count != frames {
        query::charge_query(engine, read);
        return raise(format!("Length of part list ({count}) and length of CFrame list ({frames}) do not match."));
    }
    let mut moves = Vec::with_capacity(listed.len());
    for (index, id) in listed {
        // (an instance the engine has already freed has nothing to move)
        let Some(class) = engine.state.borrow().dom.get(id).map(|instance| instance.class) else { continue };
        let info = engine.reflection.class(class);
        if !base_part.is_some_and(|base| info.is_a(base)) {
            query::charge_query(engine, read);
            return raise(format!("Can only call BulkMoveTo on BaseParts, partList[{index}] is a {}.", info.name));
        }
        let frame: LuaValue = cframes.raw_get(index).map_err(Flow::from)?;
        let Some(target) = cframe_arg(&frame) else {
            query::charge_query(engine, read);
            return raise(format!("CFrame list must only contain CFrames, cframeList[{index}] is a {}.", camera::cast_name(engine, &frame)));
        };
        moves.push((id, target));
    }
    query::charge_query(engine, crate::cost::BULK_CALL + holes as f64 * crate::cost::BULK_HOLE);
    Ok(BulkMoves { moves, mode })
}

/// What BulkMoveTo was asked: each part's target and the mode it gave (None: the default, FireAllEvents).
#[doc(hidden)]
pub struct BulkMoves {
    #[doc(hidden)]
    pub moves: Vec<(InstanceId, Affine3A)>,
    #[doc(hidden)]
    pub mode: Option<u32>,
}

/// An argument a method takes as an Array: a table keyed 1..n only, or an empty one. Measured: nil "Argument 2 missing or nil", a
/// CFrame "Unable to cast CoordinateFrame to Array", a table with other keys "Unable to cast Dictionary to Array", an Instance
/// "Unable to cast Instance to Array"; every other value named as camera.rs cast_name names it (measured with each kind of value
/// on GetPartsObscuringTarget's points and BulkMoveTo's frame list).
fn array_arg(engine: &Engine, value: &LuaValue, index: usize) -> Result<LuaTable, Flow> {
    match value {
        LuaValue::Nil => raise(format!("Argument {index} missing or nil")),
        LuaValue::Table(table) if table.raw_len() > 0 || table.clone().pairs::<LuaValue, LuaValue>().next().is_none() => Ok(table.clone()),
        LuaValue::Table(_) => raise("Unable to cast Dictionary to Array"),
        other => raise(format!("Unable to cast {} to Array", camera::cast_name(engine, other))),
    }
}

/// The list argument (1) of UnjoinFromOutsiders and JoinToOutsiders: the table [`objects_arg`] takes, its array part read raw, nil
/// holes skipped and any other entry that is no Instance "Unable to cast value to Object" (measured, 0.748 and 0.747), in order,
/// repeats kept (joints.rs walks them once). Each entry read and each hole cost what a playing client spends on them (cost.rs
/// UNJOIN_ENTRY, UNJOIN_HOLE; JoinToOutsiders' read with a mode of None: 0.04 to 0.09 us an entry at 1,000 and 10,000), and each
/// entry before one that raises LIST_CAST_FAILED, as an ignore list's do; the holes are counted, not kept.
#[doc(hidden)]
pub fn joints_list(engine: &Engine, args: &Args) -> Result<Vec<InstanceId>, Flow> {
    let objects = objects_arg(args, 1)?;
    let mut listed = Vec::new();
    let length = objects.raw_len();
    for index in 1..=length {
        let entry: LuaValue = objects.raw_get(index).map_err(Flow::from)?;
        if entry.is_nil() {
            continue;
        }
        let Some(entry) = super::lua::instance_id(&entry) else {
            query::charge_query(engine, (index - 1) as f64 * crate::cost::LIST_CAST_FAILED);
            return raise("Unable to cast value to Object");
        };
        listed.push(entry);
    }
    let holes = length - listed.len();
    query::charge_query(engine, listed.len() as f64 * crate::cost::UNJOIN_ENTRY + holes as f64 * crate::cost::UNJOIN_HOLE);
    Ok(listed)
}

/// An ignore list (GetPartsObscuringTarget's, GetLargestCutoffDistance's): the table [`objects_arg`] takes, its Instances sorted
/// without repeats, nil holes skipped and any other entry that is no Instance "Unable to cast value to Object" (measured, Studio
/// 0.748 and 0.747, tools/parity/probes/camera_cutoff.luau and ignore_list_holes.luau). Each entry read costs what a playing
/// client spends reading it (cost.rs IGNORE_LISTED, IGNORE_HOLE), and each entry before one that raises LIST_CAST_FAILED; the
/// holes are counted, not kept.
pub(super) fn ignore_list(engine: &Engine, args: &Args, index: usize) -> Result<Vec<InstanceId>, Flow> {
    Ok(ordered_ignore_list(engine, args, index)?.ids)
}

/// An ignore list's Instances as [`ignore_list`] reads them, each with its first place among them (the order a client checks
/// them in: camera.rs parts_obscuring), and how many it holds, repeats counted.
#[doc(hidden)]
pub struct IgnoreList {
    #[doc(hidden)]
    pub ids: Vec<InstanceId>,
    #[doc(hidden)]
    pub places: Vec<u32>,
    #[doc(hidden)]
    pub count: usize,
}

#[doc(hidden)]
pub fn ordered_ignore_list(engine: &Engine, args: &Args, index: usize) -> Result<IgnoreList, Flow> {
    let table = objects_arg(args, index)?;
    let (mut pairs, mut holes) = (Vec::new(), 0usize);
    for at in 1..=table.raw_len() {
        let item: LuaValue = table.raw_get(at).map_err(Flow::from)?;
        if item.is_nil() {
            holes += 1;
            continue;
        }
        match super::lua::instance_id(&item) {
            Some(id) => pairs.push((id, pairs.len() as u32)),
            None => {
                query::charge_query(engine, (at - 1) as f64 * crate::cost::LIST_CAST_FAILED);
                return raise("Unable to cast value to Object");
            }
        }
    }
    let count = pairs.len();
    query::charge_query(engine, count as f64 * crate::cost::IGNORE_LISTED + holes as f64 * crate::cost::IGNORE_HOLE);
    // (each instance once, at its first place)
    pairs.sort_unstable();
    pairs.dedup_by_key(|(id, _)| *id);
    let (ids, places) = pairs.into_iter().unzip();
    Ok(IgnoreList { ids, places, count })
}

/// A Bone's world CFrame with the animation applied (Bone.TransformedWorldCFrame): its parent's
/// (a parent bone's own TransformedWorldCFrame, so a chain carries its parents' animation: [`hung_from`]) times
/// CFrame * Transform. WorldCFrame stays the un-transformed reference (Bone's documentation).
pub fn transformed_world_cframe(state: &State, engine: &Engine, id: InstanceId) -> Affine3A {
    let local = transformed_cframe(state, engine, id);
    hung_from(state, engine, id) * local
}

/// Sets a CFrame property through RawSet (its change events and observers run).
#[doc(hidden)]
pub fn set_cframe(engine: &Engine, id: InstanceId, transform: &Affine3A) {
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    // (no whole turn of an attachment: `store_turned`)
    state.secondary_refused = None;
    core::raw_set(&mut state, &engine.reflection, &hooks, id, cframe_name(engine), frame::cframe_value(transform));
}

/// Stores what frame::attachment_store gives for a whole turn of an attachment: where its SecondaryAxis step left the frame as it was,
/// the events leave that axis out
#[doc(hidden)]
pub fn store_turned(state: &mut State, reflection: &crate::reflection::Reflection, hooks: &crate::Hooks, id: InstanceId, cframe: NameId, (stored, kept): (Affine3A, bool)) {
    state.secondary_refused = kept.then(|| (id, frame::from_affine(&stored)));
    core::raw_set(state, reflection, hooks, id, cframe, frame::cframe_value(&stored));
    // (it was for these events alone, which nobody may have listened to)
    state.secondary_refused = None;
}

#[doc(hidden)]
pub fn read_position(t: &Affine3A) -> Value {
    frame::vector_value(frame::translation(t))
}

#[doc(hidden)]
pub fn write_position(t: &Affine3A, value: &Value) -> Option<Affine3A> {
    Some(frame::with_translation(t, frame::vector_of(value)?))
}

#[doc(hidden)]
pub fn read_orientation(t: &Affine3A) -> Value {
    frame::vector_value(frame::orientation(&t.matrix3.into()))
}

#[doc(hidden)]
pub fn write_orientation(t: &Affine3A, value: &Value) -> Option<Affine3A> {
    Some(Affine3A::from_mat3_translation(frame::from_orientation(frame::vector_of(value)?), frame::translation(t)))
}

#[doc(hidden)]
pub fn read_rotation(t: &Affine3A) -> Value {
    frame::vector_value(frame::rotation_xyz(&t.matrix3.into()))
}

/// A part's Orientation and Rotation: to the thousandth of a degree (frame::part_degrees)
#[doc(hidden)]
pub fn read_part_orientation(t: &Affine3A) -> Value {
    frame::vector_value(frame::part_degrees(frame::orientation(&t.matrix3.into())))
}

#[doc(hidden)]
pub fn read_part_rotation(t: &Affine3A) -> Value {
    frame::vector_value(frame::part_degrees(frame::rotation_xyz(&t.matrix3.into())))
}

#[doc(hidden)]
pub fn write_rotation(t: &Affine3A, value: &Value) -> Option<Affine3A> {
    Some(Affine3A::from_mat3_translation(frame::from_rotation_xyz(frame::vector_of(value)?), frame::translation(t)))
}

#[doc(hidden)]
pub fn read_axis(t: &Affine3A) -> Value {
    frame::vector_value(Vec3::from(t.matrix3.x_axis))
}

#[doc(hidden)]
pub fn write_axis(t: &Affine3A, value: &Value) -> Option<Affine3A> {
    Some(frame::with_axis(t, frame::vector_of(value)?))
}

#[doc(hidden)]
pub fn write_primary_axis(t: &Affine3A, value: &Value) -> Option<Affine3A> {
    Some(frame::with_primary_axis(t, frame::vector_of(value)?))
}

#[doc(hidden)]
pub fn read_secondary_axis(t: &Affine3A) -> Value {
    frame::vector_value(Vec3::from(t.matrix3.y_axis))
}

#[doc(hidden)]
pub fn write_secondary_axis(t: &Affine3A, value: &Value) -> Option<Affine3A> {
    Some(frame::with_secondary_axis(t, frame::vector_of(value)?))
}

/// An AlignOrientation's SecondaryAxis (frame::with_goal_secondary_axis)
#[doc(hidden)]
pub fn write_goal_secondary_axis(t: &Affine3A, value: &Value) -> Option<Affine3A> {
    Some(frame::with_goal_secondary_axis(t, frame::vector_of(value)?))
}

#[doc(hidden)]
pub fn write_cframe(_: &Affine3A, value: &Value) -> Option<Affine3A> {
    cframe_of(value)
}

#[doc(hidden)]
pub fn read_cframe(t: &Affine3A) -> Value {
    frame::cframe_value(t)
}

#[doc(hidden)]
pub fn method(f: impl Fn(&Lua, &Rc<Engine>, InstanceId, &Args) -> Result<LuaMultiValue, Flow> + 'static) -> MethodFn {
    Rc::new(f)
}

/// The dom keeps each instance's home from here on (dom.rs Dom::home): its nearest WorldRoot or JointsService ancestor, where
/// [`world_root_of`] and joints.rs read which world a part or a joint is in without walking up to it.
#[doc(hidden)]
pub fn keep_homes(engine: &Engine) {
    let reflection = &engine.reflection;
    let (Some(world_root), joints_service) = (reflection.class_id("WorldRoot"), reflection.class_id("JointsService")) else {
        return;
    };
    let homes = reflection.classes.iter().enumerate().map(|(class, info)| info.is_a(world_root) || joints_service.is_some_and(|service| service as usize == class)).collect();
    let mut state = engine.state.borrow_mut();
    state.dom.keep_homes(homes);
    // (what a WorldModel's change log follows below an instance that leaves its world: its index's parts, world/broadphase.rs)
    if let (Some(base_part), Some(terrain)) = (reflection.class_id("BasePart"), reflection.class_id("Terrain")) {
        let parts = reflection.classes.iter().map(|info| info.is_a(base_part) && !info.is_a(terrain)).collect();
        state.dom.keep_logged_classes(parts);
    }
    // (what no spatial index reads, the queries modelling no collision groups (query.rs): a write of either logs no part, in the
    // Workspace's log or a WorldModel's, from the start)
    state.dom.keep_unread(["CollisionGroup", "CollisionGroupId"].into_iter().filter_map(|name| reflection.name_id(name)).collect());
}

/// Whether the live instance `id` is in the Workspace (dom.rs Dom::is_descendant_of_home) and how many WorldModels are above it (the
/// homes above it but the Workspace or JointsService at their top: cost.rs world_levels), from what the dom keeps above its home
/// (dom.rs Dom::homes_above): one lookup however deep it is and however many WorldModels are nested above it.
#[doc(hidden)]
pub fn placement(dom: &crate::dom::Dom, reflection: &super::Reflection, workspace: InstanceId, id: InstanceId) -> (bool, u32) {
    let placed = dom.is_descendant_of_home(id, workspace);
    let above = dom.homes_above(id);
    let levels = match above.top {
        Some(top) if !placed && reflection.is_a(dom.at(top).class, "WorldModel") => above.homes,
        Some(_) => above.homes - 1,
        None => 0,
    };
    (placed, levels)
}
