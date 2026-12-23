//! What the crate `motion` has of `world::parts`, which itself is in `world`

use super::*;
use crate::lua::none;
use crate::services::getter;
use crate::services::method;
use glam::Affine3A;
use glam::Vec3;
use mlua::prelude::*;
use std::rc::Rc;

pub fn install(engine: &Rc<Engine>) {
    let reflection = &engine.reflection;
    let name = |text: &str| reflection.name_id(text);
    let class = |text: &str| reflection.class_id(text);
    let (Some(base_part), Some(model), Some(attachment), Some(joint_instance)) = (class("BasePart"), class("Model"), class("Attachment"), class("JointInstance")) else {
        return;
    };
    let mut behaviors = engine.behaviors.borrow_mut();
    // (the Workspace's own BreakJoints and MakeJoints take a list of parts and lack Plugin: lua/capabilities.rs)
    let mut add = |owner: crate::ClassId, text: &str, f: crate::services::MethodFn| {
        if let Some(id) = name(text) {
            behaviors.add_method(owner, id, f);
        }
    };

    add(base_part, "GetRootPart", method(|lua, engine, id, _| {
        let root = joints::shown_root(&mut engine.state.borrow_mut(), &engine.reflection, id);
        Ok(values([match root {
            Some(root) => instance_value(lua, engine, root)?,
            None => LuaValue::Nil,
        }]))
    }));
    add(base_part, "GetConnectedParts", method(|lua, engine, id, args| {
        let recursive = bool_argument(engine, args, 1)?;
        let found = connected(&mut engine.state.borrow_mut(), &engine.reflection, id, recursive);
        charge(engine, found.len() as f64 * crate::cost::CONNECTED_PART);
        list(lua, engine, &found)
    }));
    add(base_part, "GetJoints", method(|lua, engine, id, _| {
        let found = joints_of(&mut engine.state.borrow_mut(), &engine.reflection, id, engine.options.edit_mode());
        charge(engine, found.len() as f64 * crate::cost::JOINT_LISTED);
        list(lua, engine, &found)
    }));
    add(base_part, "GetNoCollisionConstraints", method(|lua, engine, id, _| {
        let found = no_collision_constraints(&mut engine.state.borrow_mut(), &engine.reflection, id);
        charge(engine, found.len() as f64 * crate::cost::JOINT_LISTED);
        list(lua, engine, &found)
    }));
    add(base_part, "IsGrounded", method(|_, engine, id, _| {
        let mut state = engine.state.borrow_mut();
        let root = joints::root_part(&mut state, &engine.reflection, id);
        Ok(values([LuaValue::Boolean(root.is_some_and(|root| joints::is_anchored(&state, root)))]))
    }));
    let cframe = name("CFrame");
    add(base_part, "GetRenderCFrame", method(move |lua, engine, id, _| {
        let value = cframe.and_then(|cframe| engine.state.borrow().dom.raw_get(id, cframe).cloned());
        Ok(values([crate::lua::convert::to_lua(lua, engine, &frame::cframe_value(&frame::affine_of(value.as_ref())))?]))
    }));
    // (MakeJoints: the joints touching faces' surfaces make, measured: joints::make_joints; BreakJoints: the part's rigid joints,
    // measured. The Workspace's lower-case breakJoints and makeJoints are Model's, measured: docs/engine.md "CamelCase")
    for text in ["MakeJoints", "makeJoints"] {
        add(base_part, text, method(|_, engine, id, _| {
            joints::make_joints(engine, id)?;
            Ok(none())
        }));
        add(model, text, method(|_, engine, id, _| {
            joints::make_model_joints(engine, id)?;
            Ok(none())
        }));
    }
    for text in ["BreakJoints", "breakJoints"] {
        add(base_part, text, method(|_, engine, id, _| {
            take_joints(engine, &[id], true);
            Ok(none())
        }));
        add(model, text, method(|_, engine, id, _| {
            take_joints(engine, &model_parts(engine, id), true);
            Ok(none())
        }));
    }
    add(base_part, "CanCollideWith", method(move |_, engine, id, args| {
        // (nil itself: "CanCollideWith expects a BasePart argument.", measured, a 0.747 playing client and a server,
        // tools/parity/probes/argument_checks_emulated.luau)
        let Some(other) = object_argument(args, 1)? else {
            return raise(if args.len() < 2 { "Argument 1 missing or nil" } else { "CanCollideWith expects a BasePart argument." });
        };
        Ok(values([LuaValue::Boolean(can_collide_with(engine, id, other)?)]))
    }));
    add(base_part, "GetClosestPointOnSurface", method(|lua, engine, id, args| {
        let point = vector_argument(engine, args, 1)?;
        let closest = closest_point(engine, id, point);
        vector_value(lua, engine, closest)
    }));
    let resize = method(|lua, engine, id, args| {
        let normal = normal_argument(lua, engine, args, 1)?;
        let delta = int_argument(engine, args, 2)?;
        Ok(values([LuaValue::Boolean(resize_part(engine, id, &normal, delta))]))
    });
    add(base_part, "Resize", resize.clone());
    add(base_part, "resize", resize);

    add(base_part, "GetNetworkOwner", method(move |lua, engine, id, _| {
        if let Some(refused) = ownership_refused(engine, id) {
            return raise(refused);
        }
        let root = owner_root(engine, id);
        let owner = engine.state.borrow().ownership.owner(root);
        Ok(values([match owner {
            Some(owner) if engine.state.borrow().dom.get(owner).is_some() => instance_value(lua, engine, owner)?,
            _ => LuaValue::Nil,
        }]))
    }));
    add(base_part, "GetNetworkOwnershipAuto", method(move |_, engine, id, _| {
        if let Some(refused) = ownership_refused(engine, id) {
            return raise(refused);
        }
        let root = owner_root(engine, id);
        Ok(values([LuaValue::Boolean(engine.state.borrow().ownership.automatic(root))]))
    }));
    let player = class("Player");
    add(base_part, "SetNetworkOwner", method(move |_, engine, id, args| {
        let owner = object_argument(args, 1)?;
        if let Some(refused) = ownership_refused(engine, id) {
            return raise(refused);
        }
        let root = owner_root(engine, id);
        // (an instance that is no Player sets no player: a server takes a Folder without an error)
        let owner = owner.filter(|&owner| player.is_some_and(|player| engine.reflection.class(engine.state.borrow().dom.at(owner).class).is_a(player)));
        // (one of a mechanism's assemblies with no anchored part sets it for all of them: Roblox's documentation, physics/network-ownership)
        let roots = {
            let mut state = engine.state.borrow_mut();
            let roots = mechanism_roots(&mut state, &engine.reflection, id);
            if roots.iter().any(|&root| joints::is_anchored(&state, root)) { vec![root] } else { roots }
        };
        for root in roots {
            engine.state.borrow_mut().ownership.set(root, Some(owner), engine.options.physics);
        }
        if engine.options.physics { super::super::ownership::update(engine); }
        Ok(none())
    }));
    add(base_part, "SetNetworkOwnershipAuto", method(move |_, engine, id, _| {
        if let Some(refused) = ownership_refused(engine, id) {
            return raise(refused);
        }
        let root = owner_root(engine, id);
        engine.state.borrow_mut().ownership.set(root, None, engine.options.physics);
        if engine.options.physics { super::super::ownership::update(engine); }
        Ok(none())
    }));
    add(base_part, "CanSetNetworkOwnership", method(|lua, engine, id, _| match ownership_refused(engine, id) {
        Some(refused) => Ok(values([LuaValue::Boolean(false), LuaValue::String(lua.create_string(refused)?)])),
        None => Ok(values([LuaValue::Boolean(true)])),
    }));

    // Model's persistent players: a server lists those it added and streams the model to them, a client refuses to add one and
    // lists its own player when the server added it (Roblox's documentation, Model:GetPersistentPlayers; loopback/regions.rs)
    add(model, "GetPersistentPlayers", method(|lua, engine, id, _| {
        if engine.options.server() {
            let players = engine.state.borrow().persistent_players.get(&id).cloned().unwrap_or_default();
            return list(lua, engine, &players);
        }
        let own = engine.world().local_player.filter(|_| crate::loopback::is_persistent(engine, id));
        list(lua, engine, own.as_slice())
    }));
    for text in ["AddPersistentPlayer", "RemovePersistentPlayer"] {
        add(model, text, method(move |_, engine, id, args| {
            let Some(player) = object_argument(args, 1)? else {
                return raise("PersistentPerPlayer player not specified.");
            };
            if !engine.options.server() {
                return raise("PersistentPerPlayer API can only be called from the Server.");
            }
            {
                let mut state = engine.state.borrow_mut();
                let players = state.persistent_players.entry(id).or_default();
                players.retain(|&held| held != player);
                if text == "AddPersistentPlayer" {
                    players.push(player);
                }
            }
            crate::loopback::remotes::persistent_changed(engine, id, player, text);
            Ok(none())
        }));
    }

    // Attachment: the old axis methods are the Axis and SecondaryAxis properties; GetConstraints the constraints that name it
    for (text, property) in [("GetAxis", "Axis"), ("GetSecondaryAxis", "SecondaryAxis")] {
        let key = property;
        add(attachment, text, method(move |lua, engine, id, _| {
            let key = LuaValue::String(lua.create_string(key)?);
            Ok(values([crate::lua::instance::get(lua, engine, id, &key)?]))
        }));
    }
    for (text, property) in [("SetAxis", "Axis"), ("SetSecondaryAxis", "SecondaryAxis")] {
        let key = property;
        add(attachment, text, method(move |lua, engine, id, args| {
            vector_argument(engine, args, 1)?;
            let key = LuaValue::String(lua.create_string(key)?);
            crate::lua::instance::assign(lua, engine, id, &key, args.get(1))?;
            Ok(none())
        }));
    }
    add(attachment, "GetConstraints", method(|lua, engine, id, _| {
        let found = attachment_constraints(engine, id);
        charge(engine, found.len() as f64 * crate::cost::JOINT_LISTED);
        list(lua, engine, &found)
    }));

    // Motor:SetDesiredAngle writes DesiredAngle (a float argument)
    if let Some(motor) = class("Motor") {
        add(motor, "SetDesiredAngle", method(|lua, engine, id, args| {
            let angle = camera::float_argument(lua, engine, args, 1)?;
            let key = LuaValue::String(lua.create_string("DesiredAngle")?);
            crate::lua::instance::assign(lua, engine, id, &key, &LuaValue::Number(f64::from(angle)))?;
            Ok(none())
        }));
    }

    if let Some(active_name) = name("Active") {
        let animation = class("AnimationConstraint");
        let kinematic = name("IsKinematic");
        for owner in [Some(joint_instance), class("WeldConstraint"), class("AnimationConstraint"), class("RigidConstraint")].into_iter().flatten() {
            behaviors.add_getter(owner, active_name, getter(move |_, engine, id| {
                let mut state = engine.state.borrow_mut();
                if state.physics.is_some() && Some(owner) == animation && kinematic.is_some_and(|k| state.dom.boolean(id, k) == Some(false)) {
                    // animation_constraints reads false immediately after attachment. Studio 0.751's studio_animation_joint
                    // reads true at frame 2, once the dynamic drive has entered the simulation (a parity run of r-engine
                    // still reads false there: known-server.json).
                    return Ok(LuaValue::Boolean(state.dom.boolean(id, active_name) == Some(true)
                        && joints::solver_pair_active(&mut state, &engine.reflection, id)));
                }
                Ok(LuaValue::Boolean(active(&mut state, &engine.reflection, id)))
            }));
        }
    }
    // AnimationConstraint.Part0 / Part1 / C0 / C1, kinematic or not (Studio 0.751, two sessions of our own automation tool:
    // tools/parity/probes/studio_attachment_reads.luau): each end's part is the BasePart its attachment hangs in, through any Bones between them, and its C the attachment's
    // frame in that part's space (an attachment at -1 in a Bone at 4 reads C1.X 3); with no attachment there, nil and the
    // identity ([`attachment_end`]).
    if let (Some(animation), Some(cframe), true) = (class("AnimationConstraint"), name("CFrame"), animation_reads()) {
        for (part, offset, attachment) in [("Part0", "C0", "Attachment0"), ("Part1", "C1", "Attachment1")] {
            let (Some(part), Some(offset), Some(attachment)) = (name(part), name(offset), name(attachment)) else { continue };
            behaviors.add_getter(animation, part, getter(move |lua, engine, id| {
                let found = attachment_end(&engine.state.borrow(), &engine.reflection, cframe, id, attachment);
                Ok(match found {
                    Some((part, _)) => instance_value(lua, engine, part)?,
                    None => LuaValue::Nil,
                })
            }));
            behaviors.add_getter(animation, offset, getter(move |lua, engine, id| {
                let found = attachment_end(&engine.state.borrow(), &engine.reflection, cframe, id, attachment);
                let local = found.map_or(Affine3A::IDENTITY, |(_, local)| local);
                Ok(crate::lua::convert::to_lua(lua, engine, &frame::cframe_value(&local))?)
            }));
        }
    }
}

/// BasePart:Resize: grows the part on a face ([`resized`]) and answers true, unless in a world the grown part would overlap another
/// part that can collide (the part unchanged, false). A delta of 0 changes nothing and answers false (a Studio 0.751 play test's
/// client and server: studio_base_part_edges, where growing by 1 and shrinking to the least size answer true).
fn resize_part(engine: &Engine, id: InstanceId, normal: &str, delta: f32) -> bool {
    if delta == 0.0 {
        return false;
    }
    let reflection = &engine.reflection;
    let (Some(size_name), Some(cframe_name)) = (reflection.name_id("Size"), reflection.name_id("CFrame")) else { return false };
    let (size, cframe, ball, world) = {
        let state = engine.state.borrow();
        let size = state.dom.raw_get(id, size_name).and_then(frame::vector_of).unwrap_or(Vec3::ONE);
        let cframe = frame::affine_of(state.dom.raw_get(id, cframe_name));
        let ball = reflection
            .name_id("Shape")
            .and_then(|shape| state.dom.raw_get(id, shape))
            .and_then(Value::as_enum)
            .is_some_and(|item| &*reflection.enum_item_info(item).name == "Ball");
        (size, cframe, ball, joints::world_root(&state, reflection, id))
    };
    let (new_size, moved) = resized(size, &cframe, normal, delta, ball);
    if let Some(world) = world
        && box_blocked(engine, world, id, &moved, new_size)
    {
        return false;
    }
    crate::lua::instance::script_set_property(engine, id, size_name, frame::vector_value(new_size));
    crate::lua::instance::script_set_property(engine, id, cframe_name, frame::cframe_value(&moved));
    true
}
