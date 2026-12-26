//! Persistent cross-process content-addressed module store (`<state_dir>/module-store/v<N>-<abi>/packs/`).
//!
//! Stores compiled Luau bytecode (for both `require` and mutable-sandbox `debug.loadmodule`), compact binary JSON
//! payloads and what is known of source files (a file's stamp -> its content's digest, [`KIND_SOURCE_STAT`]) in
//! append-only journals: a payload file (`<seq>.mpack`, mapped read-only: identical read-only mappings share their
//! physical pages across processes, so nothing is compiled or held twice) and its index (`<seq>.midx`, one 64-byte
//! record per payload, read with ordinary reads).
//!
//! Safety invariants:
//! - Every entry is keyed by `(kind, sha256(content), content_len)` and scoped to a versioned directory and an index
//!   header holding the format version and the live compiler ABI digest.
//! - One process appends at a time (the lock on `flush.lock`): it reads what the others appended, leaves out what the
//!   store already holds, appends its payloads to the payload file and then their records to the index. Nothing
//!   already written is ever rewritten, moved or removed, so a burst of many processes filling an empty store writes
//!   each entry once and no process waits for, or maps, a merged copy of the store (the packs of format 2 were merged
//!   into one every 16 packs, which rewrote the whole store each time).
//! - A reader takes an entry only from a whole index record whose tag matches its bytes and whose payload lies inside
//!   the payload file, and checks each payload against its record's checksum before handing it out: a payload that
//!   reads otherwise is a miss, and the entry is stored again by whoever compiles it next (the newest record of a key
//!   is the one read). Windows can show a just-written file's pages zero-filled through a mapping while the machine
//!   is under heavy write load, and Luau reports bytecode that starts with a zero byte as an error whose text is only
//!   the chunk name.
//! - A writer that died in the middle of an append leaves payload bytes no record names (never read) or a torn record
//!   at the index's end (not a record: readers stop before it, and the next writer writes over it). A writer writes
//!   at the end of the records only after it read the index up to there under the lock: an index it could not read
//!   (an I/O failure, which is not a torn end) is not appended to, so records another process wrote are never written
//!   over from a stale end.
//! - An entry stays pending in its process until an index names it: a publication that failed leaves its entries in
//!   the queue for the next one.
//! - A reader that misses looks at the indexes' lengths first (a length query per journal), so what a sibling
//!   process published a moment ago is found without waiting for a timer.

use std::{
    ffi::{c_char, c_int},
    ops::Deref,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock, RwLock,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::Instant,
};

use mlua::{ffi, prelude::*};
use rustc_hash::FxHashMap;

use crate::project::plan::Mapping;

pub const KIND_STD_BYTECODE: u8 = 1;
pub(crate) const KIND_LOADMODULE_BYTECODE: u8 = 2;
/// 8: a JSON module read as `rojo build` 7.6.1 reads it (project/data_files.rs: its numbers, in the default float mode), each
/// object's nulls kept, so no entry of an older reading (4, without them, or 3, of strict JSON) is read again
pub(crate) const KIND_BINARY_JSON: u8 = 8;
/// 5: a chunk of the engine's own Luau, compiled by the engine's compiler (modules.rs `engine_store_key`: the key holds
/// what that compiler makes of a probe, beside the chunk's text)
pub const KIND_ENGINE_BYTECODE: u8 = 5;
/// 6: what a source file held when it was last read whole: the key is of the file's path and stamp ([`stat_key`]), the
/// payload its content's SHA-256. A file whose stamp is the same now has that content, so its bytecode (kind 1, keyed
/// by that digest) is loaded without the file being opened.
pub(crate) const KIND_SOURCE_STAT: u8 = 6;
/// 9: an animation file's decoded clip (animation/kept_clip.rs), keyed by the file's content (animation/source.rs
/// `stored_clip_key`). Only in a store of its own ([`derived_store`]): a build from before the kind reads an index as far
/// as its first record of a kind it does not know, so a record of it in the module store would hide every later one there.
pub(crate) const KIND_CLIP: u8 = 9;

const PACK_MAGIC: &[u8; 8] = b"REEMPK01";
const INDEX_MAGIC: &[u8; 8] = b"REEMIX03";
/// 3: append-only journals (a payload file and its index), and source stat entries
const FORMAT_VERSION: u32 = 3;
/// An index's header: magic, format version, the compiler ABI digest
pub const HEADER_LEN: usize = 64;
pub const RECORD_LEN: usize = 64;
/// A journal's payload file is not appended to beyond this size: the next publication starts a new journal
const JOURNAL_CAP: u64 = 1 << 30;
/// The file whose lock a publishing process holds (`try_lock` between a batch's jobs and from [`Store::put`], so
/// workers keep working while a peer publishes; a blocking `lock` for a final flush)
pub const FLUSH_LOCK: &str = "flush.lock";
/// Pending payload bytes at which [`Store::put`] tries to publish at once: a sibling process that needs what this one
/// just compiled then finds it a moment later, rather than compiling it as well
pub const PUBLISH_BYTES: usize = 64 * 1024;
/// How long after a publication that failed one that does not wait is not tried again ([`Store::publish`])
const PUBLISH_RETRY_MS: u64 = 500;
/// How often a miss lists the folder for new journals once the store has one (their indexes' lengths are looked at on
/// every miss; a new journal appears only when one is full)
const LIST_INTERVAL_MS: u64 = 200;

static DEFERRED_FLUSH: AtomicBool = AtomicBool::new(false);
/// True during in-process `r-engine run --batch`, where all worker threads share one `Store`: a job's end publishes without
/// waiting for the lock (a later job's end, or the batch's, publishes what is left).
static SUPPRESS_PER_RUN_FLUSH: AtomicBool = AtomicBool::new(false);

pub fn set_deferred_flush(defer: bool) {
    DEFERRED_FLUSH.store(defer, Ordering::Relaxed);
}

pub fn set_suppress_per_run_flush(suppress: bool) {
    SUPPRESS_PER_RUN_FLUSH.store(suppress, Ordering::Relaxed);
}

fn elapsed_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

const BJSON_MAGIC: &[u8; 4] = b"RBJ1";
const TAG_NULL: u8 = 0;
const TAG_FALSE: u8 = 1;
const TAG_TRUE: u8 = 2;
const TAG_NUMBER: u8 = 3;
const TAG_STRING: u8 = 4;
const TAG_ARRAY: u8 = 5;
const TAG_OBJECT: u8 = 6;
const MAX_JSON_DEPTH: usize = 256;

/// Immutable content-addressed key for an artifact in the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntryKey {
    pub kind: u8,
    pub hash: [u8; 32],
    pub source_len: u64,
}

/// Backing storage for bytes read out of the store (either a read-only OS file mapping or heap).
pub(crate) enum PackBacking {
    Mapped(Arc<Mapping>),
    Owned(Arc<[u8]>),
}

impl PackBacking {
    #[inline]
    pub(crate) fn bytes(&self) -> &[u8] {
        match self {
            PackBacking::Mapped(mapping) => mapping.bytes(),
            PackBacking::Owned(bytes) => bytes,
        }
    }
}

/// A cheap-to-clone immutable byte slice pointing either directly into a shared read-only OS file
/// mapping (zero private RAM, zero copy) or an in-memory `Arc<[u8]>`.
#[derive(Clone)]
pub struct StoredBytes {
    backing: Arc<PackBacking>,
    start: usize,
    end: usize,
}

impl StoredBytes {
    pub(crate) fn owned(bytes: Arc<[u8]>) -> Self {
        let end = bytes.len();
        Self { backing: Arc::new(PackBacking::Owned(bytes)), start: 0, end }
    }

    pub(crate) fn mapped(backing: Arc<PackBacking>, start: usize, end: usize) -> Self {
        debug_assert!(start <= end && end <= backing.bytes().len());
        Self { backing, start, end }
    }

    pub fn from_vec(bytes: Vec<u8>) -> Self {
        Self::owned(Arc::from(bytes.into_boxed_slice()))
    }

    #[inline]
    pub(crate) fn as_slice(&self) -> &[u8] {
        &self.backing.bytes()[self.start..self.end]
    }

    #[inline]
    pub fn ptr_id(&self) -> usize {
        self.as_slice().as_ptr() as usize
    }

    /// Whether these bytes are read in place from a mapped file of the store (not a block of the process's own)
    #[doc(hidden)]
    pub fn is_mapped(&self) -> bool {
        matches!(&*self.backing, PackBacking::Mapped(_))
    }
}

impl Deref for StoredBytes {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        self.as_slice()
    }
}

impl std::fmt::Debug for StoredBytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredBytes").field("len", &self.as_slice().len()).finish()
    }
}

/// Payloads read back with other bytes than their checksum says (left out as misses)
static DAMAGED: AtomicU64 = AtomicU64::new(0);

/// How many payloads this process found damaged so far (and treated as missing).
#[doc(hidden)]
pub fn damaged_reads() -> u64 {
    DAMAGED.load(Ordering::Relaxed)
}

/// A payload's checksum, kept in its record: 64 bits over its bytes, word by word (a payload that reads otherwise, such as a
/// zero-filled run of pages, fails it). Fixed here rather than borrowed from a hasher crate, so a dependency update never
/// changes what a pack on disk means.
pub fn payload_check(bytes: &[u8]) -> u64 {
    const MUL: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut hash = (bytes.len() as u64).wrapping_mul(MUL) ^ 0x243f_6a88_85a3_08d3;
    let mut words = bytes.chunks_exact(8);
    for word in &mut words {
        hash = (hash ^ u64::from_le_bytes(word.try_into().unwrap())).wrapping_mul(MUL).rotate_left(29);
    }
    let mut tail = [0u8; 8];
    tail[..words.remainder().len()].copy_from_slice(words.remainder());
    hash = (hash ^ u64::from_le_bytes(tail)).wrapping_mul(MUL);
    hash ^ (hash >> 32)
}

/// Where an entry's payload is: its journal (by place in [`Store::journals`]), its bytes there and their checksum
#[derive(Clone, Copy)]
pub struct Slot {
    journal: u32,
    len: u32,
    offset: u64,
    check: u64,
}

/// An index record's three tag bytes: of its other 61 bytes, so a torn or foreign record is not taken for one
fn record_tag(record: &[u8]) -> [u8; 3] {
    let mut plain = [0u8; RECORD_LEN];
    plain.copy_from_slice(&record[..RECORD_LEN]);
    plain[1..4].fill(0);
    let check = payload_check(&plain);
    [check as u8, (check >> 8) as u8, (check >> 16) as u8]
}

/// Appends the 64-byte index record of `key`'s payload: kind, tag, payload length, the key's hash and source length,
/// the payload's offset in the payload file and its [`payload_check`].
pub fn encode_record(out: &mut Vec<u8>, key: &EntryKey, offset: u64, len: u32, check: u64) {
    let at = out.len();
    out.push(key.kind);
    out.extend_from_slice(&[0u8; 3]);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&key.hash);
    out.extend_from_slice(&key.source_len.to_le_bytes());
    out.extend_from_slice(&offset.to_le_bytes());
    out.extend_from_slice(&check.to_le_bytes());
    let tag = record_tag(&out[at..at + RECORD_LEN]);
    out[at + 1..at + 4].copy_from_slice(&tag);
}

/// An index record's entry, when the 64 bytes are a record: (key, payload offset, length, checksum)
pub fn decode_record(record: &[u8]) -> Option<(EntryKey, u64, u32, u64)> {
    let kind = record[0];
    if !matches!(kind, KIND_STD_BYTECODE | KIND_LOADMODULE_BYTECODE | KIND_BINARY_JSON | KIND_ENGINE_BYTECODE | KIND_SOURCE_STAT | KIND_CLIP) || record[1..4] != record_tag(record) {
        return None;
    }
    let len = u32::from_le_bytes(record[4..8].try_into().ok()?);
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&record[8..40]);
    let source_len = u64::from_le_bytes(record[40..48].try_into().ok()?);
    let offset = u64::from_le_bytes(record[48..56].try_into().ok()?);
    let check = u64::from_le_bytes(record[56..64].try_into().ok()?);
    Some((EntryKey { kind, hash, source_len }, offset, len, check))
}

/// An index file's header for a store of compiler ABI `abi`
pub fn index_header(abi: &[u8; 32]) -> [u8; HEADER_LEN] {
    let mut header = [0u8; HEADER_LEN];
    header[0..8].copy_from_slice(INDEX_MAGIC);
    header[8..12].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
    header[16..48].copy_from_slice(abi);
    header
}

/// Fills `buf` from `file` at `offset` (the file's own position is not used: readers share the handle)
pub fn read_at(file: &std::fs::File, mut offset: u64, mut buf: &mut [u8]) -> std::io::Result<()> {
    while !buf.is_empty() {
        #[cfg(windows)]
        let read = std::os::windows::fs::FileExt::seek_read(file, buf, offset)?;
        #[cfg(unix)]
        let read = std::os::unix::fs::FileExt::read_at(file, buf, offset)?;
        #[cfg(not(any(windows, unix)))]
        let read = {
            let _ = (file, offset);
            return Err(std::io::Error::from(std::io::ErrorKind::Unsupported));
        };
        if read == 0 {
            return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof));
        }
        offset += read as u64;
        buf = &mut buf[read..];
    }
    Ok(())
}

/// A journal's two file names: its payloads' and its index's
fn journal_names(seq: u64) -> (String, String) {
    (format!("{seq:08}.mpack"), format!("{seq:08}.midx"))
}

/// The journal a file of the store's folder belongs to, by its name (`00000001.mpack`, `00000001.midx`)
fn journal_seq(name: &str) -> Option<u64> {
    let stem = name.strip_suffix(".midx").or_else(|| name.strip_suffix(".mpack"))?;
    (stem.len() == 8).then(|| stem.parse().ok()).flatten()
}

/// A range of a journal's payload file, as this process reads it: mapped, or read into a block where mapping fails
pub struct View {
    pub start: u64,
    pub end: u64,
    backing: Arc<PackBacking>,
}

/// One append-only journal: a payload file and its index.
pub struct Journal {
    seq: u64,
    data_path: PathBuf,
    idx_path: PathBuf,
    /// The index, open for reading
    idx: std::fs::File,
    /// Where the index's records read so far end (whole records that are records, after the header)
    pub idx_end: AtomicU64,
    /// The payload file, opened for reading when a payload is first asked for
    data: OnceLock<std::fs::File>,
    /// The payload file's ranges read so far, one after another from its start: each new one from the last one's end
    /// to the end of the payloads the index named by then ([`Journal::published_end`]), so each payload lies inside one
    pub views: RwLock<Vec<View>>,
    /// Where the payloads the index's records name end: the greatest end of a record read or written so far. A view
    /// ends here and never at the payload file's length: a writer in the middle of an append has part of a payload on
    /// disk, and a view that ended inside it left that payload split over two views, found in neither.
    published_end: AtomicU64,
    /// Test hook: the index's reads fail as an I/O error does
    #[doc(hidden)]
    pub fail_reads: AtomicBool,
}

impl Journal {
    /// Journal `seq` of `dir`, when its index starts with this store's header.
    fn open(dir: &Path, seq: u64, abi: &[u8; 32]) -> Option<Arc<Journal>> {
        let (data, idx) = journal_names(seq);
        let idx_path = dir.join(idx);
        let file = std::fs::File::open(&idx_path).ok()?;
        let mut header = [0u8; HEADER_LEN];
        read_at(&file, 0, &mut header).ok()?;
        if header != index_header(abi) {
            return None;
        }
        Some(Arc::new(Journal {
            seq,
            data_path: dir.join(data),
            idx_path,
            idx: file,
            idx_end: AtomicU64::new(HEADER_LEN as u64),
            data: OnceLock::new(),
            views: RwLock::new(Vec::new()),
            published_end: AtomicU64::new(0),
            fail_reads: AtomicBool::new(false),
        }))
    }

    fn data(&self) -> Option<&std::fs::File> {
        self.data_file().ok()
    }

    /// The payload file, opened for reading when it is first asked for, or why it cannot be opened now (an open that
    /// failed is tried again the next time)
    fn data_file(&self) -> std::io::Result<&std::fs::File> {
        if let Some(file) = self.data.get() {
            return Ok(file);
        }
        let file = std::fs::File::open(&self.data_path)?;
        Ok(self.data.get_or_init(|| file))
    }

    /// The payload file's length now
    fn data_len(&self) -> Option<u64> {
        Some(self.data()?.metadata().ok()?.len())
    }

    /// Reads the records appended to the index since the last read into `out` (as journal `at` of the store): whole
    /// records, up to the first that is none or whose payload is not in the payload file (a writer's append under way,
    /// or its torn end: read again next time). `Ok` says the index was read up to the end of its records, so
    /// [`Journal::idx_end`] is where the next record goes; an `Err` is an I/O failure (the index's or the payload file's
    /// length, or the read itself), after which nothing is known of what lies past `idx_end`: there may be whole
    /// records of another process there, and a writer must not write at `idx_end` ([`Store::append`]).
    pub fn read_new(&self, at: u32, out: &mut Vec<(EntryKey, Slot)>) -> std::io::Result<()> {
        if crate::testing::on() && self.fail_reads.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("a failed read (test)"));
        }
        let size = self.idx.metadata()?.len();
        let from = self.idx_end.load(Ordering::Acquire);
        if size < from + RECORD_LEN as u64 {
            return Ok(());
        }
        let whole = ((size - from) / RECORD_LEN as u64) as usize * RECORD_LEN;
        let mut bytes = vec![0u8; whole];
        read_at(&self.idx, from, &mut bytes)?;
        let mut data_len = 0u64;
        let mut valid = 0usize;
        let mut failed = None;
        for record in bytes.chunks_exact(RECORD_LEN) {
            let Some((key, offset, len, check)) = decode_record(record) else { break };
            let Some(end) = offset.checked_add(u64::from(len)) else { break };
            if end > data_len {
                // (the payload file's length is asked for again only when a record ends past the last answer)
                match self.data_file().and_then(|file| file.metadata()) {
                    Ok(meta) => data_len = meta.len(),
                    Err(error) => {
                        failed = Some(error);
                        break;
                    }
                }
                if end > data_len {
                    break;
                }
            }
            self.published_end.fetch_max(end, Ordering::AcqRel);
            out.push((key, Slot { journal: at, len, offset, check }));
            valid += 1;
        }
        // (the records read before a failure are whole and theirs: the next read goes on after them)
        self.idx_end.store(from + (valid * RECORD_LEN) as u64, Ordering::Release);
        failed.map_or(Ok(()), Err)
    }

    /// The `len` bytes at `offset` of the payload file: what holds them, and where they start in it.
    fn payload(&self, offset: u64, len: u32) -> Option<(Arc<PackBacking>, usize)> {
        let end = offset.checked_add(u64::from(len))?;
        let find = |views: &[View]| {
            let at = views.partition_point(|view| view.end < end);
            views.get(at).filter(|view| view.start <= offset).map(|view| (view.backing.clone(), (offset - view.start) as usize))
        };
        if let Some(found) = find(&self.views.read().unwrap_or_else(|poison| poison.into_inner())) {
            return Some(found);
        }
        let mut views = self.views.write().unwrap_or_else(|poison| poison.into_inner());
        if let Some(found) = find(&views) {
            return Some(found);
        }
        let file = self.data()?;
        let size = file.metadata().ok()?.len();
        let start = views.last().map_or(0, |view| view.end);
        // (up to the end of the payloads the index names, a payload's end, and not to the file's length: a writer's
        // append under way may have left part of its next payload there)
        let limit = self.published_end.load(Ordering::Acquire).max(end);
        if limit > size || offset < start {
            return None;
        }
        let size = limit;
        let bytes = usize::try_from(size - start).ok()?;
        let backing = match Mapping::range(file, start, bytes) {
            Some(mapping) => PackBacking::Mapped(mapping),
            None => {
                let mut block = vec![0u8; bytes];
                read_at(file, start, &mut block).ok()?;
                PackBacking::Owned(Arc::from(block.into_boxed_slice()))
            }
        };
        views.push(View { start, end: size, backing: Arc::new(backing) });
        find(&views)
    }
}

/// Cross-process content-addressed store backed by append-only journals.
pub struct Store {
    pub packs_dir: PathBuf,
    pub abi: [u8; 32],
    /// The journals read so far, in the order they were found (a [`Slot`] names one by its place)
    pub journals: RwLock<Vec<Arc<Journal>>>,
    /// Every entry the journals' indexes name: the newest record of each key
    index: RwLock<FxHashMap<EntryKey, Slot>>,
    pending: Mutex<FxHashMap<EntryKey, Arc<[u8]>>>,
    pub pending_entries: AtomicUsize,
    pub pending_bytes: AtomicUsize,
    pub has_pending: AtomicBool,
    /// Until when ([`elapsed_ms`]) a publication that does not wait is not tried again, after one failed: its entries
    /// stay pending, and every [`Store::put`] past [`PUBLISH_BYTES`] would else try the failing append again
    retry_after_ms: AtomicU64,
    /// Publications whose append failed (their entries stayed pending)
    pub failed_publications: AtomicU64,
    /// When the folder was last listed for journals ([`elapsed_ms`])
    last_listing_ms: AtomicU64,
    /// Serializes this process's reads of the indexes and its publications
    flush_lock: Mutex<()>,
}

impl Store {
    pub fn open_at(versioned_dir: PathBuf, abi: [u8; 32]) -> Arc<Self> {
        let packs_dir = versioned_dir.join("packs");
        let store = Arc::new(Self {
            packs_dir,
            abi,
            journals: RwLock::new(Vec::new()),
            index: RwLock::new(FxHashMap::default()),
            pending: Mutex::new(FxHashMap::default()),
            pending_entries: AtomicUsize::new(0),
            pending_bytes: AtomicUsize::new(0),
            has_pending: AtomicBool::new(false),
            retry_after_ms: AtomicU64::new(0),
            failed_publications: AtomicU64::new(0),
            last_listing_ms: AtomicU64::new(0),
            flush_lock: Mutex::new(()),
        });
        store.refresh_locked(true);
        store
    }

    /// Reads what was appended to the journals' indexes since the last read, after looking for new journals when
    /// `list`. Returns whether there were new entries. Callers hold `self.flush_lock` (or are `open_at`).
    fn refresh_locked(&self, list: bool) -> bool {
        if list {
            self.last_listing_ms.store(elapsed_ms(), Ordering::Relaxed);
            if let Ok(read_dir) = std::fs::read_dir(&self.packs_dir) {
                let known: Vec<u64> = self.journals.read().map(|journals| journals.iter().map(|journal| journal.seq).collect()).unwrap_or_default();
                let mut found: Vec<u64> = read_dir
                    .flatten()
                    .filter_map(|entry| {
                        let name = entry.file_name();
                        let name = name.to_str()?;
                        name.ends_with(".midx").then(|| journal_seq(name)).flatten()
                    })
                    .filter(|seq| !known.contains(seq))
                    .collect();
                found.sort_unstable();
                for seq in found {
                    // (an index whose header is not written yet, or another ABI's, is no journal now: looked at again
                    // at the next listing)
                    if let Some(journal) = Journal::open(&self.packs_dir, seq, &self.abi) {
                        if let Ok(mut journals) = self.journals.write() {
                            journals.push(journal);
                        }
                    }
                }
            }
        }
        let journals: Vec<Arc<Journal>> = self.journals.read().map(|journals| journals.clone()).unwrap_or_default();
        let mut added = Vec::new();
        for (at, journal) in journals.iter().enumerate() {
            // (an index that cannot be read now is read again at the next refresh: to a reader its entries are misses
            // meanwhile, and a writer reads the index again before it appends: [`Store::append`])
            let _ = journal.read_new(at as u32, &mut added);
        }
        if added.is_empty() {
            return false;
        }
        if let Ok(mut index) = self.index.write() {
            index.extend(added);
        }
        true
    }

    /// A miss: reads what other processes appended since (and lists the folder for journals when the store has none
    /// yet, or has not for a while). Returns whether there were new entries.
    fn refresh_on_miss(&self) -> bool {
        let _guard = self.flush_lock.lock().unwrap_or_else(|poison| poison.into_inner());
        let none = self.journals.read().map(|journals| journals.is_empty()).unwrap_or(true);
        let list = none || elapsed_ms().saturating_sub(self.last_listing_ms.load(Ordering::Relaxed)) >= LIST_INTERVAL_MS;
        self.refresh_locked(list)
    }

    /// `key`'s payload from the journals read so far, when its bytes read as they were stored (else None, as for a
    /// missing entry).
    fn stored(&self, key: &EntryKey) -> Option<StoredBytes> {
        let slot = *self.index.read().ok()?.get(key)?;
        let journal = self.journals.read().ok()?.get(slot.journal as usize)?.clone();
        let (backing, start) = journal.payload(slot.offset, slot.len)?;
        let end = start + slot.len as usize;
        if payload_check(&backing.bytes()[start..end]) != slot.check {
            DAMAGED.fetch_add(1, Ordering::Relaxed);
            return None;
        }
        Some(StoredBytes { backing, start, end })
    }

    #[inline]
    pub fn get(&self, key: &EntryKey) -> Option<StoredBytes> {
        if let Some(found) = self.stored(key) {
            return Some(found);
        }
        if self.has_pending.load(Ordering::Acquire) {
            if let Ok(pending) = self.pending.lock() {
                if let Some(bytes) = pending.get(key) {
                    return Some(StoredBytes::owned(bytes.clone()));
                }
            }
        }
        if self.refresh_on_miss() {
            return self.stored(key);
        }
        None
    }

    pub fn put(&self, key: EntryKey, payload: Arc<[u8]>) {
        if self.stored(&key).is_some() {
            return;
        }
        let Ok(mut pending) = self.pending.lock() else { return };
        if let std::collections::hash_map::Entry::Vacant(slot) = pending.entry(key) {
            let len = payload.len();
            slot.insert(payload);
            self.pending_entries.fetch_add(1, Ordering::Relaxed);
            self.pending_bytes.fetch_add(len, Ordering::Relaxed);
            self.has_pending.store(true, Ordering::Release);
        }
        drop(pending);
        if self.pending_bytes.load(Ordering::Relaxed) >= PUBLISH_BYTES {
            self.publish(false);
        }
    }

    /// The digest of the content the file `path` had when it was last read whole with the stamp `stamp`
    /// ([`KIND_SOURCE_STAT`]): the file's content now, when `stamp` is its stamp now.
    pub fn source_digest(&self, path: &str, stamp: &crate::files::FileStamp) -> Option<[u8; 32]> {
        let found = self.get(&stat_key(path, stamp))?;
        <[u8; 32]>::try_from(&*found).ok()
    }

    /// Keeps that the file `path`, read whole while its stamp was `stamp`, held the content whose SHA-256 is `digest`.
    pub fn note_source(&self, path: &str, stamp: &crate::files::FileStamp, digest: &[u8; 32]) {
        self.put(stat_key(path, stamp), Arc::from(&digest[..]));
    }

    /// Publishes the pending entries if no other thread or process is publishing now (between the jobs of a
    /// long-lived worker: what is left goes with a later publication).
    pub fn flush_deferred(&self) {
        self.publish(false);
    }

    /// Publishes the pending entries, waiting for a publication under way.
    pub fn flush(&self) {
        self.publish(true);
    }

    /// Appends the pending entries the store does not hold yet to the newest journal, under the folder's lock; with
    /// `wait` false, only when the lock is free. An entry leaves the queue only once the store's index names it: after
    /// an append that failed (the payload file or the index could not be written, or the index could not be read up to
    /// its end) its entries stay pending, where this process still finds them, and go with a later publication.
    fn publish(&self, wait: bool) {
        if !self.has_pending.load(Ordering::Acquire) {
            return;
        }
        if !wait && elapsed_ms() < self.retry_after_ms.load(Ordering::Relaxed) {
            return;
        }
        let _guard = if wait {
            self.flush_lock.lock().unwrap_or_else(|poison| poison.into_inner())
        } else {
            match self.flush_lock.try_lock() {
                Ok(guard) => guard,
                Err(std::sync::TryLockError::Poisoned(poison)) => poison.into_inner(),
                Err(std::sync::TryLockError::WouldBlock) => return,
            }
        };
        if std::fs::create_dir_all(&self.packs_dir).is_err() {
            return;
        }
        let Ok(lock) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(self.packs_dir.join(FLUSH_LOCK)) else { return };
        let locked = if wait { lock.lock().is_ok() } else { lock.try_lock().is_ok() };
        if !locked {
            return;
        }
        // (what the other processes published before this one took the lock is not written again)
        self.refresh_locked(true);
        let snapshot: Vec<(EntryKey, Arc<[u8]>)> = match self.pending.lock() {
            Ok(pending) => pending.iter().map(|(key, payload)| (*key, payload.clone())).collect(),
            Err(_) => return,
        };
        let mut to_write: Vec<&(EntryKey, Arc<[u8]>)> = snapshot.iter().filter(|(key, payload)| u32::try_from(payload.len()).is_ok() && self.stored(key).is_none()).collect();
        let mut appended = true;
        if !to_write.is_empty() {
            to_write.sort_by_key(|(key, _)| *key);
            appended = self.append(&to_write).is_some();
        }
        drop(lock);
        if appended {
            self.retry_after_ms.store(0, Ordering::Relaxed);
        } else {
            self.failed_publications.fetch_add(1, Ordering::Relaxed);
            self.retry_after_ms.store(elapsed_ms() + PUBLISH_RETRY_MS, Ordering::Relaxed);
        }
        // (the entries stay pending, where this process's other threads find them, until the index names them: those
        // of an append that failed stay on, and only what another process stored meanwhile, or what no record can
        // hold, leaves the queue with them)
        let unwritten: Vec<EntryKey> = if appended { Vec::new() } else { to_write.iter().map(|(key, _)| *key).collect() };
        if let Ok(mut pending) = self.pending.lock() {
            for (key, _) in &snapshot {
                if unwritten.binary_search(key).is_err() {
                    pending.remove(key);
                }
            }
            self.pending_entries.store(pending.len(), Ordering::Relaxed);
            self.pending_bytes.store(pending.values().map(|payload| payload.len()).sum(), Ordering::Relaxed);
            self.has_pending.store(!pending.is_empty(), Ordering::Release);
        }
    }

    /// The journal to append to (its place and itself): the newest, or a new one when there is none or it is full.
    /// The caller holds the folder's lock.
    fn active_journal(&self) -> Option<(u32, Arc<Journal>)> {
        let journals: Vec<Arc<Journal>> = self.journals.read().ok()?.clone();
        if let Some((at, journal)) = journals.iter().enumerate().max_by_key(|(_, journal)| journal.seq) {
            if journal.data_len().is_some_and(|len| len < JOURNAL_CAP) {
                return Some((at as u32, journal.clone()));
            }
        }
        // (after every journal file there is, whatever it holds: another ABI's, or one this store could not read)
        let last = std::fs::read_dir(&self.packs_dir).ok()?.flatten().filter_map(|entry| journal_seq(entry.file_name().to_str()?)).max().unwrap_or(0);
        let seq = last + 1;
        let (data, idx) = journal_names(seq);
        std::fs::OpenOptions::new().write(true).create_new(true).open(self.packs_dir.join(data)).ok()?;
        {
            use std::io::Write;
            let mut index = std::fs::OpenOptions::new().write(true).create_new(true).open(self.packs_dir.join(idx)).ok()?;
            index.write_all(&index_header(&self.abi)).ok()?;
        }
        let journal = Journal::open(&self.packs_dir, seq, &self.abi)?;
        let mut journals = self.journals.write().ok()?;
        journals.push(journal.clone());
        Some(((journals.len() - 1) as u32, journal))
    }

    /// Appends `entries`' payloads to the active journal's payload file, then their records to its index, and names
    /// them in this store's own index. The caller holds the folder's lock.
    ///
    /// The journal's index is read up to the end of its records here, under the lock, before anything is written: the
    /// records go to [`Journal::idx_end`], which is the end of the records (over a torn one, if a writer died writing
    /// it) only after a read that succeeded. A read that failed says nothing of what lies past the last end this
    /// process saw, where another process may have appended whole records since: the append is given up (None, the
    /// entries stay pending) so that none of them is written over.
    fn append(&self, entries: &[&(EntryKey, Arc<[u8]>)]) -> Option<()> {
        use std::io::{Seek, Write};
        let (at, journal) = self.active_journal()?;
        let mut read = Vec::new();
        let unread = journal.read_new(at, &mut read);
        if !read.is_empty() {
            self.index.write().ok()?.extend(read);
        }
        unread.ok()?;
        let mut data = std::fs::OpenOptions::new().append(true).open(&journal.data_path).ok()?;
        let mut offset = data.metadata().ok()?.len();
        let mut payloads = Vec::with_capacity(entries.iter().map(|(_, payload)| payload.len()).sum());
        let mut records = Vec::with_capacity(entries.len() * RECORD_LEN);
        let mut slots = Vec::with_capacity(entries.len());
        for (key, payload) in entries {
            let len = payload.len() as u32;
            let check = payload_check(payload);
            encode_record(&mut records, key, offset, len, check);
            slots.push((*key, Slot { journal: at, len, offset, check }));
            payloads.extend_from_slice(payload);
            offset += u64::from(len);
        }
        data.write_all(&payloads).ok()?;
        drop(data);
        // (at the end of the index's records: over a torn record, if a writer died writing one)
        let end = journal.idx_end.load(Ordering::Acquire);
        let mut index = std::fs::OpenOptions::new().write(true).open(&journal.idx_path).ok()?;
        index.seek(std::io::SeekFrom::Start(end)).ok()?;
        index.write_all(&records).ok()?;
        journal.idx_end.store(end + records.len() as u64, Ordering::Release);
        journal.published_end.fetch_max(offset, Ordering::AcqRel);
        self.index.write().ok()?.extend(slots);
        Some(())
    }

    /// The store's journals (tests)
    #[doc(hidden)]
    pub fn journal_count(&self) -> usize {
        self.journals.read().unwrap().len()
    }
}

/// The key of what the store knows of the source file `path` while its stamp is `stamp` ([`KIND_SOURCE_STAT`])
pub(crate) fn stat_key(path: &str, stamp: &crate::files::FileStamp) -> EntryKey {
    let mut material = Vec::with_capacity(path.len() + 72);
    material.extend_from_slice(b"r-engine source stat 2\0");
    material.extend_from_slice(path.as_bytes());
    material.push(0);
    material.extend_from_slice(&stamp.bytes());
    EntryKey { kind: KIND_SOURCE_STAT, hash: sha256(&material), source_len: stamp.len }
}

/// Process-wide store registry keyed by resolved state directory.
static STORES: OnceLock<RwLock<FxHashMap<PathBuf, Arc<Store>>>> = OnceLock::new();
/// Single-entry fast path for the common case where every engine in a process shares one state dir.
static PRIMARY_STORE: OnceLock<(PathBuf, Arc<Store>)> = OnceLock::new();

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_MODULE_CACHE, &ON, |value| value != Some("0"))
}

/// Build-time digest of the pinned Luau compiler sources, patches, and bytecode loader (`build.rs`).
pub(crate) const LUAU_COMPILER_IDENTITY: &str = include!(concat!(env!("OUT_DIR"), "/luau_identity.rs"));

/// Versioned compiler ABI digest: hashes format version, crate version, pinned Luau compiler/patch
/// identity, target arch, float-flush support, explicit compiler flags, and the actual bytecode
/// emitted by `compiler()`, `loadmodule_compiler()`, and `engine_compiler()` on a canonical probe
/// snippet so any compiler/Luau/patch/flag change cleanly separates cache layouts (including kind-5).
pub fn abi_info() -> &'static ([u8; 32], String) {
    static ABI: OnceLock<([u8; 32], String)> = OnceLock::new();
    ABI.get_or_init(|| {
        // (`workspace.Gravity`: a field global's chain, which the compiler stopped importing: modules::FIELD_GLOBALS)
        const PROBE: &str = "local v = Vector3.new(1, 2, 3)\nlocal t = typeof(v)\nlocal sub = 2 ^ -1074\nlocal n = math.abs(-1) + os.clock()\nlocal s = script\nlocal r = require\nlocal g = workspace.Gravity\nreturn { v, t, sub, n, s, r, g }\n";
        let mut material = Vec::with_capacity(1024);
        material.extend_from_slice(PACK_MAGIC);
        material.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        material.extend_from_slice(env!("CARGO_PKG_VERSION").as_bytes());
        material.push(0);
        material.extend_from_slice(LUAU_COMPILER_IDENTITY.as_bytes());
        material.push(0);
        material.extend_from_slice(std::env::consts::ARCH.as_bytes());
        material.push(u8::from(super::super::float_mode::supported()));
        // Explicit compiler option descriptors so any flag/option change invalidates even if the probe doesn't trigger it.
        material.extend_from_slice(b"opt=2;vctor=Vector3.new;vtype=Vector3;flush=");
        material.extend_from_slice(super::super::float_mode::COMPILE_FLUSH.as_bytes());
        material.push(0);
        for name in super::FIELD_GLOBALS {
            material.extend_from_slice(name.as_bytes());
            material.push(b',');
        }
        material.push(0);
        material.extend_from_slice(super::ENGINE_COMPILER_OPTIONS_DESCRIPTOR.as_bytes());
        material.push(0);
        if let Ok(bc) = super::compiler().compile(PROBE) {
            material.extend_from_slice(&(bc.len() as u32).to_le_bytes());
            material.extend_from_slice(&bc);
        }
        material.push(0xff);
        if let Ok(bc) = super::loadmodule_compiler().compile(PROBE) {
            material.extend_from_slice(&(bc.len() as u32).to_le_bytes());
            material.extend_from_slice(&bc);
        }
        material.push(0xfe);
        if let Ok(bc) = super::engine_compiler().compile(PROBE) {
            material.extend_from_slice(&(bc.len() as u32).to_le_bytes());
            material.extend_from_slice(&bc);
        }
        let digest = sha256(&material);
        let tag = format!("v{FORMAT_VERSION}-{}", hex8(&digest));
        (digest, tag)
    })
}

pub fn for_state_dir(state_dir: &Path) -> Option<Arc<Store>> {
    if !enabled() {
        return None;
    }
    if let Some((primary_path, primary)) = PRIMARY_STORE.get() {
        if primary_path == state_dir {
            return Some(primary.clone());
        }
    }
    let map = STORES.get_or_init(|| RwLock::new(FxHashMap::default()));
    if let Some(found) = map.read().ok().and_then(|m| m.get(state_dir).cloned()) {
        return Some(found);
    }
    let (abi, tag) = abi_info();
    let versioned = state_dir.join("module-store").join(tag);
    let created = Store::open_at(versioned, *abi);
    let _ = PRIMARY_STORE.set((state_dir.to_path_buf(), created.clone()));
    if let Ok(mut guard) = map.write() {
        let entry = guard.entry(state_dir.to_path_buf()).or_insert_with(|| created.clone());
        return Some(entry.clone());
    }
    Some(created)
}

/// The store of data derived from input files that is not compiled code (an animation file's decoded clip: [`KIND_CLIP`]),
/// in the state folder's `folder`, one per `identity` (what decides the derived data's content and layout: a build whose
/// derivation differs keeps its own). Apart from the module store, whose builds read its records; flushed with it
/// ([`flush_all`]).
pub fn derived_store(state_dir: &Path, folder: &str, identity: &str) -> Option<Arc<Store>> {
    if !enabled() {
        return None;
    }
    let abi = sha256(identity.as_bytes());
    let versioned = state_dir.join(folder).join(format!("v{FORMAT_VERSION}-{}", hex8(&abi)));
    let map = STORES.get_or_init(|| RwLock::new(FxHashMap::default()));
    if let Some(found) = map.read().ok().and_then(|m| m.get(&versioned).cloned()) {
        return Some(found);
    }
    let created = Store::open_at(versioned.clone(), abi);
    match map.write() {
        Ok(mut guard) => Some(guard.entry(versioned).or_insert(created).clone()),
        Err(_) => Some(created),
    }
}

pub(crate) fn default_store() -> Option<Arc<Store>> {
    for_repo(&crate::default_repo())
}

pub fn for_engine(engine: &crate::Engine) -> Option<Arc<Store>> {
    for_repo(&engine.options.repo)
}

/// The store of the state folder a run of `repo` keeps (an engine's options name its repo)
pub(crate) fn for_repo(repo: &Path) -> Option<Arc<Store>> {
    if !enabled() {
        return None;
    }
    let state = crate::try_state_dir(repo).ok()?;
    for_state_dir(&state)
}

fn for_each_store(mut f: impl FnMut(&Store)) {
    if let Some((_, primary)) = PRIMARY_STORE.get() {
        f(primary);
    }
    if let Some(map) = STORES.get() {
        let list: Vec<Arc<Store>> = map.read().map(|m| m.values().cloned().collect()).unwrap_or_default();
        for store in list {
            f(&store);
        }
    }
}

pub fn flush_all() {
    // (between the jobs of an in-process `r-engine run --batch`, whose worker threads share one Store, or of a long-lived
    // worker: publish when no other thread or process is publishing, and leave the rest to a later job's end or to
    // the final flush; a one-shot run waits, its exit is next)
    if SUPPRESS_PER_RUN_FLUSH.load(Ordering::Relaxed) || DEFERRED_FLUSH.load(Ordering::Relaxed) {
        for_each_store(|store| store.flush_deferred());
    } else {
        for_each_store(|store| store.flush());
    }
}

pub fn flush_all_now() {
    for_each_store(|store| store.flush());
}

/// Content hash key for a source buffer and artifact kind.
#[inline]
pub fn key_for(kind: u8, source: &[u8]) -> EntryKey {
    EntryKey { kind, hash: sha256(source), source_len: source.len() as u64 }
}

/// SHA-256 digest of `bytes`. Uses `sha2` when feature `bundles` is enabled and a matching
/// pure-Rust implementation otherwise, keeping zero extra dependencies.
#[cfg(feature = "bundles")]
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

#[cfg(not(feature = "bundles"))]
pub(crate) fn sha256(bytes: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity((bytes.len() + 9).div_ceil(64) * 64);
    padded.extend_from_slice(bytes);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    let mut w = [0u32; 64];
    for chunk in padded.chunks_exact(64) {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn hex8(bytes: &[u8; 32]) -> String {
    let mut out = String::with_capacity(16);
    for b in &bytes[..8] {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

// --------------------------------------------------------------------------- Compact Binary JSON

fn write_varint(out: &mut Vec<u8>, mut value: usize) {
    while value >= 0x80 {
        out.push(((value & 0x7f) as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

#[inline]
fn read_varint_checked(bytes: &[u8], pos: &mut usize) -> Option<usize> {
    let mut result = 0usize;
    let mut shift = 0u32;
    loop {
        let byte = *bytes.get(*pos)?;
        *pos += 1;
        if shift >= usize::BITS {
            return None;
        }
        result |= ((byte & 0x7f) as usize) << shift;
        if byte & 0x80 == 0 {
            return Some(result);
        }
        shift += 7;
    }
}

#[inline]
unsafe fn read_varint_unchecked(bytes: &[u8], pos: &mut usize) -> usize {
    let mut result = 0usize;
    let mut shift = 0u32;
    loop {
        let byte = unsafe { *bytes.get_unchecked(*pos) };
        *pos += 1;
        result |= ((byte & 0x7f) as usize) << shift;
        if byte & 0x80 == 0 {
            return result;
        }
        shift += 7;
    }
}

/// Encodes a parsed `serde_json::Value` into a compact, sequential binary representation preserving
/// exact key order (`BTreeMap`), float bits and nulls ([`bjson_to_json`] gives the value back).
pub fn encode_bjson(value: &serde_json::Value) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    out.extend_from_slice(BJSON_MAGIC);
    encode_bjson_value(value, &mut out);
    out
}

fn encode_bjson_value(value: &serde_json::Value, out: &mut Vec<u8>) {
    match value {
        serde_json::Value::Null => out.push(TAG_NULL),
        serde_json::Value::Bool(false) => out.push(TAG_FALSE),
        serde_json::Value::Bool(true) => out.push(TAG_TRUE),
        serde_json::Value::Number(num) => {
            out.push(TAG_NUMBER);
            out.extend_from_slice(&num.as_f64().unwrap_or(0.0).to_le_bytes());
        }
        serde_json::Value::String(text) => {
            out.push(TAG_STRING);
            write_varint(out, text.len());
            out.extend_from_slice(text.as_bytes());
        }
        serde_json::Value::Array(items) => {
            out.push(TAG_ARRAY);
            write_varint(out, items.len());
            for item in items {
                encode_bjson_value(item, out);
            }
        }
        serde_json::Value::Object(entries) => {
            out.push(TAG_OBJECT);
            write_varint(out, entries.len());
            for (key, item) in entries {
                write_varint(out, key.len());
                out.extend_from_slice(key.as_bytes());
                encode_bjson_value(item, out);
            }
        }
    }
}

/// Validates a `BinaryJson` buffer once (magic, bounds, exact trailing length, and max depth) so
/// subsequent raw C-API decodes are guaranteed memory-safe without per-byte error paths.
pub fn validate_bjson(bytes: &[u8]) -> bool {
    if bytes.len() < BJSON_MAGIC.len() || &bytes[..4] != BJSON_MAGIC {
        return false;
    }
    let mut pos = 4;
    validate_bjson_node(bytes, &mut pos, 0) && pos == bytes.len()
}

fn validate_bjson_node(bytes: &[u8], pos: &mut usize, depth: usize) -> bool {
    if depth > MAX_JSON_DEPTH {
        return false;
    }
    let Some(&tag) = bytes.get(*pos) else { return false };
    *pos += 1;
    match tag {
        TAG_NULL | TAG_FALSE | TAG_TRUE => true,
        TAG_NUMBER => {
            let Some(next) = pos.checked_add(8) else { return false };
            if next > bytes.len() {
                return false;
            }
            *pos = next;
            true
        }
        TAG_STRING => {
            let Some(len) = read_varint_checked(bytes, pos) else { return false };
            let Some(next) = pos.checked_add(len) else { return false };
            if next > bytes.len() {
                return false;
            }
            *pos = next;
            true
        }
        TAG_ARRAY => {
            let Some(len) = read_varint_checked(bytes, pos) else { return false };
            for _ in 0..len {
                if !validate_bjson_node(bytes, pos, depth + 1) {
                    return false;
                }
            }
            true
        }
        TAG_OBJECT => {
            let Some(count) = read_varint_checked(bytes, pos) else { return false };
            for _ in 0..count {
                let Some(klen) = read_varint_checked(bytes, pos) else { return false };
                let Some(next) = pos.checked_add(klen) else { return false };
                if next > bytes.len() {
                    return false;
                }
                *pos = next;
                if !validate_bjson_node(bytes, pos, depth + 1) {
                    return false;
                }
            }
            true
        }
        _ => false,
    }
}

/// Decodes a validated `BinaryJson` slice directly onto the Luau C stack in a single `exec_raw`
/// call, producing fresh mutable Luau tables with zero intermediate `mlua` registry refs.
pub fn bjson_to_lua(lua: &Lua, bytes: &[u8]) -> Result<LuaValue, String> {
    if bytes.len() < 4 || &bytes[..4] != BJSON_MAGIC {
        return Err("invalid binary JSON payload".into());
    }
    // SAFETY: `bytes` was verified by `validate_bjson` before entering the store or cache.
    unsafe {
        lua.exec_raw::<LuaValue>((), |state| {
            let mut pos = 4usize;
            push_bjson_node(state, bytes, &mut pos);
        })
    }
    .map_err(|error| error.to_string())
}

unsafe fn push_bjson_node(state: *mut ffi::lua_State, bytes: &[u8], pos: &mut usize) {
    unsafe {
        let tag = *bytes.get_unchecked(*pos);
        *pos += 1;
        match tag {
            TAG_NULL => ffi::lua_pushnil(state),
            TAG_FALSE => ffi::lua_pushboolean(state, 0),
            TAG_TRUE => ffi::lua_pushboolean(state, 1),
            TAG_NUMBER => {
                let ptr = bytes.as_ptr().add(*pos);
                *pos += 8;
                let mut raw = [0u8; 8];
                std::ptr::copy_nonoverlapping(ptr, raw.as_mut_ptr(), 8);
                ffi::lua_pushnumber(state, f64::from_le_bytes(raw));
            }
            TAG_STRING => {
                let len = read_varint_unchecked(bytes, pos);
                let ptr = bytes.as_ptr().add(*pos) as *const c_char;
                *pos += len;
                ffi::lua_pushlstring_(state, ptr, len);
            }
            TAG_ARRAY => {
                ffi::lua_rawcheckstack(state, 4);
                let len = read_varint_unchecked(bytes, pos);
                ffi::lua_createtable(state, len.min(c_int::MAX as usize) as c_int, 0);
                for index in 0..len {
                    if *bytes.get_unchecked(*pos) == TAG_NULL {
                        *pos += 1;
                    } else {
                        push_bjson_node(state, bytes, pos);
                        ffi::lua_rawseti_(state, -2, (index + 1) as c_int);
                    }
                }
            }
            TAG_OBJECT => {
                ffi::lua_rawcheckstack(state, 4);
                let count = read_varint_unchecked(bytes, pos);
                ffi::lua_createtable(state, 0, count.min(c_int::MAX as usize) as c_int);
                for _ in 0..count {
                    let klen = read_varint_unchecked(bytes, pos);
                    let kptr = bytes.as_ptr().add(*pos) as *const c_char;
                    *pos += klen;
                    if *bytes.get_unchecked(*pos) == TAG_NULL {
                        *pos += 1;
                        continue;
                    }
                    ffi::lua_pushlstring_(state, kptr, klen);
                    push_bjson_node(state, bytes, pos);
                    ffi::lua_rawset(state, -3);
                }
            }
            _ => ffi::lua_pushnil(state),
        }
    }
}

/// The value a validated `BinaryJson` slice was encoded from ([`encode_bjson`]; each number as the double it is in Luau)
pub fn bjson_to_json(bytes: &[u8]) -> serde_json::Value {
    bjson_node_to_json(bytes, &mut 4)
}

fn bjson_node_to_json(bytes: &[u8], pos: &mut usize) -> serde_json::Value {
    let length = |pos: &mut usize| read_varint_checked(bytes, pos).unwrap_or_default();
    let text = |pos: &mut usize| {
        let length = length(pos);
        *pos += length;
        String::from_utf8_lossy(&bytes[*pos - length..*pos]).into_owned()
    };
    let tag = bytes[*pos];
    *pos += 1;
    match tag {
        TAG_FALSE => serde_json::Value::Bool(false),
        TAG_TRUE => serde_json::Value::Bool(true),
        TAG_NUMBER => {
            *pos += 8;
            let bits: [u8; 8] = bytes[*pos - 8..*pos].try_into().unwrap_or_default();
            serde_json::Number::from_f64(f64::from_le_bytes(bits)).map_or(serde_json::Value::Null, serde_json::Value::Number)
        }
        TAG_STRING => serde_json::Value::String(text(pos)),
        TAG_ARRAY => serde_json::Value::Array((0..length(pos)).map(|_| bjson_node_to_json(bytes, pos)).collect()),
        TAG_OBJECT => serde_json::Value::Object(
            (0..length(pos))
                .map(|_| {
                    let key = text(pos);
                    (key, bjson_node_to_json(bytes, pos))
                })
                .collect(),
        ),
        _ => serde_json::Value::Null,
    }
}

/// Direct raw C-API converter from `serde_json::Value` to a fresh Luau value (no intermediate mlua
/// ref churn for nested tables/strings).
pub(crate) fn serde_json_to_lua(lua: &Lua, value: &serde_json::Value) -> Result<LuaValue, String> {
    unsafe {
        lua.exec_raw::<LuaValue>((), |state| {
            push_serde_json_node(state, value);
        })
    }
    .map_err(|error| error.to_string())
}

unsafe fn push_serde_json_node(state: *mut ffi::lua_State, value: &serde_json::Value) {
    unsafe {
        match value {
            serde_json::Value::Null => ffi::lua_pushnil(state),
            serde_json::Value::Bool(flag) => ffi::lua_pushboolean(state, c_int::from(*flag)),
            serde_json::Value::Number(num) => ffi::lua_pushnumber(state, num.as_f64().unwrap_or(0.0)),
            serde_json::Value::String(text) => ffi::lua_pushlstring_(state, text.as_ptr() as *const c_char, text.len()),
            serde_json::Value::Array(items) => {
                ffi::lua_rawcheckstack(state, 4);
                ffi::lua_createtable(state, items.len().min(c_int::MAX as usize) as c_int, 0);
                for (index, item) in items.iter().enumerate() {
                    if !item.is_null() {
                        push_serde_json_node(state, item);
                        ffi::lua_rawseti_(state, -2, (index + 1) as c_int);
                    }
                }
            }
            serde_json::Value::Object(entries) => {
                ffi::lua_rawcheckstack(state, 4);
                ffi::lua_createtable(state, 0, entries.len().min(c_int::MAX as usize) as c_int);
                for (key, item) in entries {
                    if !item.is_null() {
                        ffi::lua_pushlstring_(state, key.as_ptr() as *const c_char, key.len());
                        push_serde_json_node(state, item);
                        ffi::lua_rawset(state, -3);
                    }
                }
            }
        }
    }
}
