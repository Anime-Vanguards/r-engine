//! What the crate `kinds` has of `styles::pseudo`, which itself is in `gui`

use super::*;
use crate::reflection::NameId;
use crate::value::Value;

/// A pseudo-instance a rule's `::Class` gives an instance: its class and the values its rules style (by name id; a property
/// they leave reads the class's default). Never an instance a script sees.
#[derive(Clone, Debug)]
pub struct Pseudo {
    pub class: ClassId,
    pub values: Vec<(NameId, Value)>,
    /// Its name (a UIStroke's or UIShadow's `::UIStroke#Name`; None: unnamed), which GetStyled's `::Class#Name` reads it by
    #[doc(hidden)]
    pub name: Option<Str>,
    /// What tells it from the instance's other pseudo-instances: its class, name and parent ([`key`]); the unnamed one of a
    /// class at the top is the class's id
    pub key: u64,
    /// The pseudo-instance it sits under, by key (a UIGradient under a `::UIStroke`); None: directly under the instance
    pub parent: Option<u64>,
}

impl Pseudo {
    /// Its place in an instance's list: the ones directly under the instance first, each part by key
    #[inline]
    #[doc(hidden)]
    pub fn order(&self) -> (bool, u64) {
        (self.parent.is_some(), self.key)
    }
}

impl Pseudo {
    /// The styled value of property `name` (None: the class's default)
    #[inline]
    pub fn get(&self, name: NameId) -> Option<&Value> {
        self.values.binary_search_by_key(&name, |(id, _)| *id).ok().map(|index| &self.values[index].1)
    }
}
