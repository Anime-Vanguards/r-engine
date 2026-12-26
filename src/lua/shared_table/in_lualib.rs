//! What the crate `lualib` has of `lua::shared_table`, which itself is in `lualib`

use super::*;
use std::rc::Rc;

/// Methods of `Entries` that need what only this crate and those above it have
#[doc(hidden)]
pub trait EntriesInLualib: ::core::marker::Sized {
    /// The value at `key`, the search counted in `work`.
    fn get(&self, key: KeyRef, work: &mut Work) -> Option<&Stored>;
    /// The value at `key` and its place in a list past the trie's last level when it is in one ([`Trie::locate`]), the search
    /// counted in `work`.
    fn locate(&self, key: KeyRef, work: &mut Work) -> Option<(&Stored, Option<usize>)>;
    /// Puts `value` over the entry at `key` that [`Entries::locate`] found, `found` its place in a list: the list is not searched
    /// again. What it did is counted in `work` as [`Entries::set`] counts it.
    fn replace(&mut self, key: KeyRef, value: Stored, found: Option<usize>, work: &mut Work) -> Option<Stored>;
    /// Sets the entry at `key` (None removes it): the value it replaces, for the caller to drop once it has let go of the
    /// entries, what it did counted in `work` ([`Trie::insert`]).
    fn set(&mut self, key: KeyRef, value: Option<Stored>, work: &mut Work) -> Option<Stored>;
}

impl EntriesInLualib for Entries {
    fn get(&self, key: KeyRef, work: &mut Work) -> Option<&Stored> {
        self.locate(key, work).map(|(value, _)| value)
    }

    fn locate(&self, key: KeyRef, work: &mut Work) -> Option<(&Stored, Option<usize>)> {
        match key {
            KeyRef::Number(n) => self.numbers.locate(&n, u64::from(n), work),
            KeyRef::String(bytes, bits) => self.strings.locate(bytes, bits, work),
        }
    }

    fn replace(&mut self, key: KeyRef, value: Stored, found: Option<usize>, work: &mut Work) -> Option<Stored> {
        match key {
            KeyRef::Number(n) => self.numbers.insert_at(&n, u64::from(n), value, found, work),
            KeyRef::String(bytes, bits) => self.strings.insert_at(bytes, bits, value, found, work),
        }
    }

    fn set(&mut self, key: KeyRef, value: Option<Stored>, work: &mut Work) -> Option<Stored> {
        match (key, value) {
            (KeyRef::Number(n), Some(value)) => self.numbers.insert(&n, u64::from(n), value, work),
            (KeyRef::String(bytes, bits), Some(value)) => self.strings.insert(bytes, bits, value, work),
            (KeyRef::Number(n), None) => self.numbers.remove(&n, u64::from(n), work),
            (KeyRef::String(bytes, bits), None) => self.strings.remove(bytes, bits, work),
        }
    }
}

/// Methods of `Trie` that need what only this crate and those above it have
#[doc(hidden)]
pub trait TrieInLualib<K: TrieKey>: ::core::marker::Sized {
    /// The value at `key`, whose bits are `bits`: a slot's key compared once, a list searched from the front (counted).
    fn get(&self, key: &K::Ref, bits: u64, work: &mut Work) -> Option<&Stored>;
    /// The value at `key`, whose bits are `bits`, and its place in a list past the last level when it is in one (None at a
    /// slot): a slot's key compared once, a list searched from the front (counted).
    fn locate(&self, key: &K::Ref, bits: u64, work: &mut Work) -> Option<(&Stored, Option<usize>)>;
    /// Puts `value` at `key`, whose bits are `bits`: the value it replaces. `work` counts the nodes on its path that another
    /// trie shared, which it copied first, a list's search and rebuild, and the key's bytes when it adds it (the one copy).
    fn insert(&mut self, key: &K::Ref, bits: u64, value: Stored, work: &mut Work) -> Option<Stored>;
    /// [`Trie::insert`], `found` the key's place in a list when [`Trie::locate`] found it there, so the list is not searched
    /// again.
    fn insert_at(
        &mut self,
        key: &K::Ref,
        bits: u64,
        value: Stored,
        found: Option<usize>,
        work: &mut Work,
    ) -> Option<Stored>;
    /// Takes `key` out: its value, counting what it did as [`Trie::insert`] does. Nothing is copied for a key the trie does not
    /// hold: it is looked for first (counted), and a key in a list is taken out at the place found, the list searched once.
    fn remove(&mut self, key: &K::Ref, bits: u64, work: &mut Work) -> Option<Stored>;
}

impl<K: TrieKey> TrieInLualib<K> for Trie<K> {
    fn get(&self, key: &K::Ref, bits: u64, work: &mut Work) -> Option<&Stored> {
        self.locate(key, bits, work).map(|(value, _)| value)
    }

    fn locate(&self, key: &K::Ref, bits: u64, work: &mut Work) -> Option<(&Stored, Option<usize>)> {
        let mut node = self.root.as_deref()?;
        let mut level = 0;
        loop {
            let Some(slot) = K::slot(bits, level) else {
                return find(&node.entries, key, work).map(|at| (&node.entries[at].1, Some(at)));
            };
            let bit = 1 << slot;
            if node.entry_slots & bit != 0 {
                let (other, value) = &node.entries[below(node.entry_slots, bit)];
                return K::compare(other.view(), key).0.then_some((value, None));
            }
            if node.node_slots & bit == 0 {
                return None;
            }
            node = &node.nodes[below(node.node_slots, bit)];
            level += 1;
        }
    }

    fn insert(&mut self, key: &K::Ref, bits: u64, value: Stored, work: &mut Work) -> Option<Stored> {
        self.insert_at(key, bits, value, None, work)
    }

    fn insert_at(&mut self, key: &K::Ref, bits: u64, value: Stored, found: Option<usize>, work: &mut Work) -> Option<Stored> {
        let old = insert(self.root.get_or_insert_with(Rc::default), key, bits, value, 0, found, work);
        if old.is_none() {
            self.len += 1;
        }
        old
    }

    fn remove(&mut self, key: &K::Ref, bits: u64, work: &mut Work) -> Option<Stored> {
        let found = self.locate(key, bits, work)?.1;
        let old = remove(self.root.as_mut()?, key, bits, 0, found, work)?;
        self.len -= 1;
        if self.len == 0 {
            self.root = None;
        }
        Some(old)
    }
}
