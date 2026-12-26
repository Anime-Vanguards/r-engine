//! What the crate `lualib` has of `lua::stubs`, which itself is in `motion`

use super::*;
use crate::dom::in_base::InstanceId;
use mlua::prelude::*;
use std::rc::Rc;
use super::super::raw;

pub(crate) static PROFILE: &str = include_str!("../profile.luau");
/// How the profile's player answers prompts, and its avatar editor (after profile.luau)
pub(crate) static PROMPTS: &str = include_str!("../prompts.luau");
#[doc(hidden)]
pub const RIGS: &str = "r-engine.rigs";

#[doc(hidden)]
pub fn resize_humanoid(lua: &Lua, engine: &Engine, h: InstanceId, initial: bool) -> LuaResult<()> {
    let stubs: LuaTable = lua.named_registry_value(STUBS)?;
    let rigs: LuaTable = stubs.raw_get::<LuaFunction>("Rigs")?.call(())?;
    let sized: Option<bool> = rigs.raw_get::<LuaFunction>("ChangeHeight")?.call((instance_value(lua, engine, h)?, initial))?;
    if !initial && sized == Some(true) {
        crate::services::accessories::scaled(engine, h);
    }
    Ok(())
}

/// The named registry value holding server.luau's R.SetJoinData (a server run's only): what
/// Context.SetJoinData calls to give a player the join data Player:GetJoinData returns
pub const SET_JOIN_DATA: &str = "r-engine.setjoindata";

/// server.luau's R.OnRequest (a server run's only): what Context.OnRequest calls to have a harness answer the requests the
/// server's scripts make of Roblox's services
pub fn on_request(lua: &Lua) -> Option<LuaFunction> {
    lua.named_registry_value::<LuaTable>(STUBS).ok()?.raw_get("OnRequest").ok()?
}

/// The reports the engine's Luau makes, on its `R`:
///
/// - `R.Missing(class, member)`, a script's use: [`Engine::missing`], which raises it in `--unemulated error`. A stub calls it
///   before it yields or answers.
/// - `R.Note(class, member)`, a use the engine makes itself (a join's character load): [`Engine::missing_unprompted`].
/// - `R.Strict`: whether `R.Missing` raises, for a stub that reports late in report mode and must ask before it waits.
#[doc(hidden)]
pub fn set_missing(lua: &Lua, engine: &Rc<Engine>, r: &LuaTable) -> LuaResult<()> {
    let e = engine.clone();
    let strict = engine.options.unemulated == crate::UnemulatedMode::Error;
    let missing = if strict {
        // (an engine function, so the error reaches the script as a string)
        super::super::library_function(lua, "Missing", move |lua, args| {
            let (class_name, member) = <(String, String)>::from_lua_multi(args, lua)?;
            e.missing(lua, &class_name, &member)?;
            Ok(super::super::none())
        })?
    } else {
        super::super::lua_fn(lua, move |lua, (class_name, member): (String, String)| {
            // (report mode: always Ok)
            let _ = e.missing(lua, &class_name, &member);
            Ok(())
        })?
    };
    r.set("Missing", missing)?;
    let e = engine.clone();
    r.set(
        "Note",
        super::super::lua_fn(lua, move |_, (class_name, member): (String, String)| {
            e.missing_unprompted(&class_name, &member);
            Ok(())
        })?,
    )?;
    r.set("Strict", strict)
}

/// The data of a harness's change to the profile (Context.SetClientProfile, after [`set_profile`]), written to the stores a
/// script has got (server.luau R.DataChanged); the stores answer a server run alone
pub fn data_changed(lua: &Lua, patch: &serde_json::Value) -> LuaResult<()> {
    let changed: LuaFunction = lua.named_registry_value::<LuaTable>(STUBS)?.raw_get("DataChanged")?;
    changed.call(lua.to_value(patch)?)
}

/// R.Profile: the client profile's set fields as Luau tables, with its player's `UserId`, when it sets a field the service
/// stubs read ([`crate::client_profile::ClientProfile::read_by_luau`]); else nil, and the stubs answer as without a profile.
#[doc(hidden)]
pub fn profile_table(lua: &Lua, engine: &Engine, profile: &crate::client_profile::ClientProfile) -> LuaResult<LuaValue> {
    if !profile.read_by_luau(engine.options.server()) {
        return Ok(LuaValue::Nil);
    }
    profile_fields(lua, profile)
}

/// [`profile_table`]'s table, whatever the profile sets
fn profile_fields(lua: &Lua, profile: &crate::client_profile::ClientProfile) -> LuaResult<LuaValue> {
    let options = LuaSerializeOptions::new().set_array_metatable(false).serialize_none_to_null(false).serialize_unit_to_null(false);
    let value = lua.to_value_with(&profile.to_json(), options)?;
    if let LuaValue::Table(table) = &value {
        // (its player's id as the engine gives it, set or not; its name too where the profile sets its identity, which the
        // name lookups then answer for it)
        let identity = &profile.identity;
        table.raw_set("UserId", identity.user_id())?;
        if identity != &crate::client_profile::Identity::default() {
            table.raw_set("Name", identity.name())?;
            table.raw_set("DisplayName", identity.display_name())?;
            table.raw_set("HasVerifiedBadge", identity.has_verified_badge == Some(true))?;
        }
    }
    Ok(value)
}

/// The client profile's answers in the stubs (profile.luau, then prompts.luau over what it returns), loaded once into `r` (R): each
/// member they replace is wrapped, found through `Original(Class, Name)`
#[doc(hidden)]
pub fn load_profile(lua: &Lua, engine: &Rc<Engine>, r: &LuaTable) -> LuaResult<()> {
    // (they make no instance: a profile that sets a field loads them and one that sets none does not, so an instance made here,
    // a service looked up at load, would exist in one run and not the other, and every instance after it would take another id)
    let made = engine.state.borrow().dom.created();
    load_profile_scripts(lua, engine, r)?;
    let now = engine.state.borrow().dom.created();
    if now != made {
        return Err(LuaError::runtime(format!(
            "loading the client profile's answers (profile.luau, prompts.luau) made {} instance(s): look a service up where it is used",
            now - made
        )));
    }
    Ok(())
}

/// [`load_profile`]'s loading
fn load_profile_scripts(lua: &Lua, engine: &Rc<Engine>, r: &LuaTable) -> LuaResult<()> {
    let shared = engine.lua.borrow().shared.clone().ok_or_else(|| LuaError::runtime("shared globals"))?;
    let chunk = modules::load_engine_luau_in(lua, engine, PROFILE, "=r-interface.profile", Some(shared.clone()))?;
    let prompts = modules::load_engine_luau_in(lua, engine, PROMPTS, "=r-interface.prompts", Some(shared))?;
    let e = engine.clone();
    let original = super::super::lua_fn(lua, move |_, (class_name, name): (String, String)| {
        let (Some(class), Some(name)) = (e.reflection.class_id(&class_name), e.reflection.name_id(&name)) else { return Ok(LuaValue::Nil) };
        let behaviors = e.behaviors.borrow();
        Ok(match behaviors.find_method(&e.reflection, class, name) {
            Some((_, crate::services::Method::Lua(function))) => LuaValue::Function(function.clone()),
            _ => LuaValue::Nil,
        })
    })?;
    let profiles: LuaTable = crate::cost::engine_luau(lua, chunk)?.call((r.clone(), original.clone()))?;
    crate::cost::engine_luau(lua, prompts)?.call::<()>((r.clone(), original, profiles))?;
    engine.clear_member_cache();
    Ok(())
}

/// The engine's client profile from now on ([`Engine::set_profile`]), and the service stubs' (R.Profile): the profile's
/// answers loaded the first time it sets what they read (profile.luau), and the members it lets answer added
/// (R.ProfileMethods)
pub fn set_profile(lua: &Lua, engine: &Rc<Engine>, profile: crate::client_profile::ClientProfile) -> LuaResult<()> {
    let table = profile_table(lua, engine, &profile)?;
    engine.set_profile(profile);
    if let Ok(r) = lua.named_registry_value::<LuaTable>(STUBS) {
        let read = !table.is_nil();
        r.raw_set("Profile", table)?;
        match r.raw_get::<LuaValue>("ProfileMethods")? {
            LuaValue::Function(methods) => methods.call::<()>(())?,
            _ if read => load_profile(lua, engine, &r)?,
            _ => {}
        }
    }
    engine.clear_member_cache();
    Ok(())
}

/// A player a harness let in with a client profile of its own (Context.Join, services/players.rs join): its answers come from that
/// profile from now on, in Rust ([`Engine::profile_of`]) and in the stubs (R.Joined, by UserId: profile.luau ProfileOfUser), whose
/// profile answers load the first time a profile sets what they read, as for the run's ([`set_profile`])
pub fn add_joined_profile(lua: &Lua, engine: &Rc<Engine>, profile: Rc<crate::client_profile::ClientProfile>) -> LuaResult<()> {
    engine.add_joined_profile(profile.clone());
    if !profile.read_by_luau(engine.options.server()) {
        return Ok(());
    }
    let Ok(r) = lua.named_registry_value::<LuaTable>(STUBS) else { return Ok(()) };
    let joined = match r.raw_get::<LuaValue>("Joined")? {
        LuaValue::Table(joined) => joined,
        _ => {
            let joined = lua.create_table()?;
            r.raw_set("Joined", joined.clone())?;
            joined
        }
    };
    joined.raw_set(profile.identity.user_id(), profile_fields(lua, &profile)?)?;
    match r.raw_get::<LuaValue>("ProfileMethods")? {
        LuaValue::Function(methods) => methods.call::<()>(())?,
        _ => load_profile(lua, engine, &r)?,
    }
    engine.clear_member_cache();
    Ok(())
}

#[doc(hidden)]
pub fn instance_of(value: &LuaValue) -> LuaResult<crate::InstanceId> {
    match value {
        LuaValue::UserData(ud) => raw::instance_of_ud(ud).ok_or_else(|| LuaError::runtime("Instance expected")),
        _ => Err(LuaError::runtime("Instance expected")),
    }
}

/// Asset-bearing HumanoidDescription properties checked by `Rigs.FromDescription`: offline none is loaded.
const DESCRIPTION_ASSETS: &[&str] = &[
    "Head",
    "Torso",
    "LeftArm",
    "RightArm",
    "LeftLeg",
    "RightLeg",
    "Face",
    "Shirt",
    "Pants",
    "GraphicTShirt",
    "ClimbAnimation",
    "FallAnimation",
    "IdleAnimation",
    "JumpAnimation",
    "MoodAnimation",
    "RunAnimation",
    "SwimAnimation",
    "WalkAnimation",
    "HatAccessory",
    "HairAccessory",
    "FaceAccessory",
    "NeckAccessory",
    "ShouldersAccessory",
    "FrontAccessory",
    "BackAccessory",
    "WaistAccessory",
    "AccessoryBlob",
];

/// Registers native helpers for `rigs.luau` and `server.luau` character loads when `R.Rigs()` first runs:
/// - `R.JointUpgraded()` and `R.StarterAvatarSettings()`: read StarterPlayer's rig settings cached by
///   `StarterPlayer.version`, invalidated synchronously on any property write to StarterPlayer.
/// - `R.DescriptionAssets(Description)`: scans pre-interned asset property `NameId`s directly from stored
///   instance properties instead of 27 Luau `RawGet` calls per `CreateHumanoidModelFromDescription`.
#[doc(hidden)]
pub fn install_rig_helpers(lua: &Lua, engine: &Rc<Engine>, stubs: &LuaTable) -> LuaResult<()> {
    let starter_player = crate::services::get_service(engine, engine.world().game, "StarterPlayer")
        .map_err(|_| LuaError::runtime("no StarterPlayer"))?;
    let joint_prop = engine.reflection.name_id("AvatarJointUpgrade_SerializedRollout");
    let rollout_disabled = engine.reflection.enum_item("RolloutState", "Disabled");
    let avatar_prop = engine.reflection.name_id("GameSettingsAvatar");
    let avatar_r6 = engine.reflection.enum_item("GameAvatarType", "R6");
    let appear_prop = engine.reflection.name_id("LoadCharacterAppearance");
    #[derive(Clone, Copy)]
    struct StarterSettings {
        version: u32,
        upgraded: bool,
        r6: bool,
        load_appearance: bool,
    }
    let cache = Rc::new(std::cell::Cell::new(None::<StarterSettings>));
    let read_settings = Rc::new(move |engine: &Engine| -> StarterSettings {
        let state = engine.state.borrow();
        let version = state.dom.at(starter_player).version;
        if let Some(cached) = cache.get()
            && cached.version == version
        {
            return cached;
        }
        let upgraded = match (joint_prop, rollout_disabled) {
            (Some(prop), Some(disabled)) => !matches!(state.dom.raw_get(starter_player, prop), Some(crate::value::Value::EnumItem(item)) if *item == disabled),
            _ => true,
        };
        let r6 = match (avatar_prop, avatar_r6) {
            (Some(prop), Some(r6_item)) => matches!(state.dom.raw_get(starter_player, prop), Some(crate::value::Value::EnumItem(item)) if *item == r6_item),
            _ => false,
        };
        let load_appearance = match appear_prop {
            Some(prop) => !matches!(state.dom.raw_get(starter_player, prop), Some(crate::value::Value::Bool(false))),
            None => true,
        };
        let current = StarterSettings { version, upgraded, r6, load_appearance };
        cache.set(Some(current));
        current
    });
    {
        let (e, read) = (engine.clone(), read_settings.clone());
        stubs.raw_set(
            "JointUpgraded",
            super::super::lua_fn(lua, move |_, ()| Ok(read(&e).upgraded))?,
        )?;
    }
    // R.DefaultAnimate(Template, Rigged6): the default Animate's code, Roblox's (player_scripts.rs), in a run that has the
    // default player scripts; else it holds none
    {
        let e = engine.clone();
        stubs.raw_set(
            "DefaultAnimate",
            super::super::lua_fn(lua, move |_, (script, r6): (LuaValue, bool)| {
                if let Some(source) = crate::player_scripts::animate(&e, r6) {
                    let id = instance_of(&script)?;
                    e.state.borrow_mut().dom.at_mut(id).set_pinned_source(Some(source));
                }
                Ok(())
            })?,
        )?;
    }
    {
        let (e, read) = (engine.clone(), read_settings);
        stubs.raw_set(
            "StarterAvatarSettings",
            super::super::lua_fn(lua, move |_, ()| {
                let s = read(&e);
                Ok((s.r6, s.load_appearance))
            })?,
        )?;
    }
    let assets: Vec<(crate::NameId, &'static str)> = DESCRIPTION_ASSETS
        .iter()
        .filter_map(|&name| engine.reflection.name_id(name).map(|id| (id, name)))
        .collect();
    stubs.raw_set("ModelLevel", crate::cost::MODEL_LEVEL)?;
    let e = engine.clone();
    stubs.raw_set(
        "DescendantCount",
        super::super::lua_fn(lua, move |_, target: LuaValue| {
            let root = instance_of(&target)?;
            let state = e.state.borrow();
            let mut count = 0usize;
            let mut stack: Vec<InstanceId> = state.dom.at(root).children.slice().to_vec();
            while let Some(id) = stack.pop() {
                count += 1;
                let children = state.dom.at(id).children.slice();
                if !children.is_empty() {
                    stack.extend_from_slice(children);
                }
            }
            Ok(count)
        })?,
    )?;
    let e = engine.clone();
    stubs.raw_set(
        "DescriptionAssets",
        super::super::lua_fn(lua, move |lua, target: LuaValue| {
            let id = instance_of(&target)?;
            let state = e.state.borrow();
            let instance = state.dom.at(id);
            if instance.props().is_empty() {
                return Ok(LuaValue::Nil);
            }
            let mut named: Vec<&'static str> = Vec::new();
            for &(prop, name) in &assets {
                let Some(value) = instance.stored(prop) else { continue };
                let empty = match value {
                    crate::value::Value::Nil => true,
                    crate::value::Value::Number(n) => *n == 0.0,
                    crate::value::Value::String(s) => s.is_empty() || s.as_bytes() == b"[]",
                    _ => false,
                };
                if !empty {
                    named.push(name);
                }
            }
            if named.is_empty() {
                Ok(LuaValue::Nil)
            } else {
                Ok(LuaValue::String(lua.create_string(named.join(", "))?))
            }
        })?,
    )?;
    let cframe_prop = engine.reflection.name_id("CFrame");
    let size_prop = crate::reflection::K::Size as crate::NameId;
    let can_collide_prop = engine.reflection.name_id("CanCollide");
    // R.PlaceBox(Model, DirectPartsOnly): world-axis X/Y bounds of a character model's BaseParts from DOM
    // properties directly (avoiding Luau CFrame/Vector3 allocations). When DirectPartsOnly is true, also
    // returns the direct BasePart list and total descendant count for PivotParts / PivotCharge.
    let e = engine.clone();
    stubs.raw_set(
        "PlaceBox",
        super::super::lua_fn(lua, move |lua, (target, direct_only): (LuaValue, bool)| {
            let root = instance_of(&target)?;
            let mut bottom = f64::INFINITY;
            let mut upper = f64::NEG_INFINITY;
            let mut left = f64::INFINITY;
            let mut right = f64::NEG_INFINITY;
            let mut direct_parts: Vec<InstanceId> = Vec::new();
            let mut desc_count = 0usize;
            {
                let mut state = e.state.borrow_mut();
                let reflection = &e.reflection;
                if state.dom.at(root).has(crate::dom::flags::LAZY_PENDING) {
                    crate::project::materialize(&mut state, reflection, root);
                }
                if direct_only {
                    let children = state.dom.at(root).children.slice();
                    let mut stack: Vec<InstanceId> = Vec::with_capacity(children.len() * 2);
                    for &child in children {
                        let inst = state.dom.at(child);
                        if reflection.class(inst.class).flags & crate::reflection::class_flags::BASE_PART != 0 {
                            direct_parts.push(child);
                            if let Some(cf_prop) = cframe_prop {
                                let (x, y, hx, hy) = part_xy_span(&state.dom, inst, cf_prop, size_prop);
                                let (lo_y, hi_y, lo_x, hi_x) = (y - hy, y + hy, x - hx, x + hx);
                                if lo_y < bottom { bottom = lo_y; }
                                if hi_y > upper { upper = hi_y; }
                                if lo_x < left { left = lo_x; }
                                if hi_x > right { right = hi_x; }
                            }
                        }
                        stack.push(child);
                    }
                    while let Some(id) = stack.pop() {
                        desc_count += 1;
                        let kids = state.dom.at(id).children.slice();
                        if !kids.is_empty() {
                            stack.extend_from_slice(kids);
                        }
                    }
                } else {
                    let mut stack: Vec<InstanceId> = state.dom.at(root).children.slice().to_vec();
                    while let Some(id) = stack.pop() {
                        if state.dom.at(id).has(crate::dom::flags::LAZY_PENDING) {
                            crate::project::materialize(&mut state, reflection, id);
                        }
                        let inst = state.dom.at(id);
                        if reflection.class(inst.class).flags & crate::reflection::class_flags::BASE_PART != 0
                            && let Some(cf_prop) = cframe_prop
                        {
                            let (x, y, hx, hy) = part_xy_span(&state.dom, inst, cf_prop, size_prop);
                            let (lo_y, hi_y, lo_x, hi_x) = (y - hy, y + hy, x - hx, x + hx);
                            if lo_y < bottom { bottom = lo_y; }
                            if hi_y > upper { upper = hi_y; }
                            if lo_x < left { left = lo_x; }
                            if hi_x > right { right = hi_x; }
                        }
                        let kids = state.dom.at(id).children.slice();
                        if !kids.is_empty() {
                            stack.extend_from_slice(kids);
                        }
                    }
                }
            }
            let parts = if direct_only {
                let table = lua.create_table_with_capacity(direct_parts.len(), 0)?;
                for id in direct_parts {
                    table.raw_push(instance_value(lua, &e, id)?)?;
                }
                LuaValue::Table(table)
            } else {
                LuaValue::Nil
            };
            Ok((bottom, upper, left, right, parts, desc_count))
        })?,
    )?;
    // R.PlaceLowest(Model, DirectPartsOnly): lowest world-Y point among collidable BaseParts (server.luau Place Centred pass).
    let e = engine.clone();
    stubs.raw_set(
        "PlaceLowest",
        super::super::lua_fn(lua, move |_, (target, direct_only): (LuaValue, bool)| {
            let root = instance_of(&target)?;
            let mut lowest = f64::INFINITY;
            if let (Some(cf_prop), Some(cc_prop)) = (cframe_prop, can_collide_prop) {
                let state = e.state.borrow();
                let reflection = &e.reflection;
                let dom = &state.dom;
                if direct_only {
                    for &child in dom.at(root).children.slice() {
                        let inst = dom.at(child);
                        if reflection.class(inst.class).flags & crate::reflection::class_flags::BASE_PART != 0
                            && matches!(dom.raw_get_of(inst, cc_prop), Some(crate::value::Value::Bool(true)))
                        {
                            let low = part_low_y(dom, inst, cf_prop, size_prop);
                            if low < lowest { lowest = low; }
                        }
                    }
                } else {
                    let mut stack: Vec<InstanceId> = dom.at(root).children.slice().to_vec();
                    while let Some(id) = stack.pop() {
                        let inst = dom.at(id);
                        if reflection.class(inst.class).flags & crate::reflection::class_flags::BASE_PART != 0
                            && matches!(dom.raw_get_of(inst, cc_prop), Some(crate::value::Value::Bool(true)))
                        {
                            let low = part_low_y(dom, inst, cf_prop, size_prop);
                            if low < lowest { lowest = low; }
                        }
                        let kids = inst.children.slice();
                        if !kids.is_empty() {
                            stack.extend_from_slice(kids);
                        }
                    }
                }
            }
            Ok(lowest)
        })?,
    )?;
    // R.PartCount(Model): number of descendant BaseParts without allocating a Luau descendants table.
    let e = engine.clone();
    stubs.raw_set(
        "PartCount",
        super::super::lua_fn(lua, move |_, target: LuaValue| {
            let root = instance_of(&target)?;
            let mut state = e.state.borrow_mut();
            let reflection = &e.reflection;
            if state.dom.at(root).has(crate::dom::flags::LAZY_PENDING) {
                crate::project::materialize(&mut state, reflection, root);
            }
            let mut count = 0usize;
            let mut stack: Vec<InstanceId> = state.dom.at(root).children.slice().to_vec();
            while let Some(id) = stack.pop() {
                if state.dom.at(id).has(crate::dom::flags::LAZY_PENDING) {
                    crate::project::materialize(&mut state, reflection, id);
                }
                let inst = state.dom.at(id);
                if reflection.class(inst.class).flags & crate::reflection::class_flags::BASE_PART != 0 {
                    count += 1;
                }
                let kids = inst.children.slice();
                if !kids.is_empty() {
                    stack.extend_from_slice(kids);
                }
            }
            Ok(count)
        })?,
    )?;
    Ok(())
}

/// World-axis X/Y centre and half-extents of a BasePart from its DOM CFrame and Size, matching server.luau `Place` bit-for-bit.
#[inline]
fn part_xy_span(dom: &crate::dom::Dom, instance: &crate::dom::Instance, cframe_prop: crate::NameId, size_prop: crate::NameId) -> (f64, f64, f64, f64) {
    let (x, y, r00, r01, r02, r10, r11, r12) = match dom.raw_get_of(instance, cframe_prop) {
        Some(crate::value::Value::Dom(v)) => match **v {
            rbx_dom_weak::types::Variant::CFrame(cf) => (
                cf.position.x as f64,
                cf.position.y as f64,
                cf.orientation.x.x as f64,
                cf.orientation.x.y as f64,
                cf.orientation.x.z as f64,
                cf.orientation.y.x as f64,
                cf.orientation.y.y as f64,
                cf.orientation.y.z as f64,
            ),
            _ => (0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0),
        },
        _ => (0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0),
    };
    let (sx, sy, sz) = match dom.raw_get_of(instance, size_prop) {
        Some(crate::value::Value::Vector3(s)) => (s.x as f64, s.y as f64, s.z as f64),
        _ => (0.0, 0.0, 0.0),
    };
    let half_x = (r00.abs() * sx + r01.abs() * sy + r02.abs() * sz) / 2.0;
    let half_y = (r10.abs() * sx + r11.abs() * sy + r12.abs() * sz) / 2.0;
    (x, y, half_x, half_y)
}

/// Lowest world-Y point of a BasePart's world-axis box from its DOM CFrame and Size.
#[inline]
fn part_low_y(dom: &crate::dom::Dom, instance: &crate::dom::Instance, cframe_prop: crate::NameId, size_prop: crate::NameId) -> f64 {
    let (y, r10, r11, r12) = match dom.raw_get_of(instance, cframe_prop) {
        Some(crate::value::Value::Dom(v)) => match **v {
            rbx_dom_weak::types::Variant::CFrame(cf) => (
                cf.position.y as f64,
                cf.orientation.y.x as f64,
                cf.orientation.y.y as f64,
                cf.orientation.y.z as f64,
            ),
            _ => (0.0, 0.0, 1.0, 0.0),
        },
        _ => (0.0, 0.0, 1.0, 0.0),
    };
    let (sx, sy, sz) = match dom.raw_get_of(instance, size_prop) {
        Some(crate::value::Value::Vector3(s)) => (s.x as f64, s.y as f64, s.z as f64),
        _ => (0.0, 0.0, 0.0),
    };
    let half_y = (r10.abs() * sx + r11.abs() * sy + r12.abs() * sz) / 2.0;
    y - half_y
}

/// R.DrawImageTransformed's arguments: the target's pixels, width and combine type's name, the clipped area (x1, y1, x2, y2), the
/// image's pixels, width and height, whether it samples the nearest pixel, and the transform's numbers
#[doc(hidden)]
pub type TransformedDraw = (mlua::Buffer, usize, LuaString, f64, f64, f64, f64, mlua::Buffer, usize, usize, bool, mlua::Variadic<f64>);

/// Runs `draw` over the bytes of the buffer `target` and of `source` (None when the two are one buffer: an image drawn into
/// itself reads what the draw has written). Luau never moves a buffer and the handles keep both alive; nothing here
/// allocates on the VM's heap while the slices are in use.
#[doc(hidden)]
pub fn with_pixels<T>(lua: &Lua, target: &mlua::Buffer, source: &mlua::Buffer, draw: impl FnOnce(&mut [u8], Option<&[u8]>) -> T) -> LuaResult<T> {
    let mut parts = [(0usize, 0usize); 2];
    unsafe {
        lua.exec_raw::<()>((target.clone(), source.clone()), |state| {
            for (index, part) in parts.iter_mut().enumerate() {
                let mut len = 0usize;
                let data = mlua::ffi::lua_tobuffer(state, index as std::ffi::c_int + 1, &mut len);
                *part = (data as usize, if data.is_null() { 0 } else { len });
            }
        })?;
    }
    let [(target_data, target_len), (source_data, source_len)] = parts;
    let target = if target_len == 0 { &mut [][..] } else { unsafe { std::slice::from_raw_parts_mut(target_data as *mut u8, target_len) } };
    let source = (source_data != target_data).then(|| if source_len == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(source_data as *const u8, source_len) } });
    Ok(draw(target, source))
}
