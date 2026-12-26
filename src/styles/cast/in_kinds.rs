//! What the crate `kinds` has of `styles::cast`, which itself is in `gui`

use super::*;
use crate::reflection::ClassId;
use crate::reflection::NameId;
use rustc_hash::FxHashMap;

/// The client's lists of styled properties (tools/styles/styled-properties.mjs)
const LISTS: &str = include_str!("../../../data/styled-properties.txt");

/// Properties a class's list names that no style reaches: GetStyled keeps reading the own value (measured,
/// tools/parity/probes/style_properties.luau, while ScrollingFrame's ClipsDescendants and UIListLayout's FillDirection, whose
/// defaults differ from their base classes' too, take styles)
const UNSTYLED: [(&str, &str); 3] = [("ScrollingFrame", "SelectionGroup"), ("CanvasGroup", "ClipsDescendants"), ("UITableLayout", "FillDirection")];

/// The legacy names a style styles through their current property
const LEGACY: [(&str, &str); 4] = [("BackgroundColor", "BackgroundColor3"), ("Transparency", "BackgroundTransparency"), ("TextColor", "TextColor3"), ("Font", "FontFace")];

/// The styled properties of every class, by class id
#[doc(hidden)]
pub struct Styled {
    /// Each class's list (an index into `lists`), its nearest listed superclass's for one not listed
    by_class: Vec<Option<u16>>,
    lists: Vec<Box<[NameId]>>,
    /// (legacy name, current name)
    legacy: Vec<(NameId, NameId)>,
}

/// Where a rule's value for a name goes on an instance of a class
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub struct Target {
    /// The property it styles (the current one for a legacy name)
    #[doc(hidden)]
    pub name: NameId,
    /// The legacy name it was given as, if one
    #[doc(hidden)]
    pub legacy: Option<NameId>,
}

impl Styled {
    pub fn load(reflection: &Reflection) -> Self {
        let mut listed: FxHashMap<ClassId, u16> = FxHashMap::default();
        let mut lists: Vec<Box<[NameId]>> = Vec::new();
        for line in LISTS.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let Some((class_name, names)) = line.split_once(' ') else { continue };
            let Some(class) = reflection.class_id(class_name) else { continue };
            let mut ids: Vec<NameId> = names
                .split(',')
                .filter(|name| !UNSTYLED.contains(&(class_name, name)))
                .filter_map(|name| reflection.name_id(name))
                .collect();
            ids.sort_unstable();
            ids.dedup();
            listed.insert(class, lists.len() as u16);
            lists.push(ids.into_boxed_slice());
        }
        let by_class = (0..reflection.classes.len())
            .map(|index| {
                let mut at = Some(index as ClassId);
                while let Some(class) = at {
                    if let Some(&list) = listed.get(&class) {
                        return Some(list);
                    }
                    at = reflection.class(class).superclass;
                }
                None
            })
            .collect();
        let legacy = LEGACY.iter().filter_map(|(old, new)| Some((reflection.name_id(old)?, reflection.name_id(new)?))).collect();
        Styled { by_class, lists, legacy }
    }

    /// The properties `class` styles (sorted by id)
    pub fn of(&self, class: ClassId) -> &[NameId] {
        match self.by_class.get(class as usize).copied().flatten() {
            Some(list) => &self.lists[list as usize],
            None => &[],
        }
    }

    /// Whether `class` styles anything
    #[inline]
    pub fn any(&self, class: ClassId) -> bool {
        !self.of(class).is_empty()
    }

    /// Whether `name` is one of the 4 legacy styled names (BackgroundColor, Transparency, TextColor, Font)
    #[inline]
    pub fn is_legacy(&self, name: NameId) -> bool {
        self.legacy.iter().any(|&(legacy, _)| legacy == name)
    }

    /// Where a value named `name` goes on an instance of `class`, None where it styles nothing
    pub fn target(&self, reflection: &Reflection, class: ClassId, name: NameId) -> Option<Target> {
        let list = self.of(class);
        if list.binary_search(&name).is_ok() {
            return Some(Target { name, legacy: None });
        }
        let &(_, current) = self.legacy.iter().find(|(legacy, _)| *legacy == name)?;
        (list.binary_search(&current).is_ok() && reflection.class_property(class, name).is_some()).then_some(Target { name: current, legacy: Some(name) })
    }
}
