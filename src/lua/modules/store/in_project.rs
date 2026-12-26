//! What the crate `project` has of `lua::modules::store`, which itself is in `kinds`

use super::*;
use std::ops::Deref;
use std::sync::Arc;

/// Backing storage for bytes read out of the store (either a read-only OS file mapping or heap).
#[doc(hidden)]
pub enum PackBacking {
    Mapped(Arc<Mapping>),
    Owned(Arc<[u8]>),
}

impl PackBacking {
    #[inline]
    #[doc(hidden)]
    pub fn bytes(&self) -> &[u8] {
        match self {
            PackBacking::Mapped(mapping) => mapping.bytes(),
            PackBacking::Owned(bytes) => bytes,
        }
    }
}

/// A cheap-to-clone immutable byte slice pointing either directly into a shared read-only OS file
/// mapping (zero private RAM, zero copy) or an in-memory `Arc<[u8]>`.
#[derive(Clone)]
#[doc(hidden)]
pub struct StoredBytes {
    #[doc(hidden)]
    pub backing: Arc<PackBacking>,
    #[doc(hidden)]
    pub start: usize,
    #[doc(hidden)]
    pub end: usize,
}

impl StoredBytes {
    #[doc(hidden)]
    pub fn owned(bytes: Arc<[u8]>) -> Self {
        let end = bytes.len();
        Self { backing: Arc::new(PackBacking::Owned(bytes)), start: 0, end }
    }

    pub(crate) fn mapped(backing: Arc<PackBacking>, start: usize, end: usize) -> Self {
        debug_assert!(start <= end && end <= backing.bytes().len());
        Self { backing, start, end }
    }

    #[doc(hidden)]
    pub fn from_vec(bytes: Vec<u8>) -> Self {
        Self::owned(Arc::from(bytes.into_boxed_slice()))
    }

    #[inline]
    #[doc(hidden)]
    pub fn as_slice(&self) -> &[u8] {
        &self.backing.bytes()[self.start..self.end]
    }

    #[inline]
    #[doc(hidden)]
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

/// A payload's checksum, kept in its record: 64 bits over its bytes, word by word (a payload that reads otherwise, such as a
/// zero-filled run of pages, fails it). Fixed here rather than borrowed from a hasher crate, so a dependency update never
/// changes what a pack on disk means.
#[doc(hidden)]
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
