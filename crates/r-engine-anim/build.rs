//! The digest of what decides an animation file's decoded clip (src/animation/source.rs keeps each in the module store by it):
//! the model decoding that the conversion's digest covers, and the animation code that reads the clip out of the decoded model,
//! so a build that changes either decodes every file again.

#[path = "../../build/conversion.rs"]
mod conversion;
#[path = "../../build/digest.rs"]
mod digest;

/// This crate and those below it. (What stands above can't take part in reading a clip.)
const CRATES: &[&str] = &["support", "base", "io", "vm", "luacore", "project", "solver", "kinds", "engine", "script", "physics", "world", "anim"];

fn main() {
    let mut material = digest::material(conversion::INPUTS, CRATES);
    material.extend(digest::material(&[("src/animation", "")], CRATES));
    digest::write("clip_identity.rs", &material);
}
