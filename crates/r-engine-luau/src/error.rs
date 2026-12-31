// SPDX-License-Identifier: GPL-2.0-or-later
use crate::Value;
pub type Result<T> = std::result::Result<T, Error>;

/// Script exceptions are values. Only host-authored messages request a prefix.
#[derive(Clone, Debug)]
pub enum Error {
    Raised(Value),
    Message(String),
    AtCaller(String),
    Closed,
    WrongVm,
    Stack,
    Allocation,
    InDestructor,
}
impl Error {
    pub fn message(s: impl Into<String>) -> Self {
        Self::Message(s.into())
    }
    pub fn at_caller(s: impl Into<String>) -> Self {
        Self::AtCaller(s.into())
    }
    pub(crate) fn check(status: i32) -> Result<()> {
        if status == 0 { Ok(()) } else { Err(Self::Allocation) }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Raised(Value::String(s)) => match s.to_bytes() {
                Ok(b) => f.write_str(&String::from_utf8_lossy(&b)),
                Err(_) => f.write_str("Luau string (state closed)"),
            },
            Self::Raised(Value::Nil) => f.write_str("nil"),
            Self::Raised(v) => write!(f, "{v:?}"),
            Self::Message(s) | Self::AtCaller(s) => f.write_str(s),
            Self::Closed => f.write_str("Luau state closed"),
            Self::WrongVm => f.write_str("value belongs to another Luau state"),
            Self::Stack => f.write_str("stack overflow"),
            Self::Allocation => f.write_str("Luau allocation failed"),
            Self::InDestructor => f.write_str("cannot enter Luau from a destructor"),
        }
    }
}
impl std::error::Error for Error {}
