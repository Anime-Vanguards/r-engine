//! The `world` operations compiled in `r-engine`.

use super::*;
use glam::Vec3;
use crate::luau::prelude::*;
use std::rc::Rc;
use super::super::lua::none;
use super::super::lua::values;

/// Installs the world's behaviours (after Derived.Install, which owns the view table).
pub fn install(engine: &Rc<Engine>) {
    // Parts: Position, Orientation and Rotation are views of CFrame (writing one moves the part
    // without its assembly)
    cframe_view(engine, "BasePart", "Position", read_position, write_position, true);
    cframe_view(engine, "BasePart", "Orientation", read_part_orientation, write_orientation, true);
    cframe_view(engine, "BasePart", "Rotation", read_part_rotation, write_rotation, true);
    // Attachments: the same of their own CFrame, plus the axes
    cframe_view(engine, "Attachment", "Position", read_position, write_position, false);
    turned_view(engine, "Orientation", read_orientation, write_orientation);
    turned_view(engine, "Rotation", read_rotation, write_rotation);
    cframe_view(engine, "Attachment", "Axis", read_axis, write_axis, false);
    cframe_view(engine, "Attachment", "SecondaryAxis", read_secondary_axis, write_secondary_axis, false);
    world_member(engine, "WorldCFrame", read_cframe, Some(write_cframe));
    world_member(engine, "WorldPosition", read_position, Some(write_position));
    // WorldOrientation takes the cross of the two world axes as its third column. Turning the local
    // third column gives different last digits under a rotated part (studio_property_corners.luau).
    world_member(engine, "WorldOrientation", |t| frame::vector_value(frame::orientation(&frame::goal_rotation(t))), Some(write_orientation));
    world_member(engine, "WorldRotation", read_rotation, None);
    world_member(engine, "WorldAxis", read_axis, Some(write_axis));
    world_member(engine, "WorldSecondaryAxis", read_secondary_axis, Some(write_secondary_axis));
    bone_member(engine, "TransformedCFrame", transformed_cframe);
    grip_view(engine, "GripPos", frame::translation, frame::with_translation);
    grip_view(engine, "GripRight", |grip| Vec3::from(grip.matrix3.x_axis), frame::with_grip_right);
    grip_view(engine, "GripUp", |grip| Vec3::from(grip.matrix3.y_axis), frame::with_grip_up);
    grip_view(engine, "GripForward", |grip| -Vec3::from(grip.matrix3.z_axis), frame::with_grip_forward);
    bone_member(engine, "TransformedWorldCFrame", transformed_world_cframe);

    let reflection = engine.reflection.clone();
    let mut behaviors = engine.behaviors.borrow_mut();

    // ParticleEmitter:Emit(count = 16) / Clear(), Trail:Clear(): nothing is simulated, they are reported
    if let (Some(emitter), Some(emit), Some(clear)) = (reflection.class_id("ParticleEmitter"), name(engine, "Emit"), name(engine, "Clear")) {
        behaviors.add_method(emitter, emit, method(|_, engine, id, args| {
            let count = match args.get(1) {
                LuaValue::Nil => 16.0,
                _ => args.number(1).unwrap_or(16.0),
            };
            // (the frame's first Emit runs the engine's code for it cold, and an emitter the frame had not touched (the namecall's
            // touch said) is read cold: cost.rs Path::Emit, EMIT_COLD)
            {
                let state = engine.state.borrow();
                let mut touched = state.sched.touched.borrow_mut();
                touched.count(|ops| ops.emits += 1);
                let class = state.dom.at(id).class;
                let cold = touched.first_path(crate::startup::cost::Path::Emit)
                    + if touched.take_last_cold() { touched.cold(crate::startup::cost::EMIT_COLD, crate::startup::cost::ColdKey::Instance(id.index, class)) } else { 0.0 };
                drop(touched);
                state.sched.charge(cold);
                crate::startup::boundary::add_cost(cold);
            }
            let from = if observed(engine) { emission(&engine.state.borrow(), engine, id) } else { None };
            report(engine, WorldEvent::Emit { emitter: id, count, from });
            Ok(none())
        }));
        behaviors.add_method(emitter, clear, method(|_, engine, id, _| {
            report(engine, WorldEvent::Clear { instance: id });
            Ok(none())
        }));
    }
    if let (Some(trail), Some(clear)) = (reflection.class_id("Trail"), name(engine, "Clear")) {
        behaviors.add_method(trail, clear, method(|_, engine, id, _| {
            report(engine, WorldEvent::Clear { instance: id });
            Ok(none())
        }));
    }

    // Workspace.Terrain: its Terrain child, made when first asked for
    if let (Some(workspace), Some(member)) = (reflection.class_id("Workspace"), name(engine, "Terrain")) {
        behaviors.add_getter(workspace, member, Rc::new(move |lua, engine, id| match terrain(engine, id) {
            Some(found) => Ok(super::super::lua::instance_value(lua, engine, found)?),
            None => Ok(LuaValue::Nil),
        }));
    }

    // Terrain:CountCells(): r-engine's Terrain holds no voxels (measured on a Studio 0.747 playing client and server:
    // empty Terrain returns 0 and ignores extra arguments; wrong/missing self raises "Expected ':' not '.' calling
    // member function CountCells", tools/parity/probes/selection_terrain.luau).
    if let (Some(terrain_class), Some(count_cells)) = (reflection.class_id("Terrain"), name(engine, "CountCells")) {
        behaviors.add_method(terrain_class, count_cells, method(|_, _, _, _| Ok(values([LuaValue::Number(0.0)]))));
    }

    // Workspace:BulkMoveTo(parts, cframes, mode): each part's CFrame, with its events, once the lists pass a client's checks
    // (bulk_moves)
    if let (Some(world_root), Some(bulk)) = (reflection.class_id("WorldRoot"), name(engine, "BulkMoveTo")) {
        let base_part = reflection.class_id("BasePart");
        behaviors.add_method(world_root, bulk, method(move |lua, engine, _, args| {
            let BulkMoves { moves, mode } = bulk_moves(lua, engine, args, base_part)?;
            // The default mode fires every event.
            // (and how many changes each move counts for the children beside a MeshPart a part holds: cost.rs mesh_siblings, one with
            // FireCFrameChanged, a CFrame write's with every event)
            let cframe_only = mode.is_some_and(|item| &*engine.reflection.enum_item_info(item).name == "FireCFrameChanged");
            let (each, changes) = if cframe_only {
                (crate::startup::cost::BULK_MOVED, 1)
            } else {
                (crate::startup::cost::BULK_MOVED_ALL_EVENTS, crate::startup::cost::part_changes("CFrame", false))
            };
            let studio = engine.options.studio && !engine.options.edit_mode() && !engine.options.server();
            let (moved, mut fixed) = if cframe_only { crate::startup::cost::STUDIO_BULK_FAST } else { crate::startup::cost::STUDIO_BULK_ALL };
            // (the frame's first BulkMoveTo runs the engine's code for it cold, and a part the frame had not touched is read cold with
            // the emitters it carries, one the frame before touched too for less: cost.rs Path::BulkMove, BULK_COLD_PART, BULK_AGAIN_CALL)
            let mut cold = engine.state.borrow().sched.touched.borrow_mut().first_path(crate::startup::cost::Path::BulkMove);
            // (its moves carry their assemblies but pay nothing for the joints between assemblies: cost.rs JOINT_ACROSS; lowered when
            // the guard drops, a panic in a move included)
            let moving = joints::bulk_moving(&engine.state, cframe_only);
            let mut again = false;
            let cframe = cframe_name(engine);
            for (id, target) in moves {
                // (a part stores the rotation as a client does: frame::stored_rotation, measured through BulkMoveTo too)
                let target = frame::stored_transform(&target);
                // (a part given the CFrame it has costs a client the look alone: cost.rs BULK_KEPT)
                let kept = frame::affine_of(engine.state.borrow().dom.raw_get(id, cframe)) == target;
                {
                    let state = engine.state.borrow();
                    let mut touched = state.sched.touched.borrow_mut();
                    touched.count(|ops| ops.bulk_moved += 1);
                    let last = touched.mark_moved(id.index);
                    if last != crate::startup::cost::LastTouch::ThisFrame {
                        let mut extra = if last == crate::startup::cost::LastTouch::Earlier {
                            crate::startup::cost::BULK_COLD_PART
                        } else if kept {
                            crate::startup::cost::BULK_AGAIN_KEPT
                        } else {
                            crate::startup::cost::BULK_AGAIN_MOVED
                        };
                        // (the call's own share, once; BULK_COLD_PART holds it, measured by calls on 8 parts)
                        if last == crate::startup::cost::LastTouch::FrameBefore {
                            if !again {
                                again = true;
                                extra += crate::startup::cost::BULK_AGAIN_CALL;
                            }
                        } else {
                            for node in state.dom.descendants(id) {
                                if touched.is_emitter(state.dom.at(node).class) {
                                    extra += crate::startup::cost::BULK_COLD_EMITTER;
                                }
                            }
                        }
                        cold += touched.cold(extra, crate::startup::cost::ColdKey::Instance(id.index, state.dom.at(id).class));
                    }
                }
                let version = engine.state.borrow().dom.at(id).version;
                set_cframe(engine, id, &target);
                let state = engine.state.borrow();
                let part = state.dom.at(id);
                let siblings = if part.version == version { 0 } else { crate::startup::lua::instance::mesh_siblings(engine, &state, part.class, id) };
                let own = if kept {
                    crate::startup::cost::BULK_KEPT
                } else if studio && &*engine.reflection.class(part.class).name == "Part" && state.dom.is_descendant_of(id, engine.world().workspace) {
                    moved + std::mem::take(&mut fixed)
                } else {
                    each
                };
                let price = own + crate::startup::cost::mesh_siblings(siblings, changes);
                state.sched.charge(price);
                drop(state);
                // (booked to the call, so a boundary profile shows what BulkMoveTo's parts cost)
                crate::startup::boundary::add_cost(price);
            }
            drop(moving);
            if cold > 0.0 {
                engine.state.borrow().sched.charge(cold);
                crate::startup::boundary::add_cost(cold);
            }
            Ok(none())
        }));
    }
    // Workspace:UnjoinFromOutsiders(objects): the list is checked as an ignore list is (objects_arg; an entry that is no Instance
    // "Unable to cast value to Object", nil holes skipped, measured on 0.748), every entry before any joint goes (joints.rs; the
    // list's price: joints_list)
    if let (Some(workspace), Some(member)) = (reflection.class_id("Workspace"), name(engine, "UnjoinFromOutsiders")) {
        behaviors.add_method(workspace, member, method(|_, engine, id, args| {
            let listed = joints_list(engine, args)?;
            joints::unjoin_from_outsiders(engine, id, &listed)?;
            Ok(none())
        }));
    }
    // Workspace:JoinToOutsiders(objects, jointType) (a playing client and its server alike, Roblox 0.747: tools/parity/probes/
    // join_to_outsiders.luau): the mode is cast first, as an enum argument is (JointCreationMode: an item, an item's exact name, a
    // number cut toward zero to an item's value, so 0.5 and -0.5 are All, 1.5 Surface, 2.9 None, and 3, -1, NaN and infinities are
    // refused; nil or none "Argument 2 missing or nil", anything else "Unable to cast <what it is> to JointCreationMode", named as
    // a cast names it: camera::cast_name), then the list, as UnjoinFromOutsiders reads it, a mode of None too, which then makes
    // nothing. All and Surface do the same (joints.rs join_to_outsiders: the surfaces make no difference)
    if let (Some(workspace), Some(member), Some(modes)) = (reflection.class_id("Workspace"), name(engine, "JoinToOutsiders"), reflection.enum_id("JointCreationMode")) {
        behaviors.add_method(workspace, member, method(move |lua, engine, id, args| {
            let value = args.get(2);
            if value.is_nil() {
                return raise("Argument 2 missing or nil");
            }
            let cut = match value {
                LuaValue::Number(number) => LuaValue::Number(number.trunc()),
                other => other.clone(),
            };
            let Some(mode) = super::super::lua::convert::coerce_enum(lua, engine, modes, &cut) else {
                return raise(format!("Unable to cast {} to JointCreationMode", camera::cast_name(engine, value)));
            };
            let listed = joints_list(engine, args)?;
            query::charge_query(engine, crate::startup::cost::JOIN_CAST);
            joints::joins_again(engine, id);
            if &*engine.reflection.enum_item_info(mode).name != "None" {
                joints::join_to_outsiders(engine, id, &listed)?;
            }
            Ok(none())
        }));
    }
    drop(behaviors);
    broadphase::install(engine);
    query::install(engine);
    region::install(engine);
    terrain::install(engine);
    terrain_cells::install(engine);
    terrain_colors::install(engine);
    camera::install(engine);
    mouse::install(engine);
    interact::install(engine);
    keep_homes(engine);
    joints::install(engine);
    gravity::install(engine);
    let sensor = part_sensor::install(engine);
    physics::movers::in_motion::install_properties(engine);
    if engine.options.physics && !engine.options.edit_mode() {
        let before = engine.hooks.borrow().named_property_hook_count();
        physics::install(engine, sensor);
        engine.hooks.borrow_mut().mark_physics_present_hooks_from(before);
    } else if !engine.options.physics {
        physics::install_without_physics(engine);
    }
    parts::install(engine);
    let before_humanoid = engine.hooks.borrow().named_property_hook_count();
    humanoid::install(engine);
    if let Some(cframe) = engine.reflection.name_id("CFrame") {
        engine.hooks.borrow_mut().mark_quiet_cframe_hooks_from(before_humanoid, cframe);
    }
    // (Sounds: loads, lengths and playback, Play / Pause / Resume / Stop and SoundService:PlayLocalSound included)
    sound::install(engine);
    engine.clear_member_cache();
}
