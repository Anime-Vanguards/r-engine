//! Text measurement without a text layer (a host layer, r-interface's, measures with its own fonts and replaces this):
//! TextService:GetTextSize and GetTextBoundsAsync, and the TextBounds the GUI layout gives (gui::text::StudioText).
//!
//! The numbers come from the open font files of the families Roblox Studio names (data/text-fonts.json, which
//! tools/text-fonts/build.py reads from each family's own public project, pinned in tools/text-fonts/sources.json): each
//! face's advances, ligatures and pair adjustments in font units, and its hhea ascender, descender and line gap. Builder Sans
//! has no open font file: its tables (data/builder-sans.json, the same shape) are solved by tools/text-fonts/builder_sans.py
//! from Studio recordings of its widths, and are only for drawing UI meant for Roblox. No font file is in the repository.
//!
//! The layout rule, as an unmodified Studio 0.751 measures (the recordings parity/text_fit, parity-server/text_fit and the
//! ui-text board's fonts-sizes and size-sweep):
//! - Text is laid out in device pixels: a face at TextSize S is set at `floor(S x DPI)` px (a client's device scale; a server's
//!   is 1), and sized so its line, ascender to descender plus the line gap, is that many px plus one. With a line gap the
//!   ascender to descender part is requested, cut to a whole 26.6 unit (FreeType's real-dimension request).
//! - A glyph advances by its font-unit advance at that scale and its pair adjustment at the shaper's scale, in 26.6 fixed point.
//!   One pen runs through the whole text, newlines too, and each glyph stands at the pen rounded half up, so a line is as wide as
//!   the rounded pen at its end minus the rounded pen at its start.
//! - The characters before the text's first letter are a run of their own: the kern into the first letter is not applied
//!   ([`first_letter`]).
//! - Lines break greedily ([`measure`]) against the frame's width in device px; a line is `floor(S x DPI)` px tall.
//! - The answer is in GUI units, the device px divided by the device scale, rounded up to whole units (gui::text::text_bounds).
//!
//! A family file is one of those the Font datatype's reference names (and the ones Font.fromEnum gives: data/font-enums.json,
//! and LegacyArimo). A family file has the faces its font project has, or the ones a Studio server measures it with where it
//! lists fewer (recording parity-server/text_family_faces), and a face it lacks measures as the face a client picks
//! ([`picked`]). A family with no open font file to read nor recorded tables (Builder
//! Extended, Guru, Highway Gothic, Roman Antique, Zekton, Press Start 2P, Comic Neue Angular, Accanthis ADF
//! Std) measures as SourceSans and is reported missing. A cloud family (`rbxassetid://`) measures with its own face, read from
//! its font file at run time ([`cloud`]), or as SourceSans, reported missing, where that file can't be had. A family file a
//! client lacks raises "Temp read failed." once its load is done, and an `rbxassetid://` that is no asset id "Request asset was
//! not found". A client loads a face on its first call, which yields (the faces it starts with do not).

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::OnceLock,
};

use mlua::prelude::*;
use serde::Deserialize;

use crate::{
    Engine, K, NameId, Value,
    gui::num::f32r,
    lua::{Args, Flow, Ret, convert, raise, values},
    scheduler::JobTarget,
    services::{Behaviors, FIRST, method, strings},
    value::FontValue,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    family_files: Vec<String>,
    aliases: HashMap<String, Alias>,
    /// the faces a family file lists where its font project has more ("Regular Normal", ...)
    #[serde(default)]
    family_faces: HashMap<String, Vec<String>>,
    faces: HashMap<String, FaceData>,
}

/// data/builder-sans.json: faces solved from Studio recordings (tools/text-fonts/builder_sans.py), merged into data/text-fonts.json's
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Measured {
    family_faces: HashMap<String, Vec<String>>,
    faces: HashMap<String, FaceData>,
}

#[derive(Deserialize)]
struct Alias {
    family: String,
    #[serde(default)]
    size: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FaceData {
    units_per_em: i64,
    ascender: i64,
    descender: i64,
    line_gap: i64,
    chars: String,
    advances: Vec<i64>,
    ligatures: Vec<String>,
    ligature_advances: Vec<i64>,
    /// the pair adjustments, three numbers a pair: the left unit's code and the right one's (a char's own, or 128 + a ligature's
    /// index) and the adjustment (tools/text-fonts/build.py `pack`)
    kerns: Vec<i64>,
}

/// One face's tables, in font units
struct Table {
    units_per_em: i64,
    ascender: i64,
    descender: i64,
    line_gap: i64,
    advances: HashMap<char, i64>,
    /// the mean advance of its printable ASCII, for a character neither it nor SourceSans has
    mean: i64,
    /// longest first
    ligatures: Vec<(Vec<char>, i64)>,
    /// by cluster ([`LIGATURE`] + index for a ligature, else the char)
    kerns: HashMap<(u32, u32), i64>,
}

/// A ligature's cluster id: past every char's
const LIGATURE: u32 = 0x11_0000;

impl Table {
    fn of(data: FaceData) -> Table {
        let advances: HashMap<char, i64> = data.chars.chars().zip(data.advances.iter().copied()).collect();
        let printable: Vec<i64> = (' '..='~').filter_map(|c| advances.get(&c).copied()).collect();
        let mean = if printable.is_empty() { data.units_per_em / 2 } else { printable.iter().sum::<i64>() / printable.len() as i64 };
        let ligatures: Vec<(Vec<char>, i64)> = data.ligatures.iter().map(|text| text.chars().collect()).zip(data.ligature_advances.iter().copied()).collect();
        let cluster = |code: i64| -> u32 {
            let code = u32::try_from(code).unwrap_or(u32::MAX);
            if code < 128 { code } else { LIGATURE + (code - 128) }
        };
        let kerns = data.kerns.chunks_exact(3).map(|pair| ((cluster(pair[0]), cluster(pair[1])), pair[2])).collect();
        Table { units_per_em: data.units_per_em, ascender: data.ascender, descender: data.descender, line_gap: data.line_gap, advances, mean, ligatures, kerns }
    }

    /// FreeType's 16.16 x scale for a line of `pixels + 1` px and the shaper's scale (26.6 per em) from it
    fn scales(&self, pixels: i64) -> (i64, i64) {
        let real = self.ascender - self.descender;
        let line = (pixels + 1) * 64;
        let request = if self.line_gap == 0 { line } else { (line * real).div_euclid(real + self.line_gap) };
        let x_scale = (request * 65536 + real / 2).div_euclid(real);
        (x_scale, (x_scale * self.units_per_em + 32768).div_euclid(65536))
    }
}

/// A glyph's advance in 26.6: the font-unit advance scaled as FreeType's 16.16 advance, rounded to 26.6
fn advance_26(units: i64, x_scale: i64) -> i64 {
    ((units * x_scale + 32).div_euclid(64) + 512).div_euclid(1024)
}

const WEIGHTS: [&str; 9] = ["Thin", "ExtraLight", "Light", "Regular", "Medium", "SemiBold", "Bold", "ExtraBold", "Heavy"];

/// A face's place among its family's 18: FontWeight by FontStyle
fn slot(weight: &str, style: &str) -> Option<usize> {
    let style = match style {
        "Normal" => 0,
        "Italic" => 1,
        _ => return None,
    };
    WEIGHTS.iter().position(|name| *name == weight).map(|weight| weight * 2 + style)
}

/// A family file's faces: the table of each of its 18 slots it has a face for, and the size its faces are set at (LegacyArial's
/// 1.5 times the TextSize)
struct Family {
    slots: [Option<usize>; 18],
    size: f64,
}

struct Fonts {
    tables: Vec<Table>,
    /// by `rbxasset://fonts/families/<name>.json`
    families: HashMap<String, Family>,
    source_sans: usize,
}

fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut file: File = serde_json::from_slice(include_bytes!("../data/text-fonts.json")).expect("data/text-fonts.json");
        let measured: Measured = serde_json::from_slice(include_bytes!("../data/builder-sans.json")).expect("data/builder-sans.json");
        file.family_faces.extend(measured.family_faces);
        file.faces.extend(measured.faces);
        let mut tables = Vec::new();
        let mut own: HashMap<String, [Option<usize>; 18]> = HashMap::new();
        let mut faces: Vec<(String, FaceData)> = file.faces.into_iter().collect();
        faces.sort_by(|a, b| a.0.cmp(&b.0));
        for (key, data) in faces {
            let mut parts = key.split(' ');
            let (Some(family), Some(weight), Some(style)) = (parts.next(), parts.next(), parts.next()) else { continue };
            let Some(face) = slot(weight, style) else { continue };
            own.entry(family.to_string()).or_default()[face] = Some(tables.len());
            tables.push(Table::of(data));
        }
        // Studio 0.751, text_family_faces: the ASCII sample has the same width in all 18 Builder Mono faces.
        // On Builder's 1260-unit line only 600 gives 653 px for 28 characters at size 48 on a server.
        // Share the metrics and keep the load of each requested weight and style separate.
        const MONO_ADVANCE: i64 = 600;
        own.insert("BuilderMono".to_string(), [Some(tables.len()); 18]);
        tables.push(Table {
            units_per_em: 1000,
            ascender: 1260,
            descender: 0,
            line_gap: 0,
            advances: (' '..='~').map(|c| (c, MONO_ADVANCE)).collect(),
            mean: MONO_ADVANCE,
            ligatures: Vec::new(),
            kerns: HashMap::new(),
        });
        let path = |name: &str| format!("rbxasset://fonts/families/{name}.json");
        let mut families = HashMap::new();
        for name in &file.family_files {
            let (mut slots, size) = match file.aliases.get(name) {
                Some(alias) => (own.get(&alias.family).copied().unwrap_or_default(), alias.size.unwrap_or(1.0)),
                None => (own.get(name).copied().unwrap_or_default(), 1.0),
            };
            if let Some(listed) = file.family_faces.get(name) {
                let kept: Vec<usize> = listed.iter().filter_map(|face| face.split_once(' ').and_then(|(weight, style)| slot(weight, style))).collect();
                for (index, table) in slots.iter_mut().enumerate() {
                    if !kept.contains(&index) {
                        *table = None;
                    }
                }
            }
            families.insert(path(name), Family { slots, size });
        }
        let source_sans = own.get("SourceSansPro").and_then(|slots| slots[slot("Regular", "Normal").unwrap_or(0)]).expect("SourceSansPro Regular in data/text-fonts.json");
        Fonts { tables, families, source_sans }
    })
}

/// A face's table: a bundled one, or one a cloud family's font file gave at run time ([`cloud`])
fn table(index: usize) -> &'static Table {
    let fonts = fonts();
    match fonts.tables.get(index) {
        Some(table) => table,
        None => cloud::table(index - fonts.tables.len()),
    }
}

/// A face as it measures: its table and the size its family sets it at
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sized {
    table: usize,
    size: f64,
}

/// How a Font face measures: [`Sized`], or `Err` with what its load raises once done (a family file a client does not have, an
/// `rbxasset://` path or no scheme: "Temp read failed."; an `rbxassetid://` that is no asset id: "Request asset was not found");
/// `exact` unless it measures as SourceSans for want of a font file (a family file without an open font, a cloud family), and
/// `load`, the face the client loads for it.
pub struct Face {
    pub sized: Result<Sized, &'static str>,
    pub exact: bool,
    pub load: String,
}

/// Reads the face a cloud family's weight and style measure with, if `named` is one ([`cloud::prepare`]): every measurement of a
/// FontFace does, before [`face`] or [`face_sized`]
pub fn prepare_cloud(engine: &Engine, named: &str, weight: &str, style: &str) {
    if let Some(CloudId::Asset(load)) = cloud_id(named)
        && let Some(family) = cloud::family_id(&load)
    {
        cloud::prepare(engine, family, weight, style);
    }
}

/// [`prepare_cloud`] for a FontFace as the GUI layout gives it (gui::text: its family, numeric weight and "normal" / "italic")
pub fn prepare_cloud_numeric(engine: &Engine, family: &str, weight: f64, style: &str) {
    if family.starts_with("rbxassetid://") || family.get(..4).is_some_and(|scheme| scheme.eq_ignore_ascii_case("http")) {
        let weight = WEIGHTS[((weight / 100.0).round().clamp(1.0, 9.0) as usize) - 1];
        prepare_cloud(engine, family, weight, if style.eq_ignore_ascii_case("italic") { "Italic" } else { "Normal" });
    }
}

/// Why a cloud family's face measures as SourceSans: its files could not be had (cloud::prepare)
fn cloud_failure(load: &str, weight: &str, style: &str) -> Option<String> {
    cloud::sized(cloud::family_id(load)?, weight, style)?.err()
}

pub fn face(engine: &Engine, font: &FontValue) -> Face {
    let reflection = &engine.reflection;
    let named = font.family.to_str_lossy();
    face_named(&named, &reflection.enum_item_info(font.weight).name, &reflection.enum_item_info(font.style).name)
}

/// What [`measure`] reads for a FontFace as the GUI layout gives it (gui::text: its family, numeric weight and "normal" /
/// "italic"): [`face`]'s, and SourceSans where that face's load fails.
pub fn face_sized(family: &str, weight: f64, style: &str) -> Sized {
    let weight = WEIGHTS[((weight / 100.0).round().clamp(1.0, 9.0) as usize) - 1];
    let style = if style.eq_ignore_ascii_case("italic") { "Italic" } else { "Normal" };
    face_named(family, weight, style).sized.unwrap_or(Sized { table: fonts().source_sans, size: 1.0 })
}

/// [`face`] of a family and its weight and style names
fn face_named(named: &str, weight: &str, style: &str) -> Face {
    let source_sans = Sized { table: fonts().source_sans, size: 1.0 };
    let own = || format!("{named} {weight} {style}");
    match cloud_id(named) {
        // (a cloud family: no font file of its own here)
        Some(CloudId::Asset(load)) => {
            // (a weight or style the family lacks loads the face it picks, when a recording lists the family's faces)
            let asked = format!("{weight} {style}");
            let face = match CLOUD_FACES.iter().find(|(id, _)| load.strip_prefix("rbxassetid://") == Some(*id)) {
                Some((_, faces)) => {
                    let have: Vec<String> = faces.iter().map(|face| face.to_string()).collect();
                    picked(&have, weight, style).map_or(asked, str::to_string)
                }
                None => asked,
            };
            // (its own face once its font file was read: cloud::prepare)
            let sized = cloud::family_id(&load).and_then(|family| cloud::sized(family, weight, style)).and_then(Result::ok);
            return Face { sized: Ok(sized.unwrap_or(source_sans)), exact: sized.is_some(), load: format!("{load} {face}") };
        }
        // (the family's load fails: every face of it raises at once after its first call)
        Some(CloudId::NotFound(load)) => return Face { sized: Err("Request asset was not found"), exact: true, load },
        Some(CloudId::Unread) => return Face { sized: Ok(source_sans), exact: false, load: own() },
        None => {}
    }
    let Some((path, family)) = family_file(named) else {
        return Face { sized: Err("Temp read failed."), exact: true, load: own() };
    };
    let have: Vec<String> = (0..18).filter(|&index| family.slots[index].is_some()).map(|index| format!("{} {}", WEIGHTS[index / 2], if index % 2 == 0 { "Normal" } else { "Italic" })).collect();
    match picked(&have, weight, style) {
        Some(face) => {
            let (picked_weight, picked_style) = face.split_once(' ').unwrap_or_default();
            let table = slot(picked_weight, picked_style).and_then(|index| family.slots[index]).unwrap_or(fonts().source_sans);
            Face { sized: Ok(Sized { table, size: family.size }), exact: true, load: format!("{path} {face}") }
        }
        None => Face { sized: Ok(source_sans), exact: false, load: own() },
    }
}

/// The faces of the cloud families whose faces a Studio recording shows, by asset id: a face of its own loads on its first call
/// (from a metamethod it raises "thread is not yieldable"), and a face the family lacks measures as and loads the one [`picked`]
/// gives. Only what a recording shows is listed: PT Serif's four faces by their widths (recording
/// parity-server/text_cloud_faces/2026-12-17-103851-b664c2, Studio 0.751, 3 sessions: Thin to Medium measure as Regular and
/// SemiBold to Heavy as Bold, in each style, and the Italic faces measure apart from the Normal ones), and its missing weights
/// reusing the faces it has loaded from a metamethod (parity-server/text_bounds_cloud/2026-12-17-102228-f44496). A cloud family
/// not listed loads each weight and style asked for as its own face.
const CLOUD_FACES: &[(&str, &[&str])] = &[("12187606624", &["Regular Normal", "Regular Italic", "Bold Normal", "Bold Italic"])];

/// The face a client measures and loads for a weight and style: the face asked for, else the family's Bold from SemiBold up or its
/// Regular below, in the style asked, else in the other (SourceSansPro ExtraBold is its Bold though the family has Black).
fn picked<'a>(faces: &'a [String], weight: &str, style: &str) -> Option<&'a str> {
    let base = if WEIGHTS.iter().position(|name| *name == weight)? >= 5 { "Bold" } else { "Regular" };
    let other = if style == "Italic" { "Normal" } else { "Italic" };
    [(weight, style), (base, style), (base, other), ("Regular", style), ("Regular", other)]
        .into_iter()
        .find_map(|wanted| faces.iter().find(|face| face.split_once(' ') == Some(wanted)))
        .map(String::as_str)
}

/// What a family that is a content id names, as a client reads it (measured, Studio 0.747, 2026-12-03).
enum CloudId {
    /// an asset id, as the family its loads are of: the text with spaces around the id dropped (a zero or `+` before the id, a tab or
    /// `&version=` after it, load again), a www.roblox.com/asset URL's `rbxassetid://<id>` (an assetdelivery URL's loads again on a
    /// client, not here)
    Asset(String),
    /// an `rbxassetid://` that is no asset id (none, 0, a sign other than `+`, a fraction, letters, over 19 digits): its load fails
    NotFound(String),
    /// another cloud content id this engine does not read as a family (a web URL without `id=`, `rbxthumb://`)
    Unread,
}

/// A family read as a cloud content id: `rbxassetid://<id>` (the scheme in lower case, at the very start; the id after spaces and a
/// `+`, up to an `&`), or an `http://` or `https://` URL (in any case) with an `id=`. None for another text, which a client reads as
/// a family file's path: another scheme (`foo://`, `RBXASSETID://`), whitespace before it, or none.
fn cloud_id(named: &str) -> Option<CloudId> {
    // (a family file's path, which every Enum.Font face has, is none: one compare per call, no search)
    if named.starts_with("rbxasset://") {
        return None;
    }
    let id = |text: &str| -> Option<u64> {
        let digits = text.split('&').next().unwrap_or_default().trim();
        let digits = digits.strip_prefix('+').unwrap_or(digits);
        if digits.is_empty() || digits.len() > 19 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        digits.parse::<u64>().ok().filter(|&id| id > 0)
    };
    if let Some(rest) = named.strip_prefix("rbxassetid://") {
        let load = format!("rbxassetid://{}", rest.trim_matches(' '));
        return Some(match id(rest) {
            Some(_) => CloudId::Asset(load),
            None => CloudId::NotFound(load),
        });
    }
    let scheme = |prefix: &str| named.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix));
    if scheme("http://") || scheme("https://") {
        let Some(at) = named.to_ascii_lowercase().find("id=") else { return Some(CloudId::Unread) };
        let text = named[at + 3..].split('&').next().unwrap_or_default().trim_matches(' ');
        return Some(id(text).map_or(CloudId::Unread, |_| CloudId::Asset(format!("rbxassetid://{text}"))));
    }
    named.starts_with("rbxthumb://").then_some(CloudId::Unread)
}

/// The path of a family a rich text `<font face>` names.
pub(crate) fn family_path(named: &str) -> Option<&'static str> {
    family_file(named).map(|(path, _)| path)
}

/// The family file a family names, and its faces, read as a client reads an `rbxasset://` path on Windows: the file's name in any
/// case, `\` as `/`, empty and `.` parts skipped, `..` a step back, spaces at the end dropped (measured, Studio 0.747:
/// "roboto.json", "Roboto.json ", "../families/Roboto.json", "fonts//families" and "fontsamilies" read Roboto; "RBXASSET://"
/// and "Roboto" raise).
fn family_file(named: &str) -> Option<(&'static str, &'static Family)> {
    let families = &fonts().families;
    if let Some((path, family)) = families.get_key_value(named) {
        return Some((path, family));
    }
    let path = named.strip_prefix("rbxasset://")?.trim_end_matches(' ').replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let path = parts.join("/");
    families.iter().find(|(family, _)| family["rbxasset://".len()..].eq_ignore_ascii_case(&path)).map(|(path, family)| (path.as_str(), family))
}

/// The faces a playing client has loaded: the Enum.Font faces it starts with (a call from a metamethod, which cannot yield, measured
/// them; every other face raised "thread is not yieldable"), then those calls loaded.
struct LoadedFaces(RefCell<HashSet<String>>);

impl crate::Extension for LoadedFaces {}

const LOADED_AT_START: &[&str] = &["SourceSans", "SourceSansBold", "SourceSansItalic", "SourceSansLight", "SourceSansSemibold", "Arial", "ArialBold", "Arimo", "ArimoBold"];

/// Marks the face `load` loaded; whether it was already.
fn loaded(engine: &Engine, load: &str) -> bool {
    let faces = engine.extension_or_insert_with(|| {
        let faces = &engine.reflection.font_enum_faces;
        LoadedFaces(RefCell::new(LOADED_AT_START.iter().filter_map(|name| faces.get(*name)).map(|(family, weight, style)| format!("{family} {weight} {style}")).collect()))
    });
    !faces.0.borrow_mut().insert(load.to_string())
}

/// The text objects a server laid out while their face was loading: the face and the text they were laid out with.
#[derive(Default)]
struct LoadingLabels(RefCell<HashMap<crate::dom::InstanceId, (String, Vec<u8>)>>);

impl crate::Extension for LoadingLabels {}

/// Whether a server lays the text object `id` out in SourceSans for now: one first laid out while its face was not loaded
/// measures as SourceSans, and stays so until its text or face changes, though the load it started is done (a later label
/// measures in the face). Studio 0.751, a play test's server, 3 new sessions alike (recording
/// parity-server/text_face_load/2026-12-17-143303-ca5e3a): a wrapped 18 px Michroma pangram in 120 px reads SourceSans's
/// 116 x 54 for 120 frames, 105 x 72 once a "." is added, and a second label 102 x 72. A client's labels are unmeasured
/// (its own UI loads faces of its own), so a client lays them out in their face.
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
    // (a face with no file a client has measures as SourceSans already; Legacy, a label's default, a server has from its start:
    // text_face_load's Legacy label and gui_server's labels measure in it at once)
    let legacy = engine.reflection.font_enum_faces.get("Legacy").map(|(family, weight, style)| format!("{family} {weight} {style}"));
    if face.sized.is_err() || legacy.as_deref() == Some(face.load.as_str()) || loaded(engine, &face.load) {
        return false;
    }
    labels.0.borrow_mut().insert(id, (face.load, text.to_vec()));
    true
}

/// Whether the kern between `left` and the cluster starting with `right` is the one into the text's first letter, which is not
/// applied: the characters before the first letter are shaped as a run of their own (".T" alone, after a space, a digit or at a
/// paragraph's start is unkerned; "a.T", "a .T", "a1.T" and "a\n.T" kern: recording parity/text_fit; '"A', "'J", ",T", "(.T"
/// in Builder Sans, while ".." and "(." before a letter kern: text_runs_builder_sans_regular). `lettered`: whether a letter came
/// before `left`.
fn first_letter(lettered: bool, left: char, right: char) -> bool {
    !lettered && !left.is_alphabetic() && right.is_alphabetic()
}

/// The device px a face at `size` is set at: floor(size x DPI), LegacyArial's at 1.5 times the size, at least 1
pub fn pixels(face: Sized, size: f64, dpi: f64) -> f64 {
    let size = if face.size == 1.0 { size } else { f32r(size * face.size) };
    (f32r(size * dpi) + 1e-9).floor().max(1.0)
}

/// A line's height in GUI units at `size`: [`pixels`] over the device scale
pub fn line_height(face: Sized, size: f64, dpi: f64) -> f64 {
    pixels(face, size, dpi) / dpi
}

/// Lays `paragraph` out on one line: `pens` gets each cluster's rounded pen position (whole device px) and then the line's end
/// (one more than the clusters), `spaces` whether each cluster is a space or a tab. `pen` is the text's 26.6 pen, which runs on
/// from paragraph to paragraph; `lettered` whether a letter came before ([`first_letter`]).
#[allow(clippy::too_many_arguments)]
fn shape(table: &Table, scales: (i64, i64), fallback: (&Table, i64), paragraph: &[char], pen: &mut i64, lettered: &mut bool, pens: &mut Vec<i64>, spaces: &mut Vec<bool>) {
    // When appending a run, its first cluster replaces the previous run's end position.
    pens.pop();
    let (x_scale, shaper_scale) = scales;
    let round = |pen: i64| (pen + 32).div_euclid(64);
    let advance = |character: char| -> i64 {
        if character == '\t' {
            return 4 * advance_26(table.advances.get(&' ').copied().unwrap_or(table.mean), x_scale);
        }
        match table.advances.get(&character) {
            Some(&units) => advance_26(units, x_scale),
            None => match fallback.0.advances.get(&character) {
                Some(&units) => advance_26(units, fallback.1),
                None => advance_26(table.mean, x_scale),
            },
        }
    };
    let mut index = 0;
    let mut before: Option<(u32, char)> = None;
    while index < paragraph.len() {
        let character = paragraph[index];
        let ligature = table.ligatures.iter().position(|(ligature, _)| paragraph[index..].starts_with(ligature));
        let (cluster, width, length) = match ligature {
            Some(found) => (LIGATURE + found as u32, advance_26(table.ligatures[found].1, x_scale), table.ligatures[found].0.len()),
            None => (character as u32, advance(character), 1),
        };
        if let Some((left, first)) = before
            && !first_letter(*lettered, first, character)
            && let Some(&kern) = table.kerns.get(&(left, cluster))
        {
            *pen += (kern * shaper_scale).div_euclid(table.units_per_em);
        }
        if let Some((_, first)) = before {
            *lettered |= first.is_alphabetic();
        }
        pens.push(round(*pen));
        spaces.push(character == ' ' || character == '\t');
        *pen += width;
        before = Some((cluster, character));
        index += length;
    }
    if let Some((_, first)) = before {
        *lettered |= first.is_alphabetic();
    }
    pens.push(round(*pen));
}

/// Visit every line of a shaped paragraph and return the final line's start. The cluster range
/// includes spaces left at a break so the caller can measure its height independently of its trimmed width.
fn wrap(pens: &[i64], spaces: &[bool], limit: i64, mut line: impl FnMut(std::ops::Range<usize>, i64)) -> usize {
    let count = spaces.len();
    let width = |from: usize, to: usize| pens[to] - pens[from];
    let trim = |from: usize, mut to: usize| {
        while to > from && spaces[to - 1] {
            to -= 1;
        }
        to
    };
    if count > 0 && !spaces[0] && width(0, 1) > limit {
        line(0..0, 0);
    }
    let mut start = 0;
    let mut opening = 0;
    for (index, &space) in spaces.iter().enumerate() {
        if space {
            opening = index + 1;
        } else if index > start && width(start, index + 1) > limit {
            if opening > start && width(opening, index + 1) <= limit {
                line(start..opening, width(start, trim(start, opening)));
                start = opening;
            } else {
                line(start..index, width(start, index));
                start = index;
            }
        }
    }
    let end = trim(start, count);
    let (full, content) = (width(start, count), width(start, end));
    line(start..count, if full <= limit || content > limit || start == end { full } else { content });
    start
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

/// [`measure`], and the advance in device px of the last run of spaces or tabs on the text's last line (0 without one:
/// `TextMeasure::last_run`)
pub fn measure_runs(face: Sized, text: &str, size: f64, limit: f64, dpi: f64) -> (f64, f64, f64) {
    let fonts = fonts();
    let table = table(face.table);
    let pixels = pixels(face, size, dpi);
    let scales = table.scales(pixels as i64);
    let source_sans = &fonts.tables[fonts.source_sans];
    let fallback = (source_sans, source_sans.scales(pixels as i64).0);
    let limit = if limit.is_finite() { f32r(limit * dpi).floor() as i64 } else { i64::MAX };
    let (mut pens, mut spaces) = (Vec::new(), Vec::new());
    let (mut pen, mut lettered) = (0, false);
    let mut widest: i64 = 0;
    let mut lines = 0.0;
    let mut last_run: i64 = 0;
    let mut chars: Vec<char> = Vec::new();
    for paragraph in text.split('\n') {
        last_run = 0;
        chars.clear();
        chars.extend(paragraph.chars());
        pens.clear();
        spaces.clear();
        shape(table, scales, fallback, &chars, &mut pen, &mut lettered, &mut pens, &mut spaces);
        let count = spaces.len();
        let start = wrap(&pens, &spaces, limit, |_, width| {
            widest = widest.max(width);
            lines += 1.0;
        });
        if let Some(end) = (start..count).rev().find(|&index| spaces[index]) {
            let begin = (start..end).rev().take_while(|&index| spaces[index]).last().unwrap_or(end);
            last_run = pens[end + 1] - pens[begin];
        }
    }
    (widest as f64 / dpi, lines * pixels / dpi, last_run as f64)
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

#[path = "text_measure_rich.rs"]
mod rich;

#[path = "text_measure_cloud.rs"]
mod cloud;

#[cfg(test)]
#[path = "text_measure_tests.rs"]
mod tests;
