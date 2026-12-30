use std::rc::Rc;

/// A script's source, the file it is read from and the stand-in package it comes from ([`Instance::script`]).
#[derive(Clone, Debug, Default)]
pub struct ScriptSource {
    /// Script source (ModuleScript / Script) when held in memory
    pub source: Option<Rc<[u8]>>,
    /// First-read source bytes borrowed from the process cache (zero-copy `Arc` clone that pins the
    /// module's initial file text across `.Source`, `Clone()`, and Actor VMs without copying into `Rc`)
    pub pinned_source: Option<std::sync::Arc<[u8]>>,
    /// The module's file as its first require found it, when its content's bytecode was at hand: the text is pinned
    /// as [`ScriptSource::pinned_source`] pins it, held with the file's name ([`crate::files::FileText`]). A batch,
    /// whose files stay as they are, pins the file unread and reads the text only when something asks for it
    /// (`.Source`, a profile's listing, a second compile); the text is then checked against the content the bytecode
    /// was compiled from and never another's.
    pub pinned_file: Option<std::sync::Arc<crate::files::FileText>>,
    /// The pinned text's hash, when its read took one (lua/modules.rs `text_hash`): a later VM of the engine that compiles
    /// the text matches it by this, without hashing it again
    pub pinned_hash: Option<u64>,
    /// File the source is read from (project scripts, JSON modules)
    pub source_path: Option<Rc<str>>,
    /// Offline stand-in package file this module's source comes from
    pub stand_in: Option<Rc<str>>,
}
