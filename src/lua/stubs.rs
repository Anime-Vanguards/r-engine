//! Loads the Luau service stubs (`services.luau`) with the engine primitives they use.

use std::rc::Rc;

use crate::luau::prelude::*;

use super::{
    Flow, convert, enum_item_value, instance::{set_parent, set_property}, instance_value, modules, signal_value,
    types,
};
use crate::startup::{Engine, instance as core, signal::SignalId, value::Str};
use super::arguments::in_anim::SignatureInAnim as _;

#[doc(hidden)]
pub use r_engine_kinds::lua::stubs::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::playback::lua::stubs::in_sound;
#[doc(hidden)]
pub use r_engine_engine::dispatch::lua::stubs::in_services;
#[doc(hidden)]
pub use r_engine_lualib::lua::stubs::in_lualib;
use r_engine_lualib::lua::stubs::scale_to;
use in_kinds::LOG_ERROR_TEXTS;
pub use in_kinds::{log_error_texts, take_log_error_context, uncaught_log_error};
pub(crate) use in_sound::STUBS;
pub use in_services::auto_load;
pub(crate) use in_lualib::set_missing;
use in_lualib::{RIGS, install_rig_helpers, instance_of, load_profile, profile_table, with_pixels};
pub use in_lualib::{SET_JOIN_DATA, add_joined_profile, data_changed, on_request, set_profile};

// Warmup and loading must see the same addresses (modules::engine_key).
#[doc(hidden)]
pub static SERVICES: &str = include_str!("services.luau");
#[doc(hidden)]
pub static SERVER: &str = include_str!("server.luau");
/// The avatar rigs (both sides; R.Rigs loads them at a run's first rig)
#[doc(hidden)]
pub static RIGS_SOURCE: &str = include_str!("rigs.luau");

fn cached_clip(lua: &Lua, engine: &Engine, uri: &str, sequences: bool) -> LuaResult<(LuaValue, Option<String>, bool)> {
    if let Err(message) = crate::startup::animation::source::in_services::validate_provider(engine, uri) {
        return Ok((LuaValue::Nil, Some(message), false));
    }
    match crate::startup::animation::source::in_services::request_copy(engine, uri, sequences) {
        Some((copy, waiting)) => Ok((instance_value(lua, engine, copy)?, None, waiting)),
        None => Ok((LuaValue::Nil, None, false)),
    }
}

/// Signals of the ConfigSnapshots scripts were given (server.luau), oldest first, each let go of at the first
/// [`SnapshotSignals::sweep`] after nothing can hear it fire any more. Nothing here holds a value of one or a snapshot.
///
/// - Their UpdateAvailables, which one write fires all: kept for a connected handler or a waiting thread, which the signal's store
///   holds by itself, and for a script that could still connect, since it holds the signal's value or the snapshot, which holds that
///   value. The collector takes the values no script has ([`super::raw::signal_userdata`] is a weak cache).
/// - In a list of their own, the keys' GetValueChangedSignals, which only their snapshot's Refresh fires: kept for as long as a script
///   can call it, then gone with their connections and waits (as in Studio) and with the value a script may still hold.
#[derive(Default)]
struct SnapshotSignals {
    signals: Vec<SignalId>,
    /// A key's signal: by its number, what Refresh fires it through, held weakly
    owners: Option<LuaTable>,
    /// How many there are when the next one sweeps first: twice those the last sweep left, so a server that asks for a config again
    /// and again and sets nothing holds no more than that
    due: usize,
}

impl SnapshotSignals {
    /// Another signal, `name` to scripts and `label` to diagnostics, of `owner`
    fn add(&mut self, lua: &Lua, engine: &Rc<Engine>, name: &[u8], label: &str, owner: Option<&LuaValue>) -> LuaResult<LuaValue> {
        if self.signals.len() >= self.due {
            self.sweep(engine)?;
        }
        let signal = engine.state.borrow_mut().signals.create_labelled(Str::new(name), label.into());
        self.signals.push(signal);
        if let (Some(owners), Some(owner)) = (&self.owners, owner) {
            owners.raw_put(signal as i64 + 1, owner.clone())?;
        }
        signal_value(lua, engine, signal)
    }

    /// Lets go of the signals nothing can hear any more
    fn sweep(&mut self, engine: &Engine) -> LuaResult<()> {
        let handlers = |signal| engine.state.borrow().signals.has_handlers(signal);
        match &self.owners {
            None => sweep_signals(engine, &mut self.signals, |signal| {
                Ok(super::raw::signal_userdata(engine, signal)?.is_some_and(|value| value.is_nil()) && !handlers(signal))
            })?,
            Some(owners) => {
                // (what its last Refresh fired may still be to run, which the signal's end would disconnect: it goes at a later sweep)
                let queued: rustc_hash::FxHashSet<SignalId> = engine.state.borrow().sched.queued_signals().collect();
                sweep_signals(engine, &mut self.signals, |signal| {
                    let gone = owners.raw_lookup(signal as i64 + 1)?.is_nil() && !(queued.contains(&signal) && handlers(signal));
                    if gone {
                        super::raw::forget_signal(engine, signal)?;
                    }
                    Ok(gone)
                })?;
            }
        }
        self.due = (self.signals.len() * 2).max(16);
        Ok(())
    }
}

/// Frees those of `signals` that are `gone`, their connections and waits with them. Each is looked up before the first is freed, so an
/// error (no room for a value on the stack) leaves them all, to be fired and swept again.
#[doc(hidden)]
pub fn sweep_signals(engine: &Engine, signals: &mut Vec<SignalId>, gone: impl FnMut(SignalId) -> LuaResult<bool>) -> LuaResult<()> {
    let mut gone = signals.iter().copied().map(gone).collect::<LuaResult<Vec<bool>>>()?.into_iter();
    let store = &mut engine.state.borrow_mut().signals;
    signals.retain(|&signal| {
        let gone = gone.next() == Some(true);
        if gone {
            store.free_collected(signal);
        }
        !gone
    });
    Ok(())
}

/// `R.NewUpdateSignal()`, another snapshot's UpdateAvailable, `R.NewChangedSignal(Key, Owner)`, its signal of a key, which goes once
/// nothing holds the table Owner, and `R.FireUpdateSignals()`, which fires each UpdateAvailable, the newest snapshot's first
/// (measured: tools/parity/probes/loopback/config_testing_values.luau)
fn snapshot_signals(lua: &Lua, engine: &Rc<Engine>, r: &LuaTable) -> LuaResult<()> {
    let (owners, weak) = (lua.create_table()?, lua.create_table()?);
    weak.raw_put("__mode", "v")?;
    owners.set_metatable(Some(&weak))?;
    let [updates, changes] = [None, Some(owners)].map(|owners| Rc::new(std::cell::RefCell::new(SnapshotSignals { owners, ..Default::default() })));
    let (e, all) = (engine.clone(), updates.clone());
    r.put("NewUpdateSignal", lua.create_scalar(c"", move |lua, _| all.borrow_mut().add(lua, &e, b"UpdateAvailable", "UpdateAvailable", None))?)?;
    // (named by the key, measured, and labelled without it: a label "Studio.ThemeChanged" is an event a game script may not connect to)
    let (e, all) = (engine.clone(), changes.clone());
    r.put("NewChangedSignal", lua.create_scalar(c"", move |lua, input| {
        let key = LuaValue::argument::<LuaString>(input, 0)?;
        let name = [&*key.bytes()?, b"Changed"].concat();
        all.borrow_mut().add(lua, &e, &name, "ConfigSnapshot.GetValueChangedSignal", input.get(1))
    })?)?;
    let e = engine.clone();
    r.put("FireUpdateSignals", lua.create_action(c"", move |_, _| {
        // (the value is written by now, so every snapshot hears of it, swept or not: the next write sweeps again)
        let _ = changes.borrow_mut().sweep(&e);
        let mut updates = updates.borrow_mut();
        let _ = updates.sweep(&e);
        let mut state = e.state.borrow_mut();
        for &signal in updates.signals.iter().rev() {
            core::fire(&mut state, signal, Vec::new());
        }
        Ok(())
    })?)
}

pub fn load(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let r = lua.create_table()?;
    if engine.options.physics { r.put("HumanoidPhysics", true)?; }
    let e = engine.clone();
    r.put(
        "Method",
        lua.create_action(c"", move |_, input| {
            let class_name = LuaValue::argument::<String>(input, 0)?;
            let name = LuaValue::argument::<String>(input, 1)?;
            let function = LuaValue::argument::<LuaFunction>(input, 2)?;
            let (Some(class), Some(name)) = (e.reflection.class_id(&class_name), e.reflection.name_id(&name)) else {
                return Ok(());
            };
            let mut behaviors = e.behaviors.borrow_mut();
            // (a host layer's own method stays)
            if !behaviors.add_lua_method(class, name, function) {
                return Ok(());
            }
            if super::arguments::is_checked_stand_in(&e, &e.reflection.class(class).name, e.reflection.name(name)) {
                behaviors.check_arguments(class, name);
            }
            // (a Luau behaviour of a method a game script may not call refuses such code first: lua/capabilities.rs EMULATED)
            if super::capabilities::EMULATED.contains(&(class_name.as_str(), e.reflection.name(name))) {
                behaviors.guard(class, name);
            }
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "Getter",
        lua.create_action(c"", move |_, input| {
            let class_name = LuaValue::argument::<String>(input, 0)?;
            let name = LuaValue::argument::<String>(input, 1)?;
            let function = LuaValue::argument::<LuaFunction>(input, 2)?;
            let (Some(class), Some(name)) = (e.reflection.class_id(&class_name), e.reflection.name_id(&name)) else {
                return Ok(());
            };
            e.behaviors.borrow_mut().add_lua_getter(
                class,
                name,
                Rc::new(move |lua, engine, id| Ok(function.call_one(&[instance_value(lua, engine, id)?])?)),
            );
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put(
        // a setter that first passes the assigned value through `filter(instance, value)` (which may
        // swap it), then assigns what it returns as the property's own setter does (a derived view's,
        // engine::derived: a Content view of a string asset id), else as a plain assignment (coerced,
        // notified); with `shown_only`, a filter that only drops an EditableImage the property shows, asked for the instances
        // R.ShowsImage named only
        "ContentSetter",
        lua.create_action(c"", move |_, input| {
            let class_name = LuaValue::argument::<String>(input, 0)?;
            let name = LuaValue::argument::<String>(input, 1)?;
            let filter = LuaValue::argument::<LuaFunction>(input, 2)?;
            let shown_only = LuaValue::argument::<Option<bool>>(input, 3)?;
            let (Some(class), Some(name)) = (e.reflection.class_id(&class_name), e.reflection.name_id(&name)) else {
                return Ok(());
            };
            let Some(info) = e.reflection.class_property(class, name).cloned() else { return Ok(()) };
            let previous = e.behaviors.borrow().find_setter(&e.reflection, class, name).cloned();
            e.behaviors.borrow_mut().add_setter(
                class,
                name,
                Rc::new(move |lua, engine, id, value| {
                    // (a value the property refuses reaches no filter)
                    convert::coerce(lua, engine, &info, &value)?;
                    let asked = shown_only != Some(true) || engine.lua.borrow().shows_image.contains(&id);
                    let value = match if asked { filter.call_one(&[instance_value(lua, engine, id)?, value]) } else { Ok(value) } {
                        Ok(value) => value,
                        // (a filter that refuses the value raises its text, which the script sees as the property's own error)
                        Err(LuaError::Raised(LuaValue::String(message))) => return super::raise(message.to_string_lossy()),
                        Err(error) => return Err(error.into()),
                    };
                    if let Some(previous) = &previous {
                        return previous(lua, engine, id, value);
                    }
                    let coerced = convert::coerce(lua, engine, &info, &value)?;
                    set_property(engine, id, name, coerced);
                    Ok(())
                }),
            );
            // (a member resolved before now cached it without the setter)
            e.clear_member_cache();
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put(
        // a getter that passes what the property's own getter answers (a derived view's, else the stored value) through
        // `filter(instance, value)` and answers what it returns (an EditableImage's Content read back: lua/services.luau), for
        // the instances R.ShowsImage named only: every other's value is answered as it is
        "ContentGetter",
        lua.create_action(c"", move |_, input| {
            let class_name = LuaValue::argument::<String>(input, 0)?;
            let name = LuaValue::argument::<String>(input, 1)?;
            let filter = LuaValue::argument::<LuaFunction>(input, 2)?;
            let (Some(class), Some(name)) = (e.reflection.class_id(&class_name), e.reflection.name_id(&name)) else {
                return Ok(());
            };
            let previous = e.behaviors.borrow().find_getter(&e.reflection, class, name).cloned();
            e.behaviors.borrow_mut().add_getter(
                class,
                name,
                Rc::new(move |lua, engine, id| {
                    let value = match &previous {
                        Some(previous) => previous(lua, engine, id)?,
                        None => super::instance::read_property(lua, engine, id, name)?,
                    };
                    if !engine.lua.borrow().shows_image.contains(&id) {
                        return Ok(value);
                    }
                    Ok(filter.call_one(&[instance_value(lua, engine, id)?, value])?)
                }),
            );
            e.clear_member_cache();
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "Create",
        lua.create_scalar(c"", move |lua, input| {
            let class_name = LuaValue::argument::<String>(input, 0)?;
            let class = e.reflection.class_id(&class_name).ok_or_else(|| LuaError::message(format!("Unable to create an Instance of type \"{class_name}\"")))?;
            let id = core::create(&mut e.state.borrow_mut(), &e.reflection, class);
            instance_value(lua, &e, id)
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "RawSet",
        // (`mode`: true for a silent store, "unsignalled" for one scripts get no Changed event of but the recorder sees, as
        // an engine-computed value: instance::raw_set_unsignalled)
        lua.create_scalar(c"", move |_, input| {
            let target = input.first().cloned().unwrap_or_default();
            let name = LuaValue::argument::<String>(input, 1)?;
            let value = input.get(2).cloned().unwrap_or_default();
            let mode = input.get(3).cloned().unwrap_or_default();
            let id = instance_of(&target)?;
            let Some(name) = e.reflection.name_id(&name) else { return Ok(false) };
            let value = convert::from_lua(&value);
            let hooks = e.hooks.borrow();
            let mut state = e.state.borrow_mut();
            Ok(match mode {
                LuaValue::String(text) if text.bytes()?.as_ref() == b"unsignalled" => core::raw_set_unsignalled(&mut state, &e.reflection, &hooks, id, name, value),
                LuaValue::Nil | LuaValue::Boolean(false) => core::raw_set(&mut state, &e.reflection, &hooks, id, name, value),
                _ => core::raw_set_silent(&mut state, &e.reflection, id, name, value),
            })
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "WriteBodyScale",
        lua.create_action(c"", move |_, input| {
            let value = input.first().cloned().unwrap_or_default();
            let scale = LuaValue::argument::<f64>(input, 1)?;
            crate::startup::world::humanoid::write_body_scale(&e, instance_of(&value)?, scale);
            Ok(())
        })?,
    )?;
    // (an adornment's lines go with its instance: a game that draws new ones each frame would keep them all)
    engine.hooks.borrow_mut().instance_freed.push(Box::new(|state, id| state.wireframes.clear(id)));
    // WireframeHandleAdornment:AddLine, AddLines and AddPath (`joined`: "pairs", "path" or "loop"; the points as x, y, z each), AddText
    // and Clear: world/wireframe.rs
    let e = engine.clone();
    r.put(
        "WireframeAdd",
        lua.create_action(c"", move |_, input| {
            let target = input.first().cloned().unwrap_or_default();
            let flat = LuaValue::argument::<Vec<f32>>(input, 1)?;
            let joined = LuaValue::argument::<LuaString>(input, 2)?;
            let red = LuaValue::argument::<f32>(input, 3)?;
            let green = LuaValue::argument::<f32>(input, 4)?;
            let blue = LuaValue::argument::<f32>(input, 5)?;
            let transparency = LuaValue::argument::<f32>(input, 6)?;
            let thickness = LuaValue::argument::<f32>(input, 7)?;
            let id = instance_of(&target)?;
            let joined = match &*joined.bytes().expect("live string") {
                b"path" => crate::startup::world::wireframe::Joined::Path,
                b"loop" => crate::startup::world::wireframe::Joined::Loop,
                _ => crate::startup::world::wireframe::Joined::Pairs,
            };
            let points: Vec<[f32; 3]> = flat.chunks_exact(3).map(|point| [point[0], point[1], point[2]]).collect();
            e.state.borrow_mut().wireframes.add_lines(id, &points, joined, [red, green, blue], transparency, thickness);
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "WireframeText",
        lua.create_action(c"", move |_, input| {
            let target = input.first().cloned().unwrap_or_default();
            let x = LuaValue::argument::<f32>(input, 1)?;
            let y = LuaValue::argument::<f32>(input, 2)?;
            let z = LuaValue::argument::<f32>(input, 3)?;
            let text = LuaValue::argument::<String>(input, 4)?;
            let size = LuaValue::argument::<f64>(input, 5)?;
            let red = LuaValue::argument::<f32>(input, 6)?;
            let green = LuaValue::argument::<f32>(input, 7)?;
            let blue = LuaValue::argument::<f32>(input, 8)?;
            let transparency = LuaValue::argument::<f32>(input, 9)?;
            let id = instance_of(&target)?;
            let text = crate::startup::world::wireframe::Text { at: [x, y, z], text, size: size as i32, color: [red, green, blue], transparency };
            e.state.borrow_mut().wireframes.add_text(id, text);
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "WireframeClear",
        lua.create_action(c"", move |_, input| {
            let target = input.first().cloned().unwrap_or_default();
            let id = instance_of(&target)?;
            e.state.borrow_mut().wireframes.clear(id);
            Ok(())
        })?,
    )?;
    // what services.luau keeps of an EditableImage or of an instance that shows one (ImageData), and of the values a script gives an
    // instance (a CustomEvent's, a HapticEffect's waveform, a listener): the table made for it, nil without one, or a new one where
    // `make`. It is the instance's, by its slot, and lives until the collector frees the instance (raw.rs
    // forget): a userdata goes sooner, once no script holds it, while the DataModel or a Content still holds the instance
    // (measured, editable_image_kept.luau: an EditableImage only a Content, an ImageLabel or a Decal holds keeps its pixels with
    // every reference to them collected)
    let kept = lua.create_table()?;
    engine.lua.borrow_mut().kept = Some(kept.clone());
    let e = engine.clone();
    r.put(
        "Kept",
        lua.create_scalar(c"", move |lua, input| {
            let target = input.first().cloned().unwrap_or_default();
            let make = LuaValue::argument::<Option<bool>>(input, 1)?;
            // (a method called with `.` on another value: a table of the call's own)
            let id = super::instance_id(&target);
            if let Some(id) = id.filter(|id| e.lua.borrow().keeps.contains(id)) {
                return kept.raw_lookup(id.index as i64 + 1);
            }
            if make != Some(true) {
                return Ok(LuaValue::Nil);
            }
            let made = lua.create_table()?;
            if let Some(id) = id {
                kept.raw_put(id.index as i64 + 1, &made)?;
                e.lua.borrow_mut().keeps.insert(id);
            }
            Ok(LuaValue::Table(made))
        })?,
    )?;
    // how many bytes of pixels are kept of an EditableImage: enough of them in images no script holds make a collection due (raw.rs)
    let e = engine.clone();
    r.put(
        "PixelBytes",
        lua.create_action(c"", move |_, input| {
            let target = input.first().cloned().unwrap_or_default();
            let bytes = LuaValue::argument::<usize>(input, 1)?;
            if let Some(id) = super::instance_id(&target) {
                super::raw::set_pixel_bytes(&e, id, bytes);
            }
            Ok(())
        })?,
    )?;
    // an instance one of whose properties shows an EditableImage (services.luau): its slot, by which R.ShowingAt answers it again
    // while it lives (another that shows one and has the slot since, or nil)
    let e = engine.clone();
    r.put(
        "ShowsImage",
        lua.create_scalar(c"", move |_, input| {
            let target = input.first().cloned().unwrap_or_default();
            let id = instance_of(&target)?;
            e.lua.borrow_mut().shows_image.insert(id);
            Ok(id.index)
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "ShowingAt",
        lua.create_scalar(c"", move |lua, input| {
            let slot = LuaValue::argument::<u32>(input, 0)?;
            let found = e.state.borrow().dom.id_at_slot(slot).filter(|id| e.lua.borrow().shows_image.contains(id));
            match found {
                Some(id) => instance_value(lua, &e, id),
                None => Ok(LuaValue::Nil),
            }
        })?,
    )?;
    // an instance's slot, by which services.luau names one it must not hold (a CustomEvent's receivers), and the instance that has a
    // slot now, or nil: another's once the first is freed, which the caller looks at
    r.put("Slot", lua.create_scalar(c"", |_, input| {
        let target = input.first().cloned().unwrap_or_default();
        Ok(instance_of(&target)?.index)
    })?)?;
    let e = engine.clone();
    r.put(
        "AtSlot",
        lua.create_scalar(c"", move |lua, input| {
            let slot = LuaValue::argument::<u32>(input, 0)?;
            let found = e.state.borrow().dom.id_at_slot(slot);
            match found {
                Some(id) => instance_value(lua, &e, id),
                None => Ok(LuaValue::Nil),
            }
        })?,
    )?;
    // what the engine's Luau does for a CustomEvent or a CustomEventReceiver that leaves the DataModel (events_leave), given at a run's
    // first attached receiver
    let e = engine.clone();
    r.put(
        "OnEventLeaves",
        lua.create_action(c"", move |_, input| {
            let hook = LuaValue::argument::<LuaFunction>(input, 0)?;
            e.lua.borrow_mut().event_leaves = Some(hook);
            Ok(())
        })?,
    )?;
    // what the engine's Luau does for a clone of an instance it keeps something of: (template, copy), for each a clone copies
    // (kept_cloned)
    let e = engine.clone();
    r.put(
        "OnKeptClone",
        lua.create_action(c"", move |_, input| {
            let hook = LuaValue::argument::<LuaFunction>(input, 0)?;
            e.lua.borrow_mut().kept_clone = Some(hook);
            Ok(())
        })?,
    )?;
    // MaterialService:GetMaterialVariant: the variant that counts for a name and a material's name (derived.rs counting_variant)
    let e = engine.clone();
    r.put(
        "CountingVariant",
        lua.create_scalar(c"", move |lua, input| {
            let service = input.first().cloned().unwrap_or_default();
            let name = LuaValue::argument::<LuaString>(input, 1)?;
            let material = LuaValue::argument::<String>(input, 2)?;
            let service = instance_of(&service)?;
            let (Some(names), Some(material)) = (crate::startup::derived::VariantNames::of(&e.reflection), e.reflection.enum_item("Material", &material)) else { return Ok(LuaValue::Nil) };
            let found = crate::startup::derived::counting_variant(&e.state.borrow().dom, &names, service, &name.bytes().expect("live string"), material);
            match found {
                Some(id) => instance_value(lua, &e, id),
                None => Ok(LuaValue::Nil),
            }
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "RawGet",
        // (`stored_only`: nil unless the instance holds a value, never the class default)
        lua.create_scalar(c"", move |lua, input| {
            let target = input.first().cloned().unwrap_or_default();
            let name = LuaValue::argument::<String>(input, 1)?;
            let stored_only = LuaValue::argument::<Option<bool>>(input, 2)?;
            let id = instance_of(&target)?;
            let Some(name) = e.reflection.name_id(&name) else { return Ok(LuaValue::Nil) };
            let value = {
                let state = e.state.borrow();
                if stored_only == Some(true) {
                    state.dom.at(id).stored(name).filter(|value| !matches!(value, crate::startup::value::Value::Nil)).cloned()
                } else {
                    state.dom.raw_get(id, name).cloned()
                }
            };
            match value {
                Some(value) => convert::to_lua(lua, &e, &value),
                None => Ok(LuaValue::Nil),
            }
        })?,
    )?;
    // an instance's event fired from the engine's Luau, its values as a property holds them (a table as it is): HumanoidDescription's
    // EmotesChanged and EquippedEmotesChanged (services.luau)
    let e = engine.clone();
    r.put(
        "FireEvent",
        lua.create_action(c"", move |_, input| {
            let target = input.first().cloned().unwrap_or_default();
            let name = LuaValue::argument::<String>(input, 1)?;
            let values = input.iter().skip(2).cloned().collect::<LuaMultiValue>();
            let id = instance_of(&target)?;
            let Some(name) = e.reflection.name_id(&name) else { return Ok(()) };
            let values = values.iter().map(convert::from_lua).collect();
            core::fire_event(&mut e.state.borrow_mut(), id, name, values);
            Ok(())
        })?,
    )?;
    // a connection to a signal nothing fires: what DragDetector:AddConstraintFunction returns (services.luau)
    let e = engine.clone();
    r.put("Connection", lua.create_scalar(c"", move |lua, _| super::stand_ins::connection(lua, &e, super::types::new_signal(&e, "AddConstraintFunction")))?)?;
    // an error of a script's function that the engine's Luau called
    let e = engine.clone();
    r.put(
        "ScriptError",
        lua.create_action(c"", move |_, input| {
            let message = input.first().cloned().unwrap_or_default();
            e.output("error", LuaError::Raised(message).to_string(), None);
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put("InLoopback", lua.create_scalar(c"", move |_, _| Ok(e.loopback.borrow().is_some()))?)?;
    // (Player:RequestStreamAroundAsync's place, on a server: world/gravity.rs request_focus)
    let e = engine.clone();
    r.put(
        "StreamAround",
        lua.create_action(c"", move |_, input| {
            let player = input.first().cloned().unwrap_or_default();
            let at = input.get(1).cloned().unwrap_or_default();
            if let crate::startup::Value::Vector3(at) = convert::from_lua(&at) {
                crate::startup::world::gravity::request_focus(&e, instance_of(&player)?, glam::Vec3::new(at.x, at.y, at.z));
            }
            Ok(())
        })?,
    )?;
    // (Player:GetCameraState's three values, none for a player whose camera this side doesn't know: world/camera_state.rs)
    let e = engine.clone();
    r.put(
        "CameraState",
        lua.create_function(c"", move |lua, input| {
            let player = input.first().cloned().unwrap_or_default();
            let Some(camera) = crate::startup::world::camera_state::of(&e, instance_of(&player)?) else { return Ok(LuaMultiValue::new()) };
            let (x, y) = camera.viewport;
            Ok(LuaMultiValue::from(vec![
                convert::to_lua(lua, &e, &crate::startup::Value::Dom(std::rc::Rc::new(camera.cframe.into())))?,
                LuaValue::Number(f64::from(camera.field_of_view)),
                convert::to_lua(lua, &e, &crate::startup::Value::Vector2(rbx_dom_weak::types::Vector2::new(x, y)))?,
            ]))
        })?,
    )?;
    // (an event of a player that its client fires too: a loopback pair's server sends it there; loopback/remotes.rs fire_on_client)
    let e = engine.clone();
    r.put(
        "FireOnClient",
        lua.create_action(c"", move |_, input| {
            let player = input.first().cloned().unwrap_or_default();
            let name = LuaValue::argument::<String>(input, 1)?;
            let values = input.iter().skip(2).cloned().collect::<LuaMultiValue>();
            let player = instance_of(&player)?;
            let Some(name) = e.reflection.name_id(&name) else { return Ok(()) };
            crate::startup::loopback::remotes::fire_on_client(&e, player, name, values.iter().map(convert::from_lua).collect());
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "Children",
        lua.create_scalar(c"", move |lua, input| {
            let target = input.first().cloned().unwrap_or_default();
            let id = instance_of(&target)?;
            // (a lazily imported bundle instance's children are made first, as GetChildren makes them)
            if e.state.borrow().dom.at(id).has(crate::startup::dom::flags::LAZY_PENDING) {
                crate::startup::project::materialize_lazy(&mut e.state.borrow_mut(), &e.reflection, id);
            }
            let children = e.state.borrow().dom.at(id).children.to_vec();
            let table = lua.create_table_with_capacity(children.len(), 0)?;
            for child in children {
                table.raw_push(&instance_value(lua, &e, child)?)?;
            }
            Ok(table)
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "SetParent",
        lua.create_action(c"", move |_, input| {
            let child = input.first().cloned().unwrap_or_default();
            let parent = input.get(1).cloned().unwrap_or_default();
            let child = instance_of(&child)?;
            let parent = if parent.is_nil() { None } else { Some(instance_of(&parent)?) };
            set_parent(&e, child, parent).map_err(|_| LuaError::message("SetParent failed"))
        })?,
    )?;
    // Player:Kick on a server (server.luau): the player leaves about a second on (services/players.rs kick)
    let e = engine.clone();
    r.put(
        "Kick",
        lua.create_action(c"", move |_, input| {
            let player = input.first().cloned().unwrap_or_default();
            let player = instance_of(&player)?;
            crate::startup::services::players::kick(&mut e.state.borrow_mut(), player);
            Ok(())
        })?,
    )?;
    // Player:Kick on a client (services.luau): its connection closing (loopback/mod.rs kicked_itself)
    let e = engine.clone();
    r.put(
        "CloseConnection",
        lua.create_action(c"", move |_, _| {
            crate::startup::loopback::kicked_itself(&e);
            Ok(())
        })?,
    )?;
    // Player:LoadCharacter on a server (server.luau): the built character becomes the player's, in a load's order of events
    // (services/players.rs load_character)
    let e = engine.clone();
    r.put(
        "SpawnCharacter",
        lua.create_action(c"", move |_, input| {
            let player = input.first().cloned().unwrap_or_default();
            let model = input.get(1).cloned().unwrap_or_default();
            let appearance = LuaValue::argument::<bool>(input, 2)?;
            let on_spawn = LuaValue::argument::<bool>(input, 3)?;
            let (player, model) = (instance_of(&player)?, instance_of(&model)?);
            crate::startup::services::players::load_character(&e, player, model, appearance, on_spawn);
            Ok(())
        })?,
    )?;
    // InsertService:LoadAsset / LoadAssetVersion and AssetService:LoadAssetAsync on a server (server.luau): the asset's root
    // instances as the asset worker downloads it (project/model_assets.rs load_asset), else nil and why
    let e = engine.clone();
    r.put(
        "LoadAssetFile",
        lua.create_function(c"", move |lua, input| {
            use crate::luau::Scalar;
            let (v0, v1) = (|| -> LuaResult<_> {
                let kind = LuaValue::argument::<String>(input, 0)?;
                let id = LuaValue::argument::<f64>(input, 1)?;
                #[cfg(feature = "bundles")]
                let loaded = crate::startup::project::model_assets::load_asset(&e, &kind, id);
                #[cfg(not(feature = "bundles"))]
                let loaded: Result<Vec<crate::startup::InstanceId>, String> = {
                    let _ = (&e, &kind, id);
                    Err("this build downloads no assets".into())
                };
                match loaded {
                    Ok(roots) => {
                        let list = lua.create_table()?;
                        for (index, root) in roots.into_iter().enumerate() {
                            list.raw_put(index + 1, crate::startup::lua::instance_value(lua, &e, root)?)?;
                        }
                        Ok((LuaValue::Table(list), LuaValue::Nil))
                    }
                    Err(why) => Ok((LuaValue::Nil, LuaValue::String(lua.create_string(&why)?))),
                }
            })()?;
            Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?]))
        })?,
    )?;
    // R.WaitFrameStart: server.luau's character load waits for the next frame's start (lua/globals.rs wait_frame_start)
    r.put("WaitFrameStart", super::globals::wait_frame_start(lua, engine)?)?;
    // The SpawnLocations under the Workspace, in its preorder (server.luau LoadCharacter picks among them).
    let spawn_class = engine.reflection.class_id("SpawnLocation");
    let e = engine.clone();
    r.put(
        "SpawnLocations",
        lua.create_scalar(c"", move |lua, _| {
            let mut found: Vec<crate::startup::InstanceId> = Vec::new();
            if let Some(class) = spawn_class {
                let mut state = e.state.borrow_mut();
                if let Some(workspace) = state.collection.departures.workspace()
                    && state.dom.count_of_class(class) > 0
                    && let Some(slots) = state.dom.tracked_slots(class)
                {
                    for &slot in slots {
                        if let Some(id) = state.dom.id_at_slot(slot)
                            && state.dom.is_descendant_of_home(id, workspace)
                        {
                            found.push(id);
                        }
                    }
                    if found.len() > 1 {
                        let dom = &state.dom;
                        let mut keyed: Vec<(Vec<usize>, crate::startup::InstanceId)> = found
                            .into_iter()
                            .map(|id| {
                                let mut path = Vec::new();
                                let mut cur = id;
                                while cur != workspace {
                                    let Some(parent) = dom.at(cur).parent else { break };
                                    let idx = dom.at(parent).children.slice().iter().position(|&c| c == cur).unwrap_or(0);
                                    path.push(idx);
                                    cur = parent;
                                }
                                path.reverse();
                                (path, id)
                            })
                            .collect();
                        keyed.sort_by(|a, b| a.0.cmp(&b.0));
                        found = keyed.into_iter().map(|(_, id)| id).collect();
                    }
                }
            }
            let table = lua.create_table_with_capacity(found.len(), 0)?;
            for id in found {
                table.raw_push(&instance_value(lua, &e, id)?)?;
            }
            Ok(table)
        })?,
    )?;
    // Tools: equipped or not, Activate, EquipTool, UnequipTools (services/tools.rs)
    crate::startup::services::tools::functions(lua, engine, &r)?;
    // The engine's Luau that prices its own methods (services.luau Priced): Mute(true) drops the Instance API's
    // charges until Mute(false), Charge adds the method's own cost
    let e = engine.clone();
    r.put(
        "Mute",
        lua.create_action(c"", move |lua, input| {
            let on = LuaValue::argument::<bool>(input, 0)?;
            crate::startup::cost::mute_host_nanos(lua, on);
            let muted = e.state.borrow().sched.muted.clone();
            muted.set(if on { muted.get() + 1 } else { muted.get().saturating_sub(1) });
            Ok(())
        })?,
    )?;
    let costs = lua.create_table()?;
    let playing_client = !engine.options.edit_mode() && !engine.options.server();
    for (name, seconds) in [
        ("ActorInvoke", crate::startup::cost::ACTOR_INVOKE),
        ("ModelQuery", crate::startup::cost::MODEL_QUERY),
        ("ModelExtentsQuery", crate::startup::cost::MODEL_EXTENTS_QUERY),
        ("LogCall", crate::startup::cost::LOG_CALL),
        ("PivotSingle", crate::startup::cost::PIVOT_SINGLE),
        ("PivotPart", crate::startup::cost::PIVOT_PART),
        ("PivotCarried", crate::startup::cost::PIVOT_CARRIED),
        ("PivotBase", crate::startup::cost::PIVOT_BASE),
        ("PivotLoose", crate::startup::cost::PIVOT_LOOSE),
        ("PivotOffsetPart", if playing_client { crate::startup::cost::PIVOT_OFFSET_PART } else { 0.0 }),
        ("PivotOffsetModel", if playing_client { crate::startup::cost::PIVOT_OFFSET_MODEL } else { 0.0 }),
        ("PivotKept", crate::startup::cost::PIVOT_KEPT),
        ("PivotDescendant", crate::startup::cost::PIVOT_DESCENDANT),
        ("ScaleScanned", crate::startup::cost::SCALE_SCANNED),
        ("ScalePartPlaced", crate::startup::cost::SCALE_PART_PLACED),
        ("ScalePartLoose", crate::startup::cost::SCALE_PART_LOOSE),
        ("ScaleAttachment", crate::startup::cost::SCALE_ATTACHMENT),
        ("ScaleJoint", crate::startup::cost::SCALE_JOINT),
        ("TeleportRefusedClient", crate::startup::cost::TELEPORT_REFUSED_CLIENT),
        ("TeleportRefusedServer", crate::startup::cost::TELEPORT_REFUSED_SERVER),
        ("TeleportThrottled", crate::startup::cost::TELEPORT_THROTTLED),
        ("TeleportAsked", crate::startup::cost::TELEPORT_ASKED),
        ("ReserveAsked", crate::startup::cost::RESERVE_ASKED),
        ("CharacterLoadBase", crate::startup::cost::CHARACTER_LOAD_BASE),
        ("CharacterLoadPart", crate::startup::cost::CHARACTER_LOAD_PART),
        ("CharacterLoadR15", crate::startup::cost::CHARACTER_LOAD_R15),
    ] {
        costs.put(name, seconds)?;
    }
    r.put("Cost", costs)?;
    // the side the scripts play on, "client" or "server"; nil in an edit run, which is both (lua/sides.rs)
    r.put("Side", super::sides::side(engine).map(super::sides::Side::name))?;
    let e = engine.clone();
    r.put(
        "Charge",
        lua.create_action(c"", move |_, input| {
            let seconds = LuaValue::argument::<f64>(input, 0)?;
            e.state.borrow().sched.charge_priced(seconds);
            Ok(())
        })?,
    )?;
    // HttpService's requests: the error a request raises for the Secrets it holds, or nil (secret.rs `request_refusal`)
    r.put("SecretRefusal", lua.create_scalar(c"", |_, input| {
        let url = input.first().cloned().unwrap_or_default();
        let headers = input.get(1).cloned().unwrap_or_default();
        let body = input.get(2).cloned().unwrap_or_default();
        super::secret::request_refusal(&url, &headers, &body)
    })?)?;
    // HttpService:GetSecret: a new Secret of the secret Context.Secret gave that name, or nil (secret.rs `named`)
    r.put("NamedSecret", lua.create_scalar(c"", |lua, input| {
        let name = input.first().cloned().unwrap_or_default();
        super::secret::named(lua, &name)
    })?)?;
    // SharedTableRegistry:GetSharedTable: a new handle of the SharedTable a name holds (shared_table.rs `fresh_handle`)
    r.put("SharedTableHandle", lua.create_scalar(c"", |lua, input| {
        let held = LuaValue::argument::<LuaAnyUserData>(input, 0)?;
        super::shared_table::fresh_handle(lua, &held)
    })?)?;
    // a session of a place that was never published (the profile's game.published false), whose stores are refused
    r.put("Unpublished", engine.options.profile.game.published == Some(false))?;
    // SharedTableRegistry's mark on a table it holds (shared_table.rs `mark_value`; anything else is left alone)
    r.put(
        "MarkSharedTable",
        lua.create_action(c"", |_, input| {
            let value = input.first().cloned().unwrap_or_default();
            super::shared_table::mark_value(&value);
            Ok(())
        })?,
    )?;
    // SharedTableRegistry's name for a buffer: its contents, charged as a string the script built (shared_table.rs `buffer_name`)
    let e = engine.clone();
    r.put("BufferRegistryName", lua.create_scalar(c"", move |lua, input| {
        let held = input.first().cloned().unwrap_or_default();
        super::shared_table::buffer_name(lua, &e, &held)
    })?)?;
    // A value given to a method's string parameter as a client reads it (convert.rs `string_param`: warned about with the script's
    // stack and cast to text), and the warning alone (`warn_string_param`): the string parameters of the service stubs
    let e = engine.clone();
    r.put(
        "StringParam",
        lua.create_scalar(c"", move |lua, input| {
            let value = input.first().cloned().unwrap_or_default();
            let argument = LuaValue::argument::<usize>(input, 1)?;
            lua.create_string(super::convert::string_param(lua, &e, &value, argument, true)?)
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "WarnStringParam",
        lua.create_action(c"", move |lua, input| {
            let value = input.first().cloned().unwrap_or_default();
            let argument = LuaValue::argument::<usize>(input, 1)?;
            super::convert::warn_string_param(lua, &e, &value, argument);
            Ok(())
        })?,
    )?;
    // the name a cast error has for a value (arguments/in_script.rs cast_name)
    let e = engine.clone();
    r.put("CastName", lua.create_scalar(c"", move |_, input| {
        let value = input.first().cloned().unwrap_or_default();
        Ok(super::arguments::in_script::cast_name(&e, &value))
    })?)?;
    // the number a "float", "double", "int" or "int64" parameter reads a text as, or nil where it takes none (arguments.rs number)
    let e = engine.clone();
    r.put(
        "NumberText",
        lua.create_scalar(c"", move |_, input| {
            let text = input.first().cloned().unwrap_or_default();
            let kind = LuaValue::argument::<String>(input, 1)?;
            if kind == "int64" {
                return Ok(super::convert::int64_argument(&e, &text, 0).ok().map(|whole| whole as f64));
            }
            let LuaValue::String(bytes) = &text else { return Ok(None) };
            Ok(super::arguments::number(&text, kind == "int").then(|| super::convert::in_luacore::leading_number(&bytes.bytes().expect("live string"))).flatten())
        })?,
    )?;
    // TextService:GetFamilyInfoAsync: a family's name and faces, `{ { weight, style } }`, or nil (text_measure.rs family_info)
    r.put(
        "FamilyInfo",
        lua.create_function(c"", |lua, input| {
            use crate::luau::Scalar;
            let (v0, v1) = (|| -> LuaResult<_> {
                let named = LuaValue::argument::<LuaString>(input, 0)?;
                let Some((name, faces)) = crate::startup::text_measure::family_info(&named.to_string_lossy()) else { return Ok((None, None)) };
                let entries = lua.create_table()?;
                for (weight, style) in faces { entries.raw_push(lua.sequence([weight, style])?)?; }
                Ok((Some(name), Some(entries)))
            })()?;
            Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?]))
        })?,
    )?;
    // Model:PivotTo, ScaleTo and the like: many part moves as one step, of a kind (world::joints Moves)
    let e = engine.clone();
    r.put(
        "BeginMoves",
        lua.create_action(c"", move |_, input| {
            let kind = LuaValue::argument::<Option<String>>(input, 0)?;
            use crate::startup::world::joints::Moves;
            let moves = match kind.as_deref() {
                Some("part") => Moves::Part,
                Some("each") => Moves::Each,
                Some("to") => Moves::To { rejoin: false },
                Some("move") => Moves::To { rejoin: true },
                Some("roots") => Moves::Roots,
                _ => Moves::Model,
            };
            crate::startup::world::joints::begin_batch(&mut e.state.borrow_mut(), moves);
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "MoveRoots",
        lua.create_action(c"", move |_, _| {
            let hooks = e.hooks.borrow();
            let mut state = e.state.borrow_mut();
            crate::startup::world::joints::move_roots(&mut state, &e.reflection, &hooks);
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "EndMoves",
        lua.create_scalar(c"", move |_, _| {
            let hooks = e.hooks.borrow();
            let mut state = e.state.borrow_mut();
            // (how many of the parts it moved an assembly carried: cost::PIVOT_CARRIED)
            Ok(crate::startup::world::joints::end_batch(&mut state, &e.reflection, &hooks))
        })?,
    )?;
    // What a PivotTo's moved parts add when the frame before touched them too, in seconds (cost.rs Touched::pivot_again)
    let e = engine.clone();
    r.put(
        "PivotAgain",
        lua.create_scalar(c"", move |_, input| {
            let moved = LuaValue::argument::<f64>(input, 0)?;
            let carried = LuaValue::argument::<f64>(input, 1)?;
            let state = e.state.borrow();
            let seconds = state.sched.touched.borrow_mut().pivot_again(moved, carried);
            Ok(seconds)
        })?,
    )?;
    scale_to::install(lua, engine, &r)?;
    // Model:MoveTo's model leaves the parts outside it before it moves (world::joints unjoin_to_move)
    let e = engine.clone();
    r.put(
        "UnjoinToMove",
        lua.create_action(c"", move |_, input| {
            let model = input.first().cloned().unwrap_or_default();
            crate::startup::world::joints::unjoin_to_move(&e, instance_of(&model)?).map_err(|_| LuaError::message("UnjoinToMove failed"))
        })?,
    )?;
    // Model:move's model is joined to what it touches once it has moved (world::joints join_moved)
    let e = engine.clone();
    r.put(
        "JoinMoved",
        lua.create_action(c"", move |_, input| {
            let model = input.first().cloned().unwrap_or_default();
            crate::startup::world::joints::join_moved(&e, instance_of(&model)?).map_err(|_| LuaError::message("JoinMoved failed"))
        })?,
    )?;
    // A model's own pivot, and its Changed (world::joints store_pivot)
    let e = engine.clone();
    r.put(
        "StorePivot",
        lua.create_action(c"", move |_, input| {
            let model = input.first().cloned().unwrap_or_default();
            let pivot = input.get(1).cloned().unwrap_or_default();
            let (model, pivot) = (instance_of(&model)?, convert::from_lua(&pivot));
            let hooks = e.hooks.borrow();
            crate::startup::world::joints::store_pivot(&mut e.state.borrow_mut(), &e.reflection, &hooks, model, pivot);
            Ok(())
        })?,
    )?;
    // (every part of a model is read: world/joints/unread.rs)
    let e = engine.clone();
    r.put(
        "ReadPlaces",
        lua.create_action(c"", move |_, input| {
            let model = input.first().cloned().unwrap_or_default();
            if let Some(model) = super::instance_id(&model) {
                crate::startup::world::joints::unread::read_within(&mut e.state.borrow_mut(), &e.reflection, model);
            }
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "ReadPivot",
        lua.create_action(c"", move |_, input| {
            let model = input.first().cloned().unwrap_or_default();
            if let Some(model) = super::instance_id(&model) {
                crate::startup::world::model_bounds::read_pivot(&e, model);
            }
            Ok(())
        })?,
    )?;
    set_missing(lua, engine, &r)?;
    // (a method nothing emulates: `R.Unemulated(class, name)`, its function; a stub that answers only part of its calls ends with it)
    let e = engine.clone();
    r.put(
        "Unemulated",
        lua.create_scalar(c"", move |lua, input| {
            let class_name = LuaValue::argument::<String>(input, 0)?;
            let member = LuaValue::argument::<String>(input, 1)?;
            match (e.reflection.class_id(&class_name), e.reflection.name_id(&member)) {
            (Some(class), Some(name)) => super::instance::unimplemented_function(lua, &e, class, name),
            _ => Ok(LuaValue::Nil),
        }
        })?,
    )?;
    let e = engine.clone();
    r.put("LogHistory", lua.create_scalar(c"", move |lua, _| {
        let state = e.state.borrow();
        let history = lua.create_table_with_capacity(state.log_history.len(), 0)?;
        for (index, line) in state.log_history.iter().enumerate() {
            let entry = lua.create_table_with_capacity(0, 3)?;
            entry.raw_put("message", &*line.text)?;
            let name = match line.kind {
                "warn" => "MessageWarning",
                "error" => "MessageError",
                "info" => "MessageInfo",
                _ => "MessageOutput",
            };
            let item = e.reflection.enum_item("MessageType", name).unwrap();
            entry.raw_put("messageType", enum_item_value(lua, &e, item)?)?;
            entry.raw_put("timestamp", line.timestamp)?;
            // (a copy: what a caller writes to it stays out of the history)
            if let Some(crate::startup::value::Value::Lua(context)) = &line.context
                && let LuaValue::Table(context) = &**context
            {
                let copy = lua.create_table()?;
                for (key, value) in context.pairs()? { copy.raw_put(key, value)?; }
                entry.raw_put("context", copy)?;
            }
            history.raw_put(index + 1, entry)?;
        }
        Ok(history)
    })?)?;
    // LogService:ClearOutput: "GetLogHistory() will not return any entries from before the ClearOutput() call" (its reference)
    let e = engine.clone();
    r.put("LogClear", lua.create_action(c"", move |_, _| {
        let cleared = std::mem::take(&mut e.state.borrow_mut().log_history);
        drop(cleared);
        Ok(())
    })?)?;
    // BindableFunction:Invoke of a function with no OnInvoke: the thread, which yields next, goes on once it is set
    let e = engine.clone();
    r.put("InvokeWaits", lua.create_action(c"", move |_, input| {
        let function = input.first().cloned().unwrap_or_default();
        let thread = LuaValue::argument::<LuaThread>(input, 1)?;
        let function = instance_of(&function)?;
        e.state.borrow_mut().sched.invoke_waits(function, thread);
        Ok(())
    })?)?;
    // LogService's logging methods (services.luau): a line of a kind with the converted context MessageOut passes on
    let e = engine.clone();
    r.put(
        "LogLine",
        lua.create_action(c"", move |_, input| {
            let kind = LuaValue::argument::<LuaString>(input, 0)?;
            let message = LuaValue::argument::<LuaString>(input, 1)?;
            let context = LuaValue::argument::<Option<LuaTable>>(input, 2)?;
            let kind = match &*kind.bytes().expect("live string") {
                b"info" => "info",
                b"warn" => "warn",
                b"error" => "error",
                _ => "print",
            };
            let context = context.map(|table| crate::startup::value::Value::Lua(Box::new(LuaValue::Table(table))));
            e.output_with_context(kind, message.to_string_lossy(), None, context);
            Ok(())
        })?,
    )?;
    // a LogService error's `stack`: "Stack Begin", a line per frame of the script's own code, "Stack End"
    r.put(
        "LogStack",
        lua.create_scalar(c"", |lua, input| {
            let trace = LuaValue::argument::<LuaString>(input, 0)?;
            let mut lines = vec!["Stack Begin".to_string()];
            lines.extend(crate::startup::stack_frames(&trace.to_string_lossy()));
            lines.push("Stack End".to_string());
            lua.create_string(lines.join("\n"))
        })?,
    )?;
    // a LogService error table turned into text ([`uncaught_log_error`])
    r.put(
        "LogErrorText",
        lua.create_action(c"", |lua, input| {
            let text = LuaValue::argument::<LuaString>(input, 0)?;
            let context = LuaValue::argument::<Option<LuaTable>>(input, 1)?;
            let thread = lua.state() as usize;
            LOG_ERROR_TEXTS.with(|texts| {
                let mut texts = texts.borrow_mut();
                texts.count += 1;
                texts.thread = thread;
                texts.text = text.to_string_lossy();
                texts.context = context;
            });
            Ok(())
        })?,
    )?;
    // SoundService:SetListener's choice (lua/services.luau), kept where a recording reads where it hears from (world/sound.rs Listener)
    let e = engine.clone();
    r.put(
        "SoundListener",
        lua.create_action(c"", move |_, input| {
            let kind = LuaValue::argument::<String>(input, 0)?;
            let value = input.get(1).cloned().unwrap_or_default();
            use crate::startup::world::sound::Listener;
            let listener = match kind.as_str() {
                "CFrame" => crate::startup::world::cframe_arg(&value).map(|cframe| Listener::CFrame(Box::new(cframe))),
                "ObjectPosition" => super::instance_id(&value).map(Listener::ObjectPosition),
                "ObjectCFrame" => super::instance_id(&value).map(Listener::ObjectCFrame),
                _ => None,
            };
            e.state.borrow_mut().sounds.listener = listener.unwrap_or_default();
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "LocalPlayer",
        lua.create_scalar(c"", move |lua, _| {
            match e.world().local_player {
            Some(player) => instance_value(lua, &e, player),
            None => Ok(LuaValue::Nil),
        }
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "GetEnumItem",
        lua.create_scalar(c"", move |lua, input| {
            let enum_name = LuaValue::argument::<String>(input, 0)?;
            let item_name = LuaValue::argument::<String>(input, 1)?;
            match e.reflection.enum_item(&enum_name, &item_name) {
            Some(item) => enum_item_value(lua, &e, item),
            None => Ok(LuaValue::Nil),
        }
        })?,
    )?;
    // the prelude's typeof registry (a proxy's type name: services.luau's Logger is an "Object")
    r.put("Register", engine.prelude().register.clone())?;
    let e = engine.clone();
    r.put(
        "NewSignal",
        lua.create_scalar(c"", move |lua, input| {
            let name = LuaValue::argument::<String>(input, 0)?;
            let signal = types::new_signal(&e, &name);
            signal_value(lua, &e, signal)
        })?,
    )?;
    // A signal R.NewSignal made, fired with these values (a table as it is), and a new value of that signal, equal to it and not
    // rawequal: services.luau's Logger, its MessageOut and its GetPropertyChangedSignal
    let e = engine.clone();
    r.put(
        "FireSignal",
        lua.create_action(c"", move |_, input| {
            let signal = LuaValue::argument::<LuaAnyUserData>(input, 0)?;
            let values = input.iter().skip(1).cloned().collect::<LuaMultiValue>();
            let signal = signal.view::<types::LSignal>()?.0;
            let values = values.iter().map(convert::from_lua).collect();
            core::fire(&mut e.state.borrow_mut(), signal, values);
            Ok(())
        })?,
    )?;
    r.put(
        "SignalCopy",
        lua.create_scalar(c"", |lua, input| {
            let signal = LuaValue::argument::<LuaAnyUserData>(input, 0)?;
            let copy = {
                let signal = signal.view::<types::LSignal>()?;
                types::LSignal(signal.0, signal.1)
            };
            lua.create_userdata(crate::tags::SIGNAL, copy)
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "GetCallback",
        lua.create_scalar(c"", move |_, input| {
            let target = input.first().cloned().unwrap_or_default();
            let name = LuaValue::argument::<LuaString>(input, 1)?;
            let id = instance_of(&target)?;
            let Some(name) = e.reflection.name_id_bytes(&name.bytes().expect("live string")) else { return Ok(LuaValue::Nil) };
            Ok(e.state.borrow().dom.at(id).callback(name).cloned().unwrap_or(LuaValue::Nil))
        })?,
    )?;
    // A thread the engine Luau parked (a BindableFunction's caller waiting for its callback that yielded) resumed two deferred hops
    // after its callback ends: the end queues a job, and that job queues the caller, so it goes on after deferred work the callback
    // queued, and after work queued meanwhile by what runs before that job (measured, a 0.747 client and server: tools/parity/probes/
    // engine_threads.luau, callback_threads.luau "spawn2"); without task.defer's price: the call that parked it is priced whole
    let e = engine.clone();
    r.put(
        "Defer",
        lua.create_action(c"", move |_, input| {
            let thread = LuaValue::argument::<LuaThread>(input, 0)?;
            e.state.borrow_mut().sched.defer(crate::startup::scheduler::JobTarget::Hop(thread), Vec::new());
            Ok(())
        })?,
    )?;
    // The running thread when it runs in the Studio VM (lua/vms.rs), else nil: server.luau's OnRequest keeps the thread that set a
    // handler of the Studio VM's harness, whose context the handler runs in for the game's requests
    unsafe extern "C-unwind" fn studio_thread_c(state: *mut crate::luau::ffi::lua_State) -> std::ffi::c_int {
        // SAFETY: `state` is the running thread of the VM
        if unsafe { super::vms::studio_thread(state) } {
            unsafe { crate::luau::ffi::lua_pushthread(state) };
        } else {
            unsafe { crate::luau::ffi::lua_pushnil(state) };
        }
        1
    }
    r.put("StudioThread", unsafe { lua.create_c_function(c"StudioThread", studio_thread_c, &[], None) }?)?;
    // R.RunAs(From, Body, Handler, Request): Body(Handler, Request) run on a thread of its own in the context of the thread From
    // (its VM, identity and globals: scripts.rs adopt), returning `(true, results...)` when it finishes without yielding (reusing
    // the finished thread for subsequent calls of the same registrar) or `(false, thread)` when it yields (server.luau R.AnswerIn: Body
    // answers the request as it ends, whoever resumes it).
    // Fast path runs directly on the Luau C stack (no new registry roots); cold path (first call,
    // re-entrancy while yielded, or active memory categories) delegates to the typed fallback in upvalue 2.
    let e = engine.clone();
    let run_as_slow = lua.create_function(c"", move |lua, input| {
        let from = LuaValue::argument::<LuaThread>(input, 0)?;
        let body = LuaValue::argument::<LuaFunction>(input, 1)?;
        let handler = LuaValue::argument::<LuaFunction>(input, 2)?;
        let request = input.get(3).cloned().unwrap_or_default();
        let from_key = from.identity() as usize;
        let cached = e.lua.borrow_mut().request_thread.take();
        let reused = match cached {
            Some((key, thread)) if key == from_key && super::globals::reuse_thread(lua, &thread, &body) => Some(thread),
            _ => None,
        };
        let thread = match reused {
            Some(thread) => {
                crate::startup::scripts::adopt(lua, &thread, Some(&from));
                thread
            }
            None => {
                let thread = lua.create_thread(&body)?;
                crate::startup::scripts::adopt(lua, &thread, Some(&from));
                thread
            }
        };
        super::globals::memory_category_from(lua, &thread, Some(&from));
        let args = LuaMultiValue::from_iter([LuaValue::Function(handler), request]);
        let resumed = thread.with_quota_error("out of Lua stack", || {
            crate::startup::scheduler::resume_own(lua, &e, &thread, args, crate::startup::scheduler::Report::Callback)
        })?;
        match resumed {
            crate::startup::scheduler::Ran::Yielded => Ok(LuaMultiValue::from_iter([LuaValue::Boolean(false), LuaValue::Thread(thread)])),
            crate::startup::scheduler::Ran::Returned(mut values) => {
                // SAFETY: the thread returned cleanly; clear its stack so it reads "dead" and can be reused
                unsafe { crate::luau::ffi::lua_settop(thread.state(), 0) };
                if matches!(thread.status(), Ok(crate::luau::ffi::LUA_COFIN)) {
                    e.lua.borrow_mut().request_thread = Some((from_key, thread));
                }
                values.prepend(LuaValue::Boolean(true));
                Ok(values)
            }
            crate::startup::scheduler::Ran::Raised(err) => Ok(LuaMultiValue::from_iter([LuaValue::Boolean(true), err])),
        }
    })?;
    /// The coroutine.finally callbacks of a request's thread, which `run_as_c` resumed itself
    fn finish_request(lua: &Lua, thread: &LuaThread, raised: bool) {
        let Some(engine) = lua.app_data_ref::<Rc<Engine>>().map(|engine| Rc::clone(&engine)) else { return };
        crate::startup::scheduler::run_finalizers(lua, &engine, thread, raised, true);
    }
    unsafe extern "C-unwind" fn run_as_c(state: *mut crate::luau::ffi::lua_State) -> std::ffi::c_int {
        use crate::luau::ffi;
        // SAFETY: upvalue 1 is `*const super::raw::Api` (pinned in registry for the VM's lifetime), upvalue 2 is `run_as_slow`.
        unsafe {
            let nargs = ffi::lua_gettop(state);
            if nargs == 4
                && !super::globals::memory_categories_set()
                && !super::globals::in_engine::Labels::used()
                && ffi::lua_type(state, 1) == ffi::LUA_TTHREAD
                && ffi::lua_type(state, 2) == ffi::LUA_TFUNCTION
            {
                let api = &*(ffi::lua_touserdata(state, ffi::lua_upvalueindex(1)) as *const super::raw::Api);
                let engine = api.engine();
                let from_state = ffi::lua_tothread(state, 1);
                let from_key = from_state as usize;
                let cached = {
                    let mut refs = engine.lua.borrow_mut();
                    match refs.request_thread.as_ref() {
                        Some((key, _)) if *key == from_key => refs.request_thread.take().map(|(_, thread)| thread),
                        _ => None,
                    }
                };
                if let Some(thread) = cached {
                    let thread_state = thread.state();
                    if matches!(thread.status(), Ok(crate::luau::ffi::LUA_COFIN))
                        && ffi::lua_gettop(thread_state) == 0
                        && ffi::lua_checkstack(thread_state, 3) != 0
                        && ffi::lua_checkstack(state, 4) != 0
                    {
                        crate::startup::scripts::adopt_raw(state, thread_state, from_state);
                        ffi::lua_pushvalue(state, 2);
                        ffi::lua_pushvalue(state, 3);
                        ffi::lua_pushvalue(state, 4);
                        ffi::lua_xmove(state, thread_state, 3);
                        // A reused request runs outside scheduler admission and reports
                        // resource exhaustion as a stack error to its caller.
                        let resumed = thread.with_quota_error("out of Lua stack", || ffi::lua_resume(thread_state, state, 2))
                            .expect("live request thread");
                        match resumed {
                            ffi::LUA_OK => {
                                let nres = ffi::lua_gettop(thread_state);
                                ffi::luaL_checkstack(state, nres + 1, c"RunAs".as_ptr());
                                ffi::lua_pushboolean(state, 1);
                                if crate::startup::scheduler::in_base::lua_hasfinalizers(thread_state) != 0 {
                                    // (coroutine.finally's callbacks are given what the thread returned, which stays on its stack
                                    // for them, as where the scheduler resumes one: scheduler.rs resume_core)
                                    ffi::luaL_checkstack(thread_state, 1, c"RunAs".as_ptr());
                                    for index in 1..=nres {
                                        ffi::lua_pushvalue(thread_state, index);
                                        ffi::lua_xmove(thread_state, state, 1);
                                    }
                                    let _ = Lua::with_active(state, |lua| finish_request(lua, &thread, false));
                                    ffi::lua_settop(thread_state, 0);
                                } else if nres > 0 {
                                    ffi::lua_xmove(thread_state, state, nres);
                                }
                                if ffi::lua_status(thread_state) == ffi::LUA_OK && ffi::lua_gettop(thread_state) == 0 {
                                    engine.lua.borrow_mut().request_thread = Some((from_key, thread));
                                }
                                return 1 + nres;
                            }
                            ffi::LUA_YIELD => {
                                ffi::lua_settop(thread_state, 0);
                                ffi::luaL_checkstack(state, 2, c"RunAs".as_ptr());
                                ffi::luaL_checkstack(thread_state, 1, c"RunAs".as_ptr());
                                ffi::lua_pushboolean(state, 0);
                                ffi::lua_pushthread(thread_state);
                                ffi::lua_xmove(thread_state, state, 1);
                                return 2;
                            }
                            _ => {
                                // Uncaught error (e.g. OOM outside xpcall): report, clear stack, return `(true, raised)`
                                ffi::luaL_checkstack(state, 2, c"RunAs".as_ptr());
                                if crate::startup::scheduler::in_base::lua_hasfinalizers(thread_state) != 0 {
                                    let _ = Lua::with_active(state, |lua| finish_request(lua, &thread, true));
                                }
                                let trace = super::script_traceback_on(thread_state);
                                let script = super::script_of_thread(thread_state);
                                let message = if ffi::lua_type(thread_state, -1) == ffi::LUA_TSTRING {
                                    let mut len = 0usize;
                                    let data = ffi::lua_tolstring(thread_state, -1, &mut len);
                                    if data.is_null() {
                                        String::new()
                                    } else {
                                        String::from_utf8_lossy(std::slice::from_raw_parts(data as *const u8, len)).into_owned()
                                    }
                                } else {
                                    crate::startup::scheduler::NO_OUTPUT.into()
                                };
                                engine.output_error_with_script(message, Some(trace), script, true);
                                engine.state.borrow().sched.charge(crate::startup::cost::CALLBACK_ERROR_REPORTED);
                                ffi::lua_pushboolean(state, 1);
                                if ffi::lua_gettop(thread_state) > 0 {
                                    ffi::lua_xmove(thread_state, state, 1);
                                } else {
                                    ffi::lua_pushnil(state);
                                }
                                ffi::lua_settop(thread_state, 0);
                                return 2;
                            }
                        }
                    }
                }
            }
            ffi::lua_pushvalue(state, ffi::lua_upvalueindex(2));
            ffi::lua_insert(state, 1);
            ffi::lua_call(state, nargs, ffi::LUA_MULTRET);
            ffi::lua_gettop(state)
        }
    }
    let api_ptr = engine.lua.borrow().raw.as_ref().expect("raw::install ran").as_ptr().cast_mut().cast();
    let run_as = unsafe {
        lua.create_c_function(c"RunAs", run_as_c, &[LuaValue::LightUserData(api_ptr), run_as_slow.into()], None)?
    };
    r.put("RunAs", run_as)?;
    // A BindableFunction's callback run on a thread of its own, returning `(true, true, ...)` / `(true, false, err)` / `(false)`
    // directly without a Luau closure or Outcome table (lua/bindable.rs run_own_direct), priced as a client's Invoke: cost.rs BINDABLE_INVOKE
    let e = engine.clone();
    r.put(
        "RunOwn",
        lua.create_function(c"", move |lua, input| {
            let target = input.first().cloned().unwrap_or_default();
            let callback = LuaValue::argument::<LuaFunction>(input, 1)?;
            let caller = LuaValue::argument::<Option<LuaThread>>(input, 2)?;
            let args = input.iter().skip(3).cloned().collect::<LuaMultiValue>();
            e.state.borrow().sched.charge(crate::startup::cost::BINDABLE_INVOKE);
            crate::startup::boundary::add_cost(crate::startup::cost::BINDABLE_INVOKE);
            super::bindable::run_own_direct(lua, &e, target, callback, caller, args)
        })?,
    )?;
    // BindableFunction:Invoke's copies of its callback's results and of its arguments (lua/bindable.rs), whose tables
    // start above the call's frame: the results alone, `self` below the arguments
    let e = engine.clone();
    r.put("Copied", super::wrapped(lua, "Copied", move |lua, values| {
        let height = values.len();
        super::bindable::copied(lua, &e, values, height, false)
    })?)?;
    // `R.CastArguments(Class, Method, ...)`: a call's values, self first, cast as a client casts them (lua/arguments.rs), for a
    // behaviour that keeps a table it is given: each table is the copy the cast made
    let e = engine.clone();
    r.put("CastArguments", super::wrapped(lua, "CastArguments", move |lua, values| {
        let mut args: Vec<LuaValue> = values.into_iter().collect();
        let (class, method) = (LuaValue::argument::<String>(&args, 0)?, LuaValue::argument::<String>(&args, 1)?);
        let signature = e.class_id(&class).zip(e.reflection.name_id(&method)).and_then(|(class, name)| super::arguments::signature(&e, class, name));
        let Some(signature) = signature else { return super::raise(format!("{class}.{method} has no listed parameters")) };
        args.drain(..2);
        Ok(signature.check_copied(lua, &e, &super::Args::new(args.into_iter().collect()))?.0)
    })?)?;
    // (Invoke's copy of its callback's results, charged as a client's: lua/bindable.rs copy_price; named as R.Copied is; crossed
    // when they come from a callback of another VM: lua/vms.rs)
    let e = engine.clone();
    r.put("InvokeCopied", super::wrapped(lua, "Copied", move |lua, values| {
        crate::startup::boundary::resume_invoke(lua, true);
        let height = values.len();
        super::bindable::copied_for(lua, &e, values, height, true, super::vms::take_cross_next())
    })?)?;
    // Use GetPlayers' membership rule without billing a nested script method for the broadcast check.
    let e = engine.clone();
    r.put("HasPlayers", lua.create_scalar(c"", move |_, input| {
        let players = instance_of(&input.first().cloned().unwrap_or_default())?;
        Ok(!crate::startup::services::in_script::joined_players(&e, players).is_empty())
    })?)?;
    // A remote call's arguments after `Height`, converted as the network takes them, their tables' copy above the call's frame of
    // `Height` values: what cannot be sent raises (`tables cannot be cyclic`), before any other check of the call
    // (loopback/wire.rs; tools/parity/probes/remote_call_order.luau)
    let e = engine.clone();
    r.put("Sendable", super::wrapped(lua, "Sendable", move |lua, values| {
        let mut values = values.into_iter();
        let height = match values.next() {
            Some(LuaValue::Number(height)) => height as usize,
            _ => 0,
        };
        let values: Vec<LuaValue> = values.collect();
        crate::startup::loopback::copier::capture_iter(lua, &e, values.iter(), height).map(|_| LuaMultiValue::new()).or_else(super::bindable::Refused::raise)
    })?)?;
    // An Object parameter's cast, for the Luau remotes that cast their player after their arguments' copy (arguments.rs object_cast)
    let e = engine.clone();
    r.put("ObjectCast", super::wrapped(lua, "ObjectCast", move |_, values| {
        super::arguments::object_cast(&e, &values.into_iter().next().unwrap_or(LuaValue::Nil)).map(|_| LuaMultiValue::new())
    })?)?;
    let e = engine.clone();
    r.put("CopiedArguments", super::wrapped(lua, "CopiedArguments", move |lua, values| {
        crate::startup::boundary::resume_invoke(lua, false);
        let height = values.len() + 1;
        super::bindable::copied(lua, &e, values, height, true)
    })?)?;
    // A live engine's downloads. Editable assets keep the exact delivery they
    // requested. The Luau wrapper waits for it before invoking the Rust method.
    let e = engine.clone();
    r.put("BeginEditableFile", lua.create_scalar(c"", move |lua, input| {
        let kind = LuaValue::argument::<String>(input, 0)?;
        let uri = LuaValue::argument::<String>(input, 1)?;
        let request = match kind.as_str() {
            "image" => crate::startup::images::reader(&e, &uri, true),
            "mesh" => crate::startup::meshes::reader(&e, &uri, true),
            _ => None,
        };
        request.map(|receipt| lua.create_userdata(crate::tags::RECEIPT, receipt)).transpose()
    })?)?;
    r.put("PollEditableFile", lua.create_function(c"", |lua, input| {
        use crate::luau::Scalar;
        let (v0, v1) = (|| -> LuaResult<_> {
            let data = LuaValue::argument::<LuaAnyUserData>(input, 0)?;
            let reader = data.view::<crate::startup::fetches::Receipt>()?;
            Ok(match reader.result() {
                None => (false, None),
                Some(Ok(())) => (true, None),
                Some(Err(message)) => {
                    crate::startup::files::note_unchecked("an editable asset failed to load");
                    (true, Some(message.clone()))
                }
            })
        })()?;
        Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?]))
    })?)?;
    if crate::startup::fetches::prepared(engine) {
        r.put("LiveFetches", true)?;
    }
    let e = engine.clone();
    r.put(
        "AssetFetching",
        lua.create_scalar(c"", move |_, input| {
            let kind = LuaValue::argument::<String>(input, 0)?;
            let uri = LuaValue::argument::<String>(input, 1)?;
            let again = LuaValue::argument::<bool>(input, 2)?;
            Ok(match kind.as_str() {
                "animation" => crate::startup::animation::source::fetching(&e, &uri, again),
                #[cfg(feature = "bundles")]
                "asset" | "version" => uri.parse::<f64>().is_ok_and(|id| crate::startup::project::model_assets::fetching_asset(&e, &kind, id, again)),
                _ => false,
            })
        })?,
    )?;
    // File delivery belongs to the engine. A handler, unlike the delivery task,
    // inherits the requesting script's lifetime and globals.
    let waiting = engine.clone();
    // Delivering an engine response isn't a script's call to task.spawn. Resume the
    // reader with its original script identity and without billing a task creation.
    r.put("ResumeAssetWaiter", lua.create_action(c"", move |lua, input| {
        let caller = LuaValue::argument::<LuaThread>(input, 0)?;
        let args = input.iter().skip(1).cloned().collect::<LuaMultiValue>();
        // A script can have put the reader in task.delay or task.defer during the fetch.
        if crate::startup::scheduler::can_resume(&waiting, &caller) && waiting.state.borrow().sched.task_state(&caller).is_none() {
            crate::startup::scheduler::resume_ready(lua, &waiting, &caller, args);
        }
        Ok(())
    })?)?;
    // Preload's measured price includes starting delivery. Going through task.spawn
    // also charges the script for creating a thread and assigns it as the owner.
    let requests = engine.clone();
    r.put("StartAssetRequest", lua.create_action(c"", move |lua, input| {
        let body = LuaValue::argument::<LuaFunction>(input, 0)?;
        let thread = lua.create_thread(&body)?;
        crate::startup::scripts::adopt_if(lua, &thread, None);
        super::globals::memory_category_from(lua, &thread, None);
        crate::startup::scheduler::resume(lua, &requests, &thread, LuaMultiValue::new());
        Ok(())
    })?)?;
    let callbacks = engine.clone();
    r.put("RunAssetHandler", lua.create_action(c"", move |lua, input| {
        let body = LuaValue::argument::<LuaFunction>(input, 0)?;
        let maker = LuaValue::argument::<LuaThread>(input, 1)?;
        let args = input.iter().skip(2).cloned().collect::<LuaMultiValue>();
        if crate::startup::scripts::may_resume(&callbacks.state.borrow(), &maker) {
            let thread = lua.create_thread(&body)?;
            crate::startup::scripts::adopt_if(lua, &thread, Some(&maker));
            super::globals::memory_category_from(lua, &thread, Some(&maker));
            crate::startup::scheduler::resume(lua, &callbacks, &thread, args);
        }
        Ok(())
    })?)?;
    let e = engine.clone();
    r.put(
        "RustMethod",
        lua.create_scalar(c"", move |lua, input| {
            let class = LuaValue::argument::<String>(input, 0)?;
            let name = LuaValue::argument::<String>(input, 1)?;
            let (Some(class), Some(name)) = (e.reflection.class_id(&class), e.reflection.name_id(&name)) else { return Ok(LuaValue::Nil) };
            let found = e.behaviors.borrow().find_method(&e.reflection, class, name).and_then(|(_, method)| match method {
                crate::startup::services::Method::Rust(method) => Some(method.clone()),
                crate::startup::services::Method::Lua(_) => None,
            });
            let Some(method) = found else { return Ok(LuaValue::Nil) };
            let engine = e.clone();
            let label = e.reflection.name(name).to_string();
            Ok(LuaValue::Function(super::wrapped(lua, &label, move |lua, values| {
                let args = super::Args::new(values);
                let Some(this) = args.instance(0) else { return Err(super::Flow::Error(super::ScriptError::plain("Expected ':' not '.' calling member function"))) };
                method(lua, &engine, this, &args)
            })?))
        })?,
    )?;
    let provider = engine.clone();
    r.put("BeginProviderFile", lua.create_scalar(c"", move |_, input| {
        let uri = LuaValue::argument::<String>(input, 0)?;
        let sequences = LuaValue::argument::<bool>(input, 1)?;
        Ok(crate::startup::animation::source::in_services::begin_provider_file(&provider, &uri, sequences))
    })?)?;
    let provider = engine.clone();
    r.put("SubmitProviderFile", lua.create_scalar(c"", move |lua, input| {
        let key = LuaValue::argument::<String>(input, 0)?;
        crate::startup::animation::source::in_services::submit_provider_file(&provider, &key)
            .map(|download| lua.create_userdata(crate::tags::PROVIDER_DOWNLOAD, download)).transpose()
    })?)?;
    r.put("ProviderFileFailed", lua.create_scalar(c"", |_, input| {
        let request = LuaValue::argument::<LuaAnyUserData>(input, 0)?;
        Ok(request.view::<crate::startup::animation::source::in_services::ProviderDownload>()?.failed())
    })?)?;
    let provider = engine.clone();
    r.put("PollProviderFile", lua.create_function(c"", move |lua, input| {
        use crate::luau::Scalar;
        let (v0, v1) = (|| -> LuaResult<_> {
            let request = LuaValue::argument::<LuaAnyUserData>(input, 0)?;
            let key = LuaValue::argument::<String>(input, 1)?;
            let download = request.view::<crate::startup::animation::source::in_services::ProviderDownload>()?;
            Ok(download.poll(&provider, &key))
        })()?;
        Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?]))
    })?)?;
    // KeyframeSequenceProvider:GetKeyframeSequenceAsync's copy of an animation, else nil and the error; with `kept`, the copy it
    // gave before or nil (animation::source::earlier_copy)
    let e = engine.clone();
    r.put(
        "KeyframeSequence",
        lua.create_function(c"", move |lua, input| {
            use crate::luau::Scalar;
            let (v0, v1, v2) = (|| -> LuaResult<_> {
                let uri = LuaValue::argument::<String>(input, 0)?;
                let kept = LuaValue::argument::<Option<bool>>(input, 1)?;
                match kept {
                Some(true) => cached_clip(lua, &e, &uri, true),
                _ => match if kept == Some(false) {
                    crate::startup::animation::source::in_services::finish_provider_sequence(&e, &uri)
                } else {
                    crate::startup::animation::source::sequence(&e, &uri)
                } {
                    Ok(sequence) => Ok((instance_value(lua, &e, sequence)?, None, false)),
                    // (an `active://` id's error is Studio's own text, measured, and so are the one for what is no clip and those
                    // for an id no client can read: content_id::animation)
                    Err(error) if uri.trim().starts_with("active://") || error == crate::startup::animation::source::NOT_VALID || error.starts_with(crate::startup::content_id::INVALID) => {
                        Ok((LuaValue::Nil, Some(error), false))
                    }
                    Err(error) => Ok((LuaValue::Nil, Some(format!("Failed to load animation {uri}: {error}")), false)),
                },
            }
            })()?;
            Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?, v2.value(lua)?]))
        })?,
    )?;
    // AnimationClipProvider:GetAnimationClipAsync's clip, else nil and the error, or false for an id that never answers; with
    // `kept`, return a previous copy or make the first copy of an already loaded curve without waiting.
    let e = engine.clone();
    r.put(
        "AnimationClip",
        lua.create_function(c"", move |lua, input| {
            use crate::luau::Scalar;
            let (v0, v1, v2) = (|| -> LuaResult<_> {
                let uri = LuaValue::argument::<String>(input, 0)?;
                let kept = LuaValue::argument::<Option<bool>>(input, 1)?;
                match kept {
                Some(true) if !crate::startup::animation::source::loaded_curve(&e, &uri) => cached_clip(lua, &e, &uri, false),
                _ => match crate::startup::animation::source::animation_clip(&e, &uri) {
                    Ok(clip) => Ok((instance_value(lua, &e, clip)?, None, false)),
                    Err(error) if error == crate::startup::animation::source::NEVER => Ok((LuaValue::Boolean(false), None, false)),
                    // (an `active://` id's error is Studio's own text, measured, and so are those for an id no client can read)
                    Err(error) if uri.trim().starts_with("active://") || error.starts_with(crate::startup::content_id::INVALID) => Ok((LuaValue::Nil, Some(error), false)),
                    Err(error) => Ok((LuaValue::Nil, Some(format!("Failed to load animation {uri}: {error}")), false)),
                },
            }
            })()?;
            Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?, v2.value(lua)?]))
        })?,
    )?;
    // The same status and signal for preloads and requests made directly by an Animator.
    let e = engine.clone();
    r.put("FetchStatus", lua.create_scalar(c"", move |_, input| {
        let uri = LuaValue::argument::<String>(input, 0)?;
        Ok(crate::startup::services::content_provider::status(&e, &uri))
    })?)?;
    let e = engine.clone();
    r.put("FetchQueueSize", lua.create_scalar(c"", move |_, _| Ok(crate::startup::services::content_provider::queue_size(&e)))?)?;
    // BasePart:BindToCollisionSummaries' signal for a part: what the engine fires each frame with the part's contact summaries
    let e = engine.clone();
    r.put("CollisionSummaries", lua.create_scalar(c"", move |lua, input| {
        let part = input.first().cloned().unwrap_or_default();
        signal_value(lua, &e, crate::startup::world::physics::summaries::signal(&e, instance_of(&part)?))
    })?)?;
    let e = engine.clone();
    r.put("FetchStatusSignal", lua.create_scalar(c"", move |lua, input| {
        let key = LuaValue::argument::<String>(input, 0)?;
        signal_value(lua, &e, crate::startup::services::content_provider::signal(&e, &key))
    })?)?;
    let e = engine.clone();
    r.put("FinishPreload", lua.create_action(c"", move |_, input| {
        let uri = LuaValue::argument::<String>(input, 0)?;
        let loads = LuaValue::argument::<bool>(input, 1)?;
        let number = LuaValue::argument::<Option<u64>>(input, 2)?;
        if let Some(number) = number {
            crate::startup::services::content_provider::finish_delivery(&e, &uri, loads, number);
        } else {
            crate::startup::services::content_provider::finish(&e, &uri, loads);
        }
        Ok(())
    })?)?;
    // ContentProvider waits for the longest fetch and reports each item's assets in tree order.
    let e = engine.clone();
    if engine.options.studio && !engine.options.server() && !engine.options.edit_mode() {
        r.put("WaitPreload", super::globals::wait_preload(lua, engine)?)?;
        let engine = engine.clone();
        let provider = engine.clone();
        r.put("GroupRegistered", lua.create_action(c"", move |_, input| {
            let uri = LuaValue::argument::<String>(input, 0)?;
            crate::startup::services::content_provider::group_registered(&provider, &uri);
            Ok(())
        })?)?;
        let provider = engine.clone();
        r.put("ReportLoading", lua.create_action(c"", move |lua, input| {
            let uri = LuaValue::argument::<String>(input, 0)?;
            crate::startup::services::content_provider::report_loading(lua, &provider, &uri)
        })?)?;
        r.put("ReportRegistered", lua.create_action(c"", move |lua, input| {
            let uri = LuaValue::argument::<String>(input, 0)?;
            let warm = LuaValue::argument::<bool>(input, 1)?;
            crate::startup::services::content_provider::report_registered(lua, &engine, &uri, warm)
        })?)?;
    }
    let polling = engine.clone();
    r.put("PollPreload", lua.create_function(c"", move |lua, input| {
        use crate::luau::Scalar;
        let (v0, v1, v2) = (|| -> LuaResult<_> {
            let request = LuaValue::argument::<LuaAnyUserData>(input, 0)?;
            let storage = request.view::<std::cell::RefCell<crate::startup::animation::PreloadBatch>>()?;
            let mut batch = storage.try_borrow_mut().map_err(|_| LuaError::message("preload in progress"))?;
            let (wait, reports, never, _) = crate::startup::animation::poll_preload(&polling, &mut batch, false, None);
            if wait.is_none() { return Ok((wait, None, never)); }
            let entries = lua.create_table()?;
            for (uri, loads) in reports.into_iter().flatten().flatten() {
                entries.raw_push(lua.sequence([LuaValue::String(lua.create_string(&uri)?), LuaValue::Boolean(loads)])?)?;
            }
            Ok((wait, Some(entries), never))
        })()?;
        Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?, v2.value(lua)?]))
    })?)?;
    r.put(
        "PreloadAssets",
        lua.create_function(c"", move |lua, input| {
            use crate::luau::Scalar;
            let (v0, v1, v2, v3, v4, v5, v6, v7, v8, v9, v10) = (|| -> LuaResult<_> {
                let items = LuaValue::argument::<LuaTable>(input, 0)?;
                let report_early = LuaValue::argument::<Option<bool>>(input, 1)?;
                let mut ids = Vec::new();
                let mut direct = false;
                for (index, item) in items.sequence::<LuaValue>().enumerate() {
                    let item = item?;
                    if let Ok(id) = instance_of(&item) {
                        ids.push((index + 1, crate::startup::animation::PreloadItem::Instance(id)));
                    } else if let LuaValue::String(uri) = item {
                        direct = true;
                        ids.push((index + 1, crate::startup::animation::PreloadItem::Uri(uri.to_string_lossy())));
                    }
                }
                let (indices, items): (Vec<_>, Vec<_>) = ids.into_iter().unzip();
                let mut loading = Vec::new();
                let later = (report_early == Some(true) && e.options.studio).then_some(&mut loading);
                let mut batch = crate::startup::animation::preload_batch(&e, &items, true);
                let (wait, reports, never, separate) = crate::startup::animation::poll_preload(&e, &mut batch, true, later);
                let (detached, number) = (batch.detached, batch.number);
                let pending = if wait.is_none() { Some(lua.create_userdata(crate::tags::PRELOAD_BATCH, std::cell::RefCell::new(batch))?) } else { None };
                let image = if e.options.studio && !e.options.server() && !e.options.edit_mode() && wait == Some(0.0) && !never {
                    crate::startup::services::content_provider::image_beats(&e, &reports)
                } else {
                    None
                };
                let found = lua.create_table()?;
                let mut ready = None;
                // Studio 0.751, registered KeyframeSequences. PreAnimation followed 21 of 24 detached
                // returns. With callbacks, 78 of 90 calls returned after a render and before animation.
                // Separate already requires a playing client and a completed list of registered animations.
                let before_animation = separate && e.options.studio && reports.iter().flatten().flatten().all(|(uri, _)| {
                    !crate::startup::animation::source::is_active(uri) && !crate::startup::animation::source::loaded_curve(&e, uri)
                });
                let mut loading = loading.into_iter().peekable();
                for (index, report) in indices.into_iter().zip(reports) {
                    let Some(report) = report else { continue };
                    let list = lua.create_table()?;
                    for (uri, loads) in report {
                        let entry = lua.sequence([LuaValue::String(lua.create_string(&uri)?), LuaValue::Boolean(loads)])?;
                        // FinishPreload publishes success. Classify the entire list before running any callback, including duplicates.
                        if separate && report_early == Some(true) && crate::startup::services::content_provider::status(&e, &uri) == "Success" {
                            let queue = match &ready {
                                Some(queue) => queue,
                                None => ready.insert(lua.create_table()?),
                            };
                            queue.raw_push(entry)?;
                        } else {
                            if loading.next_if(|item| item == &uri).is_some() {
                                use crate::startup::services::content_provider;
                                if content_provider::start_registered(&e, &uri, before_animation && ready.is_some())
                                    && let Some(queue) = &ready
                                {
                                    queue.raw_push(lua.create_string(&uri)?)?;
                                }
                            }
                            list.raw_push(entry)?;
                        }
                    }
                    found.raw_put(index, list)?;
                }
                // An earlier provider can resume and issue another request before the old
                // response's callback worker runs. Those requests belong to different frames.
                let response_frame = before_animation.then(|| e.state.borrow().sched.heartbeat_count + 1);
                Ok((wait, found, never, ready, separate, response_frame, image, pending, detached, number, direct))
            })()?;
            Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?, v2.value(lua)?, v3.value(lua)?, v4.value(lua)?, v5.value(lua)?, v6.value(lua)?, v7.value(lua)?, v8.value(lua)?, v9.value(lua)?, v10.value(lua)?]))
        })?,
    )?;
    if engine.state.borrow().editable.is_some() {
        let e = engine.clone();
        let class = e.reflection.class_id("EditableImage").ok_or_else(|| LuaError::message("EditableImage is not available"))?;
        r.put(
            "CreateEditableImage",
            lua.create_scalar(c"", move |lua, input| {
                let width = LuaValue::argument::<u32>(input, 0)?;
                let height = LuaValue::argument::<u32>(input, 1)?;
                let copied = LuaValue::argument::<bool>(input, 2)?;
                let requested = (!copied).then_some("empty EditableImage");
                let Some(id) = crate::startup::editable::create(&e, class, requested, || u64::from(width) * u64::from(height) * crate::startup::editable::PIXEL_BYTES) else {
                    return Ok(LuaValue::Nil);
                };
                instance_value(lua, &e, id)
            })?,
        )?;
        let e = engine.clone();
        r.put(
            "ReleaseEditableImage",
            lua.create_action(c"", move |_, input| {
                let image = input.first().cloned().unwrap_or_default();
                crate::startup::editable::destroy_image(&mut e.state.borrow_mut(), instance_of(&image)?);
                Ok(())
            })?,
        )?;
    }
    // EditableImage pixels (crate::startup::images): an asset's or file's as (width, height, buffer), else nil
    // and the error; a snapshot of a drawn image written as a PNG, its path
    let e = engine.clone();
    r.put(
        "LoadImage",
        lua.create_function(c"", move |lua, input| {
            use crate::luau::Scalar;
            let (v0, v1, v2, v3) = (|| -> LuaResult<_> {
                let uri = LuaValue::argument::<String>(input, 0)?;
                match crate::startup::images::load(&e, &uri) {
                Ok(pixels) => Ok((LuaValue::Number(pixels.width as f64), LuaValue::Number(pixels.height as f64), LuaValue::Buffer(lua.create_buffer(pixels.rgba)?), None)),
                Err(error) => Ok((LuaValue::Nil, LuaValue::Nil, LuaValue::Nil, Some(error))),
            }
            })()?;
            Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?, v2.value(lua)?, v3.value(lua)?]))
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "SaveImage",
        lua.create_function(c"", move |lua, input| {
            use crate::luau::Scalar;
            let (v0, v1) = (|| -> LuaResult<_> {
                let width = LuaValue::argument::<u32>(input, 0)?;
                let height = LuaValue::argument::<u32>(input, 1)?;
                let pixels = LuaValue::argument::<crate::luau::Buffer>(input, 2)?;
                let copy = LuaValue::argument::<Option<bool>>(input, 3)?;
                let save = if copy == Some(true) { crate::startup::images::save_copy } else { crate::startup::images::save };
                Ok(match save(&e, width, height, &pixels.to_bytes()?) {
                    Ok(path) => (Some(path.to_string_lossy().replace('\\', "/")), None),
                    Err(error) => (None, Some(error)),
                })
            })()?;
            Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?]))
        })?,
    )?;
    // One pixel of an EditableImage draw (crate::startup::images::combine): the source's channels in 0-1 combined by an ImageCombineType's
    // name into the 4 bytes at `offset` of `pixels` (`solid`: a shape's colour, not an image's pixel)
    r.put(
        "Combine",
        lua.create_action(c"", |_, input| {
            let pixels = LuaValue::argument::<crate::luau::Buffer>(input, 0)?;
            let offset = LuaValue::argument::<usize>(input, 1)?;
            let kind = LuaValue::argument::<LuaString>(input, 2)?;
            let red = LuaValue::argument::<f32>(input, 3)?;
            let green = LuaValue::argument::<f32>(input, 4)?;
            let blue = LuaValue::argument::<f32>(input, 5)?;
            let alpha = LuaValue::argument::<f32>(input, 6)?;
            let solid = LuaValue::argument::<Option<bool>>(input, 7)?;
            let coverage = LuaValue::argument::<Option<f32>>(input, 8)?;
            let mut target = [0; 4];
            pixels.read_bytes(offset, &mut target)?;
            pixels.write_bytes(offset, &crate::startup::images::blend(crate::startup::images::Blend::named(&kind.bytes().expect("live string")), [red, green, blue, alpha], target, solid.unwrap_or(false), coverage.unwrap_or(1.0)))?;
            Ok(())
        })?,
    )?;
    // EditableImage draws (crate::startup::images draw_colour, draw_image, draw_transformed): every pixel of the area the draw's Luau
    // clipped (x1, y1, x2, y2 of a target `width` pixels wide) combined by an ImageCombineType's name into the target's
    // bytes, in one call: no Luau work and nothing allocated a pixel
    r.put(
        "DrawColour",
        lua.create_action(c"", |lua, input| {
            let pixels = LuaValue::argument::<crate::luau::Buffer>(input, 0)?;
            let width = LuaValue::argument::<usize>(input, 1)?;
            let kind = LuaValue::argument::<LuaString>(input, 2)?;
            let x1 = LuaValue::argument::<f64>(input, 3)?;
            let y1 = LuaValue::argument::<f64>(input, 4)?;
            let x2 = LuaValue::argument::<f64>(input, 5)?;
            let y2 = LuaValue::argument::<f64>(input, 6)?;
            let red = LuaValue::argument::<f32>(input, 7)?;
            let green = LuaValue::argument::<f32>(input, 8)?;
            let blue = LuaValue::argument::<f32>(input, 9)?;
            let alpha = LuaValue::argument::<f32>(input, 10)?;
            with_pixels(lua, &pixels, &pixels, |target, _| {
                if let Some(area) = crate::startup::images::Area::new(width, target.len(), [x1, y1, x2, y2]) {
                    crate::startup::images::draw_colour(target, area, crate::startup::images::Blend::named(&kind.bytes().expect("live string")), [red, green, blue, alpha]);
                }
            })
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "DrawImage",
        lua.create_action(c"", move |lua, input| {
            let pixels = LuaValue::argument::<crate::luau::Buffer>(input, 0)?;
            let width = LuaValue::argument::<usize>(input, 1)?;
            let kind = LuaValue::argument::<LuaString>(input, 2)?;
            let x1 = LuaValue::argument::<f64>(input, 3)?;
            let y1 = LuaValue::argument::<f64>(input, 4)?;
            let x2 = LuaValue::argument::<f64>(input, 5)?;
            let y2 = LuaValue::argument::<f64>(input, 6)?;
            let image = LuaValue::argument::<crate::luau::Buffer>(input, 7)?;
            let image_width = LuaValue::argument::<usize>(input, 8)?;
            let image_height = LuaValue::argument::<usize>(input, 9)?;
            let x0 = LuaValue::argument::<f64>(input, 10)?;
            let y0 = LuaValue::argument::<f64>(input, 11)?;
            with_pixels(lua, &pixels, &image, |target, rgba| {
                let area = crate::startup::images::Area::new(width, target.len(), [x1, y1, x2, y2]);
                let source = crate::startup::images::Source::new(rgba, rgba.map_or(target.len(), <[u8]>::len), image_width, image_height);
                if let (Some(area), Some(source)) = (area, source) {
                    crate::startup::images::draw_image(target, area, crate::startup::images::Blend::named(&kind.bytes().expect("live string")), source, [x0, y0]);
                    crate::startup::editable::image_work(&e, crate::startup::editable::ImageOp::Draw, area.x2 - area.x1, area.y2 - area.y1);
                }
            })
        })?,
    )?;
    // (the transform's numbers: position x and y, the angle's cosine and sine, scale x and y, pivot x and y)
    r.put(
        "DrawImageTransformed",
        lua.create_action(c"", |lua, input| {
            let pixels = LuaValue::argument::<crate::luau::Buffer>(input, 0)?;
            let width = LuaValue::argument::<usize>(input, 1)?;
            let kind = LuaValue::argument::<LuaString>(input, 2)?;
            let x1 = LuaValue::argument::<f64>(input, 3)?;
            let y1 = LuaValue::argument::<f64>(input, 4)?;
            let x2 = LuaValue::argument::<f64>(input, 5)?;
            let y2 = LuaValue::argument::<f64>(input, 6)?;
            let image = LuaValue::argument::<crate::luau::Buffer>(input, 7)?;
            let image_width = LuaValue::argument::<usize>(input, 8)?;
            let image_height = LuaValue::argument::<usize>(input, 9)?;
            let nearest = LuaValue::argument::<bool>(input, 10)?;
            // The transform follows the fixed arguments as eight scalar values.
            if input.len() != 19 {
                return Err(LuaError::message("DrawImageTransformed: a transform is 8 numbers"));
            }
            let mut transform = [0.0; 8];
            for (index, number) in transform.iter_mut().enumerate() {
                *number = LuaValue::argument::<f64>(input, 11 + index)?;
            }
            let [px, py, cos, sin, sx, sy, pivot_x, pivot_y] = transform;
            let transform = crate::startup::images::Transform { position: [px, py], cos, sin, scale: [sx, sy], pivot: [pivot_x, pivot_y], nearest };
            with_pixels(lua, &pixels, &image, |target, rgba| {
                let area = crate::startup::images::Area::new(width, target.len(), [x1, y1, x2, y2]);
                let source = crate::startup::images::Source::new(rgba, rgba.map_or(target.len(), <[u8]>::len), image_width, image_height);
                if let (Some(area), Some(source)) = (area, source) {
                    crate::startup::images::draw_transformed(target, area, crate::startup::images::Blend::named(&kind.bytes().expect("live string")), source, &transform);
                }
            })
        })?,
    )?;
    // AssetService:CreateDataModelContentAsync (lua/services.luau): a copy of an EditableMesh as it is now (its file URI,
    // else nil and the error), and the Opaque Content that names a copy (each call's its own)
    let e = engine.clone();
    r.put(
        "MeshCopy",
        lua.create_function(c"", move |lua, input| {
            use crate::luau::Scalar;
            let (v0, v1) = (|| -> LuaResult<_> {
                let mesh = input.first().cloned().unwrap_or_default();
                match crate::startup::meshes::data_model_copy(&e, instance_of(&mesh)?) {
                Ok(uri) => Ok((Some(uri), None)),
                Err(problem) => Ok((None, Some(problem))),
            }
            })()?;
            Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?]))
        })?,
    )?;
    r.put(
        "OpaqueContent",
        lua.create_scalar(c"", |lua, input| {
            let uri = LuaValue::argument::<LuaString>(input, 0)?;
            static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let serial = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let content = crate::startup::value::ContentValue::Opaque(serial, crate::startup::value::Str::new(&uri.bytes().expect("live string")));
            lua.create_userdata(crate::tags::CONTENT, types::LContent::new(lua, content))
        })?,
    )?;
    // What an Opaque Content copies (its snapshot's id), else nil: CreateEditableImageAsync reads the image back ("To edit the
    // image again, pass the opaque content to CreateEditableImageAsync()": AssetService.yaml, CreateDataModelContentAsync)
    r.put(
        "OpaqueUri",
        lua.create_scalar(c"", |_, input| {
            let content = input.first().cloned().unwrap_or_default();
            Ok(match convert::from_lua(&content) {
                crate::startup::value::Value::Content(content) => match &*content {
                    crate::startup::value::ContentValue::Opaque(_, uri) => Some(uri.to_string()),
                    _ => None,
                },
                _ => None,
            })
        })?,
    )?;
    // A method's int64 argument (convert::int64_argument) as its decimal text, which keeps every int64 apart (a number holds
    // integers exactly to 2^53 only); else nil and the cast error, which the stub raises without a position
    let e = engine.clone();
    r.put(
        "Int64Argument",
        lua.create_function(c"", move |lua, input| {
            use crate::luau::Scalar;
            let (v0, v1) = (|| -> LuaResult<_> {
                let value = input.first().cloned().unwrap_or_default();
                let index = LuaValue::argument::<usize>(input, 1)?;
                Ok(match convert::int64_argument(&e, &value, index) {
                    Ok(number) => (Some(number.to_string()), None),
                    Err(message) => (None, Some(message)),
                })
            })()?;
            Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?]))
        })?,
    )?;
    // The user id a "User" argument is taken for by a method that yields, else nil and the cast's error (lua/users.rs)
    let e = engine.clone();
    r.put(
        "UserArgument",
        lua.create_function(c"", move |lua, input| {
            use crate::luau::Scalar;
            let (v0, v1) = (|| -> LuaResult<_> {
                let value = input.first().cloned().unwrap_or_default();
                let index = LuaValue::argument::<usize>(input, 1)?;
                Ok(match super::users::argument(&e, &value, index, true) {
                    Ok(id) => (Some(id as f64), None),
                    Err(message) => (None, Some(message)),
                })
            })()?;
            Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?]))
        })?,
    )?;
    // HttpService JSON: Lune's serde (sorted keys, empty tables as `{}`, integral numbers as integers)
    r.put(
        "JsonEncode",
        lua.create_scalar(c"", |lua, input| {
            let value = input.first().cloned().unwrap_or_default();
            let safe = crate::startup::services::json_safe(lua, &value, &mut Vec::new(), &mut super::bindable::Tally::default()).map_err(|flow| match flow {
                Flow::Error(error) => LuaError::message(error.message),
                Flow::Fail(error) => error,
                Flow::Yield => LuaError::message("JsonEncode yielded"),
                Flow::Raised(value) => LuaError::message(Flow::raised_text(&value)),
            })?;
            serde_json::to_string(&lua.to_json(&safe)?).map_err(|error| LuaError::message(error.to_string()))
        })?,
    )?;
    r.put(
        "JsonDecode",
        lua.create_function(c"", |lua, input| {
            use crate::luau::Scalar;
            let (v0, v1) = (|| -> LuaResult<_> {
                let text = input.first().cloned().unwrap_or_default();
                let LuaValue::String(text) = text else { return Ok((false, LuaValue::Nil)) };
                // Lune's serde.decode number semantics (engine::lune_json)
                let decoded = std::str::from_utf8(&text.bytes().expect("live string")).map_err(|e| e.to_string()).and_then(crate::startup::lune_json::decode);
                match decoded {
                    Ok(value) => Ok((
                        true,
                        lua.from_json_plain(&value)?,
                    )),
                    Err(_) => Ok((false, LuaValue::Nil)),
                }
            })()?;
            Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?]))
        })?,
    )?;
    // CreateCollection's collections (services/collections.rs)
    crate::startup::services::collections::install(lua, engine, &r)?;
    // R.TopbarStart: where the top bar's band right of Roblox's buttons starts now (services/mod.rs TopBar; 0 without the bar)
    let e = engine.clone();
    r.put("TopbarStart", lua.create_scalar(c"", move |_, _| Ok(e.state.borrow().topbar.start))?)?;
    // R.Screen: the screen's width and height now, GUI pixels (a resized window's: world/camera.rs resize_screen)
    let e = engine.clone();
    r.put("Screen", lua.create_function(c"", move |lua, _| {
        use crate::luau::Scalar;
        let (v0, v1) = e.profile().device.viewport();
        Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?]))
    })?)?;
    // R.Placed(instance): GetPivot reads where a part (a Model's PrimaryPart) is (world/gravity.rs placed_read)
    let e = engine.clone();
    r.put(
        "Placed",
        lua.create_action(c"", move |_, input| {
            let target = input.first().cloned().unwrap_or_default();
            crate::startup::world::gravity::pivot_read(&e, instance_of(&target)?);
            Ok(())
        })?,
    )?;
    let options = lua.create_table()?;
    let device = &engine.options.profile.device;
    options.put("TopbarInset", device.topbar_inset())?;
    for (side, inset) in ["SafeLeft", "SafeTop", "SafeRight", "SafeBottom"].into_iter().zip(device.safe_insets()) {
        options.put(side, inset)?;
    }
    r.put("Options", options)?;
    // R.Profile: the client profile's JSON where it sets a field the service stubs read (client_profile.rs), else nil
    let profile = profile_table(lua, engine, &engine.profile())?;
    if !profile.is_nil() {
        r.put("Profile", profile)?;
    }
    lua.named()?.raw_put(STUBS, r.clone())?;
    // Player:GetMouse()'s PlayerMouse, made on the first call (world/mouse.rs)
    let e = engine.clone();
    r.put("PlayerMouse", lua.create_scalar(c"", move |lua, _| crate::startup::world::mouse::create(lua, &e))?)?;
    // R.Rigs(): the avatar rigs (rigs.luau), loaded at the first rig a run builds (a character's load, a description's model), so a
    // run that builds none loads none of it
    let e = engine.clone();
    r.put(
        "Rigs",
        lua.create_scalar(c"", move |lua, _| {
            if let LuaValue::Table(rigs) = lua.named()?.raw_read::<LuaValue>(RIGS)? {
                return Ok(rigs);
            }
            let stubs: LuaTable = lua.named()?.raw_read(STUBS)?;
            install_rig_helpers(lua, &e, &stubs)?;
            let shared = e.lua.borrow().shared.clone().ok_or_else(|| LuaError::message("shared globals"))?;
            let chunk = modules::load_engine_luau_in(lua, &e, RIGS_SOURCE, "=r-interface.rigs", Some(shared))?;
            let rigs: LuaTable = crate::startup::cost::engine_luau(lua, chunk)?.call_one(&[stubs.into()])?.read()?;
            lua.named()?.raw_put(RIGS, rigs.clone())?;
            Ok(rigs)
        })?,
    )?;

    let shared = engine.lua.borrow().shared.clone().ok_or_else(|| LuaError::message("shared globals"))?;
    let services = modules::load_engine_luau_in(lua, engine, SERVICES, "=r-interface.services", Some(shared.clone()))?;
    crate::startup::cost::engine_luau(lua, services)?.call_void(&[(&r).into()])?;
    crate::startup::world::model_bounds::install(lua, engine)?;
    crate::startup::world::lift::install(lua, engine, &r)?;
    // A server's own services (DataStores, MemoryStores, MessagingService, the server side of remotes)
    if engine.options.server() {
        snapshot_signals(lua, engine, &r)?;
        let server = modules::load_engine_luau_in(lua, engine, SERVER, "=r-interface.server", Some(shared))?;
        crate::startup::cost::engine_luau(lua, server)?.call_void(&[(&r).into()])?;
        if let LuaValue::Function(set_join_data) = r.lookup("SetJoinData")? {
            lua.named()?.raw_put(SET_JOIN_DATA, set_join_data)?;
        }
    }
    // The client profile's answers, where it sets what the stubs read (else the stubs stay as they are)
    if r.raw_lookup("Profile")?.is_table() {
        load_profile(lua, engine, &r)?;
    }
    engine.clear_member_cache();
    Ok(())
}
