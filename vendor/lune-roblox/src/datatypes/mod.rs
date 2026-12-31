pub(crate) use rbx_dom_weak::types::{Variant as DomValue, VariantType as DomType};

pub mod extension;

#[cfg(feature = "luau")]
pub mod attributes;
#[cfg(feature = "luau")]
pub mod conversion;
#[cfg(feature = "luau")]
pub mod result;
#[cfg(feature = "luau")]
pub mod script_error;
#[cfg(feature = "luau")]
pub mod types;

#[cfg(feature = "luau")]
mod util;

#[cfg(feature = "luau")]
use result::*;

#[cfg(feature = "luau")]
pub use crate::shared::userdata::*;
