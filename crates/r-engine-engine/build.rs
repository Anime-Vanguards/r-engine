//! The digest of what decides a converted bundle. A plan file written by another build is used when the digest is the same (a
//! rebuild that touched none of it keeps every plan), and converted again when it is not.

#[path = "../../build/conversion.rs"]
mod conversion;
#[path = "../../build/digest.rs"]
mod digest;

/// This crate and those below it. (What stands above can't take part in a conversion.)
const CRATES: &[&str] = &["support", "base", "io", "vm", "luacore", "project", "solver", "kinds", "engine"];

fn main() {
    digest::write("conversion_digest.rs", &digest::material(conversion::INPUTS, CRATES));
}
