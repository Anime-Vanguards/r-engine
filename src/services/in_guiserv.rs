//! The `services` operations compiled in `r-engine`.

use super::*;
use crate::input::{InstanceId, State};
use crate::luau::prelude::*;
use rbx_dom_weak::types as dom;
use std::rc::Rc;

/// Script-visible GUI behaviours that need no layout: TextScaled / TextWrapped, UICorner radii, Tween* methods, the static TextBox
/// answers.
#[inline(never)]
pub fn install_gui_behaviors(engine: &Rc<Engine>) {
    let reflection = engine.reflection.clone();
    let mut behaviors = engine.behaviors.borrow_mut();
    let n = |name: &str| reflection.name_id(name);
    // (a host layer's TextService:GetTextSize, measuring with real fonts, replaces this one)
    crate::input::text_measure::install(engine, &mut behaviors);

    for class_name in ["TextLabel", "TextButton", "TextBox"] {
        let Some(class) = class(&reflection, class_name) else { continue };
        // (its Text as it shows, rich markup read: gui/rich_text.rs; a host layer that parses rich text may give its own)
        behaviors.add_getter(class, K::ContentText as NameId, getter(|lua, engine, id| {
            let shown = crate::input::gui::rich_text::content_text(&engine.state.borrow(), &engine.reflection, id);
            Ok(LuaValue::String(lua.create_string(shown)?))
        }));
        if let Some(name) = n("LocalizedText") {
            let automatic = localization::Automatic::new(&reflection);
            behaviors.add_getter(class, name, getter(move |lua, engine, id| {
                let text = if let Some(automatic) = automatic {
                    Value::String(automatic.localized_property(engine, &mut engine.state.borrow_mut(), id))
                } else if in_data_model(&engine.state.borrow(), id) {
                    engine.state.borrow().dom.raw_get(id, K::Text as NameId).cloned().unwrap_or(Value::String(Str::default()))
                } else {
                    Value::String(Str::default())
                };
                Ok(convert::to_lua(lua, engine, &text)?)
            }));
        }
        // Measured: assigning TextScaled = true also sets TextWrapped = true, and assigning
        // TextWrapped = false also clears TextScaled (TextScaled = false leaves TextWrapped alone).
        if let (Some(scaled), Some(wrapped)) = (n("TextScaled"), n("TextWrapped")) {
            behaviors.add_setter(class, scaled, Rc::new(move |lua, engine, id, value| {
                let class = engine.state.borrow().dom.at(id).class;
                let on = match engine.reflection.class_property(class, scaled).cloned() {
                    Some(info) => convert::coerce(lua, engine, &info, &value)?,
                    None => Value::Bool(matches!(value, LuaValue::Boolean(true))),
                };
                let flag = matches!(on, Value::Bool(true));
                set_property(engine, id, scaled, on);
                if flag {
                    set_property(engine, id, wrapped, Value::Bool(true));
                }
                Ok(())
            }));
            behaviors.add_setter(class, wrapped, Rc::new(move |lua, engine, id, value| {
                let class = engine.state.borrow().dom.at(id).class;
                let on = match engine.reflection.class_property(class, wrapped).cloned() {
                    Some(info) => convert::coerce(lua, engine, &info, &value)?,
                    None => Value::Bool(matches!(value, LuaValue::Boolean(true))),
                };
                let flag = matches!(on, Value::Bool(true));
                set_property(engine, id, wrapped, on);
                if !flag {
                    set_property(engine, id, scaled, Value::Bool(false));
                }
                Ok(())
            }));
        }
    }
    let loading = GuiImages::install(engine);
    for class_name in ["ImageLabel", "ImageButton"] {
        if let (Some(class), Some(name), Some(image), Some(image_content)) = (class(&reflection, class_name), n("IsLoaded"), n("Image"), n("ImageContent")) {
            let loading = loading.clone();
            behaviors.add_getter(class, name, getter(move |_, engine, id| {
                if let Some(loading) = &loading {
                    let images = loading.borrow();
                    if images.pending.contains_key(&id) || images.loaded.contains(&id) {
                        return Ok(LuaValue::Boolean(images.loaded.contains(&id)));
                    }
                }
                let state = engine.state.borrow();
                let named = match state.dom.raw_get(id, image) {
                    Some(Value::String(uri)) => !uri.as_bytes().is_empty(),
                    _ => false,
                };
                let held = match state.dom.at(id).stored(image_content) {
                    Some(Value::Content(content)) => content.uri().is_some_and(|uri| !uri.as_bytes().is_empty()),
                    _ => false,
                };
                Ok(LuaValue::Boolean(named || held))
            }));
        }
    }
    if let Some(gui_object) = class(&reflection, "GuiObject") {
        // (GuiState's getter is the styles' own: styles/mod.rs gui_state)
        // (the Tween* methods' motion and callback: tween.rs play_gui)
        // Their arguments are cast first, from the last to the first (Studio 0.747, a playing client and a server:
        // tools/parity/probes/tween_args.luau): the callback (nil or a function, else "Unable to cast <value> to Function"),
        // override (nil, a boolean or a number, else "Unable to cast <value> to bool"), the time, the style, the direction and
        // the UDim2s, the last first (a string "Unable to cast string to UDim2", nil "Argument 1 missing or nil"). Spring and
        // Bezier are refused then ("GuiObject:TweenPosition does not support Enum.EasingStyle.Spring or Enum.EasingStyle.Bezier",
        // by item, name or value, nothing moved and no callback); and an object outside the DataModel is refused last ("Can
        // only tween objects in the workspace": a Frame with no parent, or under a ScreenGui or Folder that has none).
        let tweens: [(&str, &[&str]); 3] = [
            ("TweenPosition", &["Position"]),
            ("TweenSize", &["Size"]),
            ("TweenSizeAndPosition", &["Size", "Position"]),
        ];
        for (member, fields) in tweens {
            let Some(name) = n(member) else { continue };
            let fields: Vec<NameId> = fields.iter().filter_map(|f| n(f)).collect();
            behaviors.add_method(gui_object, name, method(move |lua, engine, id, args| {
                let after = 1 + fields.len();
                let callback = match args.get(after + 4) {
                    LuaValue::Nil => None,
                    LuaValue::Function(callback) => Some(callback.clone()),
                    other => return raise(format!("Unable to cast {} to Function", tween::cast_name(engine, other))),
                };
                let overrides = !args.get(after + 3).is_nil() && bool_param(engine, args.get(after + 3), after + 3)?;
                let time = if args.get(after + 2).is_nil() { None } else { Some(number_param(engine, args.get(after + 2), after + 2, "float")?) };
                let style = if args.get(after + 1).is_nil() { None } else { Some(tween::enum_arg(lua, engine, args, after + 1, "EasingStyle")?) };
                let direction = if args.get(after).is_nil() { None } else { Some(tween::enum_arg(lua, engine, args, after, "EasingDirection")?) };
                let mut ends = Vec::with_capacity(fields.len());
                for index in (0..fields.len()).rev() {
                    ends.push(Value::UDim2(udim2_argument(engine, args.get(1 + index), 1 + index)?));
                }
                ends.reverse();
                if let Some(message) = style.and_then(|style| tween::unsupported_style(engine, style, &format!("GuiObject:{member}"))) {
                    return raise(message);
                }
                if !in_data_model(&engine.state.borrow(), id) {
                    return raise("Can only tween objects in the workspace");
                }
                let goals: Vec<(NameId, Value)> = fields.iter().copied().zip(ends).collect();
                let motion = tween::GuiMotion { direction, style, time, overrides };
                Ok(values([LuaValue::Boolean(tween::play_gui(lua, engine, member, id, &goals, &motion, callback.as_ref())?)]))
            }));
        }
    }
    install_refused_writes(engine, &mut behaviors);
    // UIPageLayout.EasingStyle keeps its value when Spring or Bezier is assigned (Studio 0.747: by item, name or value;
    // no error and no Changed)
    if let (Some(layout), Some(name)) = (class(&reflection, "UIPageLayout"), n("EasingStyle")) {
        behaviors.add_setter(layout, name, Rc::new(move |lua, engine, id, value| {
            let class = engine.state.borrow().dom.at(id).class;
            let Some(info) = engine.reflection.class_property(class, name).cloned() else { return Ok(()) };
            let style = convert::coerce(lua, engine, &info, &value)?;
            if let Value::EnumItem(item) = style
                && tween::unsupported_style(engine, item, "").is_some()
            {
                return Ok(());
            }
            set_property(engine, id, name, style);
            Ok(())
        }));
    }
    // A Camera's projection is not in use yet: Studio 0.747 lists ProjectionType, OrthographicMode, OrthographicSize and
    // ViewStretch, reads their defaults (Perspective, Vertical, 35, 1) and drops every write without a Changed. The two
    // enums still refuse what is no item of theirs; the two numbers take any value silently (a string, a table, nil).
    if let Some(camera) = class(&reflection, "Camera") {
        for member in ["ProjectionType", "OrthographicMode"] {
            let Some(name) = n(member) else { continue };
            behaviors.add_setter(camera, name, Rc::new(move |lua, engine, id, value| {
                let class = engine.state.borrow().dom.at(id).class;
                if let Some(info) = engine.reflection.class_property(class, name).cloned() {
                    convert::coerce(lua, engine, &info, &value)?;
                }
                Ok(())
            }));
        }
        for member in ["OrthographicSize", "ViewStretch"] {
            if let Some(name) = n(member) {
                behaviors.add_setter(camera, name, Rc::new(|_, _, _, _| Ok(())));
            }
        }
    }
    // Number ranges, measured in Studio 0.747: a write outside is stored as the nearest bound, and changes nothing when
    // that is the value already (ParticleEmitter2D.TimeScale 0.5, 5, 9, 1 from 1: Changed twice). InputBinding.Deadzone
    // holds each end within 0 and 1 (2..3 reads 1 1).
    // The constraints', the Align pair's, RootPriority's, the Terrain's and AirTurbulenceIntensity's come from Roblox's reference, each
    // property's own page ("Constrained between 0 and 1", "Setting a negative speed will revert to 0").
    const RANGES: &[(&str, &str, f64, f64)] = &[
        ("ParticleEmitter", "TimeScale", 0.0, 1.0),
        ("ParticleEmitter2D", "TimeScale", 0.0, 1.0),
        ("ParticleEmitter2D", "Brightness", 0.0, 10000.0),
        ("ParticleEmitter2D", "Blend", 0.0, 1.0),
        ("ParticleEmitter2D", "FlipbookSizeX", 1.0, 64.0),
        ("ParticleEmitter2D", "FlipbookSizeY", 1.0, 64.0),
        ("UIBlur", "Transparency", 0.0, 1.0),
        ("BallSocketConstraint", "Restitution", 0.0, 1.0),
        ("HingeConstraint", "Restitution", 0.0, 1.0),
        ("RopeConstraint", "Restitution", 0.0, 1.0),
        ("SlidingBallConstraint", "Restitution", 0.0, 1.0),
        ("TorsionSpringConstraint", "Restitution", 0.0, 1.0),
        ("UniversalConstraint", "Restitution", 0.0, 1.0),
        ("CylindricalConstraint", "AngularRestitution", 0.0, 1.0),
        ("SpringConstraint", "Coils", 0.0, 8.0),
        // (angles, lengths and sizes: Studio 0.751, recording physics-probes/eng-phys/constraint_ranges/2026-12-17-063503-804787)
        ("CylindricalConstraint", "LowerAngle", -180.0, 180.0),
        ("PrismaticConstraint", "Size", 0.0, f64::INFINITY),
        ("HingeConstraint", "LowerAngle", -180.0, 180.0),
        ("HingeConstraint", "UpperAngle", -180.0, 180.0),
        ("BallSocketConstraint", "UpperAngle", 0.0, 180.0),
        ("BallSocketConstraint", "TwistLowerAngle", -180.0, 180.0),
        ("BallSocketConstraint", "TwistUpperAngle", -180.0, 180.0),
        ("CylindricalConstraint", "InclinationAngle", -180.0, 180.0),
        ("CylindricalConstraint", "UpperAngle", -180.0, 180.0),
        ("UniversalConstraint", "MaxAngle", -180.0, 180.0),
        ("RodConstraint", "LimitAngle0", 0.0, 180.0),
        ("RodConstraint", "LimitAngle1", 0.0, 180.0),
        ("TorsionSpringConstraint", "MaxAngle", 0.1f32 as f64, 180.0),
        ("AlignPosition", "Responsiveness", 5.0, 200.0),
        ("AlignOrientation", "Responsiveness", 5.0, 200.0),
        ("BasePart", "RootPriority", -127.0, 127.0),
        ("Terrain", "WaterWaveSize", 0.0, 1.0),
        ("Terrain", "WaterWaveSpeed", 0.0, 100.0),
        ("Workspace", "AirTurbulenceIntensity", 0.0, 1.0),
    ];
    for &(class_name, member, low, high) in RANGES {
        let (Some(owner), Some(name)) = (class(&reflection, class_name), n(member)) else { continue };
        behaviors.add_setter(owner, name, Rc::new(move |lua, engine, id, value| {
            let class = engine.state.borrow().dom.at(id).class;
            let Some(info) = engine.reflection.class_property(class, name).cloned() else { return Ok(()) };
            let value = match convert::coerce(lua, engine, &info, &value)? {
                Value::Number(number) => Value::Number(number.clamp(low, high)),
                other => other,
            };
            set_property(engine, id, name, value);
            Ok(())
        }));
    }
    // At its upper end Puffiness ignores NaN. Below it even a second NaN is a change
    // (Studio 0.751, studio_property_corners.luau and mover_views_1229).
    if let (Some(layer), Some(name)) = (class(&reflection, "WrapLayer"), n("Puffiness")) {
        behaviors.add_setter(layer, name, Rc::new(move |lua, engine, id, value| {
            let Some(info) = engine.reflection.class_property(layer, name) else { return Ok(()) };
            let value = convert::coerce(lua, engine, info, &value)?;
            if matches!(value, Value::Number(number) if number.is_nan())
                && matches!(engine.state.borrow().dom.raw_get(id, name), Some(Value::Number(1.0))) {
                return Ok(());
            }
            set_property(engine, id, name, value);
            Ok(())
        }));
    }
    // InputBinding.ReleasedThreshold reads its PressedThreshold at most: what was written is kept, and read again once a higher
    // PressedThreshold allows it (Studio 0.751, a play test's client and server: with 0.5 and 0.2, a PressedThreshold of 0.1 reads 0.1
    // and 0.1, then one of 0.8 reads 0.8 and 0.2, a ReleasedThreshold of 0.9 then 0.8, and only the threshold written fires Changed;
    // tools/parity/probes/studio_property_limits.luau. The page says it is "clamped to" the other)
    if let (Some(binding), Some(released)) = (class(&reflection, "InputBinding"), n("ReleasedThreshold")) {
        behaviors.add_getter(binding, released, getter(|_, engine, id| Ok(LuaValue::Number(input_actions::released_threshold(engine, id)))));
    }
    // A VehicleSeat's Throttle and Steer, "-1", "0" or "1", go with their floats: the float rounded, a half away from 0, and a
    // write to either is kept within -1 to 1 (Studio 0.751, recording physics-probes/eng-phys/vehicle_seat_floats/2026-12-17-073552-d782b1).
    // The float changes first, whichever is written (tools/parity/probes/loopback/studio_vehicle_seat_input.luau).
    for (float, whole) in [("ThrottleFloat", "Throttle"), ("SteerFloat", "Steer")] {
        let (Some(seat), Some(float), Some(whole)) = (class(&reflection, "VehicleSeat"), n(float), n(whole)) else { continue };
        behaviors.add_setter(seat, float, Rc::new(move |lua, engine, id, value| {
            let Some(info) = engine.reflection.class_property(seat, float).cloned() else { return Ok(()) };
            let Value::Number(number) = convert::coerce(lua, engine, &info, &value)? else { return Ok(()) };
            let number = number.clamp(-1.0, 1.0);
            set_property(engine, id, float, Value::Number(number));
            set_property(engine, id, whole, Value::Number(r_engine_kinds::world::ownership::in_kinds::Input::whole(number)));
            Ok(())
        }));
        behaviors.add_setter(seat, whole, Rc::new(move |lua, engine, id, value| {
            let Some(info) = engine.reflection.class_property(seat, whole).cloned() else { return Ok(()) };
            let Value::Number(number) = convert::coerce(lua, engine, &info, &value)? else { return Ok(()) };
            let number = number.clamp(-1.0, 1.0);
            set_property(engine, id, float, Value::Number(number));
            set_property(engine, id, whole, Value::Number(number));
            Ok(())
        }));
    }
    if let (Some(binding), Some(name)) = (class(&reflection, "InputBinding"), n("Deadzone")) {
        behaviors.add_setter(binding, name, Rc::new(move |lua, engine, id, value| {
            let class = engine.state.borrow().dom.at(id).class;
            let Some(info) = engine.reflection.class_property(class, name).cloned() else { return Ok(()) };
            let value = match convert::coerce(lua, engine, &info, &value)? {
                Value::NumberRange(range) => Value::NumberRange(dom::NumberRange::new(range.min.clamp(0.0, 1.0), range.max.clamp(0.0, 1.0))),
                other => other,
            };
            set_property(engine, id, name, value);
            Ok(())
        }));
    }
    // Measured: CornerRadius writes all four per-corner radii and reads back TopLeftRadius.
    if let (Some(corner), Some(radius)) = (class(&reflection, "UICorner"), n("CornerRadius")) {
        behaviors.add_getter(corner, radius, getter(|lua, engine, id| {
            let value = engine.state.borrow().dom.raw_get(id, K::TopLeftRadius as NameId).cloned().unwrap_or(Value::Nil);
            Ok(convert::to_lua(lua, engine, &value)?)
        }));
        behaviors.add_setter(corner, radius, Rc::new(move |_, engine, id, value| {
            let converted = convert::from_lua(&value);
            if !matches!(converted, Value::UDim(_)) {
                return raise(format!(
                    "Unable to assign property CornerRadius. UDim expected, got {}",
                    super::super::lua::typeof_value(engine, &value)
                ));
            }
            for name in [K::TopLeftRadius, K::TopRightRadius, K::BottomRightRadius, K::BottomLeftRadius] {
                set_property(engine, id, name as NameId, converted.clone());
            }
            let hooks = engine.hooks.borrow();
            let mut state = engine.state.borrow_mut();
            core::notify_changed(&mut state, &engine.reflection, &hooks, id, radius, None);
            Ok(())
        }));
    }
    drop(behaviors);
    engine.clear_member_cache();
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum ImageLayer {
    Screen,
    World,
}

/// For a playing Studio client, changing Image can precede drawing its new contents.
/// A GUI read does not issue a ContentProvider request or publish a fetch status.
#[derive(Default)]
struct GuiImages {
    pending: rustc_hash::FxHashMap<InstanceId, Option<&'static str>>,
    loaded: rustc_hash::FxHashSet<InstanceId>,
    first_draw: rustc_hash::FxHashMap<(ImageLayer, &'static str), u64>,
    presented: rustc_hash::FxHashSet<InstanceId>,
    unpresented: rustc_hash::FxHashSet<InstanceId>,
    hidden: Option<(u64, u64, u64)>,
}

impl GuiImages {
    fn versions(state: &State) -> (u64, u64, u64) {
        (state.dom.structure_version, state.dom.write_version, state.dom.direct_version)
    }

    fn install(engine: &Rc<Engine>) -> Option<Rc<std::cell::RefCell<Self>>> {
        if !engine.options.studio || engine.options.server() || engine.options.edit_mode() {
            return None;
        }
        let reflection = &engine.reflection;
        let label = class(reflection, "ImageLabel")?;
        let button = class(reflection, "ImageButton")?;
        let screen = class(reflection, "ScreenGui")?;
        let player = class(reflection, "PlayerGui")?;
        let billboard = class(reflection, "BillboardGui")?;
        let surface = class(reflection, "SurfaceGui")?;
        let part = class(reflection, "BasePart")?;
        let adornee = reflection.name_id("Adornee")?;
        let image = reflection.name_id("Image")?;
        let visible = reflection.name_id("Visible")?;
        let enabled = reflection.name_id("Enabled")?;
        let has_part = move |reflection: &crate::input::reflection::Reflection, state: &State, node| {
            let target = match state.dom.raw_get(node, adornee) {
                Some(Value::Instance(id)) => Some(*id),
                _ => state.dom.at(node).parent,
            };
            target.and_then(|id| state.dom.get(id)).is_some_and(|own| own.class == part || reflection.class(own.class).is_a(part))
        };
        // A targetless surface cannot start until it moves or its Adornee changes.
        // Keep it off the render path while the rest of the world changes.
        let classes = engine.reflection.clone();
        let target_changed = move |images: &mut Self, state: &State, id| {
            if !images.presented.contains(&id) && has_part(&classes, state, id) {
                images.unpresented.insert(id);
                images.hidden = None;
            } else {
                images.unpresented.remove(&id);
            }
        };
        let layer = move |engine: &Engine, state: &State, id| {
            let mut at = Some(id);
            let mut layer = None;
            while let Some(node) = at {
                let instance = state.dom.at(node);
                let class = instance.class;
                if class == player {
                    return layer.filter(|_| in_data_model(state, node));
                } else if class == screen || class == billboard || class == surface {
                    if matches!(state.dom.raw_get(node, enabled), Some(Value::Bool(false))) {
                        return None;
                    }
                    if class == screen {
                        layer = Some((ImageLayer::Screen, node));
                    } else {
                        // A billboard can submit an image without an adornee. A surface
                        // needs a part, even if the part itself is still in storage.
                        if class == surface && !has_part(&engine.reflection, state, node) {
                            return None;
                        }
                        layer = Some((ImageLayer::World, node));
                        if state.collection.departures.workspace().is_some_and(|workspace| state.dom.is_descendant_of(node, workspace)) {
                            return layer;
                        }
                    }
                } else if matches!(state.dom.raw_get(node, visible), Some(Value::Bool(false))) {
                    return None;
                }
                at = instance.parent;
            }
            None
        };
        let images = Rc::new(std::cell::RefCell::new(Self::default()));
        let register = move |images: &mut Self, state: &State, id| {
            let class = state.dom.at(id).class;
            if class != label && class != button {
                return;
            }
            images.hidden = None;
            let Some(Value::String(uri)) = state.dom.raw_get(id, image) else { return };
            if uri.as_bytes().is_empty() {
                images.pending.remove(&id);
                if images.loaded.contains(&id) {
                    images.pending.insert(id, None);
                }
            } else if let Some(key) = std::str::from_utf8(uri.as_bytes()).ok().and_then(content_provider::built_in_image) {
                images.pending.insert(id, Some(key));
            } else {
                images.forget(id);
            }
        };
        let copies = images.clone();
        let copied = target_changed.clone();
        *engine.gui.image_copies.borrow_mut() = Some(Box::new(move |state, pairs| {
            let mut images = copies.borrow_mut();
            for &(_, id) in pairs {
                if state.dom.at(id).class == surface {
                    copied(&mut images, state, id);
                } else {
                    register(&mut images, state, id);
                }
            }
        }));
        let writes = images.clone();
        let mut hooks = engine.hooks.borrow_mut();
        let mounted = images.clone();
        let moved = target_changed.clone();
        hooks.hierarchy_changed.push(Box::new(move |state, id, _, _| {
            if state.dom.at(id).class == surface {
                moved(&mut mounted.borrow_mut(), state, id);
            }
        }));
        let targeted = images.clone();
        hooks.add_non_motion_hook(&[adornee], Box::new(move |state, id, _| {
            if state.dom.at(id).class == surface {
                target_changed(&mut targeted.borrow_mut(), state, id);
            }
        }));
        hooks.add_non_motion_hook(&[image], Box::new(move |state, id, _| {
            register(&mut writes.borrow_mut(), state, id);
        }));
        let freed = images.clone();
        hooks.instance_freed.push(Box::new(move |_, id| {
            let mut images = freed.borrow_mut();
            images.forget(id);
            images.presented.remove(&id);
            images.unpresented.remove(&id);
        }));
        let render = images.clone();
        let idle = images.clone();
        engine.state.borrow_mut().sched.add_idle_hook(
            crate::input::scheduler::Phase::Render,
            Rc::new(move |_, engine, _| {
                let state = engine.state.borrow();
                let Self { pending, loaded, first_draw, hidden, unpresented, presented } = &mut *render.borrow_mut();
                let versions = Self::versions(&state);
                if (pending.is_empty() && unpresented.is_empty()) || *hidden == Some(versions) {
                    return Ok(());
                }
                // A stored tree can stay hidden for thousands of frames. A visible first draw
                // still needs another render even if nothing in the tree changes.
                let mut waiting = false;
                pending.retain(|&id, uri| {
                    // A hidden or detached label keeps the last image it submitted, even through a clear.
                    let Some((layer, owner)) = layer(engine, &state, id) else { return true };
                    if unpresented.contains(&owner) {
                        // A previously drawn screen image can start its world draw while
                        // the surface is being prepared. A new image starts afterwards.
                        if let Some(key) = *uri
                            && first_draw.get(&(ImageLayer::Screen, key)).is_some_and(|&start| start < state.sched.frame)
                        {
                            first_draw.entry((layer, key)).or_insert(state.sched.frame);
                        }
                        waiting = true;
                        return true;
                    }
                    let Some(key) = *uri else {
                        loaded.remove(&id);
                        return false;
                    };
                    // Labels drawn in the same frame see the same first use, regardless of iteration order.
                    if *first_draw.entry((layer, key)).or_insert(state.sched.frame) == state.sched.frame {
                        waiting = true;
                        loaded.remove(&id);
                        return true;
                    }
                    loaded.insert(id);
                    false
                });
                // A surface spends its first eligible render preparing its own contents,
                // even if its label is blank, hidden or not yet parented.
                unpresented.retain(|&id| {
                    if layer(engine, &state, id).is_none() {
                        return true;
                    }
                    presented.insert(id);
                    false
                });
                *hidden = (!waiting && (!pending.is_empty() || !unpresented.is_empty())).then_some(versions);
                Ok(())
            }),
            crate::input::scheduler::IdleHook {
                idle: Rc::new(move |engine| {
                    let state = engine.state.borrow();
                    let images = idle.borrow();
                    images.hidden == Some(Self::versions(&state))
                        || images.pending.keys().chain(images.unpresented.iter()).all(|&id| layer(engine, &state, id).is_none())
                }),
                skipped: None,
            },
        );
        Some(images)
    }

    fn forget(&mut self, id: InstanceId) {
        self.pending.remove(&id);
        self.loaded.remove(&id);
    }
}
