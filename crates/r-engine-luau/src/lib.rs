// SPDX-License-Identifier: GPL-2.0-or-later
//! A single-owner Luau VM. Handles are weak with respect to the VM and may
//! outlive it. Operations on them then return an error. The VM's callbacks
//! userdata slot belongs to this crate. Use raw bindings only under their
//! stack, tag, ownership, reentrancy and unwind contracts.
//!
//! ```rust
//! use r_engine_luau::{Lua, Result, Value};
//!
//! fn main() -> Result<()> {
//!     let lua = Lua::new()?;
//!     let inc = lua.create_function_one(c"inc", |_, args| {
//!         let n = args.first().unwrap_or(&Value::Nil).as_number()?;
//!         Ok(Value::Number(n + 1.))
//!     })?;
//!     lua.globals()?.set_field("inc", Value::Function(inc))?;
//!     lua.sandbox()?;
//!     assert_eq!(lua.eval("return inc(41)")?[0].as_number()?, 42.);
//!     Ok(())
//! }
//! ```
mod bridge;
mod error;
pub mod ffi;
mod function;
mod memory;
mod refs;
mod serde_json;
mod table;
mod thread;
mod userdata;
mod value;
mod vm;

pub use error::{Error, Result};
pub use ffi::lua_CFunction as CFunction;
pub use function::{Bytecode, CallbackKind, CallbackReturn, Compiler, Function, FunctionInfo};
pub use refs::{RefStats, RegistryRef};
pub use table::Table;
pub use thread::{Resume, Thread};
pub use userdata::UserData;
pub use value::{Buffer, LuaString, MultiValue, ReadValue, Scalar, StringBytes, Value, View};
pub use vm::{Cancel, Lua, Vm, Watch, WeakLua};

/// Names for embedders that also have their own Value, Function or Table.
pub mod prelude {
    pub use crate::{
        Buffer as LuaBuffer, Error as LuaError, Function as LuaFunction, Lua, LuaString,
        MultiValue as LuaMultiValue, RegistryRef as LuaRegistryKey, Result as LuaResult,
        Table as LuaTable, Thread as LuaThread, UserData as LuaAnyUserData, Value as LuaValue,
    };
}
