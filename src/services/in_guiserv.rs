//! What the crate `guiserv` has of `services`, which itself is in `services`

use super::*;
use mlua::prelude::*;
use rbx_dom_weak::types as dom;
use std::rc::Rc;

pub fn install_gui_behaviors(engine: &Rc<Engine>) {
    let reflection = engine.reflection.clone();
    let mut behaviors = engine.behaviors.borrow_mut();
    let n = |name: &str| reflection.name_id(name);
    // (a host layer's TextService:GetTextSize, measuring with real fonts, replaces this one)
    crate::text_measure::install(engine, &mut behaviors);

    for class_name in ["TextLabel", "TextButton", "TextBox"] {
        let Some(class) = class(&reflection, class_name) else { continue };
        // (its Text as it shows, rich markup read: gui/rich_text.rs; a host layer that parses rich text may give its own)
        behaviors.add_getter(class, K::ContentText as NameId, getter(|lua, engine, id| {
            let shown = crate::gui::rich_text::content_text(&engine.state.borrow(), &engine.reflection, id);
            Ok(LuaValue::String(lua.create_string(shown)?))
        }));
        // (empty until the text object is in the DataModel: measured, 0.747, tools/parity/probes/readonly_properties.luau;
        // there its Text as automatic localization shows it)
        if let Some(name) = n("LocalizedText") {
            let automatic = localization::Automatic::new(&reflection);
            behaviors.add_getter(class, name, getter(move |lua, engine, id| {
                if !in_data_model(&engine.state.borrow(), id) {
                    return Ok(LuaValue::String(lua.create_string("")?));
                }
                let mut text = engine.state.borrow().dom.raw_get(id, K::Text as NameId).cloned().unwrap_or(Value::String(Str::default()));
                let shown = match (&automatic, &text) {
                    (Some(automatic), Value::String(own)) => automatic.localized(engine, &mut engine.state.borrow_mut(), id, own),
                    _ => None,
                };
                if let Some(shown) = shown {
                    text = Value::String(shown);
                }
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
    // IsLoaded: false for an image with none set (Studio 0.751, a play test's client reads a new ImageLabel's and ImageButton's:
    // tools/parity/probes/studio_defaults_gui1.luau); one that has an image reads true, as nothing loads here
    for class_name in ["ImageLabel", "ImageButton"] {
        if let (Some(class), Some(name), Some(image), Some(image_content)) = (class(&reflection, class_name), n("IsLoaded"), n("Image"), n("ImageContent")) {
            behaviors.add_getter(class, name, getter(move |_, engine, id| {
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
                let overrides = match args.get(after + 3) {
                    LuaValue::Nil => false,
                    LuaValue::Boolean(on) => *on,
                    LuaValue::Number(number) => *number != 0.0,
                    LuaValue::Integer(number) => *number != 0,
                    other => return raise(format!("Unable to cast {} to bool", tween::cast_name(engine, other))),
                };
                let time = if args.get(after + 2).is_nil() { None } else { Some(tween::float_arg(lua, engine, args, after + 2)?) };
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
    // Settings only a plugin or the engine's own scripts use (reflection.rs CAPABILITY_ONLY): a game script's read and
    // write raise as a client's do; the engine reads the stored values itself
    for &(class_name, member, capability) in crate::reflection::CAPABILITY_ONLY {
        let (Some(owner), Some(name)) = (class(&reflection, class_name), n(member)) else { continue };
        let read = format!("The current thread cannot read '{member}' (lacking capability {capability})");
        let write = format!("The current thread cannot write '{member}' (lacking capability {capability})");
        behaviors.add_getter(owner, name, getter(move |_, _, _| raise(read.clone())));
        behaviors.add_setter(owner, name, Rc::new(move |_, _, _, _| raise(write.clone())));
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
        ("RopeConstraint", "WinchSpeed", 0.0, f64::INFINITY),
        // (angles, lengths and sizes: Studio 0.751, recording physics-probes/eng-phys/constraint_ranges/2026-12-17-063503-804787)
        ("HingeConstraint", "Radius", 0.0, f64::INFINITY),
        ("BallSocketConstraint", "Radius", 0.0, f64::INFINITY),
        ("CylindricalConstraint", "LowerAngle", -180.0, 180.0),
        ("RodConstraint", "Length", 0.2f32 as f64, f64::INFINITY),
        ("RodConstraint", "Thickness", 0.0, f64::INFINITY),
        ("RopeConstraint", "Thickness", 0.0, f64::INFINITY),
        ("RopeConstraint", "WinchTarget", 0.0, f64::INFINITY),
        ("SpringConstraint", "MinLength", 0.0, f64::INFINITY),
        ("SpringConstraint", "MaxLength", 0.1f32 as f64, f64::INFINITY),
        ("SpringConstraint", "Radius", 0.0, f64::INFINITY),
        ("SpringConstraint", "Thickness", 0.0, f64::INFINITY),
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
        ("RopeConstraint", "Length", 0.0, f64::INFINITY),
        ("SpringConstraint", "FreeLength", 0.1f32 as f64, f64::INFINITY),
        ("AlignPosition", "Responsiveness", 5.0, 200.0),
        ("AlignOrientation", "Responsiveness", 5.0, 200.0),
        ("BasePart", "RootPriority", -127.0, 127.0),
        ("ControllerPartSensor", "LadderSearchHeight", 0.0, f64::INFINITY),
        ("ControllerPartSensor", "LadderSearchOffset", 0.0, f64::INFINITY),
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
    // InputBinding.PressedThreshold "must be greater than or equal to ReleasedThreshold or else it will be clamped to" it, and
    // ReleasedThreshold "must be less than or equal to PressedThreshold or else it will be clamped to" it (their pages)
    for (member, other, at_least) in [("PressedThreshold", "ReleasedThreshold", true), ("ReleasedThreshold", "PressedThreshold", false)] {
        let (Some(binding), Some(name), Some(other)) = (class(&reflection, "InputBinding"), n(member), n(other)) else { continue };
        behaviors.add_setter(binding, name, Rc::new(move |lua, engine, id, value| {
            let Some(info) = engine.reflection.class_property(binding, name).cloned() else { return Ok(()) };
            let limit = engine.state.borrow().dom.number(id, other);
            let value = match (convert::coerce(lua, engine, &info, &value)?, limit) {
                (Value::Number(number), Some(limit)) => Value::Number(if at_least { number.max(limit) } else { number.min(limit) }),
                (value, _) => value,
            };
            set_property(engine, id, name, value);
            Ok(())
        }));
    }
    // A VehicleSeat's Throttle and Steer, "-1", "0" or "1", go with their floats: the float rounded, a half away from 0, and a
    // write to either is kept within -1 to 1 (Studio 0.751, recording physics-probes/eng-phys/vehicle_seat_floats/2026-12-17-073552-d782b1).
    for (float, whole) in [("ThrottleFloat", "Throttle"), ("SteerFloat", "Steer")] {
        let (Some(seat), Some(float), Some(whole)) = (class(&reflection, "VehicleSeat"), n(float), n(whole)) else { continue };
        behaviors.add_setter(seat, float, Rc::new(move |lua, engine, id, value| {
            let Some(info) = engine.reflection.class_property(seat, float).cloned() else { return Ok(()) };
            let Value::Number(number) = convert::coerce(lua, engine, &info, &value)? else { return Ok(()) };
            let number = number.clamp(-1.0, 1.0);
            set_property(engine, id, float, Value::Number(number));
            set_property(engine, id, whole, Value::Number(number.round()));
            Ok(())
        }));
        behaviors.add_setter(seat, whole, Rc::new(move |lua, engine, id, value| {
            let Some(info) = engine.reflection.class_property(seat, whole).cloned() else { return Ok(()) };
            let Value::Number(number) = convert::coerce(lua, engine, &info, &value)? else { return Ok(()) };
            let number = number.clamp(-1.0, 1.0);
            set_property(engine, id, whole, Value::Number(number));
            set_property(engine, id, float, Value::Number(number));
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
    // (ApplyLayout, UIPageLayout navigation, the Absolute* / TextBounds getters and the
    // CanvasPosition setter are the layout's: crate::gui)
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
