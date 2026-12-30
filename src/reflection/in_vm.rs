//! Runtime defaults for the same database used by the project reader.

use crate::value::Value;
pub use r_engine_base::reflection::*;

/// The class, member and enum database with defaults decoded as engine values.
pub type Reflection = Database<Runtime>;

#[doc(hidden)]
#[derive(Debug, Default)]
pub struct Runtime;

impl Defaults for Runtime {
    type Value = Value;

    fn default_value(database: &Reflection, class: ClassId, name: NameId) -> Option<Value> {
        crate::dom::compute_default(database, class, name)
    }

    fn parameter_default(database: &Reflection, parameter: &ParameterInfo) -> Option<Value> {
        let encoded = parameter.default.as_ref()?;
        crate::value::decode_default(database, &RawDefault::Json(encoded.clone()))
    }
}
