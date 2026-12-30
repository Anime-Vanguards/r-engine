//! What decides a converted bundle (src/project/plan.rs, `<bundle>.plan` beside the bundle files): the conversion and its file
//! format, the reflection it resolves names and classes with, the compiled-in dump and the decoders' versions.

/// (src/world/frame.rs and lune-roblox's float32 module store a received part's or joint's rotation: src/project/received.rs)
pub const INPUTS: &[(&str, &str)] = &[
    ("build/digest.rs", ""),
    ("build/conversion.rs", ""),
    ("Cargo.lock", ""),
    ("data", ""),
    ("src/derived.rs", "engine"),
    ("src/ids.rs", "support"),
    ("src/lib.rs", "r-engine"),
    ("src/reflection.rs", "base"),
    ("src/reflection/members.rs", "base"),
    ("src/value.rs", "base"),
    ("src/project.rs", "project"),
    ("src/project", ""),
    ("src/services/body_colors.rs", "world"),
    ("src/world/frame.rs", "world"),
    ("vendor/lune-roblox/src/datatypes/types/mod.rs", ""),
];
