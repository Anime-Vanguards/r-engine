#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use rustc_hash::{FxHashMap, FxHashSet};

use super::*;

/// A key as the tests name it, owned (a string's bytes hashed when it is looked for).
#[derive(Clone, Debug)]
enum Key {
    Number(u32),
    String(Rc<[u8]>),
}

impl Key {
    fn view(&self) -> KeyRef<'_> {
        match self {
            Key::Number(n) => KeyRef::Number(*n),
            Key::String(s) => KeyRef::String(s, fnv1a(s)),
        }
    }
}

trait EntriesByKey {
    fn put(&mut self, key: Key, value: Option<Stored>) -> (Option<Stored>, usize);
    fn at(&self, key: &Key) -> Option<&Stored>;
    fn ordered(&self) -> Vec<(Key, Stored)>;
}

impl EntriesByKey for Entries {
    /// [`Entries::set`] by a test's key: the value replaced, and the nodes copied because another copy shared them.
    fn put(&mut self, key: Key, value: Option<Stored>) -> (Option<Stored>, usize) {
        let mut work = Work::default();
        let replaced = self.set(key.view(), value, &mut work);
        (replaced, work.copied)
    }

    fn at(&self, key: &Key) -> Option<&Stored> {
        self.get(key.view(), &mut Work::default())
    }

    /// The entries in the order a loop walks them.
    fn ordered(&self) -> Vec<(Key, Stored)> {
        let numbers = Cursor::new(&self.numbers).map(|(n, value)| (Key::Number(n), value));
        numbers.chain(Cursor::new(&self.strings).map(|(s, value)| (Key::String(s), value))).collect()
    }
}

/// A key with few bits, to make keys whose bits are all equal: its first byte is its bits (a slot of 5 bits, then one of 3,
/// then a list), its second tells keys of equal bits apart.
#[derive(Clone, PartialEq, Debug)]
struct Tiny(u8, u8);

impl TrieKey for Tiny {
    type Ref = Tiny;
    const IN_ORDER: bool = false;
    fn view(&self) -> &Tiny {
        self
    }
    fn make(key: &Tiny) -> Tiny {
        key.clone()
    }
    fn bytes(_: &Tiny) -> usize {
        0
    }
    fn bits(&self) -> u64 {
        u64::from(self.0)
    }
    fn slot(bits: u64, level: u32) -> Option<u32> {
        match level {
            0 => Some(bits as u32 & 31),
            1 => Some((bits >> 5) as u32 & 7),
            _ => None,
        }
    }
    fn compare(a: &Tiny, b: &Tiny) -> (bool, usize) {
        COMPARED.set(COMPARED.get() + 1);
        (a == b, 0)
    }
}

thread_local! {
    /// How many times [`Tiny`] keys were compared
    static COMPARED: Cell<usize> = const { Cell::new(0) };
}

trait TrieOfTiny {
    fn put(&mut self, key: Tiny, value: Stored) -> Option<Stored>;
    fn take(&mut self, key: &Tiny) -> Option<Stored>;
    fn at(&self, key: &Tiny) -> Option<&Stored>;
    fn keys(&self) -> Vec<Tiny>;
}

impl TrieOfTiny for Trie<Tiny> {
    fn put(&mut self, key: Tiny, value: Stored) -> Option<Stored> {
        let bits = key.bits();
        self.insert(&key, bits, value, &mut Work::default())
    }

    fn take(&mut self, key: &Tiny) -> Option<Stored> {
        self.remove(key, key.bits(), &mut Work::default())
    }

    fn at(&self, key: &Tiny) -> Option<&Stored> {
        self.get(key, key.bits(), &mut Work::default())
    }

    fn keys(&self) -> Vec<Tiny> {
        Cursor::new(self).map(|(key, _)| key).collect()
    }
}

/// The order Roblox walks string keys, worked out from the keys alone (measured: [`TrieKey`] for strings): sorted by their
/// slot level by level, a level's lone keys before its groups. The trie must walk in this order after any writes.
fn string_order(keys: Vec<&[u8]>) -> Vec<&[u8]> {
    fn group_order<'a>(group: &mut [(u64, &'a [u8])], level: u32, order: &mut Vec<&'a [u8]>) {
        if group.len() <= 1 || level * 5 >= 64 {
            crate::sort::by(group, |a, b| a.1.cmp(b.1));
            order.extend(group.iter().map(|(_, key)| *key));
            return;
        }
        let slot = |hash: u64| (hash >> (5 * level)) & 31;
        crate::sort::by_key(group, |(hash, _)| slot(*hash));
        let mut groups = Vec::new();
        let mut start = 0;
        while start < group.len() {
            let at = slot(group[start].0);
            let end = start + group[start..].iter().take_while(|(hash, _)| slot(*hash) == at).count();
            if end - start == 1 {
                order.push(group[start].1);
            } else {
                groups.push(start..end);
            }
            start = end;
        }
        for range in groups {
            group_order(&mut group[range], level + 1, order);
        }
    }
    let mut hashed: Vec<(u64, &[u8])> = keys.into_iter().map(|key| (fnv1a(key), key)).collect();
    let mut order = Vec::new();
    group_order(&mut hashed, 0, &mut order);
    order
}

fn number(stored: Option<&Stored>) -> Option<f64> {
    match stored {
        Some(Stored::Number(n)) => Some(*n),
        _ => None,
    }
}

fn checked(entries: &Entries, numbers: &FxHashMap<u32, f64>, strings: &FxHashMap<Vec<u8>, f64>) {
    assert_eq!((entries.numbers.len, entries.strings.len), (numbers.len(), strings.len()));
    for (n, value) in numbers {
        assert_eq!(number(entries.at(&Key::Number(*n))), Some(*value));
    }
    for (s, value) in strings {
        assert_eq!(number(entries.at(&Key::String(s.as_slice().into()))), Some(*value));
    }
    let ordered = entries.ordered();
    let walked_numbers: Vec<u32> = ordered.iter().filter_map(|(key, _)| if let Key::Number(n) = key { Some(*n) } else { None }).collect();
    let walked_strings: Vec<&[u8]> = ordered.iter().filter_map(|(key, _)| if let Key::String(s) = key { Some(&**s) } else { None }).collect();
    let mut expected_numbers: Vec<u32> = numbers.keys().copied().collect();
    crate::sort::ord(&mut expected_numbers);
    assert_eq!(walked_numbers, expected_numbers);
    assert_eq!(walked_strings, string_order(strings.keys().map(Vec::as_slice).collect()));
}

/// The trie holds what was written and walks in Roblox's order (the integers ascending, the strings as the keys alone give
/// it), after any order of writes, overwrites and removals.
#[test]
fn the_trie_walks_in_robloxs_order_after_any_writes() {
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut entries = Entries::default();
    let (mut numbers, mut strings) = (FxHashMap::default(), FxHashMap::default());
    for step in 0..20_000u32 {
        let roll = next();
        let value = f64::from(step);
        let remove = roll % 3 == 0;
        if roll & 16 == 0 {
            let key = format!("k{}", (roll >> 8) % 3000).into_bytes();
            if remove {
                entries.put(Key::String(key.as_slice().into()), None);
                strings.remove(&key);
            } else {
                entries.put(Key::String(key.as_slice().into()), Some(Stored::Number(value)));
                strings.insert(key, value);
            }
        } else {
            // (small integers, and ones spread over the whole range)
            let key = if roll & 32 == 0 { ((roll >> 8) % 3000) as u32 } else { (roll >> 32) as u32 };
            if remove {
                entries.put(Key::Number(key), None);
                numbers.remove(&key);
            } else {
                entries.put(Key::Number(key), Some(Stored::Number(value)));
                numbers.insert(key, value);
            }
        }
        if step % 2500 == 0 {
            checked(&entries, &numbers, &strings);
        }
    }
    checked(&entries, &numbers, &strings);
    // emptied one key at a time, it ends as it began
    for key in numbers.keys().copied().collect::<Vec<_>>() {
        entries.put(Key::Number(key), None);
    }
    for key in strings.keys().cloned().collect::<Vec<_>>() {
        entries.put(Key::String(key.as_slice().into()), None);
    }
    assert!(entries.numbers.root.is_none() && entries.strings.root.is_none() && entries.len() == 0);
}

fn nodes<K>(trie: &Trie<K>, out: &mut Vec<*const ()>) {
    let mut pending: Vec<&Rc<Node<K>>> = trie.root.iter().collect();
    while let Some(node) = pending.pop() {
        out.push(Rc::as_ptr(node).cast());
        pending.extend(&node.nodes);
    }
}

fn all_nodes(entries: &Entries) -> Vec<*const ()> {
    let mut out = Vec::new();
    nodes(&entries.numbers, &mut out);
    nodes(&entries.strings, &mut out);
    out
}

/// A shallow copy shares every node of its table's trie; a write to it then copies only the nodes on the key's path, and
/// the table it was made from keeps its own entries.
#[test]
fn a_copy_shares_the_trie_and_a_write_copies_only_its_path() {
    let mut entries = Entries::default();
    for n in 0..10_000u32 {
        entries.put(Key::Number(n), Some(Stored::Number(f64::from(n))));
        entries.put(Key::String(format!("k{n}").into_bytes().into()), Some(Stored::Number(f64::from(n))));
    }
    let original = Shared::new(entries, false);
    let copied = Shared::new(original.entries.borrow().clone(), true);
    assert_eq!(all_nodes(&original.entries.borrow()), all_nodes(&copied.entries.borrow()));
    let (_, first) = copied.entries.borrow_mut().put(Key::Number(0), Some(Stored::Boolean(true)));
    let (_, again) = copied.entries.borrow_mut().put(Key::Number(1), Some(Stored::Boolean(true)));
    let (_, removed) = copied.entries.borrow_mut().put(Key::String(b"k0"[..].into()), None);
    // (each write counts the shared nodes it copied: none the second time down the same path)
    assert!(first >= 2 && again == 0 && removed >= 1, "{first} {again} {removed}");
    let shared: FxHashSet<*const ()> = all_nodes(&original.entries.borrow()).into_iter().collect();
    let fresh = all_nodes(&copied.entries.borrow()).into_iter().filter(|node| !shared.contains(node)).count();
    // (at most one node a level on each of the two paths: seven levels for integers, thirteen for strings)
    // (a removal may fold a subnode back into its parent: no more fresh nodes than the copies counted)
    assert!((2..=20).contains(&fresh) && first <= fresh && fresh <= first + removed, "{fresh} nodes copied");
    assert_eq!(number(original.entries.borrow().at(&Key::Number(0))), Some(0.0));
    assert_eq!(number(original.entries.borrow().at(&Key::String(b"k0"[..].into()))), Some(0.0));
    assert!(matches!(copied.entries.borrow().at(&Key::Number(0)), Some(Stored::Boolean(true))));
    assert_eq!(number(original.entries.borrow().at(&Key::Number(1))), Some(1.0));
    assert!(copied.entries.borrow().at(&Key::String(b"k0"[..].into())).is_none());
    assert_eq!((original.entries.borrow().len(), copied.entries.borrow().len()), (20_000, 19_999));
    assert_eq!(number(copied.entries.borrow().at(&Key::Number(2))), Some(2.0));
    assert!(copied.is_frozen() && !original.is_frozen());
}

fn store(lua: &Lua) -> Store {
    Store {
        pool: lua.create_table().unwrap(),
        released: Rc::default(),
        free: RefCell::default(),
        next: Cell::new(0),
        tables: RefCell::default(),
        tables_kept: Cell::new(1024),
        copy_proxy: RefCell::default(),
    }
}

/// A pooled value no SharedTable holds any more leaves the pool at the next read ([`load`] drains it), not only at the next
/// value pooled: a script that stops writing pooled values still gets their memory back.
#[test]
fn a_pooled_value_let_go_of_leaves_the_pool_at_the_next_read() {
    let lua = Lua::new();
    let store = store(&lua);
    let held = store.put(LuaValue::String(lua.create_string("held").unwrap()), 0.0).unwrap();
    let dropped = store.put(LuaValue::String(lua.create_string("dropped").unwrap()), 0.0).unwrap();
    let (held_id, dropped_id) = (held.id, dropped.id);
    drop(dropped);
    assert!(!store.pool.raw_get::<LuaValue>(dropped_id).unwrap().is_nil(), "kept until the pool is drained");
    store.drain().unwrap();
    assert!(store.pool.raw_get::<LuaValue>(dropped_id).unwrap().is_nil(), "let go of");
    assert!(!store.pool.raw_get::<LuaValue>(held_id).unwrap().is_nil(), "a value still held stays");
    assert_eq!(*store.free.borrow(), vec![dropped_id]);
}

/// A chain of 300,000 SharedTables, each holding the next, is deep-copied and let go of in a loop: a call nested once a link
/// would overflow the thread's stack.
#[test]
fn a_long_chain_is_copied_and_let_go_of_in_a_loop() {
    let lua = Lua::new();
    let store = store(&lua);
    let link: Rc<[u8]> = b"next"[..].into();
    let mut head = store.table(Entries::default(), false);
    for _ in 0..300_000 {
        let mut entries = Entries::default();
        entries.put(Key::String(link.clone()), Some(Stored::Shared(head)));
        head = store.table(entries, false);
    }
    let mut tally = Tally::default();
    let copied = copy(&store, &head, true, true, &mut tally, &mut bindable::Tally::default()).expect("under the guard");
    assert_eq!((tally.tables, tally.strings), (300_000, 300_000));
    let mut length = 0;
    let mut at = copied.clone();
    loop {
        assert!(at.is_frozen());
        let next = match at.entries.borrow().at(&Key::String(link.clone())) {
            Some(Stored::Shared(next)) => next.clone(),
            _ => break,
        };
        assert!(!Rc::ptr_eq(&next, &head));
        at = next;
        length += 1;
    }
    assert_eq!(length, 300_000);
    drop(at);
    drop(copied);
    drop(head);
}

/// A SharedTable that holds itself stays when nothing else does, as in Roblox, until the engine's end (its store's drop)
/// empties it, and it goes.
#[test]
fn the_engines_end_empties_a_table_that_holds_itself() {
    let lua = Lua::new();
    let store = store(&lua);
    let table = store.table(Entries::default(), false);
    table.entries.borrow_mut().put(Key::String(b"self"[..].into()), Some(Stored::Shared(table.clone())));
    table.entries.borrow_mut().put(Key::String(b"bytes"[..].into()), Some(Stored::Buffer(vec![0; 1 << 20].into())));
    let weak = Rc::downgrade(&table);
    drop(table);
    assert!(weak.upgrade().is_some());
    drop(store);
    assert!(weak.upgrade().is_none());
}

/// A conversion counts the bytes it makes, strings, string keys and buffers, against r-engine's guard on a copy, and raises the
/// guard's error past it (the count of values: `shared_table_conversions_stop_at_rees_guard_on_a_copy`).
#[test]
fn a_conversion_counts_its_bytes_against_rees_guard() {
    let engine = crate::Engine::new(crate::Options::default()).expect("engine");
    let lua = Lua::new();
    crate::lua::start(&lua, &engine).expect("start");
    let store = store(&lua);
    let convert = |table: &LuaTable, bytes: u64| {
        let mut conversion = Conversion::new(1);
        conversion.made.bytes = bytes;
        converted(&lua, &engine, &store, table, &mut conversion).map(|_| ())
    };
    let message = bindable::too_large(bindable::COPY_BYTES, "bytes");
    let fails = |result: Result<(), Flow>| matches!(result, Err(Flow::Error(error)) if error.message == message);
    let key: LuaTable = lua.load("return { abcd = true }").eval().unwrap();
    let text: LuaTable = lua.load("return { 'abcd' }").eval().unwrap();
    let bytes: LuaTable = lua.load("return { buffer.create(4) }").eval().unwrap();
    for table in [&key, &text, &bytes] {
        assert!(convert(table, bindable::COPY_BYTES - 4).is_ok());
        assert!(fails(convert(table, bindable::COPY_BYTES - 3)));
    }
}

/// The same at a run's end: once the engine's VM closes and the engine is torn down (as an Emulator's drop does), a
/// SharedTable a script left holding itself is gone.
#[test]
fn a_runs_end_lets_go_of_a_table_that_holds_itself() {
    let engine = crate::Engine::new(crate::Options::default()).expect("engine");
    let lua = Lua::new();
    crate::lua::start(&lua, &engine).expect("start");
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").expect("ModuleScript");
        crate::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    let env = crate::lua::modules::environment(&lua, &engine, script).expect("environment");
    let source = "local S = SharedTable.new() S.self = S S.bytes = buffer.create(1048576) return S";
    let handle: LuaAnyUserData = lua.load(source).set_environment(env).eval().expect("script");
    let weak = Rc::downgrade(&handle.borrow::<LSharedTable>().expect("a SharedTable").0);
    drop(handle);
    lua.gc_collect().expect("collect");
    lua.gc_collect().expect("collect");
    assert!(weak.upgrade().is_some(), "a SharedTable that holds itself stays for the session");
    drop(lua);
    engine.teardown();
    assert!(weak.upgrade().is_none(), "the run's end let go of it");
}

/// The SharedTables below `node`, recounted, each node's own count checked on the way.
fn recount<K>(node: &Node<K>) -> usize {
    let own = node.entries.iter().filter(|(_, value)| matches!(value, Stored::Shared(_))).count();
    let below: usize = node.nodes.iter().map(|child| recount(child)).sum();
    assert_eq!(node.tables, own + below, "a node's count of the SharedTables at and below it");
    own + below
}

fn recounted(entries: &Entries) -> usize {
    let held = entries.numbers.root.as_deref().map_or(0, recount) + entries.strings.root.as_deref().map_or(0, recount);
    assert_eq!(entries.tables(), held);
    held
}

/// The slots (entries and subnodes) of the nodes a deep copy walks: those with a SharedTable at or below them.
fn walked(entries: &Entries) -> u64 {
    fn slots<K>(node: &Node<K>) -> u64 {
        if node.tables == 0 {
            return 0;
        }
        (node.entries.len() + node.nodes.len()) as u64 + node.nodes.iter().map(|child| slots(child)).sum::<u64>()
    }
    entries.numbers.root.as_deref().map_or(0, slots) + entries.strings.root.as_deref().map_or(0, slots)
}

/// Each node counts the SharedTables at and below it, through any order of writes, overwrites and removals (splits and the
/// folding back of a subnode's last entry included), and a shallow copy keeps its counts while the table it was made from
/// changes the nodes they shared, and the other way round.
#[test]
fn each_node_counts_the_shared_tables_below_it() {
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let tables: Vec<Rc<Shared>> = (0..4).map(|_| Shared::new(Entries::default(), false)).collect();
    let mut entries = Entries::default();
    let mut copies: Vec<Entries> = Vec::new();
    for step in 0..40_000u32 {
        let roll = next();
        let value = match roll % 4 {
            0 => None,
            1 => Some(Stored::Shared(tables[(roll >> 40) as usize % 4].clone())),
            _ => Some(Stored::Number(f64::from(step))),
        };
        let key = if roll & 16 == 0 {
            Key::String(format!("k{}", (roll >> 8) % 2000).into_bytes().into())
        } else if roll & 32 == 0 {
            Key::Number(((roll >> 8) % 2000) as u32)
        } else {
            Key::Number((roll >> 32) as u32)
        };
        // (now and then the same key the other way in the last shallow copy, whose nodes the table shares)
        if roll & 64 == 0
            && let Some(copy) = copies.last_mut()
        {
            let other = if matches!(value, Some(Stored::Shared(_))) { None } else { Some(Stored::Shared(tables[0].clone())) };
            copy.put(key.clone(), other);
        }
        entries.put(key, value);
        if step % 5000 == 0 {
            copies.push(entries.clone());
        }
        if step % 2500 == 0 {
            recounted(&entries);
            for copy in &copies {
                recounted(copy);
            }
        }
    }
    let held = recounted(&entries);
    assert!(held > 100, "{held}");
    for copy in &copies {
        recounted(copy);
    }
    // emptied one key at a time, every count comes down to none, and the copies keep theirs
    let keys: Vec<Key> = entries.ordered().into_iter().map(|(key, _)| key).collect();
    for (at, key) in keys.into_iter().enumerate() {
        entries.put(key, None);
        if at % 500 == 0 {
            recounted(&entries);
        }
    }
    assert_eq!(recounted(&entries), 0);
    for copy in &copies {
        recounted(copy);
    }
}

/// Keys whose bits are all equal share a list, which counts its SharedTables as a node does; a deep copy reaches the only
/// SharedTable through it, copying the nodes on the way and the list once, and none when the table is taken out again.
#[test]
fn a_list_of_keys_with_equal_bits_counts_its_tables_and_a_deep_copy_reaches_them() {
    let lua = Lua::new();
    let store = store(&lua);
    let inner = store.table(Entries::default(), false);
    let mut trie: Trie<Tiny> = Trie::default();
    // (1 and 33 share slot 1 at the first level; the ones then share a list of 50, the other sits apart)
    for n in 0..50u8 {
        trie.put(Tiny(1, n), Stored::Number(f64::from(n)));
    }
    trie.put(Tiny(33, 0), Stored::Boolean(true));
    trie.put(Tiny(1, 25), Stored::Shared(inner.clone()));
    assert_eq!((recount(trie.root.as_ref().unwrap()), trie.tables()), (1, 1));
    let (mut tally, mut made) = (Tally::default(), bindable::Tally::default());
    let mut deep = DeepCopy { store: &store, frozen: false, copies: FxHashMap::default(), pending: Vec::new(), made: &mut made, tally: &mut tally };
    let root = trie.root.clone().unwrap();
    let copied = retarget(&root, &mut deep, &mut FxHashMap::default()).expect("under the guard");
    let inner_copy = deep.copies[&Rc::as_ptr(&inner)].clone();
    drop(deep);
    let copied = Trie { root: Some(copied), len: trie.len };
    assert!(matches!(copied.at(&Tiny(1, 25)), Some(Stored::Shared(table)) if Rc::ptr_eq(table, &inner_copy) && !Rc::ptr_eq(table, &inner)));
    assert!(matches!(trie.at(&Tiny(1, 25)), Some(Stored::Shared(table)) if Rc::ptr_eq(table, &inner)));
    assert!(matches!(copied.at(&Tiny(1, 24)), Some(Stored::Number(n)) if *n == 24.0));
    assert_eq!(recount(copied.root.as_ref().unwrap()), 1);
    // (made: inner's copy, the root's slot, the next node's two and the list's 50)
    assert_eq!(made.values, 1 + 1 + 2 + 50);
    // overwritten with a number, the table leaves every count on its path, and a deep copy walks nothing
    trie.put(Tiny(1, 25), Stored::Number(25.0));
    assert_eq!(recount(trie.root.as_ref().unwrap()), 0);
    let (mut tally, mut made) = (Tally::default(), bindable::Tally::default());
    let mut deep = DeepCopy { store: &store, frozen: false, copies: FxHashMap::default(), pending: Vec::new(), made: &mut made, tally: &mut tally };
    let root = trie.root.clone().unwrap();
    let same = retarget(&root, &mut deep, &mut FxHashMap::default()).expect("nothing made");
    drop(deep);
    assert!(Rc::ptr_eq(&same, &root) && made.values == 0);
    // the list's last table: emptied down to one key, which folds back up with its count
    trie.put(Tiny(1, 3), Stored::Shared(inner.clone()));
    for n in (0..50u8).filter(|n| *n != 3) {
        trie.take(&Tiny(1, n));
        assert_eq!(recount(trie.root.as_ref().unwrap()), 1);
    }
    trie.take(&Tiny(33, 0));
    let root = trie.root.as_ref().unwrap();
    assert!(root.nodes.is_empty() && root.entries.len() == 1 && root.tables == 1);
    trie.take(&Tiny(1, 3));
    assert!(trie.root.is_none() && trie.tables() == 0);
}

/// A deep copy of tables that share their trie (shallow clones) copies each node leading to a SharedTable once, and the copies
/// share it as the tables shared theirs: 1,000 shallow clones of a table whose 10,000 entries hold one SharedTable copy its trie
/// once, not 1,000 times, and that SharedTable once. Priced as Studio copies them, every entry of every table.
#[test]
fn a_deep_copy_shares_what_the_tables_it_copies_shared() {
    let lua = Lua::new();
    let store = store(&lua);
    let inner = store.table(Entries::default(), false);
    let mut entries = Entries::default();
    for n in 0..10_000u32 {
        entries.put(Key::Number(n), Some(Stored::Shared(inner.clone())));
    }
    entries.put(Key::String(b"x"[..].into()), Some(Stored::Number(1.0)));
    let table = store.table(entries, false);
    let mut holder = Entries::default();
    for n in 0..1000u32 {
        holder.put(Key::Number(n), Some(Stored::Shared(store.table(table.entries.borrow().clone(), false))));
    }
    let holder = store.table(holder, false);
    let (mut tally, mut made) = (Tally::default(), bindable::Tally::default());
    let copied = copy(&store, &holder, true, false, &mut tally, &mut made).expect("under the guard");
    let at = |table: &Rc<Shared>, n: u32| match table.entries.borrow().at(&Key::Number(n)) {
        Some(Stored::Shared(held)) => held.clone(),
        _ => panic!("a SharedTable at {n}"),
    };
    let root = |table: &Rc<Shared>| table.entries.borrow().numbers.root.clone().expect("entries");
    let (first, last) = (at(&copied, 0), at(&copied, 999));
    assert!(!Rc::ptr_eq(&first, &last) && Rc::ptr_eq(&root(&first), &root(&last)) && !Rc::ptr_eq(&root(&first), &root(&table)));
    let inner_copy = at(&first, 0);
    assert!(!Rc::ptr_eq(&inner_copy, &inner) && (0..10_000).all(|n| Rc::ptr_eq(&at(&last, n), &inner_copy)));
    assert_eq!(recounted(&last.entries.borrow()), 10_000);
    // (the entries that hold no SharedTable stay shared with the original)
    let strings = |table: &Rc<Shared>| table.entries.borrow().strings.root.clone().expect("a string key");
    assert!(Rc::ptr_eq(&strings(&last), &strings(&table)));
    // made: the holder, its 1,000 tables and inner's copy, and the nodes walked once each
    assert_eq!(made.values, 1002 + walked(&holder.entries.borrow()) + walked(&table.entries.borrow()));
    assert_eq!((tally.integers, tally.strings, tally.tables), (1000 * 10_000 + 1000, 1000, 1000 * 10_000 + 1000));
    // a write to one copy copies its own path, as a write after a shallow clone does; the others keep the shared trie
    let (_, copied_nodes) = last.entries.borrow_mut().put(Key::Number(5), Some(Stored::Number(5.0)));
    assert!(copied_nodes >= 2 && Rc::ptr_eq(&at(&first, 5), &inner_copy) && recounted(&last.entries.borrow()) == 9_999);
}

/// A deep copy walks only to the SharedTables: 1,000 shallow clones of a table of 100,000 numbers are copied as tables of
/// their own sharing that table's trie untouched, the holder's nodes alone copied, and priced by all their entries.
#[test]
fn a_deep_copy_walks_only_to_the_shared_tables() {
    let lua = Lua::new();
    let store = store(&lua);
    let mut flat = Entries::default();
    for n in 0..100_000u32 {
        flat.put(Key::String(format!("k{n}").into_bytes().into()), Some(Stored::Number(f64::from(n))));
    }
    let flat = store.table(flat, false);
    let mut holder = Entries::default();
    for n in 0..1000u32 {
        holder.put(Key::Number(n), Some(Stored::Shared(store.table(flat.entries.borrow().clone(), false))));
    }
    let holder = store.table(holder, false);
    let (mut tally, mut made) = (Tally::default(), bindable::Tally::default());
    let copied = copy(&store, &holder, true, true, &mut tally, &mut made).expect("under the guard");
    let held = match copied.entries.borrow().at(&Key::Number(7)) {
        Some(Stored::Shared(held)) => held.clone(),
        _ => panic!("a SharedTable at 7"),
    };
    let root = |table: &Rc<Shared>| table.entries.borrow().strings.root.clone().expect("entries");
    assert!(held.is_frozen() && Rc::ptr_eq(&root(&held), &root(&flat)));
    assert_eq!(made.values, 1 + 1000 + walked(&holder.entries.borrow()));
    assert_eq!((tally.strings, tally.integers, tally.tables), (1000 * 100_000, 1000, 1000));
}

/// A deep copy counts what it makes against r-engine's guard on a copy, each table and each slot of each node it copies, and
/// stops one past it with the guard's error; the copies it made are emptied, so the one that holds itself does not stay.
#[test]
fn a_deep_copy_stops_at_rees_guard_and_leaves_no_copy_behind() {
    let lua = Lua::new();
    let store = store(&lua);
    let e = store.table(Entries::default(), false);
    let t = store.table(Entries::default(), false);
    t.entries.borrow_mut().put(Key::String(b"a"[..].into()), Some(Stored::Shared(e.clone())));
    let s = store.table(Entries::default(), false);
    s.entries.borrow_mut().put(Key::String(b"self"[..].into()), Some(Stored::Shared(s.clone())));
    s.entries.borrow_mut().put(Key::String(b"t"[..].into()), Some(Stored::Shared(t.clone())));
    let alive = || store.tables.borrow().iter().filter(|table| table.strong_count() > 0).count();
    let before = alive();
    // (made: three tables and the slots of the nodes walked; T's copy and E's are made after S's copy holds itself)
    let makes = 3 + walked(&s.entries.borrow()) + walked(&t.entries.borrow());
    let attempt = |values: u64| copy(&store, &s, true, false, &mut Tally::default(), &mut bindable::Tally { values, bytes: 0 });
    let copied = attempt(bindable::COPY_VALUES - makes).expect("at the guard");
    assert!(matches!(copied.entries.borrow().at(&Key::String(b"self"[..].into())), Some(Stored::Shared(own)) if Rc::ptr_eq(own, &copied)));
    release(copied.entries.take());
    drop(copied);
    assert_eq!(alive(), before);
    assert_eq!(attempt(bindable::COPY_VALUES - makes + 1).err(), Some(bindable::too_large(bindable::COPY_VALUES, "values")));
    assert_eq!(alive(), before, "a failed copy leaves none of its copies");
}

/// Eight 48-byte keys whose 64-bit FNV-1a hashes are all 0x4b27f9ed5892fccb, real collisions (pairs of 16-byte blocks of
/// equal hash found offline, chained): key `i` takes `COLLIDING_A[j]` or `COLLIDING_B[j]` by bit `j` of `i`.
const COLLIDING_A: [&str; 3] = ["amacobmcimlpggfd", "gajldeibogfilcdn", "oaomcbcfamgpdfnp"];
const COLLIDING_B: [&str; 3] = ["jadnfnainmlpjeik", "picgfcflgnjiaddi", "okpppjoaaachdced"];

fn colliding(i: usize) -> Rc<[u8]> {
    (0..3).flat_map(|j| if i >> j & 1 == 1 { COLLIDING_B[j] } else { COLLIDING_A[j] }.bytes()).collect::<Vec<u8>>().into()
}

/// The colliding keys' indices in walk order.
fn walked_indices(entries: &Entries) -> Vec<usize> {
    let keys: Vec<Rc<[u8]>> = (0..8).map(colliding).collect();
    entries.ordered().into_iter().filter_map(|(key, _)| if let Key::String(s) = key { keys.iter().position(|k| *k == s) } else { None }).collect()
}

/// Keys whose 64-bit hashes are equal are kept in one list as Roblox keeps them (measured in a playing client with these
/// keys, Studio 0.748): the newest written first; a removal keeps the others' order; a key added goes first; an overwrite in
/// the table's own list stays in place, while one in a list a shallow copy shares copies the list and moves the key first,
/// the copy keeping its order. Each search compares from the front, and a list a key joins or leaves is rebuilt (counted).
#[test]
fn keys_with_one_hash_are_kept_newest_written_first() {
    assert!((0..8).all(|i| fnv1a(&colliding(i)) == 0x4b27_f9ed_5892_fccb));
    let mut entries = Entries::default();
    for i in 0..8 {
        entries.put(Key::String(colliding(i)), Some(Stored::Number(i as f64)));
    }
    assert_eq!(walked_indices(&entries), [7, 6, 5, 4, 3, 2, 1, 0]);
    entries.put(Key::String(colliding(3)), None);
    assert_eq!(walked_indices(&entries), [7, 6, 5, 4, 2, 1, 0]);
    let mut work = Work::default();
    entries.set(Key::String(colliding(3)).view(), Some(Stored::Number(3.0)), &mut work);
    // (a key added: the list searched to its end, each of the 7 compared (its 48 bytes, one block), and rebuilt)
    assert_eq!(walked_indices(&entries), [3, 7, 6, 5, 4, 2, 1, 0]);
    assert_eq!((work.scanned, work.compared, work.rebuilt, work.list_copied, work.added), (7, 7 * 48, 7, 0, 48));
    let mut work = Work::default();
    entries.set(Key::String(colliding(5)).view(), Some(Stored::Number(55.0)), &mut work);
    assert_eq!(walked_indices(&entries), [3, 7, 6, 5, 4, 2, 1, 0]);
    assert_eq!((work.rebuilt, work.list_copied, work.added), (0, 0, 0));
    // (a SharedTable in the list, counted by every node on its path through the moves below)
    entries.put(Key::String(colliding(2)), Some(Stored::Shared(Shared::new(Entries::default(), false))));
    assert_eq!(recounted(&entries), 1);
    let copy = entries.clone();
    let mut work = Work::default();
    entries.set(Key::String(colliding(0)).view(), Some(Stored::Number(-1.0)), &mut work);
    assert_eq!(walked_indices(&entries), [0, 3, 7, 6, 5, 4, 2, 1]);
    assert_eq!(walked_indices(&copy), [3, 7, 6, 5, 4, 2, 1, 0]);
    assert_eq!((work.list_copied, work.rebuilt, work.scanned), (8, 0, 8));
    assert_eq!(number(copy.at(&Key::String(colliding(0)))), Some(0.0));
    assert_eq!(number(entries.at(&Key::String(colliding(0)))), Some(-1.0));
    // (a removal from a list a copy shares keeps the others' order; the copy keeps its list)
    let copy = entries.clone();
    entries.put(Key::String(colliding(6)), None);
    assert_eq!(walked_indices(&entries), [0, 3, 7, 5, 4, 2, 1]);
    assert_eq!(walked_indices(&copy), [0, 3, 7, 6, 5, 4, 2, 1]);
    assert_eq!((recounted(&entries), recounted(&copy)), (1, 1));
    let copy = entries.clone();
    entries.put(Key::String(colliding(2)), Some(Stored::Number(2.0)));
    assert_eq!(walked_indices(&entries), [2, 0, 3, 7, 5, 4, 1]);
    assert_eq!((recounted(&entries), recounted(&copy)), (0, 1));
    // (one key left moves back up to the root, a slot of its own)
    for i in [0, 3, 7, 5, 4, 2] {
        entries.put(Key::String(colliding(i)), None);
        recounted(&entries);
    }
    let root = entries.strings.root.as_ref().expect("a key");
    assert!(root.nodes.is_empty() && root.entries.len() == 1 && number(entries.at(&Key::String(colliding(1)))) == Some(1.0));
}

/// Keys whose bits are all equal share a list past the last level, the newest first; when one is left, it moves back up.
#[test]
fn keys_with_equal_bits_share_a_list_and_leave_it_canonically() {
    let mut trie = Trie::default();
    for key in [Tiny(1, 5), Tiny(33, 0), Tiny(1, 9), Tiny(1, 3)] {
        trie.put(key, Stored::Boolean(true));
    }
    // (1 and 33 share slot 1 at the first level; 33 has the second level's slot 1 alone, the ones share slot 0 and then a list,
    // the newest first)
    assert_eq!(trie.keys(), [Tiny(33, 0), Tiny(1, 3), Tiny(1, 9), Tiny(1, 5)]);
    assert!(trie.at(&Tiny(1, 9)).is_some() && trie.at(&Tiny(1, 4)).is_none());
    // (a key the list does not hold takes nothing out of it)
    assert!(remove(trie.root.as_mut().unwrap(), &Tiny(1, 4), Tiny(1, 4).bits(), 0, None, &mut Work::default()).is_none() && trie.len == 4);
    assert_eq!(trie.keys(), [Tiny(33, 0), Tiny(1, 3), Tiny(1, 9), Tiny(1, 5)]);
    trie.take(&Tiny(1, 3));
    trie.take(&Tiny(1, 9));
    assert_eq!(trie.keys(), [Tiny(1, 5), Tiny(33, 0)]);
    trie.take(&Tiny(33, 0));
    let root = trie.root.as_ref().unwrap();
    assert!(root.nodes.is_empty() && root.entries.len() == 1 && root.entry_slots == 1 << 1);
}

/// A key is looked up from the bytes a call borrows, at a slot and in a list, its bytes hashed once; only a key a write adds
/// is copied in (an overwrite keeps the key held), and a list's search counts each entry it compared.
#[test]
fn a_borrowed_key_finds_what_was_stored_and_only_an_added_key_is_copied() {
    let mut entries = Entries::default();
    for i in 0..8 {
        entries.put(Key::String(colliding(i)), Some(Stored::Number(i as f64)));
    }
    entries.put(Key::String(b"plain"[..].into()), Some(Stored::Number(9.0)));
    let held = |entries: &Entries, key: &[u8]| entries.ordered().into_iter().find_map(|(k, _)| if let Key::String(s) = k { (&*s == key).then_some(s) } else { None }).unwrap();
    for i in 0..8 {
        let bytes: Vec<u8> = colliding(i).to_vec();
        assert_eq!(number(entries.get(KeyRef::String(&bytes, fnv1a(&bytes)), &mut Work::default())), Some(i as f64));
    }
    let plain = b"plain".to_vec();
    let mut work = Work::default();
    assert_eq!(number(entries.get(KeyRef::String(&plain, fnv1a(&plain)), &mut work)), Some(9.0));
    assert_eq!((work.scanned, work.compared), (0, 0));
    // (a key the list does not hold, of its hash: every entry compared; same length, so the 48 bytes read up to the block that differs)
    let mut missing = colliding(0).to_vec();
    missing[47] ^= 1;
    let mut work = Work::default();
    assert!(entries.get(KeyRef::String(&missing, 0x4b27_f9ed_5892_fccb), &mut work).is_none());
    assert_eq!((work.scanned, work.compared), (8, 8 * 48));
    // an overwrite keeps the key held, at a slot and in a list; a key added is copied once
    let before = (held(&entries, b"plain"), held(&entries, &colliding(4)));
    let mut work = Work::default();
    entries.set(KeyRef::String(&plain, fnv1a(&plain)), Some(Stored::Number(10.0)), &mut work);
    let four = colliding(4).to_vec();
    entries.set(KeyRef::String(&four, fnv1a(&four)), Some(Stored::Number(40.0)), &mut work);
    assert_eq!(work.added, 0);
    assert!(Rc::ptr_eq(&before.0, &held(&entries, b"plain")) && Rc::ptr_eq(&before.1, &held(&entries, &colliding(4))));
    let fresh = b"fresh".to_vec();
    entries.set(KeyRef::String(&fresh, fnv1a(&fresh)), Some(Stored::Number(1.0)), &mut work);
    assert_eq!(work.added, 5);
}

/// Two keys that meet in a slot move down as far as their slots stay equal: the key held is hashed again once for the whole
/// split (Roblox's too: measured), never once a level, and the key added is copied in once. Two keys of one hash go 13 levels
/// down into a list, the newer first (two colliding keys with 1,024 bytes more of the same after them: a hash of equal state
/// takes equal bytes to equal states).
#[test]
fn a_split_of_two_colliding_keys_hashes_the_held_one_once() {
    let suffix = vec![b'p'; 1024];
    let key = |i: usize| [&colliding(i)[..], &suffix[..]].concat();
    assert_eq!(fnv1a(&key(0)), fnv1a(&key(1)));
    let mut trie: Trie<Rc<[u8]>> = Trie::default();
    let first = key(0);
    trie.insert(&first, fnv1a(&first), Stored::Number(0.0), &mut Work::default());
    let second = key(1);
    let mut work = Work::default();
    trie.insert(&second, fnv1a(&second), Stored::Number(1.0), &mut work);
    assert_eq!((work.rehashed, work.added, work.copied, work.rebuilt), (1072, 1072, 0, 0));
    let mut depth = 0;
    let mut node = trie.root.as_deref().unwrap();
    while let Some(child) = node.nodes.first() {
        node = child;
        depth += 1;
    }
    assert_eq!(depth, 13);
    assert_eq!(node.entries.iter().map(|(k, _)| k.to_vec()).collect::<Vec<_>>(), [second.clone(), first.clone()]);
    // (a key at a slot of its own: nothing hashed again)
    let mut work = Work::default();
    trie.insert(&b"other"[..], fnv1a(b"other"), Stored::Number(2.0), &mut work);
    assert_eq!((work.rehashed, work.added), (0, 5));
}

/// A loop walks the entries as they were when it started, in loop order, its own stack never deeper than the trie; a write
/// while it walks copies its path first, as a write after a shallow copy does, so the loop still walks the value it started on.
#[test]
fn a_loop_walks_a_snapshot_in_order_holding_only_a_path() {
    let mut entries = Entries::default();
    let mut strings = FxHashMap::default();
    for n in 0..5000u32 {
        entries.put(Key::Number(n * 7919), Some(Stored::Number(f64::from(n))));
        let key = format!("k{n}").into_bytes();
        entries.put(Key::String(key.as_slice().into()), Some(Stored::Number(f64::from(n))));
        strings.insert(key, f64::from(n));
    }
    let mut numbers = Cursor::new(&entries.numbers);
    let mut walked = Vec::new();
    let mut deepest = 0;
    let mut last = None;
    while let Some((n, value)) = numbers.next() {
        deepest = deepest.max(numbers.stack.len());
        if n == 4999 * 7919 {
            last = Some(value);
        }
        walked.push(n);
        if walked.len() == 10 {
            // (a write while the loop holds the trie: its path copied, the loop's snapshot unchanged)
            let (_, copied) = entries.put(Key::Number(4999 * 7919), Some(Stored::Boolean(true)));
            assert!(copied >= 2, "{copied}");
        }
    }
    assert_eq!(walked, (0..5000).map(|n| n * 7919).collect::<Vec<_>>());
    assert_eq!(number(last.as_ref()), Some(4999.0), "the loop walks the value it started on, not the one written");
    assert!(deepest <= 7, "{deepest}");
    let mut cursor = Cursor::new(&entries.strings);
    let mut keys = Vec::new();
    while let Some((key, _)) = cursor.next() {
        deepest = deepest.max(cursor.stack.len());
        keys.push(key);
    }
    assert!(deepest <= 14 && cursor.stack.is_empty(), "{deepest}");
    let keys: Vec<&[u8]> = keys.iter().map(|key| &**key).collect();
    assert_eq!(keys, string_order(strings.keys().map(Vec::as_slice).collect()));
    assert!(matches!(entries.at(&Key::Number(4999 * 7919)), Some(Stored::Boolean(true))));
}

/// A removal and increment's write search a list once: a removal takes the key out at the place its lookup found, and
/// increment writes at the place its read found (`Entries::locate`, `Entries::replace`), so the host compares no more keys
/// than the call is charged for. r-engine searched the list twice and charged one search.
#[test]
fn a_removal_and_a_replace_search_a_list_once() {
    let mut trie: Trie<Tiny> = Trie::default();
    for n in 0..50u8 {
        trie.put(Tiny(1, n), Stored::Number(f64::from(n)));
    }
    // (the oldest key is the list's last)
    let oldest = Tiny(1, 0);
    COMPARED.set(0);
    let mut work = Work::default();
    let (_, found) = trie.locate(&oldest, oldest.bits(), &mut work).expect("held");
    let old = trie.insert_at(&oldest, oldest.bits(), Stored::Number(-1.0), found, &mut work);
    assert_eq!((found, COMPARED.get(), work.scanned), (Some(49), 50, 50));
    assert!(matches!(old, Some(Stored::Number(n)) if n == 0.0) && number(trie.at(&oldest)) == Some(-1.0));
    assert_eq!(trie.keys().last(), Some(&oldest), "an overwrite in the table's own list stays in place");
    COMPARED.set(0);
    let mut work = Work::default();
    assert!(trie.remove(&oldest, oldest.bits(), &mut work).is_some());
    assert_eq!((COMPARED.get(), work.scanned, work.rebuilt), (50, 50, 50));
    assert!(trie.at(&oldest).is_none());
    // (one the list does not hold: searched once, nothing taken)
    COMPARED.set(0);
    assert!(trie.take(&Tiny(1, 99)).is_none() && COMPARED.get() == 49 && trie.len == 49);
}

/// Letting go of a table's entries frees the entries of the nodes it alone held, which `clear` is charged for: a table's own
/// all of them, a shallow copy's none, a copy written to only those of the path it copied.
#[test]
fn letting_go_counts_the_entries_a_table_alone_held() {
    let mut entries = Entries::default();
    for n in 0..1000u32 {
        entries.put(Key::String(format!("k{n}").into_bytes().into()), Some(Stored::Number(f64::from(n))));
    }
    let copy = entries.clone();
    assert_eq!(release(copy), 0);
    let mut copy = entries.clone();
    copy.put(Key::String(b"k1"[..].into()), Some(Stored::Number(-1.0)));
    let path = release(copy);
    assert!((1..100).contains(&path), "{path}");
    let inner = Shared::new(Entries::default(), false);
    inner.entries.borrow_mut().put(Key::Number(1), Some(Stored::Number(1.0)));
    entries.put(Key::String(b"inner"[..].into()), Some(Stored::Shared(inner)));
    assert_eq!(release(entries), 1002);
}
