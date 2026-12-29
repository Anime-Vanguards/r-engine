//! What the crate `gui` has of `text_measure`, which itself is in `kinds`

use super::*;
use crate::in_engine::Engine;
use crate::lua::Args;
use crate::lua::Flow;
use crate::lua::Ret;
use crate::lua::convert;
use crate::lua::raise;
use crate::lua::values;
use crate::reflection::K;
use crate::reflection::NameId;
use crate::scheduler::JobTarget;
use crate::services::in_engine::Behaviors;
use crate::services::in_engine::FIRST;
use crate::services::in_engine::method;
use crate::services::in_engine::strings;
use crate::value::FontValue;
use crate::value::Value;
use mlua::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::HashSet;
use std::rc::Rc;

/// Reads the face a cloud family's weight and style measure with, if `named` is one ([`cloud::prepare`]), or that of a family of
/// a Studio install whose face is an asset ([`installed`]): every measurement of a FontFace does, before [`face`] or
/// [`face_sized`]
pub fn prepare_cloud(engine: &Engine, named: &str, weight: &str, style: &str) {
    if let Some(CloudId::Asset(load)) = cloud_id(named)
        && let Some(family) = cloud::family_id(&load)
    {
        cloud::prepare(engine, family, weight, style);
    } else if let Some((path, _)) = family_file(named)
        && let Some((_, installed::Source::Asset(id))) = installed::face(path, weight, style)
    {
        cloud::prepare_face(engine, *id);
    }
}

/// [`prepare_cloud`] for a FontFace as the GUI layout gives it (gui::text: its family, numeric weight and "normal" / "italic")
pub fn prepare_cloud_numeric(engine: &Engine, family: &str, weight: f64, style: &str) {
    let weight = WEIGHTS[((weight / 100.0).round().clamp(1.0, 9.0) as usize) - 1];
    prepare_cloud(engine, family, weight, if style.eq_ignore_ascii_case("italic") { "Italic" } else { "Normal" });
}

/// Why a face that downloads measures as SourceSans: its files could not be had (cloud::prepare, cloud::prepare_face)
fn cloud_failure(named: &str, weight: &str, style: &str) -> Option<String> {
    if let Some(CloudId::Asset(load)) = cloud_id(named) {
        return cloud::sized(cloud::family_id(&load)?, weight, style)?.err();
    }
    match installed::face(family_file(named)?.0, weight, style)?.1 {
        installed::Source::Asset(id) => cloud::face(*id)?.err(),
        _ => None,
    }
}

pub fn face(engine: &Engine, font: &FontValue) -> Face {
    let reflection = &engine.reflection;
    let named = font.family.to_str_lossy();
    face_named(&named, &reflection.enum_item_info(font.weight).name, &reflection.enum_item_info(font.style).name)
}

/// One cache per DataModel. A first layout starts a load for all labels using the resolved face.
struct LoadedFaces {
    ready: RefCell<HashSet<String>>,
    waiting: RefCell<HashMap<String, HashSet<crate::InstanceId>>>,
}

impl crate::Extension for LoadedFaces {}

// First non-yielding requests in Studio 0.751, excluding faces the script itself had already requested.
// automation/client/font_client_ready/20261229T160533 (two bare clients), parity/text_bounds/2026-12-18-181522-d3b939
// and parity-server/text_bounds/2026-12-17-101909-6029a2 (intersection of three play tests on each side).
const SOURCE_SANS: &[&str] = &["SourceSans", "SourceSansBold", "SourceSansItalic", "SourceSansLight", "SourceSansSemibold"];
const PLAY_UI: &[&str] = &["Arial", "Arimo", "BuilderSans", "BuilderSansBold", "BuilderSansExtraBold", "BuilderSansMedium", "Code", "Gotham", "GothamMedium", "Legacy"];
const SERVER: &[&str] = &["ArimoBold", "GothamBlack", "GothamBold"];

fn loaded_faces(engine: &Engine) -> &LoadedFaces {
    engine.extension_or_insert_with(|| {
        let faces = &engine.reflection.font_enum_faces;
        let server = engine.options.server();
        let ui = server || engine.options.profile.device.topbar_inset() > 0.0;
        let names = SOURCE_SANS.iter().chain(if ui { PLAY_UI } else { &[] }).chain(if server { SERVER } else { &[] });
        let mut ready: HashSet<_> = names.filter_map(|name| faces.get(*name)).map(|(family, weight, style)| face_named(family, weight, style).load).collect();
        if server {
            // The one measured initial face without an Enum.Font item. Heavy Italic is a different load.
            ready.insert(face_named("rbxasset://fonts/families/SourceSansPro.json", "Heavy", "Normal").load);
        }
        LoadedFaces { ready: RefCell::new(ready), waiting: RefCell::default() }
    })
}

/// Marks the face `load` loaded; whether it was already.
fn loaded(engine: &Engine, load: &str) -> bool {
    !loaded_faces(engine).ready.borrow_mut().insert(load.to_string())
}

/// Studio 0.751, automation/client/font_first_layout/20261229T155946: all four labels of each cold face
/// use SourceSans advances at the requested family's scale. Once loaded, later labels and TextService share it.
pub(crate) fn client_face(engine: &Engine, id: crate::InstanceId, family: &str, weight: f64, style: &str) -> Option<Sized> {
    let weight = WEIGHTS[((weight / 100.0).round().clamp(1.0, 9.0) as usize) - 1];
    let style = if style.eq_ignore_ascii_case("italic") { "Italic" } else { "Normal" };
    let face = face_named(family, weight, style);
    let mut sized = face.sized.ok()?;
    if face.exact && family_file(family).is_some() {
        let faces = loaded_faces(engine);
        if !faces.ready.borrow().contains(&face.load) {
            faces.waiting.borrow_mut().entry(face.load).or_default().insert(id);
            sized.table = fonts().source_sans;
        }
    }
    Some(sized)
}

pub(crate) fn pending_faces(engine: &Engine) -> bool {
    engine.extension::<LoadedFaces>().is_some_and(|faces| !faces.waiting.borrow().is_empty())
}

/// Load time varies. Complete the preceding pass's requests at the next frame layout, even on a quiet frame.
pub(crate) fn finish_faces(engine: &Engine, layout: &mut crate::gui::layout::Layout, state: &crate::State) {
    let Some(faces) = engine.extension::<LoadedFaces>() else { return };
    for (load, labels) in faces.waiting.borrow_mut().drain() {
        faces.ready.borrow_mut().insert(load);
        for id in labels {
            if state.dom.get(id).is_some() {
                layout.sticky.take(id);
                layout.fresh_texts.remove(&id);
                layout.mark_changed(state, id);
            }
        }
    }
}

/// The text objects a server laid out while their face was loading: the face and the text they were laid out with.
#[derive(Default)]
struct LoadingLabels(RefCell<HashMap<crate::dom::InstanceId, (String, Vec<u8>)>>);

impl crate::Extension for LoadingLabels {}

/// Whether a server lays the text object `id` out in SourceSans for now: one first laid out while its face was not loaded
/// measures as SourceSans, and stays so until its text or face changes, though the load it started is done (a later label
/// measures in the face). Studio 0.751, a play test's server, 3 new sessions alike (recording
/// parity-server/text_face_load/2026-12-17-143303-ca5e3a): a wrapped 18 px Michroma pangram in 120 px reads SourceSans's
/// 116 x 54 for 120 frames, 105 x 72 once a "." is added, and a second label 102 x 72.
pub fn laid_out_loading(engine: &Engine, id: crate::dom::InstanceId, family: &str, weight: f64, style: &str, text: &[u8]) -> bool {
    if !engine.options.server() {
        return false;
    }
    let weight = WEIGHTS[((weight / 100.0).round().clamp(1.0, 9.0) as usize) - 1];
    let style = if style.eq_ignore_ascii_case("italic") { "Italic" } else { "Normal" };
    let face = face_named(family, weight, style);
    let labels = engine.extension_or_insert_with(LoadingLabels::default);
    if let Some((load, shown)) = labels.0.borrow().get(&id)
        && *load == face.load
        && shown == text
    {
        return true;
    }
    labels.0.borrow_mut().remove(&id);
    if face.sized.is_err() || loaded(engine, &face.load) {
        return false;
    }
    labels.0.borrow_mut().insert(id, (face.load, text.to_vec()));
    true
}

/// (width, height) of `text` at `size` in `face` inside a frame `limit` GUI units wide (none when infinite), at the device scale
/// `dpi`, in GUI units before rounding up ([`crate::gui::text::text_bounds`] rounds them). Each paragraph (a newline ends one) is
/// laid out on one line and broken greedily in device px: a line's width is the distance from its first cluster's pen position to
/// the next line's, so the kern across a break counts on the line before it. A cluster that does not fit goes to the next line,
/// after the spaces before it when the clusters from there to it fit a line of their own (the spaces before the break do not count
/// in the line's width), else right before it (the spaces count: a word wider than the frame breaks between clusters, after what
/// fits on the line it starts on). A paragraph whose first cluster is wider than the frame starts with an empty line. The last
/// line's trailing spaces count when they fit, or when its other clusters do not fit either, or when it holds only spaces.
/// (Recordings parity/text_fit and parity-server/text_fit: 231 of 231 lines each, FredokaOne at 1-100 at device scales 1.5 and 1.)
pub fn measure(face: Sized, text: &str, size: f64, limit: f64, dpi: f64) -> (f64, f64) {
    let (width, height, _) = measure_runs(face, text, size, limit, dpi);
    (width, height)
}

/// The device scale TextService measures at: a client's, 1 on a server
fn device_scale(engine: &Engine) -> f64 {
    if engine.options.server() { 1.0 } else { engine.options.pixel_scale }
}

pub fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = engine.reflection.clone();
    let Some(class) = reflection.class_id("TextService") else { return };
    if let Some(name) = reflection.name_id("GetTextBoundsAsync") {
        behaviors.add_method(class, name, method(get_text_bounds));
    }
    let Some(name) = reflection.name_id("GetTextSize") else { return };
    // (its text read as a client reads a string parameter, on a server too: services::strings)
    behaviors.add_method(class, name, strings(FIRST, method(|lua, engine, _, args| {
        let text = args.string(1).map(|text| text.to_string_lossy()).unwrap_or_default();
        let size = args.number(2).unwrap_or(14.0);
        // (SourceSansItalic measured upright, as SourceSans: Studio's GetTextSize does, while its Font.fromEnum face measures
        // italic; recording parity-server/text_source_sans_italic/2026-12-17-103609-428192, Studio 0.751, 3 sessions)
        let source_sans = engine.reflection.enum_item("Font", "SourceSans").unwrap_or(0);
        let font = match convert::from_lua(args.get(3)) {
            Value::EnumItem(item) if Some(item) == engine.reflection.enum_item("Font", "SourceSansItalic") => crate::lua::types::font_from_enum(engine, source_sans),
            Value::EnumItem(item) => crate::lua::types::font_from_enum(engine, item),
            _ => crate::lua::types::font_from_enum(engine, source_sans),
        };
        let limit = match convert::from_lua(args.get(4)) {
            Value::Vector2(frame) if frame.x > 0.0 => frame.x as f64,
            _ => f64::INFINITY,
        };
        let face = face(engine, &font);
        if !face.exact {
            engine.missing(lua, "TextService", &format!("GetTextSize of {} (no open font file to measure it with; measured as SourceSans)", face.load))?;
        }
        let sized = face.sized.unwrap_or(Sized { table: fonts().source_sans, size: 1.0 });
        engine.state.borrow().sched.charge(crate::cost::TEXT_MEASURED);
        let (x, y) = measure(sized, &text, size, limit, device_scale(engine));
        let size = Value::Vector2(rbx_dom_weak::types::Vector2::new(crate::gui::text::text_bounds(x) as f32, crate::gui::text::text_bounds(y) as f32));
        Ok(values([convert::to_lua(lua, engine, &size)?]))
    })));
}

/// TextService:GetTextBoundsAsync: the measurement of GetTextSize for a Font face, with Width as the frame's width (none when not
/// above 0).
fn get_text_bounds(lua: &Lua, engine: &Rc<Engine>, service: crate::InstanceId, args: &Args) -> Ret {
    // (`TextService.GetTextBoundsAsync(params)`: the params in the service's place)
    if !engine.reflection.is_a(engine.state.borrow().dom.at(service).class, "TextService") {
        return raise("Expected ':' not '.' calling member function GetTextBoundsAsync");
    }
    let params = match args.get(1) {
        LuaValue::Nil => return raise("Argument 1 missing or nil"),
        value => match crate::lua::instance_id(value) {
            Some(params) => params,
            None => return raise("Unable to cast value to Object"),
        },
    };
    let class = engine.state.borrow().dom.at(params).class;
    if !engine.reflection.is_a(class, "GetTextBoundsParams") {
        return raise("Argument 1 is invalid: expected 'GetTextBoundsParams' instance type");
    }
    let (text, font, size, width, rich) = {
        let state = engine.state.borrow();
        let get = |name: NameId| state.dom.raw_get(params, name);
        let text = get(K::Text as NameId).and_then(Value::as_str).map(|text| text.to_str_lossy().into_owned()).unwrap_or_default();
        let font = match get(K::Font as NameId) {
            Some(Value::Font(font)) => (**font).clone(),
            _ => crate::lua::types::font_from_enum(engine, engine.reflection.enum_item("Font", "SourceSans").unwrap_or(0)),
        };
        let size = get(K::Size as NameId).and_then(Value::as_number).unwrap_or(20.0);
        let width = engine.reflection.name_id("Width").and_then(get).and_then(Value::as_number).unwrap_or(0.0);
        (text, font, size, width, matches!(get(K::RichText as NameId), Some(Value::Bool(true))))
    };
    if font.family.as_bytes().is_empty() {
        return raise("Font with empty asset ID passed to TextService:GetTextBoundsAsync()");
    }
    let (weight, style) = (engine.reflection.enum_item_info(font.weight).name.clone(), engine.reflection.enum_item_info(font.style).name.clone());
    prepare_cloud(engine, &font.family.to_str_lossy(), &weight, &style);
    let face = face(engine, &font);
    let sized = match face.sized {
        Ok(sized) => sized,
        Err(message) => {
            // A family file the client does not have, or an id that is no asset: its load fails, so the first call raises once the
            // load is done (here at the next resumption point) and every later call at once; a first call that cannot yield raises
            // "thread is not yieldable", and the load goes on (measured, Studio 0.747: text_bounds.luau, and a sweep of 22 family
            // texts)
            if loaded(engine, &face.load) {
                return raise(message);
            }
            let thread = lua.current_thread();
            crate::lua::refuse_unyieldable(&thread, crate::lua::NOT_YIELDABLE)?;
            // (resumed with a protocol error, which the call raises: lua/cfunction.rs rust_continue, lua/raw.rs namecall_continue)
            let failed = Value::String(message.into());
            let raised = vec![Value::Lua(Box::new(crate::lua::signal_marker())), Value::Number(1.0), failed, Value::Number(0.0)];
            engine.state.borrow_mut().sched.defer(JobTarget::Thread(thread), raised);
            return Err(Flow::Yield);
        }
    };
    if !face.exact {
        let missing = match cloud_failure(&font.family.to_str_lossy(), &weight, &style) {
            Some(why) => format!("GetTextBoundsAsync of {} (its font file could not be had: {why}; measured as SourceSans)", face.load),
            None => format!("GetTextBoundsAsync of {} (no open font file to measure it with; measured as SourceSans)", face.load),
        };
        engine.missing(lua, "TextService", &missing)?;
    }
    engine.state.borrow().sched.charge(crate::cost::TEXT_MEASURED);
    // (Size stores 1 to 100, whole: convert::number_for; a value from elsewhere measures within them)
    let size = if size.is_nan() { 1.0 } else { size.trunc().clamp(1.0, 100.0) };
    let limit = if width > 0.0 { width } else { f64::INFINITY };
    let dpi = device_scale(engine);
    let (x, y) = if rich && text.contains(['<', '&']) {
        let family = font.family.to_str_lossy();
        let base = rich::Style { family: &family, weight: &weight, style: &style, size, uppercase: false };
        let Some((bounds, missing)) = rich::measure(&engine.reflection, &text, base, sized, limit, dpi) else {
            return raise("Error parsing rich text");
        };
        if missing {
            engine.missing(lua, "TextService", "GetTextBoundsAsync of rich text with an unavailable face or unsupported style")?;
        }
        bounds
    } else {
        measure(sized, &text, size, limit, dpi)
    };
    let bounds = Value::Vector2(rbx_dom_weak::types::Vector2::new(crate::gui::text::text_bounds(x) as f32, crate::gui::text::text_bounds(y) as f32));
    if loaded(engine, &face.load) {
        return Ok(values([convert::to_lua(lua, engine, &bounds)?]));
    }
    // The first call of a face waits for it to load (a call that cannot yield raises, and the load goes on: a later call finds it
    // loaded). The client resumes the call when the load is done, which depends on the machine; here at the next resumption point.
    let thread = lua.current_thread();
    crate::lua::refuse_unyieldable(&thread, crate::lua::NOT_YIELDABLE)?;
    engine.state.borrow_mut().sched.defer(JobTarget::Thread(thread), vec![bounds]);
    Err(Flow::Yield)
}
