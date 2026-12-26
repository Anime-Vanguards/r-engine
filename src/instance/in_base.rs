//! What the crate `base` has of `instance`, which itself is in `engine`



/// Classes whose instances are copied by nothing, as if not Archivable: Clone of one is nil, a clone of what holds one leaves it out,
/// Instance.fromExisting raises "Unable to create an Instance of type" and ResetPropertyToDefault "cannot be used on" it (measured,
/// Roblox 0.747, a client and a server: tools/parity/probes/pathfinding.luau, a server's text_filter.luau; a Translator's and an
/// AnimationTrack's fromExisting and ResetPropertyToDefault raise the same there, which is not followed)
pub const UNCOPIED: &[&str] = &["Path", "TextFilterResult"];
