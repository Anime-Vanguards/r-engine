//! What the crate `kinds` has of `text_measure::cloud`, which itself is in `gui`

use super::*;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::RwLock;
use super::super::Sized;
use super::super::fonts;

/// The tables read at run time, past the bundled ones in [`super::Sized`]'s numbering: kept for the process, as those are
#[doc(hidden)]
pub fn extra() -> &'static RwLock<Vec<&'static Table>> {
    static EXTRA: OnceLock<RwLock<Vec<&'static Table>>> = OnceLock::new();
    EXTRA.get_or_init(|| RwLock::new(Vec::new()))
}

/// A table read at run time, by its number past the bundled ones
#[doc(hidden)]
pub fn table(index: usize) -> &'static Table {
    extra().read().unwrap_or_else(|poisoned| poisoned.into_inner())[index]
}

/// What the process learned of the cloud families
#[derive(Default)]
#[doc(hidden)]
pub struct Cloud {
    /// each family's faces ("<weight> <style>" as [`WEIGHTS`] names them, and the face's asset id), or why it has none
    #[doc(hidden)]
    pub families: HashMap<u64, Result<Vec<(String, u64)>, String>>,
    /// each face's table (its number past the bundled ones), or why it has none, by the face's asset id
    #[doc(hidden)]
    pub faces: HashMap<u64, Result<usize, String>>,
}

#[doc(hidden)]
pub fn cloud() -> &'static Mutex<Cloud> {
    static CLOUD: OnceLock<Mutex<Cloud>> = OnceLock::new();
    CLOUD.get_or_init(Mutex::default)
}

/// The asset id of a cloud family's load text (`rbxassetid://<id>`, spaces, a `+` and what follows an `&` aside)
#[doc(hidden)]
pub fn family_id(load: &str) -> Option<u64> {
    let rest = load.strip_prefix("rbxassetid://")?;
    let digits = rest.split('&').next().unwrap_or_default().trim();
    digits.strip_prefix('+').unwrap_or(digits).parse().ok().filter(|&id| id > 0)
}

/// The face of cloud family `family` that `weight` and `style` measure with, once [`prepare`] read it; why not, once it failed
#[doc(hidden)]
pub fn sized(family: u64, weight: &str, style: &str) -> Option<Result<Sized, String>> {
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
