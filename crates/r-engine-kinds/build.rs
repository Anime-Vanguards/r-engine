//! The digest of the pinned Luau compiler, its patches and the bytecode loader: a change of any of them makes kept bytecode
//! invalid (kind-5 engine chunks among it).

#[path = "../../build/digest.rs"]
mod digest;

const INPUTS: &[(&str, &str)] = &[
    ("patches/luau", ""),
    ("vendor/luau0-src/luau/Compiler", ""),
    ("vendor/luau0-src/luau/Common", ""),
    ("vendor/luau0-src/luau/VM/src/lvmload.cpp", ""),
];

fn main() {
    digest::write("luau_identity.rs", &digest::material(INPUTS, &[]));
}
