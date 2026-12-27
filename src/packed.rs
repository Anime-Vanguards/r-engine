//! Texts a process keeps for later, packed (zstd): the harnesses of a `run --batch`'s jobs until each one's turn, and its
//! finished jobs' results until the batch prints them all. The harnesses of a parity set are 17 MB and its results 12, which
//! stood as JSON trees at ten times that; packed they are 1 and 3.
//!
//! `R_ENGINE_PACK_BATCH=0` leaves them as they are (and a batch's workers keep their freed pages: record/run.rs).

use std::sync::Arc;

/// Whether a batch packs what it keeps and hands its jobs' freed pages back (`R_ENGINE_PACK_BATCH` is not 0)
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("R_ENGINE_PACK_BATCH").is_none_or(|value| value != "0"))
}

/// How long a worker keeps its jobs' freed pages at least ([`hand_back`])
const HAND_BACK_EVERY: std::time::Duration = std::time::Duration::from_millis(500);

/// After a job of a batch: hands this worker's freed pages back to the system unless it did within the last
/// [`HAND_BACK_EVERY`], and says whether it did. A job that took longer than that, as the large ones do, is followed by one
/// at once; after each of a thousand jobs of a few milliseconds it took 4 to 8 % of the batch's processor time.
pub fn hand_back() -> bool {
    thread_local! {
        static LAST: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
    }
    let due = on() && LAST.get().is_none_or(|last| last.elapsed() >= HAND_BACK_EVERY);
    if due {
        crate::alloc::collect();
        LAST.set(Some(std::time::Instant::now()));
    }
    due
}

/// A text, packed unless that would not make it smaller
#[derive(Clone, Debug)]
pub struct Packed {
    bytes: Box<[u8]>,
    /// The text's length when it is packed
    packed: Option<usize>,
    /// The text it was packed against ([`Packer`])
    like: Option<Arc<[u8]>>,
}

impl Packed {
    /// `text` by itself
    pub fn of(text: &str) -> Packed {
        let packed = on().then(|| zstd::bulk::compress(text.as_bytes(), 1).ok()).flatten();
        Packed::smaller(text, packed, None)
    }

    fn smaller(text: &str, packed: Option<Vec<u8>>, like: Option<Arc<[u8]>>) -> Packed {
        match packed.filter(|packed| packed.len() < text.len()) {
            Some(packed) => Packed { bytes: packed.into_boxed_slice(), packed: Some(text.len()), like },
            None => Packed { bytes: text.as_bytes().into(), packed: None, like: None },
        }
    }

    /// The text again
    pub fn text(&self) -> String {
        let bytes = match self.packed {
            None => self.bytes.to_vec(),
            Some(len) => match &self.like {
                None => zstd::bulk::decompress(&self.bytes, len),
                Some(like) => zstd::bulk::Decompressor::with_dictionary(like).and_then(|mut unpack| unpack.decompress(&self.bytes, len)),
            }
            .expect("a text packed by this process"),
        };
        String::from_utf8(bytes).expect("a text packed by this process")
    }

    /// The bytes it takes
    pub fn size(&self) -> usize {
        self.bytes.len()
    }
}

/// Packs texts that are much alike (the harnesses of a set of probes start with the same thousand lines), each against the first
#[derive(Default)]
pub struct Packer {
    first: Option<(Arc<[u8]>, zstd::bulk::Compressor<'static>)>,
}

impl Packer {
    pub fn pack(&mut self, text: &str) -> Packed {
        if !on() {
            return Packed::of(text);
        }
        if let Some((like, packer)) = &mut self.first {
            let packed = packer.compress(text.as_bytes()).ok();
            return Packed::smaller(text, packed, Some(like.clone()));
        }
        // (a dictionary of less than 8 bytes is none)
        if text.len() >= 8
            && let Ok(packer) = zstd::bulk::Compressor::with_dictionary(1, text.as_bytes())
        {
            self.first = Some((text.as_bytes().into(), packer));
        }
        Packed::of(text)
    }
}
