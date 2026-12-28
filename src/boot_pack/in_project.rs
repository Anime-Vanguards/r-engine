//! What the crate `project` has of `boot_pack`, which itself is in `kinds`

use super::*;
use crate::lua::modules::store::in_project::StoredBytes;
use crate::project::CachedDataRoot;
use crate::reflection::Reflection;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::RwLock;

#[doc(hidden)]
pub const MAGIC: &[u8; 8] = b"RINTBOOT";
#[doc(hidden)]
pub const TRAILER: &[u8; 8] = b"ENDBOOT1";
// 2: the magic took the product's new name; a pack cooked before it is refused (loose files load) and cooked again
// 3: JSONC entries carry validated anchors and contribute to directory meta flags.
// 4: every packed folder carries its listing's digest ([`listing`]), in place of the JSONC anchors
#[doc(hidden)]
pub const VERSION: u32 = 4;
#[doc(hidden)]
pub const HEADER_LEN: usize = 128;

/// Whether `R_INTERFACE_BOOT_PACK=0` disabled boot-pack loading.
pub fn disabled() -> bool {
    crate::env_track::var(crate::env_track::Key::R_INTERFACE_BOOT_PACK).as_deref() == Some("0")
}

/// Options for [`cook`].
#[derive(Clone, Debug)]
pub struct CookOptions {
    /// Root folder of the project (`<app>/game`).
    pub project_root: PathBuf,
    /// Layout roots to pack (e.g. `<project>/shared`, `<project>/source`).
    pub roots: Vec<String>,
    /// Optional repo directory whose warm `module-store` can supply already-compiled bytecode and BJSON.
    pub repo: Option<PathBuf>,
    /// Destination `.r-interface-boot` path (written atomically via a temporary sibling file and rename).
    pub out_path: PathBuf,
}

/// Summary returned by [`cook`].
#[derive(Clone, Debug)]
pub struct CookStats {
    pub dirs: usize,
    pub luau: usize,
    pub luau_from_store: usize,
    pub bjson: usize,
    pub bjson_from_store: usize,
    pub raw: usize,
    pub engine_chunks: usize,
    pub total_bytes: u64,
    pub elapsed_ms: f64,
}

/// Summary returned by [`activate`].
#[derive(Clone, Debug)]
pub struct OpenStats {
    pub dirs: usize,
    pub luau: usize,
    pub bjson: usize,
    pub raw: usize,
    pub engine_chunks: usize,
    pub file_bytes: u64,
    pub open_ms: f64,
    pub mapped: bool,
}

#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Anchor {
    #[doc(hidden)]
    pub rel_path: String,
    #[doc(hidden)]
    pub present: bool,
    #[doc(hidden)]
    pub stamp: Option<FileStamp>,
    #[doc(hidden)]
    pub sha256: [u8; 32],
}

#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct DirIdAnchor {
    #[doc(hidden)]
    pub rel_path: String,
    #[doc(hidden)]
    pub volume: u64,
    #[doc(hidden)]
    pub file: [u64; 2],
}

#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct PackedDir {
    #[doc(hidden)]
    pub rel_path: String,
    #[doc(hidden)]
    pub entries: Arc<[String]>,
    #[doc(hidden)]
    pub child_dirs: Vec<(String, u32)>,
    #[doc(hidden)]
    pub unlisted: bool,
    #[doc(hidden)]
    pub approx_instances: usize,
    #[doc(hidden)]
    pub meta_files: bool,
}

#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct PackedLuau {
    #[doc(hidden)]
    pub source_len: u64,
    #[doc(hidden)]
    pub source_sha256: [u8; 32],
    #[doc(hidden)]
    pub offset: u64,
    #[doc(hidden)]
    pub len: u32,
    #[doc(hidden)]
    pub check: u64,
}

#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct PackedBjson {
    #[doc(hidden)]
    pub offset: u64,
    #[doc(hidden)]
    pub len: u32,
    #[doc(hidden)]
    pub check: u64,
    #[doc(hidden)]
    pub runs_source: bool,
}

#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct PackedRaw {
    #[doc(hidden)]
    pub offset: u64,
    #[doc(hidden)]
    pub len: u32,
    #[doc(hidden)]
    pub check: u64,
}

#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct PackedEngineChunk {
    #[doc(hidden)]
    pub source_sha256: [u8; 32],
    #[doc(hidden)]
    pub source_len: u64,
    #[doc(hidden)]
    pub offset: u64,
    #[doc(hidden)]
    pub len: u32,
    #[doc(hidden)]
    pub check: u64,
}

#[doc(hidden)]
pub struct BootPack {
    #[doc(hidden)]
    pub project_root_norm: String,
    #[doc(hidden)]
    pub backing: Arc<PackBacking>,
    #[doc(hidden)]
    pub dirs: Vec<PackedDir>,
    #[doc(hidden)]
    pub dir_index: FxHashMap<String, u32>,
    #[doc(hidden)]
    pub layout_roots: FxHashMap<String, Vec<(String, u32)>>,
    #[doc(hidden)]
    pub data_roots_entries: Vec<(String, Vec<String>)>,
    #[doc(hidden)]
    pub data_roots_external: Option<String>,
    #[doc(hidden)]
    pub data_roots_noted: Vec<String>,
    #[doc(hidden)]
    pub luau: FxHashMap<String, PackedLuau>,
    #[doc(hidden)]
    pub bjson: FxHashMap<String, PackedBjson>,
    #[doc(hidden)]
    pub raw: FxHashMap<String, PackedRaw>,
    #[doc(hidden)]
    pub engine_chunks: Vec<PackedEngineChunk>,
}

#[doc(hidden)]
pub static ACTIVE: RwLock<Option<Arc<BootPack>>> = RwLock::new(None);

#[doc(hidden)]
pub fn active_pack() -> Option<Arc<BootPack>> {
    if files::is_noting() {
        return None;
    }
    ACTIVE.read().ok()?.clone()
}

/// Returns whether a boot pack is currently active in this process.
pub fn is_active() -> bool {
    active_pack().is_some()
}

/// RAII guard that keeps an activated [`BootPack`] registered until dropped.
pub struct ActiveGuard {
    #[doc(hidden)]
    pub pack: Arc<BootPack>,
}

impl Drop for ActiveGuard {
    fn drop(&mut self) {
        if let Ok(mut active) = ACTIVE.write() {
            let same = active.as_ref().is_some_and(|current| Arc::ptr_eq(current, &self.pack));
            if same {
                *active = None;
            }
        }
    }
}

#[doc(hidden)]
pub fn norm_path(path: &str) -> String {
    let mut s = path.replace('\\', "/");
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

#[doc(hidden)]
pub fn norm_path_buf(path: &Path) -> String {
    norm_path(&path.to_string_lossy())
}

/// `path` relative to `folder`, both with forward slashes ([`norm_path`]): "" for the folder itself, None for a path outside it, a
/// neighbour whose name only starts as the folder's does among them. (Windows compares without ASCII case.)
#[doc(hidden)]
pub fn below<'a>(folder: &str, path: &'a str) -> Option<&'a str> {
    let (head, rest) = path.as_bytes().split_at_checked(folder.len())?;
    let same = if cfg!(windows) { head.eq_ignore_ascii_case(folder.as_bytes()) } else { head == folder.as_bytes() };
    (same && matches!(rest.first(), None | Some(b'/'))).then(|| path[folder.len()..].trim_start_matches('/'))
}

/// A packed folder's listing as one number: each entry's name and kind, and each file's length and modification time. An edit inside a
/// file, and an entry added, removed or renamed, give another one. (A link counts as what it leads to.) None when the folder cannot be
/// listed.
#[doc(hidden)]
pub fn listing(folder: &Path) -> Option<u64> {
    use std::hash::{BuildHasher as _, BuildHasherDefault};
    let entry = |name: &str, stamp: Option<files::Stamp>| {
        let stamp = stamp.or_else(|| files::stamp(&folder.join(name)));
        // (a folder's own time moves with its listing, which has a number of its own)
        let state = stamp.map(|stamp| if stamp.directory { (true, 0, 0) } else { (false, stamp.len, stamp.modified) });
        BuildHasherDefault::<rustc_hash::FxHasher>::default().hash_one((name, state))
    };
    // (added up: the listing's order does not count)
    if let Some(listed) = files::list_directory(folder) {
        return Some(listed.iter().fold(0, |sum, found| u64::wrapping_add(sum, entry(&found.name, found.plain))));
    }
    std::fs::read_dir(folder).ok()?.try_fold(0, |sum, found| {
        let found = found.ok()?;
        Some(u64::wrapping_add(sum, entry(found.file_name().to_str()?, files::entry_stamp(&found))))
    })
}

/// The folders directly in a layout root that a mount looks at, sorted: each is a service's, or a name no service has
#[doc(hidden)]
pub fn layout_folders(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let Ok(name) = entry.file_name().into_string() else { continue };
        if name.starts_with('.') {
            continue;
        }
        let is_dir = entry.file_type().ok().is_some_and(|ft| !ft.is_symlink() && ft.is_dir())
            || std::fs::metadata(root.join(&name)).is_ok_and(|m| m.is_dir());
        if is_dir {
            names.push(name);
        }
    }
    names.sort_unstable();
    names
}

impl BootPack {
    /// Strips the bound `project_root` from `path`, returning `(prefix_used_by_caller, rel_path)`
    /// where `rel_path` uses forward slashes with no leading/trailing slash (`""` for the root itself).
    #[doc(hidden)]
    pub fn split_rel(&self, path: &str) -> Option<(String, String)> {
        let norm = norm_path(path);
        let rel = below(&self.project_root_norm, &norm)?.to_string();
        let prefix = norm[..self.project_root_norm.len()].to_string();
        Some((prefix, rel))
    }

    #[doc(hidden)]
    pub fn payload_slice(&self, offset: u64, len: u32, check: u64) -> Option<StoredBytes> {
        let start = usize::try_from(offset).ok()?;
        let end = start.checked_add(len as usize)?;
        let bytes = self.backing.bytes();
        if end > bytes.len() {
            return None;
        }
        if store::payload_check(&bytes[start..end]) != check {
            return None;
        }
        Some(StoredBytes::mapped(self.backing.clone(), start, end))
    }

    fn build_scan_node(&self, dir_idx: u32, prefix: &str) -> ScanNode {
        let packed = &self.dirs[dir_idx as usize];
        let full_path = if packed.rel_path.is_empty() {
            prefix.to_string()
        } else {
            format!("{prefix}/{}", packed.rel_path)
        };
        let mut dirs = FxHashMap::with_capacity_and_hasher(packed.child_dirs.len(), Default::default());
        for (name, child_idx) in &packed.child_dirs {
            dirs.insert(name.clone(), self.build_scan_node(*child_idx, prefix));
        }
        let (_, has_init, default_project) = project::scan_entry_flags(&packed.entries);
        ScanNode {
            path: full_path,
            entries: packed.entries.clone(),
            stamps: Vec::new(),
            dirs,
            loops: Vec::new(),
            linked: false,
            unlisted: packed.unlisted,
            approx_instances: packed.approx_instances,
            meta_files: packed.meta_files,
            has_init,
            default_project,
        }
    }
}

// Lookup hooks called from project.rs, lua/modules.rs, project/model_assets.rs

#[doc(hidden)]
pub fn lookup_dir(path: &str) -> Option<Arc<ScanNode>> {
    let pack = active_pack()?;
    let (prefix, rel) = pack.split_rel(path)?;
    let &idx = pack.dir_index.get(&rel)?;
    Some(Arc::new(pack.build_scan_node(idx, &prefix)))
}

#[doc(hidden)]
pub fn lookup_layout_root(root: &str, reflection: &Reflection) -> Option<Vec<(String, Arc<ScanNode>)>> {
    let mut out = lookup_layout_root_dirs(root)?;
    out.retain(|(name, _)| reflection.class_by_name(name).is_some_and(|c| c.service));
    Some(out)
}

#[doc(hidden)]
pub fn lookup_layout_root_dirs(root: &str) -> Option<Vec<(String, Arc<ScanNode>)>> {
    let pack = active_pack()?;
    let (prefix, rel) = pack.split_rel(root)?;
    let entries = pack.layout_roots.get(&rel)?;
    let mut out = Vec::with_capacity(entries.len());
    for (name, dir_idx) in entries {
        if !name.starts_with('.') {
            out.push((name.clone(), Arc::new(pack.build_scan_node(*dir_idx, &prefix))));
        }
    }
    Some(out)
}

#[doc(hidden)]
pub fn lookup_data_roots(project_root: &str) -> Option<CachedDataRoot> {
    let pack = active_pack()?;
    let (prefix, rel) = pack.split_rel(project_root)?;
    if !rel.is_empty() {
        return None;
    }
    let entries = pack
        .data_roots_entries
        .iter()
        .map(|(rel_source, paths)| (format!("{prefix}/{rel_source}"), paths.clone()))
        .collect();
    let external_dir = pack.data_roots_external.as_ref().map(|r| format!("{prefix}/{r}"));
    let noted_paths = pack.data_roots_noted.iter().map(|r| format!("{prefix}/{r}")).collect();
    Some(CachedDataRoot { entries, external_dir, noted_paths })
}

#[doc(hidden)]
pub fn lookup_luau(path: &str) -> Option<(u64, [u8; 32], StoredBytes)> {
    let pack = active_pack()?;
    let (_, rel) = pack.split_rel(path)?;
    let entry = pack.luau.get(&rel)?;
    let bytecode = pack.payload_slice(entry.offset, entry.len, entry.check)?;
    Some((entry.source_len, entry.source_sha256, bytecode))
}

#[doc(hidden)]
pub enum PackedBjsonResult {
    Payload(StoredBytes),
    RunsSource,
}

#[doc(hidden)]
pub fn lookup_raw(path: &str) -> Option<StoredBytes> {
    let pack = active_pack()?;
    let (_, rel) = pack.split_rel(path)?;
    let entry = pack.raw.get(&rel)?;
    pack.payload_slice(entry.offset, entry.len, entry.check)
}

/// Reads a packed raw file (such as the project asset manifest) from the active boot pack without
/// opening loose files on disk.
pub fn lookup_raw_bytes(path: &str) -> Option<Vec<u8>> {
    lookup_raw(path).map(|bytes| bytes.to_vec())
}

#[doc(hidden)]
pub fn has_file(path: &str) -> Option<bool> {
    let pack = active_pack()?;
    let (_, rel) = pack.split_rel(path)?;
    Some(pack.raw.contains_key(&rel) || pack.luau.contains_key(&rel) || pack.bjson.contains_key(&rel))
}

#[doc(hidden)]
pub fn lookup_engine_bytecode(source: &str) -> Option<StoredBytes> {
    let pack = active_pack()?;
    let len = source.len() as u64;
    let hash = store::sha256(source.as_bytes());
    let entry = pack.engine_chunks.iter().find(|c| c.source_len == len && c.source_sha256 == hash)?;
    pack.payload_slice(entry.offset, entry.len, entry.check)
}

#[doc(hidden)]
pub struct Writer {
    #[doc(hidden)]
    pub buf: Vec<u8>,
}

impl Writer {
    #[doc(hidden)]
    pub fn new(cap: usize) -> Self {
        Self { buf: Vec::with_capacity(cap) }
    }
    #[doc(hidden)]
    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    #[doc(hidden)]
    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    #[doc(hidden)]
    pub fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    #[doc(hidden)]
    pub fn bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }
    #[doc(hidden)]
    pub fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.buf.extend_from_slice(s.as_bytes());
    }
    #[doc(hidden)]
    pub fn opt_stamp(&mut self, stamp: Option<FileStamp>) {
        match stamp {
            Some(st) => {
                self.u8(1);
                self.bytes(&st.bytes());
            }
            None => self.u8(0),
        }
    }
}

#[doc(hidden)]
pub struct Reader<'a> {
    bytes: &'a [u8],
    #[doc(hidden)]
    pub pos: usize,
}

impl<'a> Reader<'a> {
    #[doc(hidden)]
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.pos.checked_add(n).ok_or_else(|| "boot pack TOC overflow".to_string())?;
        if end > self.bytes.len() {
            return Err("boot pack TOC truncated".to_string());
        }
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(slice)
    }
    #[doc(hidden)]
    pub fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    #[doc(hidden)]
    pub fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    #[doc(hidden)]
    pub fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    #[doc(hidden)]
    pub fn hash32(&mut self) -> Result<[u8; 32], String> {
        let mut out = [0u8; 32];
        out.copy_from_slice(self.take(32)?);
        Ok(out)
    }
    #[doc(hidden)]
    pub fn str(&mut self) -> Result<String, String> {
        let len = self.u32()? as usize;
        let slice = self.take(len)?;
        std::str::from_utf8(slice).map(str::to_string).map_err(|_| "boot pack invalid UTF-8".to_string())
    }
    #[doc(hidden)]
    pub fn opt_stamp(&mut self) -> Result<Option<FileStamp>, String> {
        if self.u8()? == 0 {
            return Ok(None);
        }
        let raw = self.take(48)?;
        let field = |i: usize| u64::from_le_bytes(raw[i * 8..i * 8 + 8].try_into().unwrap());
        Ok(Some(FileStamp {
            volume: field(0),
            file: [field(1), field(2)],
            len: field(3),
            modified: field(4),
            changed: field(5),
        }))
    }
}

#[doc(hidden)]
pub fn anchor_paths() -> [&'static str; 7] {
    [
        ".game-commit",
        "r-interface.json",
        "default.project.json",
        project::DATA_ROOTS_FILE,
        project::PLACES_FILE,
        project::STUDIO_NAME_MAP,
        project::model_assets::MANIFEST,
    ]
}

#[doc(hidden)]
pub fn collect_anchor(project_root: &Path, rel_path: &str) -> Anchor {
    let full = project_root.join(rel_path);
    match std::fs::read(&full) {
        Ok(bytes) => {
            let stamp = files::file_stamp(&full).filter(FileStamp::strict);
            Anchor { rel_path: rel_path.to_string(), present: true, stamp, sha256: store::sha256(&bytes) }
        }
        Err(_) => Anchor { rel_path: rel_path.to_string(), present: false, stamp: None, sha256: [0u8; 32] },
    }
}

#[doc(hidden)]
pub fn verify_anchor(project_root: &Path, anchor: &Anchor) -> Result<(), String> {
    let full = project_root.join(&anchor.rel_path);
    if !anchor.present {
        if files::stamp(&full).is_some() {
            return Err(format!("anchor {} appeared since pack was cooked", anchor.rel_path));
        }
        return Ok(());
    }
    if let Some(expected_stamp) = anchor.stamp {
        let current = files::file_stamp(&full).ok_or_else(|| format!("anchor {} missing", anchor.rel_path))?;
        if current == expected_stamp {
            return Ok(());
        }
        // Fallback to exact content digest check in case timestamps shifted (e.g. copy) while bytes are identical
    }
    let bytes = std::fs::read(&full).map_err(|e| format!("anchor {}: {e}", anchor.rel_path))?;
    if store::sha256(&bytes) != anchor.sha256 {
        return Err(format!("anchor {} changed", anchor.rel_path));
    }
    Ok(())
}

#[doc(hidden)]
pub fn ends_with_ci(s: &str, suffix: &str) -> bool {
    s.len() >= suffix.len() && s.as_bytes()[s.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
}

#[doc(hidden)]
pub fn is_raw_mounted_ext(name: &str) -> bool {
    ends_with_ci(name, ".meta.json")
        || ends_with_ci(name, ".model.json")
        || ends_with_ci(name, ".project.json")
        || ends_with_ci(name, ".meta.jsonc")
        || ends_with_ci(name, ".model.jsonc")
        || ends_with_ci(name, ".project.jsonc")
        || ends_with_ci(name, ".toml")
        || ends_with_ci(name, ".yaml")
        || ends_with_ci(name, ".yml")
        || ends_with_ci(name, ".txt")
        || ends_with_ci(name, ".csv")
        || ends_with_ci(name, ".rbxm")
        || ends_with_ci(name, ".rbxmx")
        || ends_with_ci(name, ".rbx")
}

/// Flattens a `ScanNode` tree into `dirs` (deduplicating by relative path) and appends every
/// encountered file's `(rel_path, full_path)` to `files_out`.
#[doc(hidden)]
pub fn flatten_scan_node(
    node: &ScanNode,
    project_norm: &str,
    dirs: &mut Vec<PackedDir>,
    dir_index: &mut FxHashMap<String, u32>,
    files_out: &mut Vec<(String, String)>,
    seen_files: &mut FxHashSet<String>,
) -> u32 {
    let node_norm = norm_path(&node.path);
    let rel = below(project_norm, &node_norm).unwrap_or(&node_norm).to_string();
    if let Some(&existing) = dir_index.get(&rel) {
        return existing;
    }
    let idx = dirs.len() as u32;
    dir_index.insert(rel.clone(), idx);
    dirs.push(PackedDir {
        rel_path: rel.clone(),
        entries: node.entries.clone(),
        child_dirs: Vec::new(),
        unlisted: node.unlisted,
        approx_instances: node.approx_instances,
        meta_files: node.meta_files,
    });
    let mut child_dirs = Vec::with_capacity(node.dirs.len());
    for entry in node.entries.iter() {
        if let Some(child_node) = node.dirs.get(entry) {
            let child_idx = flatten_scan_node(child_node, project_norm, dirs, dir_index, files_out, seen_files);
            child_dirs.push((entry.clone(), child_idx));
        } else {
            let file_rel = if rel.is_empty() { entry.clone() } else { format!("{rel}/{entry}") };
            if seen_files.insert(file_rel.clone()) {
                files_out.push((file_rel, format!("{}/{entry}", node.path)));
            }
        }
    }
    dirs[idx as usize].child_dirs = child_dirs;
    idx
}

#[doc(hidden)]
pub enum CookedFile {
    Luau { rel: String, source_len: u64, sha: [u8; 32], bytecode: Vec<u8>, from_store: bool },
    Bjson { rel: String, bjson: Vec<u8>, from_store: bool },
    BjsonRunsSource { rel: String, raw: Vec<u8> },
    Raw { rel: String, raw: Vec<u8> },
    Skip,
}
