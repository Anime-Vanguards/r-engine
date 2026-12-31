//! What the crate `lualib` has of `derived`, which itself is in `engine`

use super::*;
use crate::derived::in_anim::DescriptionPartsInAnim as _;
use crate::in_engine::Engine;
use rbx_dom_weak::types as dom;
use rbx_dom_weak::types::Variant;
use std::rc::Rc;
use super::super::lua::convert;
use super::super::reflection::ScriptType;
use super::super::services::GetterFn;
use super::super::services::SetterFn;
use super::super::value::ContentValue;
use super::super::value::Str;

/// Derived.Install: registers every view and its getter / setter behaviours.
pub fn install(engine: &Rc<Engine>) {
    let reflection = engine.reflection.clone();
    let mut views = DerivedViews { description: DescriptionParts::of(&reflection).map(Rc::new), ..DerivedViews::default() };
    if let Some(parts) = &views.description { parts.install(engine); }
    let mut getters: Vec<(ClassId, NameId, GetterFn)> = Vec::new();
    let mut setters: Vec<(ClassId, NameId, SetterFn)> = Vec::new();

    let mut derive = |views: &mut DerivedViews, class_name: &str, name_str: &str, source: &str, events: ViewEvents, read: ReadFn, write: WriteFn| {
        let (Some(class), Some(name), Some(source)) = (reflection.class_id(class_name), reflection.name_id(name_str), reflection.name_id(source)) else {
            return;
        };
        let extra = crate::cost::read_property_extra(name_str);
        let (getter, setter) = view_behaviours(name, source, extra, read.clone(), write.clone());
        getters.push((class, name, getter));
        setters.push((class, name, setter));
        views.add(class, DerivedView { name, source, events, read, write });
    };

    let name_of = |n: &str| reflection.name_id(n);
    let unknown_font = reflection.enum_item("Font", "Unknown");
    let mut font_sizes: Vec<(f64, u32)> = Vec::new();
    if let Some(id) = reflection.enum_id("FontSize") {
        for &item in &reflection.enums[id as usize].items {
            let name = &reflection.enum_item_info(item).name;
            let digits: String = name.chars().filter(|c| c.is_ascii_digit()).collect();
            if let Ok(size) = digits.parse::<f64>() {
                font_sizes.push((size, item));
            }
        }
    }
    crate::sort::by(&mut font_sizes, |a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let font_sizes = Rc::new(font_sizes);

    for class_name in ["TextLabel", "TextButton", "TextBox"] {
        // Measured: setting Font fires FontFace then Font; Enum.Font.Unknown is ignored.
        let e = engine.clone();
        let read: ReadFn = Rc::new(move |face| match face {
            Some(Value::Font(face)) => super::super::lua::types::font_to_enum(&e, face).map_or(Value::Nil, Value::EnumItem),
            _ => unknown_font.map_or(Value::Nil, Value::EnumItem),
        });
        let e = engine.clone();
        let font_face = name_of("FontFace");
        let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
            let Some(item) = value.as_enum() else { return };
            if Some(item) == unknown_font {
                return;
            }
            let face = super::super::lua::types::font_from_enum(&e, item);
            if let Some(font_face) = font_face {
                raw_set(state, reflection, hooks, id, font_face, Value::Font(Rc::new(face)));
            }
        });
        derive(&mut views, class_name, "Font", "FontFace", ViewEvents::After, read, write);

        // Measured: FontSize reads as the smallest Enum.FontSize >= TextSize (Size96 at most).
        let sizes = font_sizes.clone();
        let read: ReadFn = Rc::new(move |size| {
            let value = size.and_then(Value::as_number).unwrap_or(8.0);
            sizes.iter().find(|(s, _)| *s >= value).or(sizes.last()).map_or(Value::Nil, |(_, item)| Value::EnumItem(*item))
        });
        let text_size = name_of("TextSize");
        let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
            let Some(item) = value.as_enum() else { return };
            let digits: String = reflection.enum_item_info(item).name.chars().filter(|c| c.is_ascii_digit()).collect();
            if let (Ok(size), Some(text_size)) = (digits.parse::<f64>(), text_size) {
                raw_set(state, reflection, hooks, id, text_size, Value::Number(size));
            }
        });
        derive(&mut views, class_name, "FontSize", "TextSize", ViewEvents::EveryAfter, read, write);

        let identity: ReadFn = Rc::new(|value| value.cloned().unwrap_or(Value::Nil));
        let wrapped = name_of("TextWrapped");
        let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
            if let Some(wrapped) = wrapped {
                raw_set(state, reflection, hooks, id, wrapped, value);
            }
        });
        derive(&mut views, class_name, "TextWrap", "TextWrapped", ViewEvents::None, identity, write);
        color_view(&mut views, &mut derive, class_name, "TextColor", "TextColor3", &reflection, nearest_brick_color);
    }
    color_view(&mut views, &mut derive, "GuiObject", "BackgroundColor", "BackgroundColor3", &reflection, nearest_brick_color);
    color_view(&mut views, &mut derive, "GuiObject", "BorderColor", "BorderColor3", &reflection, nearest_brick_color);
    // A part's BrickColor is the nearest palette colour to its Color, and writing it sets Color (measured in a playing
    // client, Studio 0.744: either write fires BrickColor's events and then Color's, tools/parity/probes/changed.luau and
    // derived_changed.luau).
    color_view(&mut views, &mut derive, "BasePart", "BrickColor", "Color", &reflection, part_brick_color);
    // A BodyColors' brick colours are views of its Color3s, as a GUI object's are (measured, a 0.747 server offline: the stand-in
    // avatar's Body Colors, its Color3s set from the description, reads Bright yellow, Bright blue and Br. yellowish green,
    // tools/parity/probes/loopback/character_appearance_offline.luau)
    // (a write "will also set" the Color3: the BrickColor's Color as BrickColor.Color reads it, n * (1 / 255))
    for limb in BODY_LIMBS {
        let source = name_of(&format!("{limb}Color3"));
        let read: ReadFn = Rc::new(nearest_brick_color);
        let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
            if let (Some(color), Some(source)) = (shown_brick_color(&value), source) {
                raw_set(state, reflection, hooks, id, source, Value::Color3(color));
            }
        });
        derive(&mut views, "BodyColors", &format!("{limb}Color"), &format!("{limb}Color3"), ViewEvents::Before, read, write);
    }

    // A Sound's Pitch is its PlaybackSpeed's deprecated name, which Roblox's RbxCharacterSounds writes (measured, a 0.747 client:
    // tools/parity/probes/sound_pitch.luau): it reads PlaybackSpeed; a write of either name stores PlaybackSpeed, held to 0..20 as a
    // float32 (a number's text counts, other text and nil store 0: not measured), and fires PlaybackSpeed's events, then Pitch's (a Studio
    // 0.751 play test's client and server, where 0.747's client fired Pitch's first).
    let identity: ReadFn = Rc::new(|value| value.cloned().unwrap_or(Value::Nil));
    let speed = name_of("PlaybackSpeed");
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        if let (Some(speed), Value::Number(number)) = (speed, value) && !number.is_nan() {
            raw_set(state, reflection, hooks, id, speed, Value::Number(f64::from(number.clamp(0.0, 20.0) as f32)));
        }
    });
    derive(&mut views, "Sound", "Pitch", "PlaybackSpeed", ViewEvents::After, identity, write);

    // A Sparkles' Color is its SparkleColor seen through the default sparkle colour (144, 25, 255 in bytes): each of red and green
    // read as the stored channel times 255 over 144 or 25, in single precision, and a write of Color stores each times 144 or 25 over
    // 255; blue is the same in both, and only SparkleColor fires Changed (a Studio 0.751 server, our own automation tool's recording:
    // tools/parity/probes/studio_sparkles_color.luau, 15 lines to the bit; studio_fx_links.luau). The reference page says Color
    // "functions identically" to SparkleColor.
    const SPARKLE: [f32; 2] = [144.0, 25.0];
    let read: ReadFn = Rc::new(|value| match value {
        Some(Value::Color3(c)) => Value::Color3(dom::Color3::new((c.r * 255.0) / SPARKLE[0], (c.g * 255.0) / SPARKLE[1], c.b)),
        other => other.cloned().unwrap_or(Value::Nil),
    });
    let sparkle = name_of("SparkleColor");
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        if let (Value::Color3(c), Some(sparkle)) = (&value, sparkle) {
            let stored = dom::Color3::new((c.r * SPARKLE[0]) / 255.0, (c.g * SPARKLE[1]) / 255.0, c.b);
            raw_set(state, reflection, hooks, id, sparkle, Value::Color3(stored));
        }
    });
    derive(&mut views, "Sparkles", "Color", "SparkleColor", ViewEvents::None, read, write);

    // Measured: Transparency reads BackgroundTransparency; on text objects writing it also sets
    // TextTransparency (events: TextTransparency, BackgroundTransparency; none for Transparency).
    let identity: ReadFn = Rc::new(|value| value.cloned().unwrap_or(Value::Nil));
    let text_transparency = name_of("TextTransparency");
    let background = name_of("BackgroundTransparency");
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        let class = state.dom.at(id).class;
        let text = ["TextLabel", "TextButton", "TextBox"].iter().any(|c| reflection.is_a(class, c));
        if let (true, Some(name)) = (text, text_transparency) {
            raw_set(state, reflection, hooks, id, name, value.clone());
        }
        if let Some(name) = background {
            raw_set(state, reflection, hooks, id, name, value);
        }
    });
    derive(&mut views, "GuiObject", "Transparency", "BackgroundTransparency", ViewEvents::None, identity, write);

    // IgnoreGuiInset is true unless ScreenInsets is CoreUISafeInsets (events: IgnoreGuiInset, ScreenInsets). Documented
    // (ScreenGui.IgnoreGuiInset): false sets ScreenInsets to CoreUISafeInsets; "If this property is changed to true and
    // ScreenInsets is currently set to CoreUISafeInsets, ScreenInsets will be set to DeviceSafeInsets", so true leaves any
    // other inset as it is.
    let core_insets = reflection.enum_item("ScreenInsets", "CoreUISafeInsets");
    let device_insets = reflection.enum_item("ScreenInsets", "DeviceSafeInsets");
    let read: ReadFn = Rc::new(move |insets| Value::Bool(insets.and_then(Value::as_enum) != core_insets));
    let screen_insets = name_of("ScreenInsets");
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        let Some(name) = screen_insets else {
            return;
        };
        let on = !matches!(value, Value::Nil | Value::Bool(false));
        let item = if !on {
            core_insets
        } else if state.dom.raw_get(id, name).and_then(Value::as_enum) == core_insets {
            device_insets
        } else {
            None
        };
        if let Some(item) = item {
            raw_set(state, reflection, hooks, id, name, Value::EnumItem(item));
        }
    });
    derive(&mut views, "ScreenGui", "IgnoreGuiInset", "ScreenInsets", ViewEvents::Before, read, write);

    let identity: ReadFn = Rc::new(|value| value.cloned().unwrap_or(Value::Nil));
    let auto_localize = name_of("AutoLocalize");
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        if let Some(name) = auto_localize {
            raw_set(state, reflection, hooks, id, name, value);
        }
    });
    derive(&mut views, "GuiBase2d", "Localize", "AutoLocalize", ViewEvents::None, identity.clone(), write);

    // TrussPart.Style is the lowercase `style` a file holds (Roblox's API dump: Style is scriptable and not saved, style saved and
    // hidden from scripts). Two stores of their own lost a script's style in a recording's scene, and a file's to its scripts.
    let truss_style = name_of("style");
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        if let Some(name) = truss_style {
            raw_set(state, reflection, hooks, id, name, value);
        }
    });
    derive(&mut views, "TrussPart", "Style", "style", ViewEvents::None, identity.clone(), write);
    // (its events are Style's: Studio 0.751, a client and a server, tools/parity/probes/second_name_events.luau)
    views.renamed.extend(truss_style.zip(name_of("Style")));

    // TorsionSpringConstraint.LimitEnabled, deprecated for LimitsEnabled, is the same setting: a write of either reads back
    // through the other (Studio 0.751's server: tools/parity/probes/studio_attachment_reads.luau)
    let limits = name_of("LimitsEnabled");
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        if let Some(name) = limits {
            raw_set(state, reflection, hooks, id, name, value);
        }
    });
    derive(&mut views, "TorsionSpringConstraint", "LimitEnabled", "LimitsEnabled", ViewEvents::None, identity, write);
    if let (Some(class), Some(limits), Some(angle)) = (reflection.class_id("TorsionSpringConstraint"), limits, name_of("MaxAngle")) {
        views.torsion_limits = Some((class, limits, angle));
    }

    // Measured (Studio 2026-10-16): Model.WorldPivot is the stored WorldPivotData (what files and
    // clones carry), identity while unset; Model:GetPivot reads the same store (lua/services.luau).
    let read: ReadFn = Rc::new(|value| match value {
        Some(Value::Dom(variant)) if matches!(**variant, Variant::CFrame(_)) => Value::Dom(variant.clone()),
        Some(Value::Dom(variant)) => match &**variant {
            Variant::OptionalCFrame(Some(cframe)) => Value::Dom(Rc::new(Variant::CFrame(*cframe))),
            _ => Value::Dom(Rc::new(Variant::CFrame(dom::CFrame::new(dom::Vector3::new(0.0, 0.0, 0.0), dom::Matrix3::identity())))),
        },
        _ => Value::Dom(Rc::new(Variant::CFrame(dom::CFrame::new(dom::Vector3::new(0.0, 0.0, 0.0), dom::Matrix3::identity())))),
    });
    // (its events are WorldPivot's, and every write fires them, also one of the value it has: Studio 0.751, a client and a server,
    // tools/parity/probes/reset_views.luau, second_name_events.luau, weld_model_moves_after.luau)
    let pivot = name_of("WorldPivotData").zip(name_of("WorldPivot"));
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        crate::world::joints::store_pivot(state, reflection, hooks, id, value);
    });
    derive(&mut views, "Model", "WorldPivot", "WorldPivotData", ViewEvents::None, read, write);
    views.renamed.extend(pivot);

    // Content views of string asset ids: every Content property with a string sibling
    // (Reflection::content_sibling: Image, AnimationId, TextureID, Sound's SoundId). Measured: events
    // ImageContent, Image; each readable and settable through the other (Animation, SpecialMesh,
    // Sound, MeshPart, Sky, 2026-10-12). Which of the two a file holds does not matter here: Studio 0.740's
    // dump marked the string as the serialized one, 0.747's marks the Content, and the pairs are the same.
    let mut content_views: Vec<(String, String, String)> = Vec::new();
    for class in &reflection.classes {
        for (&property_name, &index) in &class.properties {
            let property = reflection.property(index);
            if property.owner != class.id || property.script_type != ScriptType::Content {
                continue;
            }
            let Some(source) = reflection.content_sibling(class.id, property_name) else { continue };
            // (Decal's colour map views, below)
            if &*class.name == "Decal" && reflection.name(property_name) == "ColorMapContent" {
                continue;
            }
            content_views.push((class.name.to_string(), reflection.name(property_name).to_string(), reflection.name(source).to_string()));
        }
    }
    crate::sort::ord(&mut content_views);
    let content_view = |source: Option<NameId>| -> (ReadFn, WriteFn) {
        let read: ReadFn = Rc::new(|uri| match uri {
            Some(Value::String(uri)) if !uri.is_empty() => Value::Content(Rc::new(ContentValue::Uri(uri.clone()))),
            _ => Value::Content(Rc::new(ContentValue::None)),
        });
        let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
            let uri = match &value {
                Value::Content(content) => content.uri().cloned().unwrap_or_default(),
                _ => Str::default(),
            };
            if let Some(source) = source {
                raw_set(state, reflection, hooks, id, source, Value::String(uri));
            }
        });
        (read, write)
    };
    for (class_name, name, source_name) in content_views {
        let (read, write) = content_view(name_of(&source_name));
        // (a Sound's SoundId fires before its AudioContent, where the others' Content fires first: Studio 0.751, a client and a
        // server, tools/parity/probes/reset_views.luau)
        let events = if class_name == "Sound" { ViewEvents::After } else { ViewEvents::Before };
        derive(&mut views, &class_name, &name, &source_name, events, read, write);
    }
    // Decal's ColorMap and ColorMapContent are its Texture and TextureContent under other names: what one of the four is written
    // the other three read, and a write of any (that changes it) fires TextureContent's events, Texture's, ColorMap's and then
    // ColorMapContent's, each Changed with its property's signal; a write of what it holds fires none, and a clone holds the four
    // as its template did (measured in Roblox 0.747, a client and a server: a Decal and a Texture, each of the four written a
    // string or a Content; tools/parity/probes/decal_color_map.luau).
    let texture = name_of("Texture");
    let color_map: ReadFn = Rc::new(|value| value.cloned().filter(|value| !value.is_nil()).unwrap_or_else(|| Value::String(Str::default())));
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        if let Some(texture) = texture {
            raw_set(state, reflection, hooks, id, texture, value);
        }
    });
    derive(&mut views, "Decal", "ColorMap", "Texture", ViewEvents::After, color_map, write);
    let (read, write) = content_view(texture);
    derive(&mut views, "Decal", "ColorMapContent", "Texture", ViewEvents::After, read, write);

    // BasePart.Color is stored in 1/255 steps (`uint8_t(int(channel * 255.0f)) / 255.0f`, measured in Studio 0.747:
    // direct writes and TweenService blends both cut each channel down to whole 1/255 steps, tools/parity/probes/tween_color.luau).
    if let (Some(base_part), Some(color)) = (reflection.class_id("BasePart"), reflection.name_id("Color"))
        && let Some(info) = reflection.class_property(base_part, color).cloned()
    {
        setters.push((
            base_part,
            color,
            Rc::new(move |lua, engine, id, value| {
                let coerced = convert::coerce(lua, engine, &info, &value)?;
                let quantized = match coerced {
                    Value::Color3(c) => Value::Color3(part_color(c)),
                    other => other,
                };
                crate::lua::instance::set_property(engine, id, color, quantized);
                Ok(())
            }),
        ));
    }

    // BasePart.CurrentPhysicalProperties: the CustomPhysicalProperties set, else the Material's (PhysicalProperties.new(material),
    // with its AcousticAbsorption), as a client reads it (measured, Studio 0.747, a client and a server: Plastic 0.7, 0.3, 0.5, 1, 1,
    // 0.3, Wood, Neon, Ice, Concrete, Granite, Air, Water, a custom one and one cleared again: tools/parity/probes/
    // instance_api_texts.luau, readonly_properties.luau). Its Changed fires beside Material's and CustomPhysicalProperties'
    // (part companions).
    if let (Some(base_part), Some(current), Some(material), Some(custom)) =
        (reflection.class_id("BasePart"), name_of("CurrentPhysicalProperties"), name_of("Material"), name_of("CustomPhysicalProperties"))
    {
        let variant_names = VariantNames::of(&reflection);
        let getter: GetterFn = Rc::new(move |lua, engine, id| {
            let value = {
                let state = engine.state.borrow();
                match state.dom.raw_get(id, custom) {
                    Some(value @ Value::Dom(variant)) if matches!(**variant, Variant::PhysicalProperties(dom::PhysicalProperties::Custom(_))) => value.clone(),
                    // (a script's PhysicalProperties.new(...), kept as it was given: a copy of it)
                    Some(value @ Value::Lua(_)) => value.clone(),
                    // (else the MaterialVariant's: material_variant_properties)
                    _ => match variant_names.and_then(|names| material_variant_properties(&state.dom, &names, id)) {
                        Some(value) => value.clone(),
                        None => {
                            let item = state.dom.raw_get(id, material).and_then(Value::as_enum);
                            let name = item.map_or("Plastic", |item| &*engine.reflection.enum_item_info(item).name);
                            material_physical_properties(name)
                        }
                    },
                }
            };
            if let Value::Lua(held) = &value
                && let Some(copy) = crate::lua::instance::copied_datatype(lua, held)?
            {
                return Ok(copy);
            }
            Ok(convert::to_lua(lua, engine, &value)?)
        });
        getters.push((base_part, current, getter));
    }

    // BasePart.ExtentsCFrame is the part's CFrame, and reading it reads the part's place (world/joints/unread.rs). ExtentsSize is its
    // Size as physics takes it: a ball is as wide as its shortest side, a cylinder as round as the shorter of its Y and Z
    // (tools/parity/probes/part_extents.luau). Neither has a Changed event of its own. Terrain's size is its own (services/mod.rs).
    if let Some(base_part) = reflection.class_id("BasePart") {
        if let (Some(extents), Some(cframe)) = (name_of("ExtentsCFrame"), name_of("CFrame")) {
            getters.push((base_part, extents, Rc::new(move |lua, engine, id| crate::lua::instance::read_property(lua, engine, id, cframe))));
        }
        if let (Some(extents), Some(size), Some(shape)) = (name_of("ExtentsSize"), name_of("Size"), name_of("Shape")) {
            let getter: GetterFn = Rc::new(move |lua, engine, id| {
                let round = {
                    let state = engine.state.borrow();
                    let shape = state.dom.raw_get(id, shape).and_then(Value::as_enum).map(|item| &*engine.reflection.enum_item_info(item).name);
                    match (shape, state.dom.raw_get(id, size)) {
                        (Some(shape @ ("Ball" | "Cylinder")), Some(Value::Vector3(size))) => {
                            let across = size.y.min(size.z);
                            Some(if shape == "Ball" {
                                let across = across.min(size.x);
                                dom::Vector3::new(across, across, across)
                            } else {
                                dom::Vector3::new(size.x, across, across)
                            })
                        }
                        _ => None,
                    }
                };
                match round {
                    Some(size) => Ok(convert::to_lua(lua, engine, &Value::Vector3(size))?),
                    None => crate::lua::instance::read_property(lua, engine, id, size),
                }
            });
            getters.push((base_part, extents, getter));
        }
    }

    let mut behaviors = engine.behaviors.borrow_mut();
    for (class, name, getter) in getters {
        behaviors.add_getter(class, name, getter);
    }
    for (class, name, setter) in setters {
        behaviors.add_setter(class, name, setter);
    }
    drop(behaviors);
    views.add_part_companions(&reflection);
    views.add_attachment_events(&reflection);
    views.accessories = AccessoryFields::install(engine);
    // A CharacterMesh keeps an asset's number and its Content, and a write of either sets both (services/documented.rs character_mesh),
    // so a reset by either is a write of what a new one reads (Studio 0.751, a client and a server:
    // tools/parity/probes/reset_other_name.luau)
    if let Some(class) = reflection.class_id("CharacterMesh") {
        for base in ["Mesh", "BaseTexture", "OverlayTexture"] {
            let reads = [("Id", Value::Number(0.0)), ("Content", Value::Content(Rc::new(ContentValue::None)))];
            views.computed.extend(reads.into_iter().filter_map(|(end, value)| Some(((class, name_of(&format!("{base}{end}"))?), value))));
        }
    }
    let mut hooks = engine.hooks.borrow_mut();
    // (the services came first: camera_fov.rs)
    views.computed.extend(std::mem::take(&mut hooks.derived.computed));
    hooks.derived = views;
    drop(hooks);
    engine.clear_member_cache();
}

/// A GUI object's BrickColor view of a Color3 (BackgroundColor, BorderColor, TextColor): BrickColor.new(Color3)'s
/// nearest colour (lune-roblox's brick_color.rs: float32 L1 against each brick colour's Color, the lowest number on a
/// tie; not-a-number and infinite channels give Medium stone grey). Measured equal to BrickColor.new over 502 palette
/// midpoints in a 0.747 client and server (tools/parity/probes/brickcolor_views.luau).
#[doc(hidden)]
pub fn nearest_brick_color(value: Option<&Value>) -> Value {
    let brick = match value.and_then(Value::as_color3) {
        Some(color) => dom::BrickColor::from(lune_roblox::datatypes::types::BrickColor::from(lune_roblox::datatypes::types::Color3::from(color))),
        None => dom::BrickColor::from_number(194).unwrap_or(dom::BrickColor::MediumStoneGrey),
    };
    Value::Dom(Rc::new(Variant::BrickColor(brick)))
}

/// Methods of `DescriptionParts` that need what only this crate and those above it have
pub(crate) trait DescriptionPartsInLualib: ::core::marker::Sized {
    /// [`find`](Self::find) for a script's read or write, which pays for the children it looks at.
    fn find_charged(&self, engine: &Engine, id: InstanceId, kind: crate::reflection::EnumItemId) -> Option<InstanceId>;
    fn install(self: &Rc<Self>, engine: &Rc<Engine>);
}

impl DescriptionPartsInLualib for DescriptionParts {
    fn find_charged(&self, engine: &Engine, id: InstanceId, kind: crate::reflection::EnumItemId) -> Option<InstanceId> {
        let (found, looked) = {
            let state = engine.state.borrow();
            let children = state.dom.at(id).children.slice();
            let found = self.find(&state, id, kind);
            (found, found.and_then(|x| children.iter().position(|&y| y == x)).map_or(children.len(), |at| at + 1))
        };
        crate::lua::instance::charge_find(engine, looked, false);
        found
    }

    fn install(self: &Rc<Self>, engine: &Rc<Engine>) {
        let mut behaviors = engine.behaviors.borrow_mut();
        for &(kind, names) in &self.parts {
            for (name, source) in names.into_iter().zip(self.fields) {
                let parts = self.clone();
                behaviors.add_getter(self.parent, name, Rc::new(move |lua, engine, id| {
                    crate::lua::instance::materialize(engine, id);
                    let child = parts.find_charged(engine, id, kind);
                    let (object, property) = child.map_or((id, name), |x| (x, source));
                    crate::lua::instance::read_property(lua, engine, object, property)
                }));
                let parts = self.clone();
                let Some(info) = engine.reflection.class_property(self.parent, name).cloned() else { continue };
                behaviors.add_setter(self.parent, name, Rc::new(move |lua, engine, id, value| {
                    let value = convert::coerce(lua, engine, &info, &value)?;
                    crate::lua::instance::materialize(engine, id);
                    let found = parts.find_charged(engine, id, kind);
                    let mut state = engine.state.borrow_mut();
                    let r = &engine.reflection;
                    let hooks = engine.hooks.borrow();
                    if let Some(child) = found {
                        core::raw_set(&mut state, r, &hooks, child, source, value);
                    } else {
                        let cost = crate::cost::created(r, parts.child);
                        state.sched.charge(cost);
                        crate::boundary::add_cost(cost);
                        let child = core::create(&mut state, r, parts.child);
                        core::raw_set_silent(&mut state, r, child, parts.kind, Value::EnumItem(kind));
                        for (legacy, key) in names.into_iter().zip(parts.fields) {
                            if let Some(old) = state.dom.at(id).stored(legacy).cloned() {
                                core::raw_set_silent(&mut state, r, child, key, old);
                            }
                        }
                        core::raw_set_silent(&mut state, r, child, source, value);
                        core::set_parent(&mut state, r, &hooks, child, Some(id)).map_err(crate::lua::Flow::Error)?;
                    }
                    Ok(())
                }));
            }
        }
        let parts = self.clone();
        let r = engine.reflection.clone();
        engine.hooks.borrow_mut().add_non_motion_hook(&[self.kind, self.fields[0], self.fields[1]], Box::new(move |state, id, name| {
            let child = state.dom.at(id);
            if child.class == parts.child && let Some(parent) = child.parent {
                parts.notify(state, &r, id, parent, Some(name), false);
            }
        }));
    }
}

/// Methods of `AccessoryFields` that need what only this crate and those above it have
pub(crate) trait AccessoryFieldsInLualib: ::core::marker::Sized {
    fn install(engine: &Rc<Engine>) -> Option<Rc<Self>>;
}

impl AccessoryFieldsInLualib for AccessoryFields {
    fn install(engine: &Rc<Engine>) -> Option<Rc<Self>> {
        let r = engine.reflection.clone();
        let fields = ["Hat", "Hair", "Face", "Neck", "Shoulder", "Front", "Back", "Waist"].iter().filter_map(|&name| {
            let field = if name == "Shoulder" { "Shoulders" } else { name };
            Some((r.enum_item("AccessoryType", name)?, r.name_id(&format!("{field}Accessory"))?))
        }).collect();
        let parts = Rc::new(Self {
            parent: r.class_id("HumanoidDescription")?, child: r.class_id("AccessoryDescription")?,
            kind: r.name_id("AccessoryType")?, layered: r.name_id("IsLayered")?, fields,
        });
        let asset = r.name_id("AssetId")?;
        for &(_, name) in &parts.fields {
            let entries = parts.clone();
            engine.behaviors.borrow_mut().add_getter(parts.parent, name, Rc::new(move |lua, engine, id| {
                crate::lua::instance::materialize(engine, id);
                let looked = engine.state.borrow().dom.at(id).children.slice().len();
                crate::lua::instance::charge_find(engine, looked, false);
                let state = engine.state.borrow();
                let mut ids = String::new();
                for &part in state.dom.at(id).children.slice() {
                    if entries.field(&state, part) != Some(name) { continue; }
                    if !ids.is_empty() { ids.push(','); }
                    ids.push_str(&state.dom.raw_get(part, asset).and_then(Value::as_number).unwrap_or(0.0).to_string());
                }
                drop(state);
                if ids.is_empty() { return crate::lua::instance::read_property(lua, engine, id, name); }
                Ok(crate::luau::Value::String(lua.create_string(ids)?))
            }));
        }
        let watch: Vec<_> = ["AccessoryType", "IsLayered", "AssetId", "Position", "Rotation", "Scale", "Order", "Puffiness"].iter().filter_map(|n| r.name_id(n)).collect();
        let entries = parts.clone();
        engine.hooks.borrow_mut().add_non_motion_hook(&watch, Box::new(move |state, id, _| {
            let part = state.dom.at(id);
            if part.class == entries.child && let Some(owner) = part.parent { entries.notify(state, &r, id, owner); }
        }));
        Some(parts)
    }
}
