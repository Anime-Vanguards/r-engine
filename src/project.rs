//! Builds the virtual DataModel (port of `runtime/engine/project.luau`): Studio snapshots and
//! models (.rbxm / .rbxmx through rbx-dom) and filesystem script trees mounted over them (Rojo
//! layout `<root>/<Service>/...`: init.luau, *.server.luau, *.client.luau, init.meta.json,
//! JSON modules, *.model.json models), offline stand-ins for Studio-only packages, and Studio-only
//! placeholders from the place's hierarchy snapshot, created when a script first looks up or lists
//! children.

use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

use rbx_dom_weak::WeakDom;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{
    ClassId, InstanceId, NameId, Reflection, reflection::{Database, EnumItemId, KClass}, value::Str,
};
use ignore_paths::IgnoreRule;

#[doc(hidden)]
pub mod data_files;
#[doc(hidden)]
pub mod ignore_paths;
pub mod json_model;
#[doc(hidden)]
pub mod localization_csv;
#[cfg(feature = "bundles")]
pub mod model_assets;
pub mod plan {
    #[doc(hidden)]
    pub mod codec;
    #[doc(hidden)]
    pub mod in_project;
    #[doc(hidden)]
    pub mod store;
    #[allow(unused_imports)]
    pub(crate) use crate::project::plan::store::{Array, Mapping, Pod};
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::reflection::{ClassId, EnumItemId, NameId};
    #[allow(unused_imports)]
    pub(crate) use crate::project::plan::in_project::{FlatVariant, Span};
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::ids::InstanceId;
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::value::Str;
    #[allow(unused_imports)]
    pub use crate::project::plan::in_project::Unmodeled;
    #[allow(unused_imports)]
    pub(crate) use crate::project::dom_enum_item;
}

pub use plan::Unmodeled;


/// A run's own choice of asset manifest bundles to mount, over r-interface.json `modelAssets` (`r-interface
/// record --assets-at <Service.Path>` / `--assets <prefix>,...`): where they mount (a playing client
/// finds its delivered bundles elsewhere than an edit-mode story) and which (`*`: every bundle).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelAssetsOverride {
    pub mount: Option<String>,
    pub prefixes: Option<Vec<String>>,
    /// What the run is (`r-engine record` / `r-engine run`: its harness, place and context): the bundles decoded
    /// ahead are the ones the last run of the same scene imported, not the last run of the mount's
    pub scene: Option<String>,
}

/// The children the listings of the directories made while roots mount over one another ([`begin_root_listings`]), by the
/// names of the entries that made them, in Rojo's order ([`sort_listing`]). Kept in one arena, so that a directory's listing
/// allocates nothing of its own: a project of two roots lists thousands of directories, nearly all of them once.
#[derive(Default)]
#[doc(hidden)]
pub struct RootListings {
    /// Every listing's entries, by its number
    #[doc(hidden)]
    pub listings: Vec<std::sync::Arc<[String]>>,
    /// (listing, entry index, child): each directory's run in Rojo's order
    #[doc(hidden)]
    pub made: Vec<(u32, u32, InstanceId)>,
    /// Each directory's run of `made` (start, length)
    #[doc(hidden)]
    pub runs: FxHashMap<InstanceId, (u32, u32)>,
    /// Lists for a directory's entries while it mounts, one for each directory being mounted on the way down
    #[doc(hidden)]
    pub spare: Vec<Vec<(u32, InstanceId)>>,
}

impl RootListings {
    /// How many directories' runs and listings the tables start with room for: a project of two roots lists thousands
    const DIRECTORIES: usize = 4096;
    /// How many children's entries
    #[doc(hidden)]
    pub const CHILDREN: usize = 16384;
    /// A mount that grew a table past this many times its first size does not leave it to its thread
    #[doc(hidden)]
    pub const KEPT_GROWTH: usize = 8;

    /// Empty tables. They are the long-lived heap's (alloc.rs): a thread keeps them across its runs
    #[doc(hidden)]
    pub fn new() -> Box<Self> {
        crate::alloc::long_lived(|| Box::new(RootListings { runs: FxHashMap::with_capacity_and_hasher(Self::DIRECTORIES, Default::default()), made: Vec::with_capacity(Self::CHILDREN), listings: Vec::with_capacity(Self::DIRECTORIES), spare: Vec::new() }))
    }

    #[doc(hidden)]
    pub fn name(&self, (listing, index, _): (u32, u32, InstanceId)) -> &str {
        &self.listings[listing as usize][index as usize]
    }

    /// Room for one more listing, one more run and `children` more entries of [`Self::made`], taken from the long-lived
    /// heap where a table has to grow
    #[doc(hidden)]
    pub fn reserve(&mut self, children: usize) {
        if self.made.capacity() - self.made.len() < children || self.listings.len() == self.listings.capacity() || self.runs.len() == self.runs.capacity() {
            crate::alloc::long_lived(|| {
                self.made.reserve(children);
                self.listings.reserve(1);
                self.runs.reserve(1);
            });
        }
    }

    /// Whether the tables are small enough for their thread to keep
    #[doc(hidden)]
    pub fn keeps(&self) -> bool {
        // (a map has room for 7/8 of its buckets, twice what was asked for at most)
        self.made.capacity() <= Self::KEPT_GROWTH * Self::CHILDREN && self.listings.capacity() <= Self::KEPT_GROWTH * Self::DIRECTORIES && self.runs.capacity() <= 2 * Self::KEPT_GROWTH * Self::DIRECTORIES
    }
}

/// A directory tree as a mount listed it: what a later [`Listing::unchanged`] compares the directory
/// with now.
pub struct Listing(#[doc(hidden)] pub std::sync::Arc<ScanNode>);

impl Listing {
    /// Whether the directory listed now is as it was: the same entries, of the same kinds, in the same
    /// order, and the same stamps for every file but the Luau sources (a source the run did not read may
    /// change: the run reads it later, as it is then; one it read is in [`crate::files::Noted`]).
    pub fn unchanged(&self) -> bool {
        same_listing(&self.0, &scan(self.0.path.clone()))
    }

    pub fn path(&self) -> &str {
        &self.0.path
    }
}

fn same_listing(old: &ScanNode, new: &ScanNode) -> bool {
    if old.entries != new.entries || old.stamps.len() != new.stamps.len() || old.dirs.len() != new.dirs.len() || old.loops != new.loops {
        return false;
    }
    for (index, entry) in old.entries.iter().enumerate() {
        match (old.dirs.get(entry), new.dirs.get(entry)) {
            (Some(old_dir), Some(new_dir)) => {
                if !same_listing(old_dir, new_dir) {
                    return false;
                }
            }
            // a link left out still leads where it did (a link has no stamp of its own)
            (None, None) if old.loops.iter().any(|(name, _)| name == entry) => {}
            (None, None) => {
                let (before, now) = (old.stamps.get(index).copied().flatten(), new.stamps.get(index).copied().flatten());
                let source = ends_with_ignore_ascii_case(entry, ".luau") || ends_with_ignore_ascii_case(entry, ".lua");
                if !source && (before.is_none() || before != now) {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

#[inline]
#[doc(hidden)]
pub fn ends_with_ignore_ascii_case(text: &str, suffix: &str) -> bool {
    text.len() >= suffix.len() && text.as_bytes()[text.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
}

#[inline]
#[doc(hidden)]
pub fn starts_with_ignore_ascii_case(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len() && text.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

#[doc(hidden)]
pub struct Studio {
    #[doc(hidden)]
    pub game: InstanceId,
    #[doc(hidden)]
    pub index: std::sync::Arc<StudioIndex>,
    /// A loopback client's, its server's shared ([`share_studio`]): what stays on the server is not made here
    #[doc(hidden)]
    pub joined: bool,
}

const STUDIO_INDEX_MAGIC: &[u8; 8] = b"REESTUD1";
const STUDIO_INDEX_TRAILER: &[u8; 8] = b"ENDSTUD1";
const STUDIO_INDEX_VERSION: u32 = 2;
const STUDIO_INDEX_HEADER_BYTES: usize = 48;
#[doc(hidden)]
pub const STUDIO_INDEX_MAX_FILES: usize = 16;

#[doc(hidden)]
pub enum StudioBytes {
    Mapped(std::sync::Arc<plan::Mapping>),
    /// 4-byte-aligned owned backing for non-mmap platforms or fallback.
    Owned { words: Box<[u32]>, byte_len: usize },
}

impl StudioBytes {
    #[doc(hidden)]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            StudioBytes::Mapped(mapping) => mapping.bytes(),
            StudioBytes::Owned { words, byte_len } => unsafe { std::slice::from_raw_parts(words.as_ptr().cast::<u8>(), *byte_len) },
        }
    }

    /// Reads `count` little-endian `u32`s starting at 4-byte-aligned byte `offset`.
    #[inline]
    fn u32_slice(&self, offset: usize, count: usize) -> &[u32] {
        let bytes = self.as_bytes();
        debug_assert!(offset % 4 == 0 && offset + count * 4 <= bytes.len());
        #[cfg(target_endian = "little")]
        unsafe {
            std::slice::from_raw_parts(bytes.as_ptr().add(offset).cast::<u32>(), count)
        }
        #[cfg(not(target_endian = "little"))]
        compile_error!("StudioIndex binary layout assumes little-endian")
    }
}

/// A place's Studio hierarchy as the mount reads it: compact 4-byte-aligned CSR + interned class
/// table, mmapped read-only from `<state_dir>/studio/v1-<hash>.studio` so processes share pages
/// without parsing JSON or allocating tens of thousands of per-node Strings/HashMaps.
pub struct StudioIndex {
    bytes: StudioBytes,
    node_count: u32,
    class_count: u32,
    name_bytes_off: usize,
    name_bytes_len: usize,
    name_ends_off: usize,
    class_bytes_off: usize,
    class_bytes_len: usize,
    class_ends_off: usize,
    node_classes_off: usize,
    parents_off: usize,
    child_offsets_off: usize,
    child_nodes_off: usize,
    child_nodes_len: usize,
    stand_ins_off: usize,
    stand_in_count: usize,
}

impl StudioIndex {
    fn align4(value: usize) -> usize {
        (value + 3) & !3
    }

    fn encode(snapshot: &HierarchySnapshot) -> Vec<u8> {
        let nodes = &snapshot.nodes;
        let node_count = nodes.len();
        let mut name_bytes = Vec::with_capacity(node_count * 12);
        let mut name_ends: Vec<u32> = Vec::with_capacity(node_count);
        let mut class_map: FxHashMap<&str, u32> = FxHashMap::default();
        let mut class_bytes = Vec::new();
        let mut class_ends: Vec<u32> = Vec::new();
        let mut node_classes: Vec<u32> = Vec::with_capacity(node_count);
        let mut parents: Vec<u32> = Vec::with_capacity(node_count);
        let mut child_counts: Vec<u32> = vec![0; node_count];
        let mut stand_ins: Vec<u32> = Vec::new();

        for (index, node) in nodes.iter().enumerate() {
            name_bytes.extend_from_slice(node.name.as_bytes());
            name_ends.push(name_bytes.len() as u32);
            let class_idx = match class_map.get(node.class_name.as_str()) {
                Some(&id) => id,
                None => {
                    let id = class_ends.len() as u32;
                    class_bytes.extend_from_slice(node.class_name.as_bytes());
                    class_ends.push(class_bytes.len() as u32);
                    class_map.insert(node.class_name.as_str(), id);
                    id
                }
            };
            node_classes.push(class_idx);
            let parent_1based = match node.parent {
                Some(p) if p >= 0 && (p as usize) < node_count => {
                    child_counts[p as usize] += 1;
                    p as u32 + 1
                }
                _ => 0,
            };
            parents.push(parent_1based);
            if node.class_name == "ModuleScript" && stand_in_file(&node.name).is_some() {
                stand_ins.push(index as u32 + 1);
            }
        }

        let mut child_offsets: Vec<u32> = Vec::with_capacity(node_count + 1);
        let mut cursor = 0u32;
        for &count in &child_counts {
            child_offsets.push(cursor);
            cursor += count;
        }
        child_offsets.push(cursor);
        let mut write_pos = child_offsets[..node_count].to_vec();
        let mut child_nodes: Vec<u32> = vec![0; cursor as usize];
        for (index, &parent_1based) in parents.iter().enumerate() {
            if parent_1based != 0 {
                let slot = &mut write_pos[parent_1based as usize - 1];
                child_nodes[*slot as usize] = index as u32 + 1;
                *slot += 1;
            }
        }

        let name_padded = Self::align4(name_bytes.len());
        let class_padded = Self::align4(class_bytes.len());
        let total = STUDIO_INDEX_HEADER_BYTES
            + name_padded
            + node_count * 4
            + class_padded
            + class_ends.len() * 4
            + node_count * 4
            + node_count * 4
            + (node_count + 1) * 4
            + child_nodes.len() * 4
            + stand_ins.len() * 4
            + STUDIO_INDEX_TRAILER.len();

        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(STUDIO_INDEX_MAGIC);
        out.extend_from_slice(&STUDIO_INDEX_VERSION.to_le_bytes());
        out.extend_from_slice(&(node_count as u32).to_le_bytes());
        out.extend_from_slice(&(class_ends.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&(class_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&(child_nodes.len() as u32).to_le_bytes());
        out.extend_from_slice(&(stand_ins.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        let checksum_off = out.len();
        out.extend_from_slice(&0u64.to_le_bytes());

        out.extend_from_slice(&name_bytes);
        out.resize(out.len() + (name_padded - name_bytes.len()), 0);
        for &v in &name_ends {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&class_bytes);
        out.resize(out.len() + (class_padded - class_bytes.len()), 0);
        for &v in &class_ends {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for &v in &node_classes {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for &v in &parents {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for &v in &child_offsets {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for &v in &child_nodes {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for &v in &stand_ins {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(STUDIO_INDEX_TRAILER);
        debug_assert_eq!(out.len(), total);
        let checksum = hash_payload_64(&out[STUDIO_INDEX_HEADER_BYTES..]);
        out[checksum_off..checksum_off + 8].copy_from_slice(&checksum.to_le_bytes());
        out
    }

    fn from_bytes(bytes: StudioBytes) -> Option<StudioIndex> {
        let raw = bytes.as_bytes();
        if raw.len() < STUDIO_INDEX_HEADER_BYTES + STUDIO_INDEX_TRAILER.len() || raw.len() % 4 != 0 {
            return None;
        }
        if &raw[..8] != STUDIO_INDEX_MAGIC || &raw[raw.len() - 8..] != STUDIO_INDEX_TRAILER {
            return None;
        }
        let u32_at = |off: usize| -> u32 { u32::from_le_bytes(raw[off..off + 4].try_into().unwrap()) };
        let version = u32_at(8);
        if version != STUDIO_INDEX_VERSION {
            return None;
        }
        let node_count = u32_at(12);
        let class_count = u32_at(16);
        let name_bytes_len = u32_at(20) as usize;
        let class_bytes_len = u32_at(24) as usize;
        let child_nodes_len = u32_at(28) as usize;
        let stand_in_count = u32_at(32) as usize;
        let reserved = u32_at(36);
        if reserved != 0 {
            return None;
        }
        let stored_checksum = u64::from_le_bytes(raw[40..48].try_into().unwrap());
        if stored_checksum != hash_payload_64(&raw[STUDIO_INDEX_HEADER_BYTES..]) {
            return None;
        }

        let n = node_count as usize;
        let c = class_count as usize;
        let mut off = STUDIO_INDEX_HEADER_BYTES;
        let name_bytes_off = off;
        off = off.checked_add(Self::align4(name_bytes_len))?;
        let name_ends_off = off;
        off = off.checked_add(n.checked_mul(4)?)?;
        let class_bytes_off = off;
        off = off.checked_add(Self::align4(class_bytes_len))?;
        let class_ends_off = off;
        off = off.checked_add(c.checked_mul(4)?)?;
        let node_classes_off = off;
        off = off.checked_add(n.checked_mul(4)?)?;
        let parents_off = off;
        off = off.checked_add(n.checked_mul(4)?)?;
        let child_offsets_off = off;
        off = off.checked_add(n.checked_add(1)?.checked_mul(4)?)?;
        let child_nodes_off = off;
        off = off.checked_add(child_nodes_len.checked_mul(4)?)?;
        let stand_ins_off = off;
        off = off.checked_add(stand_in_count.checked_mul(4)?)?;
        let expected_len = off.checked_add(STUDIO_INDEX_TRAILER.len())?;
        if raw.len() != expected_len {
            return None;
        }

        // Validate table invariants once on open so every lookup is bounds- and UTF-8-safe.
        let class_text = std::str::from_utf8(&raw[class_bytes_off..class_bytes_off + class_bytes_len]).ok()?;
        let class_ends = bytes.u32_slice(class_ends_off, c);
        let mut prev = 0u32;
        for &end in class_ends {
            if end < prev || (end as usize) > class_bytes_len || !class_text.is_char_boundary(end as usize) {
                return None;
            }
            prev = end;
        }

        let name_ends = bytes.u32_slice(name_ends_off, n);
        let mut prev = 0u32;
        for &end in name_ends {
            if end < prev || (end as usize) > name_bytes_len {
                return None;
            }
            prev = end;
        }

        if n > 0 {
            if c == 0 {
                return None;
            }
            for &cls in bytes.u32_slice(node_classes_off, n) {
                if cls >= class_count {
                    return None;
                }
            }
        }
        for &parent in bytes.u32_slice(parents_off, n) {
            if parent > node_count {
                return None;
            }
        }
        let child_offsets = bytes.u32_slice(child_offsets_off, n + 1);
        if child_offsets[0] != 0 || child_offsets[n] as usize != child_nodes_len {
            return None;
        }
        let mut prev = 0u32;
        for &co in child_offsets {
            if co < prev {
                return None;
            }
            prev = co;
        }
        for &child in bytes.u32_slice(child_nodes_off, child_nodes_len) {
            if child == 0 || child > node_count {
                return None;
            }
        }
        for &si in bytes.u32_slice(stand_ins_off, stand_in_count) {
            if si == 0 || si > node_count {
                return None;
            }
        }

        Some(StudioIndex {
            bytes,
            node_count,
            class_count,
            name_bytes_off,
            name_bytes_len,
            name_ends_off,
            class_bytes_off,
            class_bytes_len,
            class_ends_off,
            node_classes_off,
            parents_off,
            child_offsets_off,
            child_nodes_off,
            child_nodes_len,
            stand_ins_off,
            stand_in_count,
        })
    }

    fn from_owned(encoded: Vec<u8>) -> Option<StudioIndex> {
        if encoded.len() % 4 != 0 {
            return None;
        }
        let word_count = encoded.len() / 4;
        let mut words: Vec<u32> = Vec::with_capacity(word_count);
        unsafe {
            std::ptr::copy_nonoverlapping(encoded.as_ptr(), words.as_mut_ptr().cast::<u8>(), encoded.len());
            words.set_len(word_count);
        }
        Self::from_bytes(StudioBytes::Owned { words: words.into_boxed_slice(), byte_len: encoded.len() })
    }

    #[doc(hidden)]
    pub fn open_mapped(path: &Path) -> Option<StudioIndex> {
        if let Some(mapping) = plan::Mapping::open(path) {
            return Self::from_bytes(StudioBytes::Mapped(mapping));
        }
        // Fallback when mmap is unavailable (e.g., non-Windows)
        let encoded = std::fs::read(path).ok()?;
        Self::from_owned(encoded)
    }

    #[inline]
    #[doc(hidden)]
    pub fn node_count(&self) -> usize {
        self.node_count as usize
    }

    /// Node `node`'s name (1-based).
    #[inline]
    #[doc(hidden)]
    pub fn name(&self, node: u32) -> &[u8] {
        let idx = node as usize - 1;
        let ends = self.bytes.u32_slice(self.name_ends_off, self.node_count as usize);
        let end = ends[idx] as usize;
        let start = if idx > 0 { ends[idx - 1] as usize } else { 0 };
        &self.bytes.as_bytes()[self.name_bytes_off..self.name_bytes_off + self.name_bytes_len][start..end]
    }

    /// Node `node`'s class name (1-based).
    #[inline]
    #[doc(hidden)]
    pub fn class_name(&self, node: u32) -> &str {
        self.class_at(self.bytes.u32_slice(self.node_classes_off, self.node_count as usize)[node as usize - 1] as usize)
    }

    /// The nodes of class `name`, in their order (none, by a look at its class names alone, where it has no such class)
    #[doc(hidden)]
    pub fn nodes_of(&self, name: &str) -> impl Iterator<Item = u32> {
        let class = (0..self.class_count).find(|&cls| self.class_at(cls as usize) == name);
        let nodes = if class.is_some() { self.bytes.u32_slice(self.node_classes_off, self.node_count as usize) } else { &[] };
        nodes.iter().zip(1..).filter(move |&(&cls, _)| Some(cls) == class).map(|(_, node)| node)
    }

    #[inline]
    fn class_at(&self, cls: usize) -> &str {
        let ends = self.bytes.u32_slice(self.class_ends_off, self.class_count as usize);
        let end = ends[cls] as usize;
        let start = if cls > 0 { ends[cls - 1] as usize } else { 0 };
        let slice = &self.bytes.as_bytes()[self.class_bytes_off..self.class_bytes_off + self.class_bytes_len][start..end];
        // SAFETY: validated UTF-8 and char boundaries in `from_bytes`.
        unsafe { std::str::from_utf8_unchecked(slice) }
    }

    /// Node `node`'s 1-based parent (`0` if root / no parent).
    #[inline]
    #[doc(hidden)]
    pub fn parent(&self, node: u32) -> u32 {
        self.bytes.u32_slice(self.parents_off, self.node_count as usize)[node as usize - 1]
    }

    /// Children (1-based node indices) of 1-based `node`.
    #[inline]
    #[doc(hidden)]
    pub fn children(&self, node: u32) -> &[u32] {
        if node == 0 || node > self.node_count {
            return &[];
        }
        let offsets = self.bytes.u32_slice(self.child_offsets_off, self.node_count as usize + 1);
        let start = offsets[node as usize - 1] as usize;
        let end = offsets[node as usize] as usize;
        &self.bytes.u32_slice(self.child_nodes_off, self.child_nodes_len)[start..end]
    }

    /// Pre-indexed 1-based node ids of stand-in ModuleScript packages.
    #[inline]
    #[doc(hidden)]
    pub fn stand_ins(&self) -> &[u32] {
        self.bytes.u32_slice(self.stand_ins_off, self.stand_in_count)
    }
}

/// What a script file is to Rojo (its ScriptType), which with the project's `emitLegacyScripts` gives the instance's class and
/// RunContext ([`ScriptKind::class`])
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum ScriptKind {
    Server,
    Client,
    Plugin,
    Module,
}

/// The RunContext [`ScriptKind::class`] writes on a Script that needs a non-default one
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum RunContextKind {
    Server,
    Client,
    Plugin,
}

impl ScriptKind {
    /// The class and the RunContext a script of this kind is made with, as `rojo build` 7.6.1 and 7.7.0 make it: with the
    /// `emitLegacyScripts` of the project file it belongs to true (the default, also when it is absent or null), a server script
    /// is a Script (Rojo writes its RunContext Legacy, the Script's default, so r-engine writes nothing) and a client script a
    /// LocalScript; with it false, Scripts with RunContext Server and Client. Each project file's own setting decides for its
    /// tree, a project inside another included (one without it is true whatever the outer one says); modules and plugin scripts
    /// are the same either way, and a meta file's RunContext is written after it.
    #[doc(hidden)]
    pub fn class(self, emit_legacy_scripts: bool) -> (KClass, Option<RunContextKind>) {
        match (self, emit_legacy_scripts) {
            (ScriptKind::Server, true) => (KClass::Script, None),
            (ScriptKind::Server, false) => (KClass::Script, Some(RunContextKind::Server)),
            (ScriptKind::Client, true) => (KClass::LocalScript, None),
            (ScriptKind::Client, false) => (KClass::Script, Some(RunContextKind::Client)),
            (ScriptKind::Plugin, _) => (KClass::Script, Some(RunContextKind::Plugin)),
            (ScriptKind::Module, _) => (KClass::ModuleScript, None),
        }
    }
}

/// Rojo's script rules: a file's suffix and the kind of script it makes (`.plugin.luau` is a Script that runs in a plugin alone).
/// A rule takes its suffix in lower case only: `A.LUAU` and `C.SERVER.LUAU` make nothing, `E.Server.luau` is a ModuleScript
/// "E.Server" (`rojo build` 7.6.1 and 7.7.0, whose sync rules are case-sensitive globs, on Windows too).
const SCRIPT_SUFFIXES: &[(&str, ScriptKind)] = &[
    (".server.luau", ScriptKind::Server),
    (".server.lua", ScriptKind::Server),
    (".client.luau", ScriptKind::Client),
    (".client.lua", ScriptKind::Client),
    (".plugin.luau", ScriptKind::Plugin),
    (".plugin.lua", ScriptKind::Plugin),
    (".luau", ScriptKind::Module),
    (".lua", ScriptKind::Module),
];

/// The files that make a directory a script, in the order Rojo looks for them (a module before a server script before a client
/// one, `.luau` before `.lua`: `rojo build` 7.6.1 and 7.7.0-rc.1 make a directory holding `init.luau` and `init.server.luau` a
/// ModuleScript); `init.csv` comes after them (a LocalizationTable: [`mount_plain_directory_as`]). Every other `init.` file is an
/// entry as any other: `init.txt` is a StringValue "init", `init.json` a JSON module "init", `init.storybook.luau` a ModuleScript
/// "init.storybook", `init.plugin.luau` a Script "init" with RunContext Plugin (7.6.1, the game's; 7.7.0 makes that one the
/// directory's script, a Script with RunContext Plugin).
#[doc(hidden)]
pub const INIT_SCRIPTS: &[(&str, ScriptKind)] = &[
    ("init.luau", ScriptKind::Module),
    ("init.lua", ScriptKind::Module),
    ("init.server.luau", ScriptKind::Server),
    ("init.server.lua", ScriptKind::Server),
    ("init.client.luau", ScriptKind::Client),
    ("init.client.lua", ScriptKind::Client),
];

/// A project file's `emitLegacyScripts` (true when it is absent or null), or why Rojo refuses the project ("Failed to deserialize
/// JSON": `rojo build` 7.6.1 reads it as an optional boolean)
pub(crate) fn emits_legacy_scripts(project: &serde_json::Value) -> Result<bool, String> {
    match project.get("emitLegacyScripts") {
        None | Some(serde_json::Value::Null) => Ok(true),
        Some(serde_json::Value::Bool(emit)) => Ok(*emit),
        Some(_) => Err("emitLegacyScripts is not a boolean".into()),
    }
}

/// A project file's (`path`'s) `emitLegacyScripts` and compiled `globIgnorePaths`, or why Rojo refuses the project: its
/// `globIgnorePaths`, that setting, or a node's `$properties` or `$attributes` ([`json_model::check_tree`])
#[doc(hidden)]
pub fn project_problem(project: &serde_json::Value, path: &str) -> Result<(bool, Vec<std::sync::Arc<ignore_paths::Glob>>), String> {
    let globs = ignore_paths::project_globs(project)?;
    let emit = emits_legacy_scripts(project)?;
    json_model::check_tree(project.get("tree").unwrap_or(&serde_json::Value::Null), path)?;
    Ok((emit, globs))
}

/// Runs `f`, which mounts the tree of a project file whose `emitLegacyScripts` is `emit`, with that setting for its scripts
#[doc(hidden)]
pub fn with_legacy_scripts<T>(mount: &mut MountCounts, emit: bool, f: impl FnOnce(&mut MountCounts) -> T) -> T {
    let outer = std::mem::replace(&mut mount.emit_legacy_scripts, emit);
    let result = f(mount);
    mount.emit_legacy_scripts = outer;
    result
}

/// Whether directory entry `entry` is the file Rojo opens at `<directory>/<name>`. Rojo looks a directory's init files,
/// `init.meta.json` and `default.project.json` up by path, so the file system's case rule decides: NTFS and APFS ignore case,
/// and on Windows `rojo build` 7.6.1 makes a directory holding `Init.luau` a ModuleScript of it ([`is_init_entry`] keeps the file
/// a child too).
#[doc(hidden)]
pub fn opens_as(entry: &str, name: &str) -> bool {
    if cfg!(any(windows, target_os = "macos")) { entry.eq_ignore_ascii_case(name) } else { entry == name }
}

/// Whether a directory's entry `entry` makes no child of its own: Rojo skips these names exactly as they are spelled
/// (snapshot_from_vfs), so an init file the directory found under another case (`Init.luau`, `INIT.lua`, `Init.server.luau`)
/// is also a child by its own rule ("Init", "INIT"; `INIT.LUAU` takes no rule). `.meta.json` files make nothing either
/// ([`mount_directory`]).
#[doc(hidden)]
pub fn is_init_entry(entry: &str) -> bool {
    matches!(entry, "init.server.luau" | "init.server.lua" | "init.client.luau" | "init.client.lua" | "init.luau" | "init.lua" | "init.csv")
}

/// Offline stand-ins (lua/packages/*, compiled in) for packages a place keeps only in Studio.
#[doc(hidden)]
pub const PACKAGE_STAND_INS: &[(&str, &str)] = &[("ui-labs", "ui-labs.luau"), ("UILabs", "ui-labs.luau")];

#[doc(hidden)]
pub fn stand_in_file(name: &str) -> Option<&'static str> {
    PACKAGE_STAND_INS.iter().find(|(n, _)| *n == name).map(|(_, f)| *f)
}

/// Reflection ids cached once per mount for [`set_run_context`] so each script avoids hashing "RunContext" and its items.
#[derive(Debug, Clone, Copy)]
#[doc(hidden)]
pub struct MountIds {
    #[doc(hidden)]
    pub run_context: Option<NameId>,
    rc_server: Option<EnumItemId>,
    rc_client: Option<EnumItemId>,
    rc_plugin: Option<EnumItemId>,
}

impl MountIds {
    fn new(reflection: &Reflection) -> Self {
        Self {
            run_context: reflection.name_id("RunContext"),
            rc_server: reflection.enum_item("RunContext", "Server"),
            rc_client: reflection.enum_item("RunContext", "Client"),
            rc_plugin: reflection.enum_item("RunContext", "Plugin"),
        }
    }

    #[inline]
    #[doc(hidden)]
    pub fn run_context_item(&self, kind: RunContextKind) -> Option<EnumItemId> {
        match kind {
            RunContextKind::Server => self.rc_server,
            RunContextKind::Client => self.rc_client,
            RunContextKind::Plugin => self.rc_plugin,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MountCounts {
    pub created: u32,
    pub scripts: u32,
    pub conflicts: u32,
    pub skipped: u32,
    /// The projects being mounted on the way down to the directory at hand
    #[doc(hidden)]
    pub project_depth: u32,
    /// The projects this mount has followed
    #[doc(hidden)]
    pub projects: u32,
    /// The `emitLegacyScripts` of the project file the directory at hand belongs to ([`ScriptKind::class`])
    #[doc(hidden)]
    pub emit_legacy_scripts: bool,
    /// Reflection ids cached lazily for [`set_run_context`]
    #[doc(hidden)]
    pub ids: Option<MountIds>,
}

impl MountCounts {
    #[inline]
    #[doc(hidden)]
    pub fn ids<D>(&mut self, reflection: &Database<D>) -> MountIds {
        *self.ids.get_or_insert_with(|| MountIds::new(reflection.metadata()))
    }
}

impl Default for MountCounts {
    fn default() -> MountCounts {
        MountCounts { created: 0, scripts: 0, conflicts: 0, skipped: 0, project_depth: 0, projects: 0, emit_legacy_scripts: true, ids: None }
    }
}

/// The name a project node's instance mounts under while one of its name that its parent's `$path` made stands beside it, so that
/// it is an instance of its own ([`rename`] gives it its name after): no file or node is named so
#[doc(hidden)]
pub fn beside_name(name: &str) -> String {
    format!("\u{1}{name}")
}

/// What [`share_studio`] gives a client, read off its server, in a form another thread can own (loopback/replicate.rs join_split)
pub struct StudioShare {
    #[doc(hidden)]
    pub index: Option<std::sync::Arc<StudioIndex>>,
    #[doc(hidden)]
    pub stand_in_sources: Vec<(String, Box<[u8]>)>,
    #[doc(hidden)]
    pub hierarchy_path: Option<String>,
}

// Paths

#[doc(hidden)]
pub fn normalize(path: &str) -> String {
    path.replace('\\', "/")
}

#[doc(hidden)]
pub fn parent_path(path: &str) -> String {
    match path.rfind('/') {
        Some(index) => path[..index].to_string(),
        None => String::new(),
    }
}

fn batch_read_json(path: &str) -> Option<std::sync::Arc<serde_json::Value>> {
    use std::sync::{Arc, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<FxHashMap<String, Option<Arc<serde_json::Value>>>>> = OnceLock::new();
    let map = CACHE.get_or_init(|| crate::alloc::long_lived(Default::default));
    if let Some(found) = map.lock().unwrap_or_else(|e| e.into_inner()).get(path) {
        return found.clone();
    }
    let parsed = std::fs::read(path)
        .ok()
        .and_then(|bytes| crate::alloc::long_lived(|| data_files::read_json(&bytes).ok().map(Arc::new)));
    crate::alloc::long_lived(|| {
        map.lock().unwrap_or_else(|e| e.into_inner()).insert(path.to_string(), parsed.clone());
    });
    parsed
}

#[doc(hidden)]
pub fn kept_read_json(path: &str) -> Option<std::sync::Arc<serde_json::Value>> {
    use std::sync::{Arc, OnceLock, RwLock};
    type Entry = (Option<crate::files::Stamp>, Option<Arc<serde_json::Value>>);
    static CACHE: OnceLock<RwLock<FxHashMap<String, Entry>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| crate::alloc::long_lived(Default::default));
    let file_path = Path::new(path);
    let stamp = crate::files::stamp(file_path);
    crate::files::note_stamp(file_path, stamp);
    if let Some((known_stamp, value)) = cache.read().ok().and_then(|map| map.get(path).cloned()) {
        if known_stamp == stamp {
            return value;
        }
    }
    let Some(stamp_before) = stamp else {
        if let Ok(mut map) = cache.write() {
            crate::alloc::long_lived(|| map.insert(path.to_string(), (None, None)));
        }
        return None;
    };
    let parsed = std::fs::read(path)
        .ok()
        .and_then(|bytes| crate::alloc::long_lived(|| data_files::read_json(&bytes).ok().map(Arc::new)));
    if let Some(value) = parsed {
        // Only cache a successful parse whose file stamp did not change while reading.
        if crate::files::stamp(file_path) == Some(stamp_before) {
            if let Ok(mut map) = cache.write() {
                crate::alloc::long_lived(|| map.insert(path.to_string(), (Some(stamp_before), Some(value.clone()))));
            }
        }
        return Some(value);
    }
    // Never cache a failed read or parse of an existing file (e.g., a file observed mid-write).
    if let Ok(mut map) = cache.write() {
        map.remove(path);
    }
    None
}

/// A JSON file of the project's (a project file, r-engine's own settings), read as Rojo reads its JSON files (lenient JSONC,
/// data_files.rs; strict JSON reads as serde_json reads it); None when it does not read
#[doc(hidden)]
pub fn read_json(path: &str) -> Option<std::sync::Arc<serde_json::Value>> {
    if let Some(files) = template_files() {
        return files.json(path);
    }
    read_json_now(path)
}

/// [`read_json`], of the file as it is now
fn read_json_now(path: &str) -> Option<std::sync::Arc<serde_json::Value>> {
    if let Some(raw) = crate::boot_pack::lookup_raw(path) {
        crate::files::note(Path::new(path));
        return data_files::read_json(&raw).ok().map(std::sync::Arc::new);
    }
    if crate::lua::modules::is_batch_frozen() {
        crate::files::note(Path::new(path));
        return batch_read_json(path);
    }
    if crate::lua::modules::keeping_between_runs() {
        return kept_read_json(path);
    }
    crate::files::note(Path::new(path));
    data_files::read_json(&std::fs::read(path).ok()?).ok().map(std::sync::Arc::new)
}

/// A project's places, at its folder: `{"environments": [{"name": "<Place>", "projectFile":
/// "<root>/default.project.json", "studioPlaceId": <id>}]}`. A root that is the folder of a place's
/// project file belongs to that place ([`find_hierarchy_snapshot`], [`declared_place_id`]).
pub const PLACES_FILE: &str = "studio-places.json";
/// Where a project keeps each place's Studio hierarchy snapshot, `<dir>/<Place>.json` (`{"nodes":
/// [{"name", "className", "parent"}]}`, a node's parent an index into the list, -1 for the DataModel)
pub const SNAPSHOTS_DIR: &str = "studio-snapshots";
/// A project's data roots: `{"<key>": ["<path>", ...]}` at its folder lists the folders that each
/// `<project>/external/<Name>/src` checkout holds for the game ([`data_roots`]); a path may start with
/// the prefix, which is dropped.
pub const DATA_ROOTS_FILE: &str = "data-roots.json";
pub const DATA_ROOTS_KEY: &str = "paths";
const DATA_ROOTS_PREFIX: &str = "";
/// The Studio names of mounted files whose names a file system cannot hold, at a project's folder
/// ([`apply_studio_names`])
pub const STUDIO_NAME_MAP: &str = "studio-name-map.json";
/// Where a project folder keeps its asset manifest: a Luau module returning a table with one bundle a
/// line, `["<key>"] = { AssetId = <id>, Version = <version>, ... },`
#[doc(hidden)]
pub const ASSET_MANIFEST: &str = "asset-manifest.luau";

/// A place's Studio hierarchy snapshot (`<project>/<SNAPSHOTS_DIR>/<Place>.json`), parsed once
/// per process and file modification time.
#[derive(serde::Deserialize)]
pub struct HierarchySnapshot {
    pub nodes: Vec<HierarchyNode>,
}

#[derive(serde::Deserialize)]
pub struct HierarchyNode {
    #[serde(default)]
    pub name: String,
    #[serde(default, rename = "className")]
    pub class_name: String,
    #[serde(default)]
    pub parent: Option<i64>,
}

pub fn load_hierarchy(path: &str) -> Option<std::sync::Arc<HierarchySnapshot>> {
    use std::sync::{Arc, Mutex, OnceLock};
    type Entry = (String, Option<std::time::SystemTime>, Arc<HierarchySnapshot>);
    static CACHE: OnceLock<Mutex<Vec<Entry>>> = OnceLock::new();
    crate::files::note(Path::new(path));
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let cache = CACHE.get_or_init(Default::default);
    if let Ok(entries) = cache.lock() {
        if let Some((_, _, found)) = entries.iter().find(|(p, m, _)| p == path && *m == modified) {
            return Some(found.clone());
        }
    }
    let bytes = std::fs::read(path).ok()?;
    // (kept for the process: parsed into the long-lived heap)
    let snapshot: HierarchySnapshot = crate::alloc::long_lived(|| serde_json::from_slice(&bytes)).ok()?;
    let snapshot = crate::alloc::long_lived(|| Arc::new(snapshot));
    if let Ok(mut entries) = cache.lock() {
        entries.retain(|(p, _, _)| p != path);
        crate::alloc::long_lived(|| entries.push((path.to_string(), modified, snapshot.clone())));
    }
    Some(snapshot)
}

/// Fast streaming 128-bit content hash over 8-byte words (used for content-addressed StudioIndex files).
/// Partial trailing bytes are buffered across `update` calls so arbitrary read boundaries hash identically
/// to a single-shot buffer.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Hash128 {
    a: u64,
    b: u64,
    len: u64,
    tail: [u8; 8],
    tail_len: u8,
}

impl Hash128 {
    #[doc(hidden)]
    pub fn new() -> Self {
        let mut h = Hash128 {
            a: 0x9e37_79b9_7f4a_7c15,
            b: 0xc2b2_ae3d_27d4_eb4f,
            len: 0,
            tail: [0u8; 8],
            tail_len: 0,
        };
        // Bind the stand-in package list into the content key so changing it invalidates old files.
        for &(name, file) in PACKAGE_STAND_INS {
            h.update(name.as_bytes());
            h.update(&[0]);
            h.update(file.as_bytes());
            h.update(&[0xff]);
        }
        h.flush_tail();
        h.len = 0;
        h
    }

    fn new_raw() -> Self {
        Hash128 {
            a: 0x517c_c1b7_2722_0a95,
            b: 0x94d0_49bb_1331_11eb,
            len: 0,
            tail: [0u8; 8],
            tail_len: 0,
        }
    }

    #[inline]
    fn mix_word(&mut self, word: u64) {
        self.a = (self.a ^ word).wrapping_mul(0x9e37_79b1_85eb_ca87).rotate_left(27);
        self.b = (self.b.wrapping_add(word)).wrapping_mul(0xc2b2_ae3d_27d4_eb4f).rotate_left(31);
    }

    fn flush_tail(&mut self) {
        let n = self.tail_len as usize;
        if n > 0 {
            for slot in &mut self.tail[n..] {
                *slot = 0;
            }
            let word = u64::from_le_bytes(self.tail);
            self.a = (self.a ^ word).wrapping_mul(0x9e37_79b1_85eb_ca87).rotate_left(27);
            self.b = (self.b.wrapping_add(word ^ (n as u64))).wrapping_mul(0xc2b2_ae3d_27d4_eb4f).rotate_left(31);
            self.tail = [0u8; 8];
            self.tail_len = 0;
        }
    }

    #[doc(hidden)]
    pub fn update(&mut self, mut bytes: &[u8]) {
        self.len = self.len.wrapping_add(bytes.len() as u64);
        if self.tail_len > 0 {
            let need = 8 - self.tail_len as usize;
            let take = need.min(bytes.len());
            self.tail[self.tail_len as usize..self.tail_len as usize + take].copy_from_slice(&bytes[..take]);
            self.tail_len += take as u8;
            bytes = &bytes[take..];
            if self.tail_len == 8 {
                let word = u64::from_le_bytes(self.tail);
                self.tail = [0u8; 8];
                self.tail_len = 0;
                self.mix_word(word);
            }
        }
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            self.mix_word(u64::from_le_bytes(chunk.try_into().unwrap()));
        }
        let rem = chunks.remainder();
        if !rem.is_empty() {
            self.tail[..rem.len()].copy_from_slice(rem);
            self.tail_len = rem.len() as u8;
        }
    }

    #[doc(hidden)]
    pub fn finish(mut self) -> (u64, u64) {
        self.flush_tail();
        let mut a = self.a ^ self.len;
        let mut b = self.b.wrapping_add(self.len.rotate_left(17));
        a ^= a >> 33;
        a = a.wrapping_mul(0xff51_afd7_ed55_8ccd);
        a ^= a >> 33;
        a = a.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        a ^= a >> 33;
        b ^= b >> 30;
        b = b.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        b ^= b >> 27;
        b = b.wrapping_mul(0x94d0_49bb_1331_11eb);
        b ^= b >> 31;
        (a ^ b.rotate_left(13), b ^ a.rotate_right(19))
    }
}

pub(crate) fn hash_payload_64(bytes: &[u8]) -> u64 {
    let mut h = Hash128::new_raw();
    h.update(bytes);
    let (a, b) = h.finish();
    a ^ b.rotate_left(7)
}

#[doc(hidden)]
pub fn hash_bytes_128(bytes: &[u8]) -> (u64, u64) {
    let mut h = Hash128::new();
    h.update(bytes);
    h.finish()
}

fn hash_file_128(path: &Path) -> Option<(u64, u64)> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut h = Hash128::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(h.finish())
}

/// Whether `stamp`'s mtime is recent enough relative to `now` that a same-length rewrite could share the same tick.
fn stamp_is_recent_at(stamp: crate::files::Stamp, now: std::time::SystemTime) -> bool {
    let window = if cfg!(windows) { 20_000_000u64 } else { 2_000_000_000u64 };
    crate::files::ticks(now).is_none_or(|now| stamp.modified.abs_diff(now) < window)
}

/// Per-user cache root (`%LOCALAPPDATA%/r-engine`, `~/Library/Caches/r-engine`, `$XDG_CACHE_HOME/r-engine`, or
/// `~/.cache/r-engine`), matching `lib.rs::per_user_cache_dir`. Returns `None` if unavailable.
#[doc(hidden)]
pub fn per_user_r_engine_cache_dir() -> Option<PathBuf> {
    let env_path = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let cache = match std::env::consts::OS {
        "windows" => env_path("LOCALAPPDATA"),
        "macos" => env_path("HOME").map(|home| home.join("Library/Caches")),
        _ => env_path("XDG_CACHE_HOME").filter(|dir| dir.is_absolute()).or_else(|| env_path("HOME").map(|home| home.join(".cache"))),
    };
    cache.filter(|dir| dir.is_absolute()).map(|dir| dir.join("r-engine"))
}

/// Read directories (searched in order, read-only) and optional write directory for an immutable
/// content-addressed store (`kind`, e.g. `"studio"` or `"reflection"`).
///
/// - Without `R_INTERFACE_STATE_DIR` / `R_INTERFACE_CACHE_DIR`: reads and writes share `<per_user_cache>/r-engine/shared/<kind>`
///   across every checkout, worktree, host, and standalone binary on the machine.
/// - With `R_INTERFACE_STATE_DIR` / `R_INTERFACE_CACHE_DIR`: reads check `<state_dir>/<kind>` first and then probe
///   `<per_user_cache>/r-engine/shared/<kind>` read-only (never creating dirs or writing outside the override);
///   writes go strictly to `<state_dir>/<kind>`.
/// - Setting `R_ENGINE_SHARED_CACHE=0` disables the per-user shared directory, and r-engine's own tests never use it: what they
///   mount would push a real place's files out.
#[doc(hidden)]
pub fn shared_store_dirs(repo: &Path, kind: &str) -> (Vec<PathBuf>, Option<PathBuf>) {
    let has_override = std::env::var_os("R_INTERFACE_STATE_DIR").is_some_and(|v| !v.is_empty())
        || std::env::var_os("R_INTERFACE_CACHE_DIR").is_some_and(|v| !v.is_empty());
    let allow_shared = !crate::testing::on() && std::env::var_os("R_ENGINE_SHARED_CACHE").as_deref() != Some(std::ffi::OsStr::new("0"));
    let shared = allow_shared.then(|| per_user_r_engine_cache_dir().map(|d| d.join("shared").join(kind))).flatten();

    if has_override {
        let own = crate::try_state_dir(repo).ok().map(|d| d.join(kind));
        let mut reads = Vec::new();
        if let Some(dir) = &own {
            reads.push(dir.clone());
        }
        if let Some(dir) = shared {
            if !reads.iter().any(|existing| existing == &dir) {
                reads.push(dir);
            }
        }
        return (reads, own);
    }

    if let Some(dir) = shared {
        return (vec![dir.clone()], Some(dir));
    }
    if repo.as_os_str().is_empty() && !crate::is_standalone_binary() {
        return (Vec::new(), None);
    }
    match crate::try_state_dir(repo).ok().map(|d| d.join(kind)) {
        Some(dir) => (vec![dir.clone()], Some(dir)),
        None => (Vec::new(), None),
    }
}

/// Removes stale `.tmp` files (>5 min old) and keeps at most `max_files` newest files with `ext`
/// inside `dir`. Removal errors (e.g. a file mapped by another process) are ignored.
pub(crate) fn sweep_immutable_store_dir(dir: &Path, ext: &str, max_files: usize) {
    let Ok(read_dir) = std::fs::read_dir(dir) else { return };
    let now = std::time::SystemTime::now();
    let stale_tmp = std::time::Duration::from_secs(300);
    let mut entries: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let modified = entry.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
        if name.ends_with(".tmp") {
            if now.duration_since(modified).unwrap_or_default() > stale_tmp {
                let _ = std::fs::remove_file(&path);
            }
        } else if name.ends_with(ext) {
            entries.push((modified, path));
        }
    }
    if entries.len() <= max_files {
        return;
    }
    crate::sort::by(&mut entries, |a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    for (_, old_path) in entries.into_iter().skip(max_files) {
        let _ = std::fs::remove_file(old_path);
    }
}

#[doc(hidden)]
pub fn studio_cache_file(dir: &Path, hash: (u64, u64)) -> PathBuf {
    dir.join(format!("v{STUDIO_INDEX_VERSION}-{:016x}{:016x}.studio", hash.0, hash.1))
}

/// Loads `path`'s binary [`StudioIndex`], reusing an in-process entry when unchanged, else mapping
/// an immutable content-addressed `.studio` file from `read_dirs` (building and atomically renaming
/// into `write_dir` on miss, corrupt file, or older version). Never retains [`HierarchySnapshot`]
/// in memory, and never caches a recent mtime stamp that could hide a same-tick edit after the
/// recency window closes.
#[doc(hidden)]
pub fn load_studio_index_in(path: &str, read_dirs: &[PathBuf], write_dir: Option<&Path>) -> Option<std::sync::Arc<StudioIndex>> {
    load_studio_index_in_at(path, read_dirs, write_dir, std::time::SystemTime::now)
}

#[doc(hidden)]
pub fn load_studio_index_in_at(
    path: &str,
    read_dirs: &[PathBuf],
    write_dir: Option<&Path>,
    mut now: impl FnMut() -> std::time::SystemTime,
) -> Option<std::sync::Arc<StudioIndex>> {
    use std::sync::{Arc, Mutex, OnceLock};
    type Entry = (String, Option<crate::files::Stamp>, (u64, u64), Arc<StudioIndex>);
    static CACHE: OnceLock<Mutex<Vec<Entry>>> = OnceLock::new();

    let source_path = Path::new(path);
    crate::files::note(source_path);
    let stamp = crate::files::stamp(source_path);
    let stable_stamp = stamp.filter(|st| !stamp_is_recent_at(*st, now()));
    let cache = CACHE.get_or_init(Default::default);
    if let Some(st) = stable_stamp
        && let Ok(entries) = cache.lock()
        && let Some((_, _, _, found)) = entries.iter().find(|(p, s, _, _)| p == path && *s == Some(st))
    {
        return Some(found.clone());
    }

    let hash = hash_file_128(source_path)?;
    if let Ok(mut entries) = cache.lock()
        && let Some((_, cached_stamp, _, found)) = entries.iter_mut().find(|(p, _, h, _)| p == path && *h == hash)
    {
        // (a file touched, or written again as it was: its new time is known from here on)
        if stable_stamp.is_some() {
            *cached_stamp = stable_stamp;
        }
        return Some(found.clone());
    }

    for dir in read_dirs {
        let target = studio_cache_file(dir, hash);
        if let Some(index) = StudioIndex::open_mapped(&target) {
            let index = crate::alloc::long_lived(|| Arc::new(index));
            if let Ok(mut entries) = cache.lock() {
                entries.retain(|(p, _, _, _)| p != path);
                crate::alloc::long_lived(|| entries.push((path.to_string(), stable_stamp, hash, index.clone())));
            }
            return Some(index);
        }
    }

    // Cold build (or cache miss / invalid file on disk): parse JSON, encode binary, drop JSON immediately.
    let pre_stamp = crate::files::stamp(source_path);
    let raw_bytes = std::fs::read(source_path).ok()?;
    let actual_hash = hash_bytes_128(&raw_bytes);
    let snapshot: HierarchySnapshot = serde_json::from_slice(&raw_bytes).ok()?;
    let encoded = StudioIndex::encode(&snapshot);
    drop(snapshot);
    drop(raw_bytes);

    let index = if let Some(dir) = write_dir {
        let target = studio_cache_file(dir, actual_hash);
        let _ = std::fs::create_dir_all(dir);
        let _ = crate::files::write_atomic(&target, &encoded);
        sweep_immutable_store_dir(dir, ".studio", STUDIO_INDEX_MAX_FILES);
        StudioIndex::open_mapped(&target).or_else(|| StudioIndex::from_owned(encoded))?
    } else {
        StudioIndex::from_owned(encoded)?
    };
    let index = crate::alloc::long_lived(|| Arc::new(index));
    let actual_stable_stamp = crate::files::stamp(source_path).filter(|st| Some(*st) == pre_stamp && !stamp_is_recent_at(*st, now()));
    if let Ok(mut entries) = cache.lock() {
        entries.retain(|(p, _, _, _)| p != path);
        crate::alloc::long_lived(|| entries.push((path.to_string(), actual_stable_stamp, actual_hash, index.clone())));
    }
    Some(index)
}

/// The Studio hierarchy snapshot of the place the roots belong to (`<project>/<PLACES_FILE>`).
pub fn find_hierarchy_snapshot(roots: &[String]) -> Option<String> {
    for root in roots {
        let normalized = normalize(root);
        let project_root = parent_path(&normalized);
        if project_root.is_empty() {
            continue;
        }
        let Some(config) = read_json(&format!("{project_root}/{PLACES_FILE}")) else { continue };
        let Some(environments) = config.get("environments").and_then(|e| e.as_array()) else { continue };
        for environment in environments {
            let project_file = environment.get("projectFile").and_then(|p| p.as_str()).map(normalize).unwrap_or_default();
            let Some(name) = environment.get("name").and_then(|n| n.as_str()) else { continue };
            if format!("{project_root}/{}", parent_path(&project_file)) != normalized {
                continue;
            }
            let committed = format!("{project_root}/{SNAPSHOTS_DIR}/{name}.json");
            crate::files::note(Path::new(&committed));
            if Path::new(&committed).is_file() {
                return Some(committed);
            }
        }
    }
    None
}

/// The place id a project declares for these roots ([`PLACES_FILE`] `studioPlaceId`).
pub fn declared_place_id(roots: &[String]) -> Option<f64> {
    for root in roots {
        let normalized = normalize(root);
        let project_root = parent_path(&normalized);
        if project_root.is_empty() {
            continue;
        }
        let Some(config) = read_json(&format!("{project_root}/{PLACES_FILE}")) else { continue };
        let Some(environments) = config.get("environments").and_then(|e| e.as_array()) else { continue };
        for environment in environments {
            let project_file = environment.get("projectFile").and_then(|p| p.as_str()).map(normalize).unwrap_or_default();
            if format!("{project_root}/{}", parent_path(&project_file)) == normalized {
                if let Some(id) = environment.get("studioPlaceId").and_then(|v| v.as_f64()) {
                    return Some(id);
                }
            }
        }
    }
    None
}

/// r-interface.json at the project root: the first root folder with a value for `key` wins.
pub fn project_setting(roots: &[String], key: &str) -> Option<serde_json::Value> {
    for root in roots {
        let normalized = normalize(root);
        let trimmed = normalized.trim_end_matches('/');
        let (project_root, folder) = trimmed.rsplit_once('/')?;
        let Some(config) = read_json(&format!("{project_root}/r-interface.json")) else { continue };
        if let Some(value) = config.get(key).and_then(|values| values.get(folder)) {
            if !value.is_null() {
                return Some(value.clone());
            }
        }
    }
    None
}

// Filesystem scan (same listing order and directory checks as the Luau scan)

#[derive(Clone)]
#[doc(hidden)]
pub struct ScanNode {
    #[doc(hidden)]
    pub path: String,
    /// In Rojo's order ([`sort_listing`]); shared with what a mount keeps of it ([`RootListings`])
    #[doc(hidden)]
    pub entries: std::sync::Arc<[String]>,
    /// The entries' stamps from the listing, when a process keeps compiled modules (they check
    /// a module file is unchanged without a query per file)
    pub(crate) stamps: Vec<Option<crate::files::Stamp>>,
    #[doc(hidden)]
    pub dirs: FxHashMap<String, ScanNode>,
    /// Entries that are links back to a directory on the way down to them (the entry, that directory's
    /// path): not listed, since the directory would hold itself without end
    #[doc(hidden)]
    pub loops: Vec<(String, String)>,
    /// A file or directory below was listed through a link, whose target a watch on this tree does not see
    pub(crate) linked: bool,
    /// A [`GIT_DIRECTORY`] below a listed one, left unlisted: it mounts as an empty Folder
    #[doc(hidden)]
    pub unlisted: bool,
    /// Approximate instance count in this subtree (used to pre-reserve the DOM slot arena).
    #[doc(hidden)]
    pub approx_instances: usize,
    /// Whether an entry is named as a meta file (`*.meta.json` or `*.meta.jsonc`, in any case): only then does a file entry look for the meta
    /// file beside it ([`adjacent_meta_files`])
    #[doc(hidden)]
    pub meta_files: bool,
    /// Whether any entry starts with `init.` (ignoring ASCII case), so plain directory mounts skip scanning for init files
    #[doc(hidden)]
    pub has_init: bool,
    /// Index of the first `default.project.json`, falling back to `default.project.jsonc` ([`opens_as`])
    #[doc(hidden)]
    pub default_project: Option<u32>,
}

/// Scans `entries` once for meta files, `init.*` entries, and `default.project.json[c]`.
pub(crate) fn scan_entry_flags(entries: &[String]) -> (bool, bool, Option<u32>) {
    let mut meta_files = false;
    let mut has_init = false;
    let mut default_project = None;
    let mut jsonc = None;
    for (index, entry) in entries.iter().enumerate() {
        if !meta_files && (ends_with_ignore_ascii_case(entry, ".meta.json") || ends_with_ignore_ascii_case(entry, ".meta.jsonc")) {
            meta_files = true;
        }
        if !has_init && starts_with_ignore_ascii_case(entry, "init.") {
            has_init = true;
        }
        if default_project.is_none() && opens_as(entry, "default.project.json") {
            default_project = Some(index as u32);
        } else if jsonc.is_none() && opens_as(entry, "default.project.jsonc") {
            jsonc = Some(index as u32);
        }
        if meta_files && has_init && default_project.is_some() {
            break;
        }
    }
    (meta_files, has_init, default_project.or(jsonc))
}

/// A directory's entries (with their kinds and, when kept, their stamps) in the order Rojo mounts them: memofs sorts a
/// listing by file name, which compares code points (UTF-8 bytes; a name's case first: `Bar.server.luau` before `bar.luau`,
/// U+FF61 before U+1F600), so a directory's children come in the order of the names of the entries that made them, not of
/// their instance names (`a-b.luau`, `a.b.luau`, `a.luau`, `a.server.luau`, `a_b.luau`; `zz.project.json` named "AAA" among
/// the z's). `rojo build` 7.6.1 and 7.7.0 on Windows; NTFS lists names by their UTF-16 code units with case folded.
fn sort_listing(entries: &mut Vec<String>, kinds: &mut Vec<Option<crate::files::EntryKind>>, stamps: &mut Vec<Option<crate::files::Stamp>>) {
    if entries.is_sorted() {
        return;
    }
    let mut order: Vec<u32> = (0..entries.len() as u32).collect();
    order.sort_unstable_by(|&a, &b| entries[a as usize].cmp(&entries[b as usize]));
    let mut names: Vec<Option<String>> = std::mem::take(entries).into_iter().map(Some).collect();
    *entries = order.iter().map(|&index| names[index as usize].take().unwrap_or_default()).collect();
    *kinds = order.iter().map(|&index| kinds[index as usize]).collect();
    if !stamps.is_empty() {
        *stamps = order.iter().map(|&index| stamps[index as usize]).collect();
    }
}

/// The directory Git keeps a repository's own data in. Rojo builds it as any folder (`rojo build` 7.6.1 and 7.7.0-rc.1: a
/// Folder for each directory in it, and an instance for each file a sync rule takes, such as the JSON files tools leave
/// there), which is thousands of Folders for a repository with worktrees and remote branches. A scan lists none of it: a
/// `.git` below a mounted directory mounts as an empty Folder, reported ([`mount_plain_directory_as`]). A `.git` file (a
/// submodule's or a worktree's link to its repository) is a file no sync rule takes, in Rojo or here.
const GIT_DIRECTORY: &str = ".git";

/// A directory on the way a walk took to the one it lists, for finding a link back to one of them.
#[doc(hidden)]
pub struct Above<'a> {
    #[doc(hidden)]
    pub path: &'a str,
    /// Its real path, the links resolved: found once, when a link below asks
    real: std::sync::OnceLock<Option<std::path::PathBuf>>,
    up: Option<&'a Above<'a>>,
}

impl<'a> Above<'a> {
    fn new(path: &'a str, up: Option<&'a Above<'a>>) -> Self {
        Above { path, real: std::sync::OnceLock::new(), up }
    }

    /// The path of the directory on this way that link `child` leads back to, if it does.
    fn looped_by(&self, child: &Path) -> Option<&'a str> {
        let target = std::fs::canonicalize(child).ok()?;
        let mut at = Some(self);
        while let Some(above) = at {
            if above.real.get_or_init(|| std::fs::canonicalize(above.path).ok()).as_deref() == Some(target.as_path()) {
                return Some(above.path);
            }
            at = above.up;
        }
        None
    }
}

/// Whether a scan checks entry `entry` for a directory: any but a Luau source's name. A name that starts with a dot is listed
/// and mounted as any other, as Rojo builds it (a package manager's folder, pesde's `Packages/.pesde`, which its link
/// modules require through), but for [`GIT_DIRECTORY`]'s contents.
#[doc(hidden)]
pub fn may_be_directory(entry: &str) -> bool {
    !ends_with_ignore_ascii_case(entry, ".luau") && !ends_with_ignore_ascii_case(entry, ".lua")
}

/// Lists a directory tree (directories checked and scanned in parallel; listing order kept).
#[doc(hidden)]
pub fn scan(path: String) -> ScanNode {
    scan_below(path, None)
}

/// [`scan`] of a directory the walk reached through the directories `up`.
fn scan_below(path: String, up: Option<&Above>) -> ScanNode {
    use rayon::prelude::*;
    let mut entries = Vec::new();
    let mut kinds = Vec::new();
    let mut stamps = Vec::new();
    let stamped = crate::lua::modules::keeping_between_runs() && !crate::lua::modules::is_batch_frozen();
    // (Windows: the directory's own listing, read in large blocks, holds every entry's name, kind, length and times:
    // files::list_directory, with no query per entry and no 8.3 names looked up. Where a directory cannot be listed
    // so, and on other systems, std lists it.)
    #[cfg(windows)]
    let listed = crate::files::list_directory(Path::new(&path));
    #[cfg(not(windows))]
    let listed: Option<Vec<crate::files::Listed>> = None;
    if let Some(mut listed) = listed {
        if !listed.is_sorted_by(|a, b| a.name <= b.name) {
            listed.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        }
        entries.reserve(listed.len());
        kinds.reserve(listed.len());
        if stamped {
            stamps.reserve(listed.len());
        }
        let remember_strict = crate::lua::modules::is_batch_frozen() && !crate::boot_pack::is_active();
        let mut strict_stamps: Vec<(String, crate::files::FileStamp)> = Vec::new();
        for entry in listed {
            kinds.push(Some(entry.kind));
            if stamped {
                stamps.push(entry.plain);
            }
            if remember_strict
                && let Some(st) = entry.stamp
            {
                strict_stamps.push((format!("{path}/{}", entry.name), st));
            }
            entries.push(entry.name);
        }
        if !strict_stamps.is_empty() {
            crate::files::remember_listed_stamps(strict_stamps);
        }
    } else if let Ok(read) = std::fs::read_dir(&path) {
        let mut valid = true;
        for entry in read {
            let Ok(entry) = entry else {
                valid = false;
                break;
            };
            match entry.file_name().into_string() {
                Ok(name) => {
                    kinds.push(entry.file_type().ok().map(crate::files::EntryKind::of));
                    if stamped {
                        stamps.push(crate::files::entry_stamp(&entry));
                    }
                    entries.push(name);
                }
                Err(_) => {
                    valid = false;
                    break;
                }
            }
        }
        if !valid {
            entries.clear();
            kinds.clear();
            stamps.clear();
        }
    }
    sort_listing(&mut entries, &mut kinds, &mut stamps);
    let mut has_symlink = false;
    // Pre-filter candidate subdirectories without rayon overhead on leaf directories (the common case).
    let mut candidates: Vec<usize> = Vec::new();
    for (index, (entry, kind)) in entries.iter().zip(kinds.iter()).enumerate() {
        if !kind.is_some_and(|k| !k.is_symlink()) {
            has_symlink = true;
        }
        if !may_be_directory(entry) {
            continue;
        }
        let plain = kind.is_some_and(|k| !k.is_symlink()) && !entry.ends_with(['.', ' ']);
        if plain && !kind.unwrap().is_dir() {
            continue;
        }
        candidates.push(index);
    }
    if candidates.is_empty() {
        let approx_instances = entries.len();
        let (meta_files, has_init, default_project) = scan_entry_flags(&entries);
        return ScanNode { path, entries: entries.into(), stamps, dirs: FxHashMap::default(), loops: Vec::new(), linked: has_symlink, unlisted: false, approx_instances, meta_files, has_init, default_project };
    }
    let here = Above::new(&path, up);
    let visit = |index: usize| -> Option<(String, Result<ScanNode, String>)> {
        let entry = &entries[index];
        let kind = kinds[index];
        let child = format!("{path}/{entry}");
        // Lune's isDir on the joined path (follows links; Windows drops a trailing dot, so a
        // directory named "X." is not a directory to the Luau scan either). The listing's own
        // type says the same for any other entry, without a query per entry.
        let plain = kind.is_some_and(|kind| !kind.is_symlink()) && !entry.ends_with(['.', ' ']);
        let is_dir = match kind {
            Some(kind) if plain => kind.is_dir(),
            _ => std::fs::metadata(&child).is_ok_and(|m| m.is_dir()),
        };
        if !is_dir {
            return None;
        }
        if entry == GIT_DIRECTORY {
            return Some((entry.clone(), Ok(ScanNode { path: child, entries: Vec::new().into(), stamps: Vec::new(), dirs: FxHashMap::default(), loops: Vec::new(), linked: false, unlisted: true, approx_instances: 1, meta_files: false, has_init: false, default_project: None })));
        }
        let via_link = !kind.is_some_and(|kind| !kind.is_symlink());
        if let Some(above) = via_link.then(|| here.looped_by(Path::new(&child))).flatten() {
            return Some((entry.clone(), Err(above.to_string())));
        }
        let mut node = scan_below(child, Some(&here));
        node.linked |= via_link;
        Some((entry.clone(), Ok(node)))
    };
    let found: Vec<(String, Result<ScanNode, String>)> = if candidates.len() == 1 {
        visit(candidates[0]).into_iter().collect()
    } else {
        candidates.into_par_iter().filter_map(visit).collect()
    };
    let mut dirs = FxHashMap::default();
    let mut loops = Vec::new();
    for (entry, found) in found {
        match found {
            Ok(node) => {
                dirs.insert(entry, node);
            }
            Err(above) => loops.push((entry, above)),
        }
    }
    let linked = has_symlink || dirs.values().any(|dir| dir.linked);
    let approx_instances = entries.len() + dirs.values().map(|d| d.approx_instances).sum::<usize>();
    let (meta_files, has_init, default_project) = scan_entry_flags(&entries);
    ScanNode { path, entries: entries.into(), stamps, dirs, loops, linked, unlisted: false, approx_instances, meta_files, has_init, default_project }
}

/// One scan per key for a whole batch (`r-engine run --batch` keeps the filesystem frozen): the first thread that asks for a
/// key makes its value, the threads that ask meanwhile wait for it, and every later one is answered with what was kept.
#[doc(hidden)]
pub struct ScanFlights<V> {
    #[doc(hidden)]
    pub slots: std::sync::Mutex<FxHashMap<String, ScanSlot<V>>>,
}

/// A key's flight: where it stands, and what its waiters wait on
type ScanSlot<V> = std::sync::Arc<(std::sync::Mutex<ScanFlight<V>>, std::sync::Condvar)>;

#[doc(hidden)]
pub enum ScanFlight<V> {
    /// Its owner is scanning
    Running,
    /// Scanned: the value kept for the batch
    Done(V),
    /// Its owner unwound before it had a value (a panic in the scan): the key is free again
    Abandoned,
}

/// A flight's owner. When it goes without having kept a value, unwinding from a panic in its scan, the flight is marked
/// abandoned, its waiters are woken and the key is taken out of the map: a waiter then scans for itself, and so does
/// every later run. Without it the waiters stayed on the condition variable for ever, and every later mount of the key
/// behind them.
struct ScanOwner<'a, V> {
    flights: &'a ScanFlights<V>,
    key: &'a str,
    slot: ScanSlot<V>,
}

impl<V> Drop for ScanOwner<'_, V> {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.slot;
        {
            let mut flight = lock.lock().unwrap_or_else(|e| e.into_inner());
            if !matches!(*flight, ScanFlight::Running) {
                return;
            }
            *flight = ScanFlight::Abandoned;
        }
        cvar.notify_all();
        // (only this flight's own entry: a later owner of the key has another slot)
        let mut slots = self.flights.slots.lock().unwrap_or_else(|e| e.into_inner());
        if slots.get(self.key).is_some_and(|current| std::sync::Arc::ptr_eq(current, &self.slot)) {
            slots.remove(self.key);
        }
    }
}

impl<V: Clone> ScanFlights<V> {
    #[doc(hidden)]
    pub fn new() -> Self {
        ScanFlights { slots: std::sync::Mutex::new(FxHashMap::default()) }
    }

    /// The value of `key`: made now by `make` when no thread made it yet (`keep` gives the copy kept for the batch, in
    /// the heap that outlives the run: crate::alloc), else the kept one, waited for while its owner scans.
    #[doc(hidden)]
    pub fn run(&self, key: &str, make: impl Fn() -> V, keep: impl Fn(&V) -> V) -> V {
        use std::sync::{Arc, Condvar, Mutex};
        loop {
            let (slot, owner) = {
                let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
                match slots.get(key) {
                    Some(existing) => (existing.clone(), false),
                    None => {
                        let created: ScanSlot<V> = crate::alloc::long_lived(|| Arc::new((Mutex::new(ScanFlight::Running), Condvar::new())));
                        crate::alloc::long_lived(|| slots.insert(key.to_string(), created.clone()));
                        (created, true)
                    }
                }
            };
            if owner {
                // (dropped at the end of this block, or by a panic in `make`: then the waiters wake and the key is free)
                let owner = ScanOwner { flights: self, key, slot };
                let made = make();
                let kept = keep(&made);
                let (lock, cvar) = &*owner.slot;
                *lock.lock().unwrap_or_else(|e| e.into_inner()) = ScanFlight::Done(kept);
                cvar.notify_all();
                return made;
            }
            let (lock, cvar) = &*slot;
            let mut flight = lock.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                match &*flight {
                    ScanFlight::Done(value) => return value.clone(),
                    // (its owner unwound: this thread asks again, and scans itself when no other took the key)
                    ScanFlight::Abandoned => break,
                    ScanFlight::Running => flight = cvar.wait(flight).unwrap_or_else(|e| e.into_inner()),
                }
            }
        }
    }
}

/// Single-flight directory scan cache used while `r-engine run --batch` keeps the filesystem frozen:
/// parallel workers share one scan per root (including symlink/junction stages on Windows and Linux).
fn batch_listed(path: String) -> std::sync::Arc<ScanNode> {
    // Never block a rayon worker thread waiting on a scan that itself uses rayon.
    if rayon::current_thread_index().is_some() {
        return std::sync::Arc::new(scan(path));
    }
    static BATCH_LISTINGS: std::sync::OnceLock<ScanFlights<std::sync::Arc<ScanNode>>> = std::sync::OnceLock::new();
    let flights = BATCH_LISTINGS.get_or_init(|| crate::alloc::long_lived(ScanFlights::new));
    flights.run(
        &path,
        || {
            let node = scan(path.clone());
            crate::alloc::long_lived(|| std::sync::Arc::new(node.clone()))
        },
        Clone::clone,
    )
}

/// A project's files as a mount found them, kept for the mounts after it ([`crate::mount::DomTemplate`]): each mounted
/// tree's listing, each layout root's service directories, the project's JSON files (parsed), its data roots, whether a
/// mounted path names a directory, and the small files a mount reads whole (meta files, text, TOML, YAML and CSV
/// files). Each is taken from the file system the first time a mount asks for it and answered from here from then on:
/// what no mount reaches is never listed or read, and what one reached is not looked at again.
///
/// It is what `r-engine run --batch` keeps for its process while the file system is frozen, owned by a value instead: any
/// thread's mounts share it, and it goes when its last holder does.
#[derive(Default)]
pub struct TemplateFiles {
    listings: std::sync::Mutex<FxHashMap<String, std::sync::Arc<ScanNode>>>,
    /// By the root and the reflection that told which of its directories are services ([`Reflection::unique`]: not its
    /// address, which a later reflection of other classes may have)
    layout_roots: std::sync::Mutex<FxHashMap<(String, u64), Vec<(String, std::sync::Arc<ScanNode>)>>>,
    #[doc(hidden)]
    pub json: std::sync::Mutex<FxHashMap<String, Option<std::sync::Arc<serde_json::Value>>>>,
    data_roots: std::sync::Mutex<FxHashMap<String, CachedDataRoot>>,
    directories: std::sync::Mutex<FxHashMap<String, Result<bool, (std::io::ErrorKind, String)>>>,
    files: std::sync::Mutex<FxHashMap<String, Result<std::sync::Arc<[u8]>, (std::io::ErrorKind, String)>>>,
    taken: std::sync::atomic::AtomicUsize,
    served: std::sync::atomic::AtomicUsize,
}

thread_local! {
    /// The template whose files this thread's mount reads now ([`TemplateFiles::using`])
    static TEMPLATE_FILES: std::cell::RefCell<Option<std::sync::Arc<TemplateFiles>>> = const { std::cell::RefCell::new(None) };
}

/// The template whose files this thread's mount reads ([`TemplateFiles::using`]). None while the thread notes what its
/// engine reads (crate::files: a noted run reads the files themselves, and its notes tell every one).
#[doc(hidden)]
pub fn template_files() -> Option<std::sync::Arc<TemplateFiles>> {
    TEMPLATE_FILES.with(|files| files.borrow().clone()).filter(|_| !crate::files::is_noting())
}

/// A file a mount reads whole (a meta file, a text, TOML, YAML or CSV file): a template's copy, for a mount of one
#[doc(hidden)]
pub fn read_mounted(path: &str) -> std::io::Result<Vec<u8>> {
    if let Some(raw) = crate::boot_pack::lookup_raw(path) {
        return Ok(raw.as_slice().to_vec());
    }
    match template_files() {
        Some(files) => files.file(path),
        None => std::fs::read(path),
    }
}

impl TemplateFiles {
    /// A file larger than this is read each time, not kept
    const KEPT_FILE: usize = 1 << 20;

    /// Runs `f`, a mount or a part of one, with this thread's mount code reading the project's files through `self`
    pub fn using<T>(self: &std::sync::Arc<Self>, f: impl FnOnce() -> T) -> T {
        struct Restore(Option<std::sync::Arc<TemplateFiles>>);
        impl Drop for Restore {
            fn drop(&mut self) {
                let previous = self.0.take();
                TEMPLATE_FILES.with(|files| *files.borrow_mut() = previous);
            }
        }
        let _restore = Restore(TEMPLATE_FILES.with(|files| files.borrow_mut().replace(self.clone())));
        f()
    }

    /// How many answers were taken from the file system (a tree listed, a file read)
    pub fn taken(&self) -> usize {
        self.taken.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// How many answers were given from what was kept
    pub fn served(&self) -> usize {
        self.served.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The kept answer for `key`, or `take`'s, kept (in the long-lived heap: it outlives the run that took it)
    fn answer<K: std::hash::Hash + Eq, V: Clone>(&self, map: &std::sync::Mutex<FxHashMap<K, V>>, key: K, take: impl FnOnce(&K) -> V) -> V {
        if let Some(found) = map.lock().unwrap_or_else(|poison| poison.into_inner()).get(&key) {
            self.served.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return found.clone();
        }
        let taken = take(&key);
        self.taken.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // (two threads that asked at once: the first answer kept is both's)
        crate::alloc::long_lived(|| map.lock().unwrap_or_else(|poison| poison.into_inner()).entry(key).or_insert(taken).clone())
    }

    fn listing(&self, path: String) -> std::sync::Arc<ScanNode> {
        self.answer(&self.listings, path, |path| {
            let node = listed_now(path.clone());
            crate::alloc::long_lived(|| std::sync::Arc::new((*node).clone()))
        })
    }

    fn layout_root(&self, root: &str, reflection: &Reflection) -> Vec<(String, std::sync::Arc<ScanNode>)> {
        self.answer(&self.layout_roots, (root.to_string(), reflection.unique()), |_| {
            let listed = scan_layout_root_uncached(root, reflection);
            crate::alloc::long_lived(|| listed.iter().map(|(name, node)| (name.clone(), std::sync::Arc::new((**node).clone()))).collect())
        })
    }

    fn json(&self, path: &str) -> Option<std::sync::Arc<serde_json::Value>> {
        self.answer(&self.json, path.to_string(), |path| {
            let read = read_json_now(path);
            crate::alloc::long_lived(|| read.map(|value| std::sync::Arc::new((*value).clone())))
        })
    }

    fn data_root(&self, project_root: &str) -> CachedDataRoot {
        self.answer(&self.data_roots, project_root.to_string(), |root| {
            let roots = project_data_roots(root);
            crate::alloc::long_lived(|| roots.clone())
        })
    }

    #[doc(hidden)]
    pub fn is_dir(&self, path: &str) -> std::io::Result<bool> {
        self.answer(&self.directories, path.to_string(), |path| {
            let kind = std::fs::metadata(path).map(|metadata| metadata.is_dir()).map_err(|error| (error.kind(), error.to_string()));
            crate::alloc::long_lived(|| kind.clone())
        })
        .map_err(|(kind, message)| std::io::Error::new(kind, message))
    }

    fn file(&self, path: &str) -> std::io::Result<Vec<u8>> {
        let kept = self.files.lock().unwrap_or_else(|poison| poison.into_inner()).get(path).cloned();
        let kept = match kept {
            Some(kept) => {
                self.served.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                kept
            }
            None => {
                let read = std::fs::read(path);
                self.taken.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                match read {
                    Ok(bytes) if bytes.len() > Self::KEPT_FILE => return Ok(bytes),
                    read => {
                        let kept = crate::alloc::long_lived(|| read.map(|bytes| std::sync::Arc::<[u8]>::from(bytes)).map_err(|error| (error.kind(), error.to_string())));
                        crate::alloc::long_lived(|| self.files.lock().unwrap_or_else(|poison| poison.into_inner()).entry(path.to_string()).or_insert(kept).clone())
                    }
                }
            }
        };
        kept.map(|bytes| bytes.to_vec()).map_err(|(kind, message)| std::io::Error::new(kind, message))
    }
}

/// [`scan`] of a mounted tree: a template's, for a mount of one ([`TemplateFiles`]); else kept between VMs in a process
/// that keeps compiled modules ([`kept_listing`]).
#[doc(hidden)]
pub fn listed(path: String) -> std::sync::Arc<ScanNode> {
    if let Some(files) = template_files() {
        return files.listing(path);
    }
    listed_now(path)
}

/// [`listed`], of the file system as it is now
#[doc(hidden)]
pub fn listed_now(path: String) -> std::sync::Arc<ScanNode> {
    if let Some(packed) = crate::boot_pack::lookup_dir(&path) {
        return packed;
    }
    if crate::lua::modules::is_batch_frozen() {
        return batch_listed(path);
    }
    #[cfg(windows)]
    if crate::lua::modules::keeping_between_runs() {
        return kept_listing::listed(path);
    }
    std::sync::Arc::new(scan(path))
}

/// Listings kept while Windows reports no change below them and their path names the same directory. A kept listing is
/// answered only when nothing below changed before it was asked for: a change whose writer's call has returned is always
/// seen ([`Watch`]).
#[cfg(windows)]
#[doc(hidden)]
pub mod kept_listing {
    use super::{FxHashMap, ScanNode, scan};
    use std::ffi::c_void;
    use std::fs::File;
    use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle};
    use std::sync::{Arc, Mutex, OnceLock};

    #[repr(C)]
    #[derive(Default)]
    struct FileInformation {
        attributes: u32,
        created: [u32; 2],
        accessed: [u32; 2],
        written: [u32; 2],
        volume: u32,
        size: [u32; 2],
        links: u32,
        index_high: u32,
        index_low: u32,
    }

    /// Windows' OVERLAPPED
    #[repr(C)]
    #[derive(Default)]
    struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: [u32; 2],
        event: usize,
    }

    unsafe extern "system" {
        fn CreateIoCompletionPort(file: *mut c_void, port: *mut c_void, key: usize, threads: u32) -> *mut c_void;
        fn ReadDirectoryChangesW(directory: *mut c_void, buffer: *mut c_void, length: u32, subtree: i32, filter: u32, returned: *mut u32, request: *mut Overlapped, routine: *mut c_void) -> i32;
        fn GetQueuedCompletionStatus(port: *mut c_void, bytes: *mut u32, key: *mut usize, request: *mut *mut Overlapped, milliseconds: u32) -> i32;
        fn GetLastError() -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn GetDriveTypeW(root: *const u16) -> u32;
        fn GetFileInformationByHandle(file: *mut c_void, information: *mut FileInformation) -> i32;
    }

    const WAIT_TIMEOUT: u32 = 0x102;
    const DRIVE_FIXED: u32 = 3;
    const FILE_LIST_DIRECTORY: u32 = 0x1;
    /// Opens a directory
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
    /// File and directory names, attributes, sizes and last-write times anywhere below
    const CHANGES: u32 = 0x1 | 0x2 | 0x4 | 0x8 | 0x10;
    /// A port gives out no packet while as many threads as its limit looked at it and run on, so it has none: with a
    /// limit a change is not seen by one thread for as long as the others work (with 0, the processors, measured with a
    /// few threads more than them)
    const NO_THREAD_LIMIT: u32 = i32::MAX as u32;

    /// A watch on a directory's tree: whether anything below changed since it was opened.
    ///
    /// The file system reports a change within the call that makes it (a write as its file is closed), and a completion
    /// port takes the report there, so the next look finds it, on whatever thread. A `FindFirstChangeNotificationW` handle
    /// does not give that: the system signals it on the thread that opened it, when that thread next runs. A look from
    /// another thread then found nothing for a while after the change (measured: up to 20 ms on a PC with processors to
    /// spare, 622 ms on a loaded one, 2.5 s with that thread kept from running), and a mount missed a file added before it.
    struct Watch {
        /// None once Drop closed it
        directory: Option<File>,
        port: *mut c_void,
        /// The request for changes (a box's), the system's until its packet was taken from the port; null from then on
        request: *mut Overlapped,
        changed: bool,
    }

    // SAFETY: the handles and the request belong to the process, not to a thread, and are used only through `&mut Watch`
    unsafe impl Send for Watch {}

    impl Watch {
        /// Of `path`'s tree, on a local fixed drive only (a share may not report changes, and reports them late).
        pub fn open(path: &str) -> Option<Watch> {
            let absolute = std::path::absolute(path).ok()?;
            let absolute = absolute.to_str()?;
            let drive = absolute.as_bytes();
            if absolute.len() > 240 || drive.len() < 3 || drive[1] != b':' || !matches!(drive[2], b'\\' | b'/') {
                return None;
            }
            let root: Vec<u16> = std::ffi::OsStr::new(&format!("{}:\\", drive[0] as char)).encode_wide().chain([0]).collect();
            if unsafe { GetDriveTypeW(root.as_ptr()) } != DRIVE_FIXED {
                return None;
            }
            let directory = std::fs::OpenOptions::new().access_mode(FILE_LIST_DIRECTORY).share_mode(7).custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED).open(absolute).ok()?;
            let handle = directory.as_raw_handle().cast();
            let port = unsafe { CreateIoCompletionPort(handle, std::ptr::null_mut(), 0, NO_THREAD_LIMIT) };
            if port.is_null() {
                return None;
            }
            let mut watch = Watch { directory: Some(directory), port, request: std::ptr::null_mut(), changed: false };
            let request = Box::into_raw(crate::alloc::long_lived(Box::<Overlapped>::default));
            // SAFETY: the request is let go of only once its packet was taken ([`Watch::ended`]). It has no buffer: only
            // whether something changed is asked, not what
            if unsafe { ReadDirectoryChangesW(handle, std::ptr::null_mut(), 0, 1, CHANGES, std::ptr::null_mut(), request, std::ptr::null_mut()) } == 0 {
                // SAFETY: refused, so it is not the system's, and no packet comes
                drop(unsafe { Box::from_raw(request) });
                return None;
            }
            watch.request = request;
            Some(watch)
        }

        /// Whether the request ended: its packet is on the port, or comes within `milliseconds`.
        fn ended(&mut self, milliseconds: u32) -> bool {
            if self.request.is_null() {
                return true;
            }
            let (mut bytes, mut key, mut taken) = (0, 0, std::ptr::null_mut());
            let status = unsafe { GetQueuedCompletionStatus(self.port, &mut bytes, &mut key, &mut taken, milliseconds) };
            if taken.is_null() {
                // (nothing has come; a port that cannot be read tells nothing: its listing is not answered again)
                self.changed |= status == 0 && unsafe { GetLastError() } != WAIT_TIMEOUT;
                return false;
            }
            self.changed = true;
            // SAFETY: its packet was taken: the system is done with it
            drop(unsafe { Box::from_raw(std::mem::replace(&mut self.request, std::ptr::null_mut())) });
            true
        }

        /// Whether anything below the directory changed since the watch was opened (from then on).
        fn changed(&mut self) -> bool {
            self.ended(0);
            self.changed
        }
    }

    impl Drop for Watch {
        fn drop(&mut self) {
            // (closing the directory ends the request: its packet is on the port then. Should it not end, its memory stays
            // the system's)
            self.directory = None;
            self.ended(1000);
            unsafe { CloseHandle(self.port) };
        }
    }

    struct Kept {
        watch: Watch,
        id: (u32, u64),
        node: Arc<ScanNode>,
    }

    static KEPT: OnceLock<Mutex<FxHashMap<String, Kept>>> = OnceLock::new();

    /// The volume and file index of an open directory.
    fn id(directory: &File) -> Option<(u32, u64)> {
        let mut information = FileInformation::default();
        if unsafe { GetFileInformationByHandle(directory.as_raw_handle().cast(), &mut information) } == 0 || information.attributes & 0x10 == 0 {
            return None;
        }
        Some((information.volume, (u64::from(information.index_high) << 32) | u64::from(information.index_low)))
    }

    /// The volume and file index of the directory `path` names now.
    fn directory_id(path: &str) -> Option<(u32, u64)> {
        // (no access asked, every share allowed)
        id(&std::fs::OpenOptions::new().access_mode(0).share_mode(7).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path).ok()?)
    }

    pub fn listed(path: String) -> Arc<ScanNode> {
        let Some(id) = directory_id(&path) else { return Arc::new(scan(path)) };
        let kept = KEPT.get_or_init(|| crate::alloc::long_lived(Default::default));
        if let Ok(mut map) = kept.lock() {
            if let Some(entry) = map.get_mut(&path).filter(|entry| entry.id == id) {
                if !entry.watch.changed() {
                    return entry.node.clone();
                }
            }
        }
        // The watch starts before the listing, so a change made while it lists shows next time
        let Some(watch) = Watch::open(&path) else { return Arc::new(scan(path)) };
        let node = scan(path.clone());
        if node.linked {
            return Arc::new(node);
        }
        let shared = crate::alloc::long_lived(|| Arc::new(node.clone()));
        let replaced = match kept.lock() {
            Ok(mut map) => crate::alloc::long_lived(|| map.insert(path, Kept { watch, id, node: shared.clone() })),
            Err(_) => None,
        };
        // (its watch is closed with the map let go of)
        drop(replaced);
        shared
    }

    unsafe extern "system" {
        pub fn GetCurrentThread() -> *mut c_void;
        pub fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32;
    }
}

/// A script file's instance name and kind ([`SCRIPT_SUFFIXES`]). Rojo strips a `.server` / `.client` / `.plugin` suffix whole, so
/// `.server.luau` is a Script named "", and names a module by its file stem, so `.luau` is a ModuleScript named ".luau" (`rojo
/// build` 7.6.1 and 7.7.0-rc.1).
#[doc(hidden)]
pub fn script_info(file_name: &str) -> Option<(&str, ScriptKind)> {
    for &(suffix, kind) in SCRIPT_SUFFIXES {
        if file_name.ends_with(suffix) {
            let stem = &file_name[..file_name.len() - suffix.len()];
            return Some((if stem.is_empty() && kind == ScriptKind::Module { file_name } else { stem }, kind));
        }
    }
    None
}

/// Byte-borrowed wrapper around [`Str`] for zero-allocation `&[u8]` lookups in [`ChildIndex`].
#[derive(Clone)]
#[doc(hidden)]
pub struct ChildKey(#[doc(hidden)] pub Str);

impl std::borrow::Borrow<[u8]> for ChildKey {
    #[inline]
    fn borrow(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

impl PartialEq for ChildKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.0.as_bytes() == other.0.as_bytes()
    }
}

impl Eq for ChildKey {}

impl std::hash::Hash for ChildKey {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.as_bytes().hash(state);
    }
}

#[inline]
#[doc(hidden)]
pub fn resolve_mount_class<D>(reflection: &Database<D>, class_name: &str) -> Option<ClassId> {
    match class_name {
        "Folder" => reflection.k(KClass::Folder),
        "ModuleScript" => reflection.k(KClass::ModuleScript),
        "Script" => reflection.k(KClass::Script),
        "LocalScript" => reflection.k(KClass::LocalScript),
        _ => reflection.class_id(class_name),
    }
}

#[doc(hidden)]
pub fn default_project_path(node: &ScanNode) -> String {
    format!("{}/{}", node.path, node.entries[node.default_project.expect("nested project") as usize])
}

/// A validated nested Rojo project file (`default.project.json`): its parsed JSON, `emitLegacyScripts`,
/// and compiled `globIgnorePaths`.
#[doc(hidden)]
pub struct ValidatedProject {
    #[doc(hidden)]
    pub json: std::sync::Arc<serde_json::Value>,
    #[doc(hidden)]
    pub emit: bool,
    #[doc(hidden)]
    pub globs: Vec<std::sync::Arc<ignore_paths::Glob>>,
}

/// How many projects a project can sit inside, the depth where r-interface's cli/rojo.mjs stops
const MAX_PROJECT_NESTING: u32 = 32;
/// How many projects one mount follows, far more than a game's packages: a tree's child nodes can each `$path` to the same
/// project, which doubles the mounts at every level within [`MAX_PROJECT_NESTING`]
const MAX_PROJECTS_PER_MOUNT: u32 = 10_000;

/// Why the mount follows no further project, past a limit above
#[doc(hidden)]
pub fn projects_stopped(mount: &MountCounts) -> Option<String> {
    if mount.project_depth > MAX_PROJECT_NESTING {
        Some(format!("project nesting too deep (past {MAX_PROJECT_NESTING} levels)"))
    } else if mount.projects >= MAX_PROJECTS_PER_MOUNT {
        Some(format!("more than {MAX_PROJECTS_PER_MOUNT} projects in one mount"))
    } else {
        None
    }
}

/// Whether a `$path` (split into `segments`) could name something outside its project file's folder: absolute (a leading
/// slash, which a UNC path has, or a drive) or with a `..` segment. Project files can come from third-party packages.
#[doc(hidden)]
pub fn leaves_project_folder(path: &str, segments: &[&str]) -> bool {
    path.starts_with(['/', '\\']) || matches!(path.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic()) || segments.contains(&"..")
}

/// What a `$path` names in its project's folder ([`listed_target`])
#[doc(hidden)]
pub enum Listed<'a> {
    /// The folder itself
    Base,
    Directory(&'a ScanNode),
    /// A file, by its whole path, in the folder listed
    File(&'a ScanNode, String),
}

/// What to say about a node `name` of `project_file` whose `$className` and `$path` Rojo refuses together ([`take_node_class`])
#[doc(hidden)]
pub fn class_refused(project_file: &str, name: &str, class_name: &str, path: &str, made: &str) -> String {
    format!("{project_file}: {name} has \"$className\": \"{class_name}\" and a $path to {path}, which is a {made}: Rojo takes both only when the $path is a Folder (Rojo refuses the build); mounted as the {made}")
}

/// The meta file Rojo reads for the instance a file entry makes: `<name>.meta.json` in the file's `directory` (`name`: the
/// instance name the file's rule gives, before a project node renames it; `.server.luau` is "" and reads `.meta.json`), opened
/// by path as Rojo opens it, so the file system's case rule decides (`up.meta.json` for `Up.luau` on NTFS). `folder`: the
/// directory's listing, when the caller has it. None when there is none.
#[doc(hidden)]
pub fn adjacent_meta_files(folder: Option<&ScanNode>, directory: &str, name: &str) -> impl Iterator<Item = String> {
    ["json", "jsonc"].into_iter().filter_map(move |ext| {
        if folder.is_some_and(|folder| !folder.meta_files) {
            return None;
        }
        let wanted = format!("{name}.meta.{ext}");
        match folder {
            Some(folder) => folder.entries.iter().find(|entry| opens_as(entry, &wanted) && !folder.dirs.contains_key(*entry)).map(|entry| format!("{directory}/{entry}")),
            None => {
                let path = format!("{directory}/{wanted}");
                Path::new(&path).is_file().then_some(path)
            }
        }
    })
}

/// What Rojo makes of something mapped to a service (snapshot_project_node, `rojo build` 7.6.1)
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub enum OnService {
    /// A Folder, which takes the service's class: its contents are the service's
    Folder,
    /// An instance of the service's own class, which no `$className` can stand beside
    Named,
    /// An instance of another class, named as the service: the service gets nothing of it
    Other,
}

/// The name Rojo gives the instance of a file a rule without a suffix of its own takes (`.txt`, `.rbxm`, `.rbxmx`): the file's
/// stem, its name up to the last dot (`a.b.txt` is "a.b"); a name with no dot but a leading one is all stem (`.txt` is ".txt").
#[doc(hidden)]
pub fn file_stem(file_name: &str) -> &str {
    match file_name.rfind('.') {
        Some(0) | None => file_name,
        Some(dot) => &file_name[..dot],
    }
}

/// Use the same suffix rules and stem lengths for both JSON spellings (Rojo 7.7).
#[doc(hidden)]
pub fn json_rule_name(name: &str) -> &str {
    if name.ends_with(".jsonc") { &name[..name.len() - 1] } else { name }
}

/// The `id` of each `.model.json` read whose top instance gives one, by path, as the file read last ([`decode_model_file`])
#[doc(hidden)]
pub fn model_json_ids() -> &'static std::sync::Mutex<FxHashMap<String, String>> {
    static IDS: std::sync::OnceLock<std::sync::Mutex<FxHashMap<String, String>>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| crate::alloc::long_lived(Default::default))
}

/// The `id` the `.model.json` at `path` gives its top instance
#[doc(hidden)]
pub fn model_json_id(path: &str) -> Option<String> {
    model_json_ids().lock().ok()?.get(path).cloned()
}

/// One explicit mount (`--mount Service/Name=<path>` / `--instance Service/Name=<ClassName>`,
/// cli/rojo.mjs translates Rojo project files into these): `segments` is the instance path below
/// the DataModel, starting with a service.
#[derive(Clone, Debug, PartialEq)]
pub struct Mount {
    pub segments: Vec<String>,
    pub target: MountTarget,
    /// What a Rojo project file's `globIgnorePaths` leave out of a directory ([`crate::rojo::Tree`])
    #[doc(hidden)]
    pub ignored: Vec<IgnoreRule>,
    /// The `emitLegacyScripts` of the Rojo project file that maps the path ([`crate::rojo::Tree`]; true for `--mount`): false makes
    /// `.server` / `.client` files Scripts with RunContext Server / Client ([`ScriptKind::class`])
    #[doc(hidden)]
    pub emit_legacy_scripts: bool,
    /// What the Rojo project tree node the mount stands for brings to it ([`crate::rojo::Tree`]; nothing for `--mount`)
    #[doc(hidden)]
    pub node: RojoNode,
}

/// What a Rojo project tree's node brings to its mount ([`Mount::node`])
#[derive(Clone, Debug, Default, PartialEq)]
#[doc(hidden)]
pub struct RojoNode {
    /// The `$properties` and `$attributes` of the nodes the mounted instance stands for, given to it in order once it is mounted
    /// ([`apply_node_values`]): a `$path`ed project file's root's, then the node's own
    #[doc(hidden)]
    pub values: Vec<std::sync::Arc<json_model::NodeValues>>,
    /// The node's `$className` beside its `$path`, which what the `$path` makes takes when it is a Folder ([`take_node_class`])
    #[doc(hidden)]
    pub class: Option<NodeClass>,
    /// The mount is a tree's: each middle segment is the last instance of its name, as a node's instance comes after what its
    /// parent's `$path` made (`rojo build` 7.6.1)
    #[doc(hidden)]
    pub in_tree: bool,
    /// The node's parent has a `$path`: an instance of the node's name that `$path` made is another than the node's own, which is
    /// made beside it ([`ProjectState::rojo_made`])
    #[doc(hidden)]
    pub beside_path: bool,
    /// The node has child nodes: the names its `$path` makes below its instance are kept for them
    #[doc(hidden)]
    pub has_child_nodes: bool,
    /// The node's `$id`, which Rojo's Ref attributes name ([`resolve_rojo_refs`])
    #[doc(hidden)]
    pub id: Option<String>,
}

/// A Rojo project node's `$className` beside its `$path`, and the project file that gives it ([`Mount::class`])
#[derive(Clone, Debug, PartialEq)]
#[doc(hidden)]
pub struct NodeClass {
    #[doc(hidden)]
    pub class_name: String,
    #[doc(hidden)]
    pub file: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MountTarget {
    /// A directory (its contents become the instance's children, as a Rojo $path) or a file
    Path(String),
    /// An instance of this class (Rojo $className nodes without a $path)
    Class(String),
}

impl Mount {
    #[doc(hidden)]
    pub fn starts_with_service<D>(&self, reflection: &Database<D>) -> bool {
        reflection.class_by_name(&self.segments[0]).is_some_and(|class| class.service)
    }

    /// `Service/Name/...=<value>`; `class` for --instance.
    pub fn parse(text: &str, class: bool) -> Result<Mount, String> {
        let flag = if class { "--instance" } else { "--mount" };
        let (path, value) = text.split_once('=').ok_or_else(|| format!("{flag} needs Service/Name=<{}>", if class { "ClassName" } else { "path" }))?;
        let segments: Vec<String> = path.split(['/', '\\']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
        if segments.is_empty() || value.trim().is_empty() {
            return Err(format!("{flag} {text}: an instance path and a value are needed"));
        }
        let target = if class { MountTarget::Class(value.trim().to_string()) } else { MountTarget::Path(value.to_string()) };
        Ok(Mount { segments, target, ignored: Vec::new(), emit_legacy_scripts: true, node: RojoNode::default() })
    }
}

/// The class of a place's own instance that a project's tree names without one, by the class it is in: Rojo's rule (`rojo build` 7.6.1:
/// a node with neither `$className` nor `$path` is one of these, or a service, or refused)
#[doc(hidden)]
pub fn place_class(parent_class: &str, name: &str) -> Option<&'static str> {
    match (parent_class, name) {
        ("StarterPlayer", "StarterPlayerScripts") => Some("StarterPlayerScripts"),
        ("StarterPlayer", "StarterCharacterScripts") => Some("StarterCharacterScripts"),
        ("Workspace", "Terrain") => Some("Terrain"),
        _ => None,
    }
}

/// Why a file gives a service nothing ([`mount_service_model`])
#[doc(hidden)]
pub enum NotService {
    /// Rojo makes another instance of it, named as the service
    Other(String),
    /// Rojo refuses it
    Refused(String),
}

/// Single-flight layout root cache used while `r-engine run --batch` keeps the filesystem frozen.
fn batch_layout_root(root: &str, reflection: &Reflection) -> Vec<(String, std::sync::Arc<ScanNode>)> {
    static BATCH_ROOTS: std::sync::OnceLock<ScanFlights<Vec<(String, std::sync::Arc<ScanNode>)>>> = std::sync::OnceLock::new();
    let flights = BATCH_ROOTS.get_or_init(|| crate::alloc::long_lived(ScanFlights::new));
    // (by the root and the reflection that tells which of its directories are services: [`Reflection::unique`])
    let key = format!("{}\u{0}{root}", reflection.unique());
    flights.run(&key, || scan_layout_root_uncached(root, reflection), |scanned| crate::alloc::long_lived(|| scanned.clone()))
}

/// Layout root `root`'s service directories, listed: what [`mount_layout_root`] mounts, in its order.
#[doc(hidden)]
pub fn scan_layout_root<D>(root: &str, reflection: &Database<D>) -> Vec<(String, std::sync::Arc<ScanNode>)> {
    let reflection = reflection.metadata();
    crate::files::note_listing(Path::new(root));
    if let Some(packed) = crate::boot_pack::lookup_layout_root(root, reflection) {
        return packed;
    }
    if let Some(files) = template_files() {
        return files.layout_root(root, reflection);
    }
    if crate::lua::modules::is_batch_frozen() && rayon::current_thread_index().is_none() {
        return batch_layout_root(root, reflection);
    }
    scan_layout_root_uncached(root, reflection)
}

fn scan_layout_root_uncached(root: &str, reflection: &Reflection) -> Vec<(String, std::sync::Arc<ScanNode>)> {
    let mut services_found = Vec::new();
    if let Ok(read) = std::fs::read_dir(root) {
        for entry in read.flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            if name.starts_with('.') || !reflection.class_by_name(&name).is_some_and(|c| c.service) {
                continue;
            }
            let kind = entry.file_type().ok();
            let plain = kind.is_some_and(|k| !k.is_symlink()) && !name.ends_with(['.', ' ']);
            let is_dir = match kind {
                Some(k) if plain => k.is_dir(),
                _ => std::fs::metadata(format!("{root}/{name}")).is_ok_and(|m| m.is_dir()),
            };
            if is_dir {
                services_found.push(name);
            }
        }
    }
    // (in Rojo's order, as a DataModel tree's services are: a service the mount makes is the DataModel's next child)
    services_found.sort_unstable();
    if services_found.len() > 1 && !crate::lua::modules::is_batch_frozen() {
        use rayon::prelude::*;
        services_found.into_par_iter().map(|name| {
            let node = listed(format!("{root}/{name}"));
            (name, node)
        }).collect()
    } else {
        services_found.into_iter().map(|name| {
            let node = listed(format!("{root}/{name}"));
            (name, node)
        }).collect()
    }
}

fn is_common_service_name(name: &str) -> bool {
    matches!(
        name,
        "Workspace"
            | "ReplicatedStorage"
            | "ReplicatedFirst"
            | "ServerScriptService"
            | "ServerStorage"
            | "StarterGui"
            | "StarterPack"
            | "StarterPlayer"
            | "Lighting"
            | "SoundService"
            | "Players"
            | "Teams"
            | "Chat"
            | "TextChatService"
            | "LocalizationService"
            | "MaterialService"
            | "TestService"
            | "VoiceChatService"
            | "CoreGui"
            | "GuiService"
            | "HttpService"
            | "RunService"
            | "CollectionService"
            | "TweenService"
            | "UserInputService"
            | "TextService"
            | "InsertService"
            | "JointsService"
            | "Debris"
            | "ContextActionService"
            | "MarketplaceService"
            | "ProximityPromptService"
            | "PathfindingService"
            | "PhysicsService"
            | "PolicyService"
            | "SocialService"
            | "BadgeService"
            | "GroupService"
            | "MemoryStoreService"
            | "MessagingService"
            | "DataStoreService"
            | "TeleportService"
            | "AssetService"
            | "ContentProvider"
            | "AvatarEditorService"
            | "AnalyticsService"
            | "LogService"
            | "ScriptContext"
    )
}

#[doc(hidden)]
pub enum EarlyEntry {
    Scanned(String, std::sync::Arc<ScanNode>),
    Deferred(String),
}

#[doc(hidden)]
pub fn scan_layout_root_early(root: &str) -> Vec<EarlyEntry> {
    crate::files::note_listing(Path::new(root));
    if let Some(packed) = crate::boot_pack::lookup_layout_root_dirs(root) {
        return packed
            .into_iter()
            .map(|(name, node)| {
                if is_common_service_name(&name) {
                    EarlyEntry::Scanned(name, node)
                } else {
                    EarlyEntry::Deferred(name)
                }
            })
            .collect();
    }
    let mut dirs: Vec<(String, bool)> = Vec::new();
    if let Ok(read) = std::fs::read_dir(root) {
        for entry in read.flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            if name.starts_with('.') {
                continue;
            }
            let kind = entry.file_type().ok();
            let plain = kind.is_some_and(|k| !k.is_symlink()) && !name.ends_with(['.', ' ']);
            let is_dir = match kind {
                Some(k) if plain => k.is_dir(),
                _ => std::fs::metadata(format!("{root}/{name}")).is_ok_and(|m| m.is_dir()),
            };
            if is_dir {
                let common = is_common_service_name(&name);
                dirs.push((name, common));
            }
        }
    }
    dirs.sort_unstable();
    let common_count = dirs.iter().filter(|(_, c)| *c).count();
    if common_count > 1 && !crate::lua::modules::is_batch_frozen() {
        use rayon::prelude::*;
        dirs.into_par_iter()
            .map(|(name, common)| {
                if common {
                    let node = listed(format!("{root}/{name}"));
                    EarlyEntry::Scanned(name, node)
                } else {
                    EarlyEntry::Deferred(name)
                }
            })
            .collect()
    } else {
        dirs.into_iter()
            .map(|(name, common)| {
                if common {
                    let node = listed(format!("{root}/{name}"));
                    EarlyEntry::Scanned(name, node)
                } else {
                    EarlyEntry::Deferred(name)
                }
            })
            .collect()
    }
}

// Each pending receiver can hold a whole directory tree, even after its worker finishes.
#[doc(hidden)]
pub const MAX_ROJO_LISTINGS: usize = 4;

/// What a [`Prescan`] job sent (None if it failed). A caller that is a thread of the pool the job went
/// to runs the jobs it queued there while it waits: a pool built on its caller's thread
/// (`use_current_thread`, r-interface's browser module, whose page has no other thread) runs a job that
/// thread spawned only when the thread yields to rayon, so blocking on the channel there waited forever.
#[doc(hidden)]
pub fn listing<T: Send + 'static>(receive: crate::sort::channel::Receiver<T>) -> Option<T> {
    loop {
        match receive.try_recv() {
            Ok(listed) => return Some(listed),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => return None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                if rayon::yield_local() != Some(rayon::Yield::Executed) {
                    return receive.recv().ok();
                }
            }
        }
    }
}

#[derive(Clone)]
#[doc(hidden)]
pub struct CachedDataRoot {
    #[doc(hidden)]
    pub entries: Vec<(String, Vec<String>)>,
    #[doc(hidden)]
    pub external_dir: Option<String>,
    #[doc(hidden)]
    pub noted_paths: Vec<String>,
}

#[doc(hidden)]
pub fn project_data_roots(project_root: &str) -> CachedDataRoot {
    if let Some(packed) = crate::boot_pack::lookup_data_roots(project_root) {
        return packed;
    }
    let manifest = read_json(&format!("{project_root}/{DATA_ROOTS_FILE}"));
    let Some(paths) = manifest.as_ref().and_then(|m| m.get(DATA_ROOTS_KEY)).and_then(|p| p.as_array()) else {
        return CachedDataRoot { entries: Vec::new(), external_dir: None, noted_paths: Vec::new() };
    };
    let external = format!("{project_root}/external");
    crate::files::note_listing(Path::new(&external));
    let mut entries = Vec::new();
    let mut noted_paths = Vec::new();
    if let Ok(read) = std::fs::read_dir(&external) {
        for entry in read.flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            let source = format!("{external}/{name}/src");
            let mut found = Vec::new();
            for path in paths {
                let text = match path {
                    serde_json::Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                let clean = text.strip_prefix(DATA_ROOTS_PREFIX).unwrap_or(&text).trim_end_matches('/').to_string();
                let full = format!("{source}/{clean}");
                crate::files::note(Path::new(&full));
                if !clean.is_empty() && Path::new(&full).is_dir() {
                    found.push(clean);
                }
                noted_paths.push(full);
            }
            if !found.is_empty() {
                entries.push((source, found));
            }
        }
    }
    CachedDataRoot { entries, external_dir: Some(external), noted_paths }
}

/// [`DATA_ROOTS_FILE`]'s [`DATA_ROOTS_KEY`] paths materialized from `<project>/external/<Name>/src`.
pub fn data_roots(roots: &[String]) -> Vec<(String, Vec<String>)> {
    use std::sync::{Mutex, OnceLock};
    static BATCH_DATA_ROOTS: OnceLock<Mutex<FxHashMap<String, CachedDataRoot>>> = OnceLock::new();
    let frozen = crate::lua::modules::is_batch_frozen();
    let template = template_files();
    let mut result = Vec::new();
    let mut seen = FxHashSet::default();
    for root in roots {
        let project_root = parent_path(&normalize(root));
        if project_root.is_empty() || !seen.insert(project_root.clone()) {
            continue;
        }
        if let Some(files) = &template {
            result.extend(files.data_root(&project_root).entries);
        } else if frozen {
            let cache = BATCH_DATA_ROOTS.get_or_init(|| crate::alloc::long_lived(Default::default));
            if let Some(cached) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&project_root).cloned() {
                crate::files::note(Path::new(&format!("{project_root}/{DATA_ROOTS_FILE}")));
                if let Some(ext) = &cached.external_dir {
                    crate::files::note_listing(Path::new(ext));
                }
                for p in &cached.noted_paths {
                    crate::files::note(Path::new(p));
                }
                result.extend(cached.entries);
                continue;
            }
            let computed = project_data_roots(&project_root);
            let stored = crate::alloc::long_lived(|| computed.clone());
            crate::alloc::long_lived(|| {
                cache.lock().unwrap_or_else(|e| e.into_inner()).insert(project_root, stored);
            });
            result.extend(computed.entries);
        } else {
            result.extend(project_data_roots(&project_root).entries);
        }
    }
    result
}

#[doc(hidden)]
pub fn stand_in_source(file: &str) -> Option<Rc<[u8]>> {
    match file {
        "ui-labs.luau" => Some(Rc::from(&include_bytes!("lua/packages/ui-labs.luau")[..])),
        _ => None,
    }
}

/// The model files below place-content directory `dir`, reached through the directories `up`, and its `init.meta.json` files
/// (`metas`); a link back to one of those directories is not followed, but noted in `loops` (the link, that directory).
#[doc(hidden)]
pub fn place_content_files(dir: &Path, up: Option<&Above>, files: &mut Vec<PathBuf>, metas: &mut Vec<PathBuf>, loops: &mut Vec<(String, String)>) {
    crate::files::note_listing(dir);
    let Ok(read) = std::fs::read_dir(dir) else { return };
    let path = dir.to_string_lossy();
    let here = Above::new(&path, up);
    for entry in read.flatten() {
        let child = entry.path();
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if child.is_dir() {
            let via_link = !entry.file_type().is_ok_and(|kind| !kind.is_symlink());
            match via_link.then(|| here.looped_by(&child)).flatten() {
                Some(above) => loops.push((child.to_string_lossy().into_owned(), above.to_string())),
                None => place_content_files(&child, Some(&here), files, metas, loops),
            }
        } else if name.ends_with(".rbxm") || name.ends_with(".rbxmx") || name.ends_with(".rbx") {
            files.push(child);
        } else if name == "init.meta.json" {
            metas.push(child);
        }
    }
}

// Models and snapshots (rbx-dom -> engine instances)

/// A model or place file's instances, and what reading it noted. A Roblox archive (.rbx) is read as the standalone
/// .rbxl / .rbxm it holds, with the values it keeps in objects of their own written back first: rbx_binary reads the
/// stored scene without them and without an error, so a script's Source would come back empty (the format and the
/// reader: r-object's docs/archives.md). The notes are the archive reader's: content kept as objects
/// with no documented layout, which reads as empty, and what it read past. An archive it refuses is an error.
pub fn decode_model(bytes: &[u8]) -> Result<(WeakDom, Vec<String>), String> {
    let scene = match r_object_archive::unwrap(bytes) {
        Ok(scene) => scene,
        // neither a Roblox file nor a ZIP: decoded as before, so the error is the parser's
        Err(r_object_archive::Error::NotArchive) => return decode_scene(bytes).map(|dom| (dom, Vec::new())),
        Err(error) => return Err(format!("Roblox archive: {error}")),
    };
    let notes = archive_notes(&scene.report);
    decode_scene(&scene.bytes).map(|dom| (dom, notes))
}

/// What an archive's reader reported, as load warnings (the wording r-object gives them).
#[doc(hidden)]
pub fn archive_notes(report: &r_object_archive::Report) -> Vec<String> {
    let mut notes: Vec<String> = report
        .embedded_content
        .iter()
        .map(|content| {
            let plural = if content.values == 1 { "" } else { "s" };
            format!("{}.{}: {} value{plural} kept in the archive as content objects ({} bytes) that have no documented layout; read as empty", content.class, content.property, content.values, content.bytes)
        })
        .collect();
    notes.extend(report.warnings.iter().map(|warning| format!("Roblox archive: {warning}")));
    notes
}

/// Refuses a binary model or place whose headers say it is cut short or damaged, or is of a version rbx_binary doesn't read
/// (r-object's wording). Every caller of rbx_binary on a file asks it first. Other bytes pass: their own reader answers for them.
#[doc(hidden)]
pub fn check_binary(bytes: &[u8]) -> Result<(), String> {
    use r_object_archive::BinaryCondition;
    if !bytes.starts_with(b"<roblox!") {
        return Ok(());
    }
    match r_object_archive::binary_condition(bytes) {
        BinaryCondition::Whole => Ok(()),
        BinaryCondition::CutShort => Err("binary model: the file is cut short".into()),
        BinaryCondition::Damaged => Err("binary model: the file is damaged".into()),
        BinaryCondition::UnsupportedVersion(version) => Err(format!("binary model: file version {version} is not supported")),
    }
}

/// A standalone binary or XML model or place.
#[doc(hidden)]
pub fn decode_scene(bytes: &[u8]) -> Result<WeakDom, String> {
    if bytes.starts_with(b"<roblox!") {
        check_binary(bytes)?;
        // Files from a newer Studio can store a property as a type our reflection database doesn't
        // expect (2026-09: Tags written as a SharedString); rbx_binary rejects the whole file. Retry
        // with that property left out of a copy of the database, so it's skipped (only non-rendering
        // metadata has done this so far).
        let mut first_error = None;
        let mut database: Option<rbx_reflection::ReflectionDatabase<'static>> = None;
        for _ in 0..8 {
            let result = match &database {
                Some(db) => rbx_binary::Deserializer::new().reflection_database(db).deserialize(bytes),
                None => rbx_binary::from_reader(bytes),
            };
            let error = match result {
                Ok(dom) => return Ok(dom),
                Err(error) => error.to_string(),
            };
            let Some((class, property)) = mismatched_property(&error) else { return Err(first_error.unwrap_or(error)) };
            let db = database.get_or_insert_with(|| rbx_reflection_database::get().expect("reflection database").clone());
            if !forget_property(db, &class, &property) {
                return Err(first_error.unwrap_or(error));
            }
            first_error.get_or_insert(error);
        }
        Err(first_error.unwrap_or_default())
    } else {
        // (properties rbx-dom's database does not know are read too, as rbx_binary reads them: a newer Studio's, which the
        // engine's reflection has)
        let options = rbx_xml::DecodeOptions::new().property_behavior(rbx_xml::DecodePropertyBehavior::ReadUnknown);
        rbx_xml::from_reader(bytes, options).map_err(|e| e.to_string())
    }
}

/// (class, property) of an rbx_binary "Type mismatch: Property Class.Name should be ..." error.
fn mismatched_property(error: &str) -> Option<(String, String)> {
    let rest = error.split("Type mismatch: Property ").nth(1)?;
    let (qualified, _) = rest.split_once(" should be ")?;
    let (class, property) = qualified.split_once('.')?;
    Some((class.to_string(), property.to_string()))
}

/// Removes `property` from the class that declares it (walking up from `class`); false if absent.
fn forget_property(db: &mut rbx_reflection::ReflectionDatabase<'static>, class: &str, property: &str) -> bool {
    let mut current = Some(class.to_string());
    while let Some(name) = current {
        let Some(descriptor) = db.classes.get_mut(name.as_str()) else { return false };
        if descriptor.properties.remove(property).is_some() {
            return true;
        }
        current = descriptor.superclass.as_ref().map(|s| s.to_string());
    }
    false
}

/// The enum the engine's reflection gives `class_name.property`, when it is an enum property.
pub(crate) fn engine_enum<D>(reflection: &Database<D>, class_name: &str, property: &str) -> Option<crate::reflection::EnumId> {
    let class = reflection.class_id(class_name)?;
    reflection.class_property(class, reflection.name_id(property)?)?.enum_type
}

/// The enum an rbx-dom Enum property holds (from rbx-dom's property descriptor, as Lune reads it).
fn dom_enum_name(class_name: &str, property: &str) -> Option<String> {
    let database = rbx_reflection_database::get().ok()?;
    let mut current = database.classes.get(class_name);
    while let Some(class) = current {
        if let Some(descriptor) = class.properties.get(property) {
            if let rbx_reflection::DataType::Enum(name) = &descriptor.data_type {
                return Some(name.to_string());
            }
            return None;
        }
        current = class.superclass.and_then(|s| database.classes.get(s));
    }
    None
}

/// An rbx-dom Enum property value as the engine's enum item: by the engine's own reflection when it
/// gives the property an enum (data/reflection.json, which may be a newer Studio than rbx-dom's database: an
/// InputBinding's Type and PrimaryModifier, KeyCode.MouseWheel), else by rbx-dom's descriptor, as
/// Lune reads it.
#[doc(hidden)]
pub fn dom_enum_item<D>(reflection: &Database<D>, class_name: &str, property: &str, item: u32) -> Option<EnumItemId> {
    if let Some(enum_id) = engine_enum(reflection, class_name, property) {
        return reflection.enums[enum_id as usize].by_value.get(&(item as i64)).copied();
    }
    let enum_name = dom_enum_name(class_name, property)?;
    let database = rbx_reflection_database::get().ok()?;
    let descriptor = database.enums.get(enum_name.as_str())?;
    let (item_name, _) = descriptor.items.iter().find(|(_, v)| **v == item)?;
    reflection.enum_item(&enum_name, item_name)
}

/// The saved Workspace's settings physics reads from the place: PhysicsSteppingMethod, whether NextGenerationPhysicsSolver is
/// saved as Enabled (the RolloutState token 2, which r-engine only warns about), TouchesUseCollisionGroups, which no game
/// script can read (identity 2 in Studio 0.749), and the air: FluidForces (no script access, so only the place sets it),
/// AirDensity and GlobalWind. Replication also reads StreamOutBehavior with physics off.
#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct WorkspaceStart {
    #[doc(hidden)]
    pub stepping: Option<EnumItemId>,
    #[doc(hidden)]
    pub stream_out: Option<EnumItemId>,
    #[doc(hidden)]
    pub other_solver: bool,
    #[doc(hidden)]
    pub touch_groups: Option<bool>,
    #[doc(hidden)]
    pub fluid: Option<EnumItemId>,
    #[doc(hidden)]
    pub density: Option<f32>,
    #[doc(hidden)]
    pub wind: Option<rbx_dom_weak::types::Vector3>,
}

#[doc(hidden)]
pub fn workspace_stepping<D>(reflection: &Database<D>, source: &rbx_dom_weak::Instance) -> WorkspaceStart {
    if source.class.as_str() != "Workspace" { return WorkspaceStart::default(); }
    let get = |property: &str| source.properties.get(&rbx_dom_weak::ustr(property));
    let item = |property: &str| match get(property) {
        Some(rbx_dom_weak::types::Variant::Enum(item)) => Some(item.to_u32()),
        _ => None,
    };
    let enum_item = |property: &str| item(property).and_then(|item| dom_enum_item(reflection, "Workspace", property, item));
    WorkspaceStart {
        stepping: enum_item("PhysicsSteppingMethod"),
        stream_out: enum_item("StreamOutBehavior"),
        other_solver: item("NextGenerationPhysicsSolver") == Some(2),
        touch_groups: match get("TouchesUseCollisionGroups") { Some(rbx_dom_weak::types::Variant::Bool(on)) => Some(*on), _ => None },
        fluid: enum_item("FluidForces"),
        density: match get("AirDensity") { Some(rbx_dom_weak::types::Variant::Float32(d)) => Some(*d), _ => None },
        wind: match get("GlobalWind") { Some(rbx_dom_weak::types::Variant::Vector3(v)) => Some(*v), _ => None },
    }
}

/// The place's "Allow HTTP Requests" setting, which a place snapshot's HttpService carries (`HttpEnabled`): only the place
/// sets it (no script can write it), so a place file's value is the run's, as Workspace's settings are ([`mount_stepping`]).
#[doc(hidden)]
pub fn place_http(source: &rbx_dom_weak::Instance) -> Option<bool> {
    if source.class.as_str() != "HttpService" { return None; }
    match source.properties.get(&rbx_dom_weak::ustr("HttpEnabled")) {
        Some(rbx_dom_weak::types::Variant::Bool(on)) => Some(*on),
        _ => None,
    }
}

/// The LightingStyle and PrioritizeLightingQuality a place file's `Technology` becomes ([`migrate_place_lighting`]); None for one
/// the place decides itself (its Lighting has the marker, no place file was mounted) or a project gives.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MigratedLighting {
    /// LightingStyle Soft (else Realistic)
    pub soft: Option<bool>,
    pub prioritize_quality: Option<bool>,
    /// The place's Technology is Compatibility: Studio's ColorGrading and Bloom go under Lighting too ([`add_compatibility_effects`])
    pub compatibility: bool,
}

impl MigratedLighting {
    /// What a client's copy of the server's Lighting is given beside the values it copies, whichever way the client joins
    /// (loopback/replicate.rs): never Compatibility's, whose effects, Brightness and attributes the copy has from the server's already
    /// (the conversion run on its own result gives 3.13339, where the server reads 1.98125)
    #[doc(hidden)]
    pub fn for_client(self) -> MigratedLighting {
        MigratedLighting { compatibility: false, ..self }
    }
}

/// The attribute the engine leaves on a Lighting whose Technology it has turned into a LightingStyle: the places Studio saves have it
#[doc(hidden)]
pub const MIGRATED_LIGHTING: &str = "RBX_LightingTechnologyUnifiedMigration";

/// What `Technology` becomes in a place file without the marker, whatever LightingStyle and PrioritizeLightingQuality it saves
#[doc(hidden)]
pub fn migrated_lighting(technology: Option<u32>) -> MigratedLighting {
    let (soft, prioritize_quality) = match technology {
        // (Future)
        Some(4) => (false, true),
        // (ShadowMap)
        Some(3) => (true, true),
        // (Legacy, Voxel, Compatibility, Unified, none saved: a place without a Lighting too)
        _ => (true, false),
    };
    // (a Lighting that saves no Technology is Compatibility's: Studio records RBX_OriginalTechnologyOnFileLoad 2 for it and adds the
    // same effects, 0.751.0.7511587)
    MigratedLighting { soft: Some(soft), prioritize_quality: Some(prioritize_quality), compatibility: matches!(technology, None | Some(2)) }
}

/// The sun's Brightness under Voxel that gives a Compatibility place's `brightness` (Roblox's published conversion:
/// https://devforum.roblox.com/t/compatibility-lighting-becomes-retro-tone-mapping-sunset-migration/3128560 and, for its float32
/// rounding, https://devforum.roblox.com/t/compatibility-lighting-brightness-is-not-migrated-correctly-when-opening-a-place-file-in-studio/4715913/2):
/// clamped to 0-5, from 0.5 up 3.135266 + (0.5605744 - 3.135266) / (1 + (b / 92.74922)^3.400255)^3365850, below it b x 1.44611366946,
/// in float32 throughout (`1 + ...` rounded before the outer power: in double 1 would give 1.84, not 1.98125). (r-object's
/// scene/environment.rs compatibility_brightness is the same.)
#[doc(hidden)]
pub fn compatibility_brightness(brightness: f32) -> f32 {
    let b = brightness.clamp(0.0, 5.0);
    if b >= 0.5 {
        let inner: f32 = 1.0 + (b / 92.749_22_f32).powf(3.400_255);
        3.135_266 + (0.560_574_4 - 3.135_266) / inner.powf(3_365_850.0)
    } else {
        b * 1.446_113_7
    }
}

/// Whether a place file's service gives the service already there its own saved values here. Lighting's are
/// [`mount_lighting`]'s, which also notes that the run's Lighting is a place's. Workspace keeps the run's: its streaming is the
/// client profile's (`--streaming`, which Engine.Start writes before snapshots load) and its stepping method is
/// [`mount_stepping`]'s, so a Studio place, which saves both, does not override them.
#[doc(hidden)]
pub fn takes_saved_values(class: &str) -> bool {
    !matches!(class, "Workspace" | "Lighting")
}

#[doc(hidden)]
pub const SNAPSHOT_PLAN_MAGIC: &[u8; 8] = b"REESNAP2";
#[doc(hidden)]
pub const SNAPSHOT_ROOT_KEY: &[u8] = b"snap";

#[doc(hidden)]
pub fn snapshot_plan_cache_enabled() -> bool {
    std::env::var("R_ENGINE_SNAPSHOT_PLAN_CACHE").ok().as_deref() != Some("0")
}

#[doc(hidden)]
pub fn snapshot_plan_norm(path: &Path) -> String {
    let mut norm = normalize(&path.to_string_lossy());
    #[cfg(windows)]
    norm.make_ascii_lowercase();
    norm
}

/// Whether `SnapshotPlan::instantiate` shares memory-mapped `ModelPlan` tables via `Props::Plan`
/// and `Attributes::Plan` instead of materializing owned property vectors per instance
/// (`R_ENGINE_SNAPSHOT_SHARE_PLAN=0` disables).
#[doc(hidden)]
pub fn snapshot_share_plan_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_SNAPSHOT_SHARE_PLAN, &ENABLED, |v| v.map(str::trim) != Some("0"))
}

#[inline]
#[doc(hidden)]
pub fn paths_equal_ignore_case_ascii(source: &str, wanted_lower_slash: &[u8]) -> bool {
    let bytes = source.as_bytes();
    if bytes.len() != wanted_lower_slash.len() {
        return false;
    }
    for (&a, &b) in bytes.iter().zip(wanted_lower_slash.iter()) {
        let a = if a == b'\\' { b'/' } else { a.to_ascii_lowercase() };
        if a != b {
            return false;
        }
    }
    true
}
