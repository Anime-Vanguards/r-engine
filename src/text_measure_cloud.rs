//! Cloud font families (`rbxassetid://<id>`, Roblox's font catalogue) measured with their own faces. A family's FontFamily file
//! and the font file of the face a weight and style pick download through the engine's asset fetch (crate::fetches, the asset
//! worker) into `<state dir>/fonts`, and the face's tables are read from the font file as tools/text-fonts/build.py reads an open
//! one with HarfBuzz, here with rustybuzz, its Rust port: units per em, the hhea line metrics, the advances of the characters
//! build.py covers, the ligatures HarfBuzz's default features join among them, and the pair adjustments between printable ASCII
//! and those ligatures. Nothing of a downloaded file is kept but the file in that cache and the tables in this process.
//!
//! A face whose files can't be had (no asset worker, offline, an asset the public route refuses) measures as SourceSans, as
//! before, and its GetTextBoundsAsync reports why. Studio 0.751 measures these families with these faces: Builder Mono's and
//! Poppins Bold's widths, read this way, are a play test's (parity/text_bounds_cloud/2026-12-18-181522-7d9893,
//! parity-server/text_bounds_cloud/2026-12-17-102228-f44496).

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Mutex, OnceLock, RwLock},
};

use super::{FaceData, Sized, Table, WEIGHTS, fonts, picked};
use crate::Engine;

/// The characters a face's tables hold: printable ASCII, Latin-1 and the punctuation UI text uses most (build.py's COVERED)
fn covered() -> impl Iterator<Item = char> {
    (' '..='~').chain('\u{a0}'..='\u{ff}').chain(['\u{2013}', '\u{2014}', '\u{2018}', '\u{2019}', '\u{201a}', '\u{201c}', '\u{201d}', '\u{201e}', '\u{2022}', '\u{2026}', '\u{20ac}', '\u{2122}'])
}

/// A face's tables from its font file, as build.py's `build_face` makes them from an open one
pub(super) fn read_font(data: &[u8]) -> Result<FaceData, String> {
    let face = rustybuzz::Face::from_slice(data, 0).ok_or("not a font file")?;
    // (each glyph HarfBuzz's default features give the text: its cluster, glyph and advance in font units)
    let shape = |text: &str| -> Vec<(usize, u16, i64)> {
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        let glyphs = rustybuzz::shape(&face, &[], buffer);
        glyphs.glyph_infos().iter().zip(glyphs.glyph_positions()).map(|(info, position)| (info.cluster as usize, info.glyph_id as u16, i64::from(position.x_advance))).collect()
    };
    let nominal = |glyph: u16| i64::from(face.glyph_hor_advance(rustybuzz::ttf_parser::GlyphId(glyph)).unwrap_or(0));
    let chars: Vec<char> = covered().filter(|&c| face.glyph_index(c).is_some()).collect();
    let advance: HashMap<char, i64> = chars.iter().filter_map(|&c| face.glyph_index(c).map(|glyph| (c, nominal(glyph.0)))).collect();
    // ligatures: pairs HarfBuzz shapes as one glyph, then triples that hold one of those pairs
    let mut ligatures: HashMap<String, i64> = HashMap::new();
    let printing: Vec<char> = chars.iter().copied().filter(|&c| c != ' ').collect();
    for &a in &printing {
        for &b in &printing {
            let text: String = [a, b].iter().collect();
            if let [(_, glyph, _)] = shape(&text)[..] {
                ligatures.insert(text, nominal(glyph));
            }
        }
    }
    let mut pairs: Vec<String> = ligatures.keys().cloned().collect();
    pairs.sort();
    for pair in pairs {
        for &c in &printing {
            for triple in [format!("{pair}{c}"), format!("{c}{pair}")] {
                if let [(_, glyph, _)] = shape(&triple)[..] {
                    ligatures.insert(triple, nominal(glyph));
                }
            }
        }
    }
    let mut ordered: Vec<String> = ligatures.keys().cloned().collect();
    ordered.sort_by(|a, b| b.chars().count().cmp(&a.chars().count()).then_with(|| a.cmp(b)));
    let width = |unit: &str| -> i64 {
        let mut chars = unit.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => advance.get(&c).copied().unwrap_or(0),
            _ => ligatures.get(unit).copied().unwrap_or(0),
        }
    };
    // (a unit's code: a char's own, a ligature 128 + its index)
    let code = |unit: &str| -> i64 {
        match ordered.iter().position(|ligature| ligature == unit) {
            Some(index) => 128 + index as i64,
            None => unit.chars().next().map_or(0, |c| i64::from(u32::from(c))),
        }
    };
    // (pairs of printable ASCII and the ligatures among them: Latin-1 and the punctuation above advance without kerning)
    let kerned: Vec<String> = chars.iter().map(|c| c.to_string()).chain(ordered.iter().cloned()).filter(|unit| unit.chars().all(|c| (' '..='~').contains(&c))).collect();
    let mut kerns = Vec::new();
    for left in &kerned {
        for right in &kerned {
            let glyphs = shape(&format!("{left}{right}"));
            if glyphs.len() != 2 || glyphs[1].0 != left.len() {
                continue;
            }
            let kern = glyphs[0].2 - width(left);
            if kern != 0 {
                kerns.extend([code(left), code(right), kern]);
            }
        }
    }
    let hhea = face.tables().hhea;
    Ok(FaceData {
        units_per_em: i64::from(face.units_per_em()),
        ascender: i64::from(hhea.ascender),
        descender: i64::from(hhea.descender),
        line_gap: i64::from(hhea.line_gap),
        chars: chars.iter().collect(),
        advances: chars.iter().map(|c| advance[c]).collect(),
        ligature_advances: ordered.iter().map(|ligature| ligatures[ligature]).collect(),
        ligatures: ordered,
        kerns,
    })
}

/// The tables read at run time, past the bundled ones in [`super::Sized`]'s numbering: kept for the process, as those are
fn extra() -> &'static RwLock<Vec<&'static Table>> {
    static EXTRA: OnceLock<RwLock<Vec<&'static Table>>> = OnceLock::new();
    EXTRA.get_or_init(|| RwLock::new(Vec::new()))
}

/// A table read at run time, by its number past the bundled ones
pub(super) fn table(index: usize) -> &'static Table {
    extra().read().unwrap_or_else(|poisoned| poisoned.into_inner())[index]
}

/// What the process learned of the cloud families
#[derive(Default)]
struct Cloud {
    /// each family's faces ("<weight> <style>" as [`WEIGHTS`] names them, and the face's asset id), or why it has none
    families: HashMap<u64, Result<Vec<(String, u64)>, String>>,
    /// each face's table (its number past the bundled ones), or why it has none, by the face's asset id
    faces: HashMap<u64, Result<usize, String>>,
}

fn cloud() -> &'static Mutex<Cloud> {
    static CLOUD: OnceLock<Mutex<Cloud>> = OnceLock::new();
    CLOUD.get_or_init(Mutex::default)
}

/// The asset id of a cloud family's load text (`rbxassetid://<id>`, spaces, a `+` and what follows an `&` aside)
pub(super) fn family_id(load: &str) -> Option<u64> {
    let rest = load.strip_prefix("rbxassetid://")?;
    let digits = rest.split('&').next().unwrap_or_default().trim();
    digits.strip_prefix('+').unwrap_or(digits).parse().ok().filter(|&id| id > 0)
}

/// A FontFamily file's faces: each face's weight and style as [`WEIGHTS`] names them, and its asset id
pub(super) fn family_faces(json: &[u8]) -> Result<Vec<(String, u64)>, String> {
    let family: serde_json::Value = serde_json::from_slice(json).map_err(|error| format!("not a FontFamily file: {error}"))?;
    let faces = family.get("faces").and_then(serde_json::Value::as_array).ok_or("not a FontFamily file: no faces")?;
    let mut out = Vec::new();
    for face in faces {
        let (Some(weight), Some(style), Some(asset)) = (face.get("weight").and_then(serde_json::Value::as_f64), face.get("style").and_then(serde_json::Value::as_str), face.get("assetId").and_then(serde_json::Value::as_str)) else {
            continue;
        };
        let Some(id) = family_id(asset) else { continue };
        let weight = WEIGHTS[((weight / 100.0).round().clamp(1.0, 9.0) as usize) - 1];
        let style = if style.eq_ignore_ascii_case("italic") { "Italic" } else { "Normal" };
        out.push((format!("{weight} {style}"), id));
    }
    Ok(out)
}

/// The face of cloud family `family` that `weight` and `style` measure with, once [`prepare`] read it; why not, once it failed
pub(super) fn sized(family: u64, weight: &str, style: &str) -> Option<Result<Sized, String>> {
    let cloud = cloud().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let faces = match cloud.families.get(&family)? {
        Ok(faces) => faces,
        Err(error) => return Some(Err(error.clone())),
    };
    let names: Vec<String> = faces.iter().map(|(name, _)| name.clone()).collect();
    let picked = picked(&names, weight, style)?;
    let (_, asset) = faces.iter().find(|(name, _)| name == picked)?;
    Some(match cloud.faces.get(asset)? {
        Ok(index) => Ok(Sized { table: fonts().tables.len() + index, size: 1.0 }),
        Err(error) => Err(error.clone()),
    })
}

/// Reads the tables of the face of cloud family `family` that `weight` and `style` measure with, downloading its files: at once,
/// waiting for them, or (a live engine) when they have arrived, at a later call
pub(super) fn prepare(engine: &Engine, family: u64, weight: &str, style: &str) {
    let known = cloud().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).families.get(&family).cloned();
    let faces = match known {
        Some(Ok(faces)) => faces,
        Some(Err(_)) => return,
        None => {
            let read = match file(engine, family) {
                Ok(None) => return,
                Ok(Some(path)) => std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display())).and_then(|json| family_faces(&json)),
                Err(error) => Err(error),
            };
            cloud().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).families.insert(family, read.clone());
            match read {
                Ok(faces) => faces,
                Err(_) => return,
            }
        }
    };
    let names: Vec<String> = faces.iter().map(|(name, _)| name.clone()).collect();
    let Some(picked) = picked(&names, weight, style) else { return };
    let Some(&(_, asset)) = faces.iter().find(|(name, _)| name == picked) else { return };
    if cloud().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).faces.contains_key(&asset) {
        return;
    }
    let read = match file(engine, asset) {
        Ok(None) => return,
        Ok(Some(path)) => std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display())).and_then(|data| read_font(&data)),
        Err(error) => Err(error),
    };
    let table = read.map(|data| {
        let mut extra = extra().write().unwrap_or_else(|poisoned| poisoned.into_inner());
        extra.push(Box::leak(Box::new(Table::of(data))));
        extra.len() - 1
    });
    cloud().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).faces.insert(asset, table);
}

/// Asset `id`'s file in `<state dir>/fonts`, downloaded if it is not there; None while it is on its way (a live engine)
fn file(engine: &Engine, id: u64) -> Result<Option<PathBuf>, String> {
    let uri = format!("rbxassetid://{id}");
    let asset = crate::content_id::asset(&uri).ok_or_else(|| format!("{uri}: not an asset id"))?;
    let cache = crate::state_dir(&engine.options.repo).join("fonts");
    let cached = cache.join(asset.file_stem());
    let wanted = crate::fetches::Wanted { uri: &uri, asset, cached: &cached, cache: &cache, again: false, fresh: false };
    Ok(match crate::fetches::have(engine, &wanted, || None)? {
        crate::fetches::Have::Here => Some(cached),
        crate::fetches::Have::Fetching => None,
    })
}
