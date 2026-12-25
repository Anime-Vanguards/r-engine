//! What the crate `anim` has of `lua::shared_table`, which itself is in `lualib`

use super::*;
use mlua::prelude::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

/// A SharedTable as a script holds it: a handle to its contents, a new one each time the table reaches a script ([`handle`]).
pub struct LSharedTable(#[doc(hidden)] pub Rc<Shared>);

/// A SharedTable: whether it is frozen, whether an engine value was made of it, its entries, whose nodes the copies made of it
/// share, and how often they changed. Its identity is this allocation.
#[doc(hidden)]
pub struct Shared {
    frozen: Cell<bool>,
    /// Set for good once the engine makes a value of the table, as a client marks one ([`Shared::mark`]): from then on a failed
    /// increment leaves no key behind ([`increment`]).
    #[doc(hidden)]
    pub marked: Cell<bool>,
    /// Bumped by every write, increment, clear and update's store that completes, whatever it changed: a client's update calls
    /// its callback again after each of those, also nil or a dropped value written to a key the table does not hold, a clear of
    /// an empty table and a nested update storing nothing there, but not after one that raised (measured, Studio 0.748, a
    /// playing client: two calls each; a failed increment, a write of a function, a nested update with an unstorable result,
    /// a read, a clone, a write to another table, one call). Update calls its callback again when it moved while the callback ran ([`update_commit`])
    #[doc(hidden)]
    pub version: Cell<u64>,
    #[doc(hidden)]
    pub entries: RefCell<Entries>,
}

impl Shared {
    #[doc(hidden)]
    pub fn new(entries: Entries, frozen: bool) -> Rc<Shared> {
        Rc::new(Shared { frozen: Cell::new(frozen), marked: Cell::new(false), version: Cell::new(0), entries: RefCell::new(entries) })
    }

    #[doc(hidden)]
    pub fn is_frozen(&self) -> bool {
        self.frozen.get()
    }

    /// Marks the table for good: a client marks a SharedTable once it makes an engine value of it, after which a failed
    /// increment of a key the table does not hold leaves nothing (measured, Studio 0.748, a playing client, two runs of each
    /// probe). It marks the table stored in a SharedTable (a write, also one that then raises on the frozen flag, new's nested
    /// tables, update's result, a table a write converts, a table holding it that a write or new converts up to where the
    /// conversion fails), set in or made by SharedTableRegistry (Set before it checks the name), sent by a BindableEvent or
    /// BindableFunction (at top level or in a table, Invoke's results too), given to SetAttribute, print or warn, the source of a
    /// deep copy and the copies of the tables it holds, and the table of an update whose checks passed. Nothing else marks one: a
    /// read, a loop, size, tostring, a shallow clone or a deep copy's top table (also of a marked table), JSONEncode, a property
    /// cast, a key refused before the value, an update refused by its checks.
    #[doc(hidden)]
    pub fn mark(&self) {
        self.marked.set(true);
    }

    /// Marks a change of the entries.
    #[doc(hidden)]
    pub fn changed(&self) {
        self.version.set(self.version.get() + 1);
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        release(std::mem::take(self.entries.get_mut()));
    }
}

/// Lets go of `entries` one SharedTable at a time: a SharedTable they were the last to hold is emptied in turn here, not
/// dropped inside this drop, so a chain of any length (each holding the next) never nests a drop once a link. The entries it
/// freed: those of the nodes no other table shared ([`Trie::drain`]), what `clear` is charged for.
#[doc(hidden)]
pub fn release(entries: Entries) -> usize {
    let mut freed = 0;
    let mut pending = vec![entries];
    while let Some(entries) = pending.pop() {
        entries.drain(&mut |value| {
            freed += 1;
            if let Stored::Shared(shared) = value
                && let Some(mut shared) = Rc::into_inner(shared)
            {
                pending.push(std::mem::take(shared.entries.get_mut()));
            }
        });
    }
    freed
}

#[derive(Clone, Default)]
#[doc(hidden)]
pub struct Entries {
    #[doc(hidden)]
    pub numbers: Trie<u32>,
    #[doc(hidden)]
    pub strings: Trie<Rc<[u8]>>,
}

/// A value as a SharedTable holds it.
#[derive(Clone)]
#[doc(hidden)]
pub enum Stored {
    /// A key with no value: what increment leaves at a key it did not find before it raises, in a table no engine value was made
    /// of ([`Shared::mark`]; measured, Studio 0.748, a playing client: size counts it, a loop gives it as (key, nil) in its key's
    /// place, clones, deep copies and what a BindableEvent delivers keep it, as does marking the table afterwards, a read and
    /// update's callback get nil, another increment says it does not exist; writing nil, a dropped value or update's nil takes it
    /// out, as clear does; not a change for update)
    Nil,
    Boolean(bool),
    Number(f64),
    Vector(f32, f32, f32),
    String(Rc<[u8]>),
    /// A buffer's bytes: a copy goes in, and every read makes a new buffer of them
    Buffer(Rc<[u8]>),
    /// A value type the engine has a value for (CFrame, UDim2, Color3, EnumItem, Font, ...)
    Value(Value),
    /// Another value type, kept in the [`Store`]'s pool
    Pooled(Rc<PoolSlot>),
    Shared(Rc<Shared>),
}

impl Entries {
    #[doc(hidden)]
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.numbers.len + self.strings.len
    }

    /// How many entries hold a SharedTable (each node keeps the count of those below it: [`Node::tables`]).
    #[doc(hidden)]
    pub fn tables(&self) -> usize {
        self.numbers.tables() + self.strings.tables()
    }

    /// Every value of the nodes no other copy shares ([`Trie::drain`]).
    fn drain(self, out: &mut impl FnMut(Stored)) {
        self.numbers.drain(out);
        self.strings.drain(out);
    }
}

/// The keys of a [`Trie`]: the bits it branches on, five a level.
#[doc(hidden)]
pub trait TrieKey: Clone {
    /// The key as a call names it: an integer, or a string's bytes, borrowed
    type Ref: ?Sized;
    /// Whether a node walks its slots in order, entries and subnodes mixed (integers, which so come ascending), or its
    /// entries first and then its subnodes (strings, as Roblox walks them)
    const IN_ORDER: bool;
    fn view(&self) -> &Self::Ref;
    /// The key a write adds, made from the one the call names: the one copy of a string's bytes
    fn make(key: &Self::Ref) -> Self;
    /// The bytes of a key, which hashing or copying it reads
    fn bytes(key: &Self::Ref) -> usize;
    /// A held key's bits: a string's hashed again (only a slot split asks, [`insert_into`])
    fn bits(&self) -> u64;
    /// The slot of `bits` at `level`; None past the last level, where the keys left have equal bits
    fn slot(bits: u64, level: u32) -> Option<u32>;
    /// Whether two keys are equal, and the bytes comparing them read
    fn compare(a: &Self::Ref, b: &Self::Ref) -> (bool, usize);
}

/// Integer keys branch on their own bits from the highest (two, then six levels of five), so walking the slots in order walks
/// the integers ascending. Two never share every slot, so an integer list never forms.
impl TrieKey for u32 {
    type Ref = u32;
    const IN_ORDER: bool = true;

    fn view(&self) -> &u32 {
        self
    }

    fn make(key: &u32) -> u32 {
        *key
    }

    fn bytes(_: &u32) -> usize {
        0
    }

    fn bits(&self) -> u64 {
        u64::from(*self)
    }

    fn slot(bits: u64, level: u32) -> Option<u32> {
        match level {
            0 => Some((bits >> 30) as u32 & 3),
            1..=6 => Some((bits >> (30 - 5 * level)) as u32 & 31),
            _ => None,
        }
    }

    fn compare(a: &u32, b: &u32) -> (bool, usize) {
        (a == b, 0)
    }
}

/// String keys branch on the 64-bit FNV-1a hash of their bytes, five bits a level from the lowest; a node's entries come
/// before its subnodes. Measured: 299 random keys, 40 keys sharing a prefix, and keys after deletes and re-adds all came out in
/// this order, whatever order they were added in. Keys whose hashes are equal share a list past the last level ([`find`]).
impl TrieKey for Rc<[u8]> {
    type Ref = [u8];
    const IN_ORDER: bool = false;

    fn view(&self) -> &[u8] {
        self
    }

    fn make(key: &[u8]) -> Self {
        Rc::from(key)
    }

    fn bytes(key: &[u8]) -> usize {
        key.len()
    }

    fn bits(&self) -> u64 {
        fnv1a(self)
    }

    fn slot(bits: u64, level: u32) -> Option<u32> {
        (level * 5 < 64).then(|| (bits >> (5 * level)) as u32 & 31)
    }

    /// (by blocks of 64 bytes, as fast as a memcmp, up to the first that differs: what Roblox's byte comparison of a list's keys
    /// reads, measured 0.03 to 0.05 ns a byte with keys sharing a 64 KB prefix)
    fn compare(a: &[u8], b: &[u8]) -> (bool, usize) {
        if a.len() != b.len() {
            return (false, 0);
        }
        let mut read = 0;
        for (x, y) in a.chunks(64).zip(b.chunks(64)) {
            read += x.len();
            if x != y {
                return (false, read);
            }
        }
        (true, read)
    }
}

#[doc(hidden)]
pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// A persistent hash trie, as Roblox keeps a SharedTable's entries: a copy shares every node, and a write copies only the nodes
/// on its path that another copy shares. It is canonical (a CHAMP): a key sits at the shallowest level where its slot is its
/// own, whatever order keys came and went in, so the order it walks in is a function of its keys, but for the lists of keys
/// whose bits are all equal ([`find`]).
#[derive(Clone)]
#[doc(hidden)]
pub struct Trie<K> {
    #[doc(hidden)]
    pub root: Option<Rc<Node<K>>>,
    #[doc(hidden)]
    pub len: usize,
}

impl<K> Default for Trie<K> {
    fn default() -> Self {
        Trie { root: None, len: 0 }
    }
}

/// A node of a [`Trie`]: 32 slots, each empty, an entry or a subnode. Past the last level its entries have no slots: a list,
/// the newest written first.
#[derive(Clone)]
#[doc(hidden)]
pub struct Node<K> {
    #[doc(hidden)]
    pub entry_slots: u32,
    #[doc(hidden)]
    pub node_slots: u32,
    /// The entries at and below this node that hold a SharedTable, so a deep copy walks only the nodes that lead to one
    /// ([`retarget`]). It changes only through [`node_mut`], which copies a node another trie shares first, so a shared node
    /// keeps the count of what it holds.
    #[doc(hidden)]
    pub tables: usize,
    #[doc(hidden)]
    pub entries: Vec<(K, Stored)>,
    #[doc(hidden)]
    pub nodes: Vec<Rc<Node<K>>>,
}

impl<K> Default for Node<K> {
    fn default() -> Self {
        Node { entry_slots: 0, node_slots: 0, tables: 0, entries: Vec::new(), nodes: Vec::new() }
    }
}

impl<K: TrieKey> Trie<K> {
    /// How many entries hold a SharedTable.
    #[doc(hidden)]
    pub fn tables(&self) -> usize {
        self.root.as_ref().map_or(0, |root| root.tables)
    }

    /// Every value of the nodes no other trie shares, handed to `out`; the nodes others share are only let go of. In a loop:
    /// a drop never nests in a trie's levels.
    fn drain(self, out: &mut impl FnMut(Stored)) {
        let mut nodes: Vec<Rc<Node<K>>> = self.root.into_iter().collect();
        while let Some(node) = nodes.pop() {
            if let Some(node) = Rc::into_inner(node) {
                for (_, value) in node.entries {
                    out(value);
                }
                nodes.extend(node.nodes);
            }
        }
    }
}

/// A pool slot of the [`Store`]: its value is dropped from the pool once the last SharedTable holding it lets go (at the
/// next SharedTable read or value pooled, [`Store::drain`]; a drop may come from the collector, where no Lua may run).
#[doc(hidden)]
pub struct PoolSlot {
    #[doc(hidden)]
    pub id: u32,
    #[doc(hidden)]
    pub released: Rc<RefCell<Vec<u32>>>,
    /// What a read making a new object of it costs ([`load`]: cost.rs [`cost::SHARED_MADE_VALUE`] or
    /// [`cost::SHARED_MADE_WIDE_VALUE`]; a loop's step pays [`cost::SHARED_LOOP_MADE_VALUE`] for any)
    #[doc(hidden)]
    pub made: f64,
}

impl Drop for PoolSlot {
    fn drop(&mut self) {
        if let Ok(mut released) = self.released.try_borrow_mut() {
            released.push(self.id);
        }
    }
}

/// A new handle of `shared` for a script. Roblox makes a new userdata each time a SharedTable reaches a script, `==` to every
/// other of the same table (the `__eq` in [`register`]) and to no other (measured in a playing client, Studio 0.748: `S.t`
/// read twice, a loop's value against a read, a value written and read back and the registry's Get called twice are each `==`
/// but not rawequal, their tostring differs, and a table keyed by one is not found by another; two SharedTables, a clone and
/// its original among them, are not `==`). What a BindableEvent or BindableFunction delivers is a new handle too, at top level
/// and inside a table, for Fire and for Invoke's arguments and results (measured: rawequal false, tostring different, `==`
/// true; lua/bindable.rs).
#[doc(hidden)]
pub fn handle(lua: &Lua, shared: &Rc<Shared>) -> LuaResult<LuaAnyUserData> {
    lua.create_any_userdata(LSharedTable(shared.clone()))
}

/// A new handle of the SharedTable `held` is one of: what SharedTableRegistry:GetSharedTable returns (services.luau, stubs.rs
/// `SharedTableHandle`) and what a bindable delivers (lua/bindable.rs `rebuild`).
pub fn fresh_handle(lua: &Lua, held: &LuaAnyUserData) -> LuaResult<LuaAnyUserData> {
    let shared = held.borrow::<LSharedTable>()?.0.clone();
    handle(lua, &shared)
}

/// Marks the SharedTable `value` is a handle of, if it is one ([`Shared::mark`]): the engine making a value of it elsewhere (the
/// registry, services.luau; a bindable's copy, lua/bindable.rs; SetAttribute, lua/instance.rs; print and warn, prelude.luau).
pub fn mark_value(value: &LuaValue) {
    if let LuaValue::UserData(ud) = value
        && let Ok(held) = ud.borrow::<LSharedTable>()
    {
        held.0.mark();
    }
}

/// Runs `work`, a call of the engine's own into the VM (a TweenInfo's copy locking its metatable through a C call, a prelude
/// proxy's copy calling into the prelude), taking back what the VM's counters priced of it as the script's work (cost.rs
/// [`cost::luau`]). They count it when the script's own frame made the call that copies, a loop's step or update (its old
/// value and its result), and not under the prelude's wrapper a read or a write runs in; a client's copy makes no such calls, so
/// the price of what is copied is its caller's alone (measured: a loop's step over TweenInfos or Path2DControlPoints cost a
/// client what one over CFrames does, cost.rs [`cost::SHARED_LOOP_MADE_VALUE`], where the VM's count put 0.012 and 0.015 us on
/// r-engine's).
#[doc(hidden)]
pub fn engine_work<T>(engine: &Engine, work: impl FnOnce() -> LuaResult<T>) -> LuaResult<T> {
    let counters = engine.state.borrow().sched.vm_counters;
    // SAFETY: the VM's own counters, alive as long as the VM, which is running this call
    let priced = || counters.map_or(0.0, |counters| cost::luau(unsafe { &*counters }));
    let before = priced();
    let result = work();
    let counted = priced() - before;
    if counted != 0.0 {
        let state = engine.state.borrow();
        state.sched.charge(-counted);
        if !state.sched.is_muted() {
            crate::boundary::add_cost(-counted);
        }
    }
    result
}
