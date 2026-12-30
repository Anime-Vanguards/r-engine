//! Copy limits, prices and callback threads for `lua::bindable`.

use super::*;
use mlua::ffi;
use std::rc::Rc;
use super::super::Flow;
use super::super::raise;

/// Why a copy stopped: the engine's own error, or one a script's code raised while the copy ran (a dictionary key's
/// `__tostring`), which the call raises as it was raised (a table as that table, nil as nil).
#[derive(Debug)]
pub enum Refused {
    Message(String),
    Raised(LuaValue),
}

impl From<String> for Refused {
    fn from(message: String) -> Self {
        Refused::Message(message)
    }
}

impl Refused {
    /// The error the engine call raises
    pub fn raise<T>(self) -> Result<T, Flow> {
        match self {
            Refused::Message(message) => raise(message),
            Refused::Raised(value) => Err(Flow::Raised(value)),
        }
    }

    /// The error as text, where only text goes on (a RemoteFunction's answer to its caller): a raised string's text, any
    /// other raised value's empty text (as a RemoteFunction answers a callback's table error)
    pub fn text(self) -> String {
        match self {
            Refused::Message(message) => message,
            Refused::Raised(LuaValue::String(text)) => text.to_string_lossy(),
            Refused::Raised(_) => String::new(),
        }
    }
}

/// The engine value of a sent table or buffer: each conversion to Luau (convert::to_lua) rebuilds a new copy.
pub struct Copied(pub Rc<Sent>);

impl LuaUserData for Copied {}

/// The highest slot of the Lua stack a copied table may sit at ([`nested_height`]); one higher is [`STACK_FULL`].
pub const STACK_LIMIT: usize = 300;

/// The error of a table nested too deep for the stack.
pub const STACK_FULL: &str = "Max lua stack size reached";

/// r-engine's guard on one copy: the values an engine call's copy may make (each argument, each array slot walked, holes
/// included, and each dictionary entry, a table counted each time it appears). Roblox has no limit but memory (10,000,000
/// values crossed Fire, Invoke, a ValueCurveKey and JSONEncode in a 0.747 client: the module's notes); this is hundreds of
/// times what a game sends, and r-engine's copy of this many holds about half a gigabyte.
pub const COPY_VALUES: u64 = 1 << 22;

/// The same guard for what JSONEncode writes, which is text and holds no copy: four times as many values, so the 10,000,000 a 0.747
/// client and server wrote (table_breadth.luau) are written here too.
pub const JSON_VALUES: u64 = 1 << 24;

/// r-engine's guard on the bytes one copy makes: the strings and dictionary keys it writes out and buffers' bytes (a string a
/// bindable passes on is shared, not counted); as much as one Luau string may hold.
pub const COPY_BYTES: u64 = 1 << 30;

/// What one engine call's copy has made so far, against r-engine's guard ([`COPY_VALUES`], [`COPY_BYTES`]). Every copy of script
/// tables counts as it goes (this module's, loopback/copier.rs and wire.rs, services/json.rs; server.luau `Data` keeps a
/// count of its own), so a table copied once for each place it appears stops at the guard; a SharedTable conversion checks a
/// table's slots against it before it walks them, and counts the empty ones it walks and the trie slots a deep copy copies
/// (lua/shared_table.rs).
#[derive(Default)]
pub struct Tally {
    pub values: u64,
    pub bytes: u64,
}

impl Tally {
    /// One more value copied, making `bytes` bytes: [`too_large`]'s error past the guard
    #[inline]
    pub fn add(&mut self, bytes: usize) -> Result<(), String> {
        self.values += 1;
        self.bytes += bytes as u64;
        if self.values > COPY_VALUES || self.bytes > COPY_BYTES { Err(self.too_large()) } else { Ok(()) }
    }

    /// One more value written by JSONEncode, of `bytes` bytes: [`too_large`]'s error past its guard ([`JSON_VALUES`])
    #[inline]
    pub fn add_written(&mut self, bytes: usize) -> Result<(), String> {
        self.values += 1;
        self.add_bytes(bytes)?;
        if self.values > JSON_VALUES { Err(too_large(JSON_VALUES, "values")) } else { Ok(()) }
    }

    /// `count` more values made at once (the empty slots a SharedTable conversion walks, the slots of a node its deep copy
    /// copies): [`too_large`]'s error past the guard
    #[inline]
    pub fn add_values(&mut self, count: u64) -> Result<(), String> {
        self.values += count;
        if self.values > COPY_VALUES { Err(self.too_large()) } else { Ok(()) }
    }

    /// Whether `count` more values would still be within the guard, counting nothing: [`too_large`]'s error when they would not
    /// (a SharedTable conversion's check of a table's slots, read at once, before it walks them)
    #[inline]
    pub fn check_values(&self, count: u64) -> Result<(), String> {
        if self.values.saturating_add(count) > COPY_VALUES { Err(too_large(COPY_VALUES, "values")) } else { Ok(()) }
    }

    /// `bytes` more bytes made beside a value (a dictionary key JSONEncode writes): [`too_large`]'s error past the guard
    #[inline]
    pub fn add_bytes(&mut self, bytes: usize) -> Result<(), String> {
        self.bytes += bytes as u64;
        if self.bytes > COPY_BYTES { Err(too_large(COPY_BYTES, "bytes")) } else { Ok(()) }
    }

    #[cold]
    #[doc(hidden)]
    pub fn too_large(&self) -> String {
        if self.values > COPY_VALUES { too_large(COPY_VALUES, "values") } else { too_large(COPY_BYTES, "bytes") }
    }
}

/// The most entries a copy reserves ahead for an array: a table's border (`#t`) can stand for an array part far larger than
/// what it holds (`table.create(n)` with only its last slot set), so a longer array's copy grows as it fills
pub const PRESIZE_LIMIT: usize = 1 << 16;

/// The error of a copy past r-engine's guard ([`Tally`]): more than `limit` `what` (values, bytes)
pub fn too_large(limit: u64, what: &str) -> String {
    format!("r-engine: this copy would make more than {limit} {what} (a table is copied once for each place it appears)")
}

/// The stack height of a table found inside one at `height`: an array's item sits one slot above it, a dictionary's value
/// two (above its key); an error when that is above [`STACK_LIMIT`].
pub fn nested_height(height: usize, array: bool) -> Result<usize, String> {
    let nested = height + if array { 1 } else { 2 };
    if nested > STACK_LIMIT { Err(STACK_FULL.into()) } else { Ok(nested) }
}

/// The bytes a copy of `value` makes: a buffer's
#[inline]
#[doc(hidden)]
pub fn buffer_bytes(value: &LuaValue) -> usize {
    if let LuaValue::Buffer(buffer) = value { buffer.len() } else { 0 }
}

/// A dictionary key of `table` as the receiver sees it (always a string: the module's notes). HttpService:JSONEncode and a
/// localization table's arguments and values name their keys the same way (services/json.rs, services/localization.rs). A
/// key's text is tostring's, called in protected mode: the error it raises, as it was raised, is the copy's
/// ([`Refused::Raised`]). Where that ran a script's code (a table's or a newproxy's `__tostring`), the table's `next` from the
/// key is checked too, as a client's walk takes it next: `invalid key to 'next'` once the code took the key out of the table
/// (`table.clear`; setting its value to nil keeps it).
#[doc(hidden)]
pub fn key_name(lua: &Lua, engine: &Engine, table: &LuaTable, key: &LuaValue) -> Result<Vec<u8>, Refused> {
    let typeof_name;
    let (text, scripted) = match key {
        LuaValue::String(text) => return Ok(text.as_bytes().to_vec()),
        LuaValue::Integer(number) => return Ok(number.to_string().into_bytes()),
        LuaValue::Number(number) => return Ok(integer_of(*number).to_string().into_bytes()),
        LuaValue::Boolean(_) | LuaValue::Thread(_) => return Err(Refused::Message("Invalid table key type used".into())),
        LuaValue::Table(_) => ("Table", true),
        LuaValue::Function(_) => ("Function", false),
        LuaValue::Buffer(_) => ("Buffer", false),
        LuaValue::Vector(_) => ("Vector3", false),
        other => {
            typeof_name = super::super::typeof_value(engine, other);
            (key_type(&typeof_name), typeof_name == "userdata")
        }
    };
    let shown = match protected(engine, lua, "tostring", [key.clone()])? {
        LuaValue::String(shown) => shown.to_string_lossy(),
        _ => String::new(),
    };
    if scripted {
        protected(engine, lua, "next", [LuaValue::Table(table.clone()), key.clone()])?;
    }
    Ok(format!("<{text}> ({shown})").into_bytes())
}

/// The type a dictionary key's name gives a value whose typeof is `kind`: a client's own name for some types, the typeof for
/// the rest (measured in a 0.747 playing client and server: tools/parity/probes/table_keys.luau)
fn key_type(kind: &str) -> &str {
    match kind {
        "EnumItem" => "token",
        "InstanceHandle" => "InstanceRef",
        "CFrame" => "CoordinateFrame",
        "BrickColor" => "int",
        "Rect" => "Rect2D",
        "RBXScriptSignal" => "EventInstance",
        "RBXScriptConnection" => "Connection",
        // (an Enum, `Enum` itself, a RotationCurveKey and a newproxy)
        "Enum" | "Enums" | "RotationCurveKey" | "userdata" => "null",
        other => other,
    }
}

/// The library function `name` called with `args` in protected mode: its first result, or the error it raised, as it was
/// raised (charged what that raise costs a client beyond the call's own: cost.rs [`crate::runtime::cost::COPY_KEY_RAISED`])
fn protected<const N: usize>(engine: &Engine, lua: &Lua, name: &str, args: [LuaValue; N]) -> Result<LuaValue, Refused> {
    let failed = |error: LuaError| Refused::Message(error.to_string());
    let globals = lua.globals();
    let pcall: LuaFunction = globals.get("pcall").map_err(failed)?;
    let function: LuaFunction = globals.get(name).map_err(failed)?;
    let mut call = LuaMultiValue::with_capacity(N + 1);
    call.push_back(LuaValue::Function(function));
    call.extend(args);
    let mut results = pcall.call::<LuaMultiValue>(call).map_err(failed)?.into_iter();
    let ok = matches!(results.next(), Some(LuaValue::Boolean(true)));
    let first = results.next().unwrap_or(LuaValue::Nil);
    if ok {
        return Ok(first);
    }
    if let Ok(state) = engine.state.try_borrow() {
        state.sched.charge(crate::runtime::cost::COPY_KEY_RAISED);
    }
    Err(Refused::Raised(first))
}

/// A number key's integer, as a C cast on x86-64 makes it: toward zero, the least 64-bit integer when out of range.
fn integer_of(number: f64) -> i64 {
    if (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&number) {
        number as i64
    } else {
        i64::MIN
    }
}

/// Pushes an mlua value onto `state` through the raw bridge, returning `Err(LuaError::StackError)`
/// instead of silently leaving the stack one slot short if the bridge push fails.
///
/// # Safety
/// `state` must be a live thread of `engine`'s VM.
#[inline]
#[doc(hidden)]
pub unsafe fn push_bridged_checked<V: mlua::IntoLua>(state: *mut ffi::lua_State, engine: &Engine, value: V) -> LuaResult<()> {
    if unsafe { super::super::raw::push_bridged(state, engine, value) } {
        Ok(())
    } else {
        Err(LuaError::StackError)
    }
}

/// What BindableEvent:Fire's copy of its arguments costs a client past the call (Roblox 0.747, a headless playing client, six
/// sessions of 15-sample medians of 200 calls, nothing connected, beyond `Fire()`'s 0.064 us): 0.133 us when it has arguments and
/// 0.012 an argument (one number 0.145, three 0.169, ten 0.252; a boolean, an Instance or a Vector3 as a number), a string 0.02
/// and 0.0106 ns a byte (10 bytes 0.015 more than a number, 1,000 0.057, 10,000 0.116, 100,000 1.09), a buffer 0.1 and its bytes
/// at the same price (100 bytes 0.101, 100,000 1.16), and a table what SendMessage's copy of it costs (lua/actors.rs MESSAGE_*: an
/// empty one 0.156; its strings' and buffers' bytes as above). With a handler connected it costs what it does without one, past the
/// queueing (cost.rs signal_costs). BindableFunction:Invoke copies its arguments into the engine and out again for its callback,
/// and its callback's results so too: each copy [`copy_price`] (an Invoke of a 10-number table 0.80 us more than one of nothing, of
/// a 10-entry dictionary 1.80, a callback returning a 10-number table 0.77).
pub const FIRE_ARGUMENTS: f64 = 0.133e-6;
pub const FIRE_ARGUMENT: f64 = 0.012e-6;
pub const STRING_SENT: f64 = 0.02e-6;
pub const BUFFER_SENT: f64 = 0.1e-6;
pub const BYTE_SENT: f64 = 0.0106e-9;

/// BindableEvent:Fire's price for the arguments it sends ([`FIRE_ARGUMENTS`]), charged by both its paths (raw.rs Base::FireBindable,
/// services/mod.rs).
pub fn fire_price(arguments: &[Value]) -> f64 {
    if arguments.is_empty() {
        return 0.0;
    }
    let mut tables = 0;
    let mut price = FIRE_ARGUMENTS + arguments.len() as f64 * FIRE_ARGUMENT;
    for value in arguments {
        price += match value {
            Value::String(text) => STRING_SENT + text.as_bytes().len() as f64 * BYTE_SENT,
            Value::Lua(held) => match &**held {
                LuaValue::UserData(userdata) => userdata.borrow::<Copied>().map(|copied| copy_price(&copied.0, true, &mut tables)).unwrap_or(0.0),
                _ => 0.0,
            },
            _ => 0.0,
        };
    }
    if tables > 0 {
        price += super::super::actors::MESSAGE_FIRST_TABLE;
    }
    price
}

/// What a client's copy of `sent` costs ([`FIRE_ARGUMENTS`]): a table SendMessage's prices (each counted in `tables`), a string's
/// and a buffer's bytes [`BYTE_SENT`], a string that is an argument ([`STRING_SENT`]) and a buffer ([`BUFFER_SENT`]) more.
pub fn copy_price(sent: &Sent, top: bool, tables: &mut u32) -> f64 {
    use super::super::actors::{MESSAGE_ENTRY, MESSAGE_ITEM, MESSAGE_TABLE};
    match sent {
        Sent::Value(LuaValue::String(text)) => (if top { STRING_SENT } else { 0.0 }) + text.as_bytes().len() as f64 * BYTE_SENT,
        Sent::Value(_) => 0.0,
        Sent::Buffer(bytes) => BUFFER_SENT + bytes.len() as f64 * BYTE_SENT,
        Sent::Table(entries) => {
            *tables += 1;
            let mut price = MESSAGE_TABLE;
            for (key, item) in entries {
                price += if matches!(key, Key::Index(_)) { MESSAGE_ITEM } else { MESSAGE_ENTRY } + copy_price(item, false, tables);
            }
            price
        }
        Sent::Numbers(numbers) => {
            *tables += 1;
            // (added one at a time, as a table's entries are: a product rounds to another price)
            numbers.iter().fold(MESSAGE_TABLE, |price, _| price + MESSAGE_ITEM)
        }
    }
}

/// The threads of BindableFunction callbacks (app data, made at the first callback set or run): by callback, the thread that set
/// it ([`callback_set`]) and, by the BindableFunction it is set on, the thread of its last run when that run returned
#[doc(hidden)]
pub struct CallbackThreads {
    /// callback -> the thread that set it (weak keys)
    #[doc(hidden)]
    pub setters: LuaTable,
    /// callback -> { [BindableFunction] = thread } (weak keys)
    #[doc(hidden)]
    pub kept: LuaTable,
    /// Callback writes so far on this VM: a run reads it as it begins and as it returns, and looks at its own
    /// instance's last write only when it moved ([`written_since`])
    #[doc(hidden)]
    pub writes: std::cell::Cell<u64>,
    /// Each instance's last callback write, as [`CallbackThreads::writes`] counted it ([`callback_written`])
    written: std::cell::RefCell<rustc_hash::FxHashMap<crate::runtime::InstanceId, u64>>,
}

/// Ensures [`CallbackThreads`] is installed in `lua`'s app data (without cloning its tables).
#[inline]
#[doc(hidden)]
pub fn ensure_callback_threads(lua: &Lua) -> LuaResult<()> {
    if lua.app_data_ref::<CallbackThreads>().is_some() {
        return Ok(());
    }
    init_callback_threads(lua)
}

#[cold]
#[inline(never)]
fn init_callback_threads(lua: &Lua) -> LuaResult<()> {
    let weak = lua.create_table()?;
    weak.raw_set("__mode", "k")?;
    let setters = lua.create_table()?;
    setters.set_metatable(Some(weak.clone()))?;
    let kept = lua.create_table()?;
    kept.set_metatable(Some(weak))?;
    lua.set_app_data(CallbackThreads { setters, kept, writes: std::cell::Cell::new(0), written: Default::default() });
    Ok(())
}

/// A callback member of `id` (OnInvoke, a RemoteFunction's) was written over `old`, the same function again too: the thread a run
/// of `old` kept on it goes to no later run, nor does the thread of a run going on now ([`run_own`])
#[doc(hidden)]
pub fn callback_written(lua: &Lua, engine: &Engine, id: crate::runtime::InstanceId, old: &LuaValue) -> LuaResult<()> {
    let held = {
        let Some(threads) = lua.app_data_ref::<CallbackThreads>() else { return Ok(()) };
        let writes = threads.writes.get().wrapping_add(1);
        threads.writes.set(writes);
        threads.written.borrow_mut().insert(id, writes);
        if let LuaValue::Function(old) = old {
            threads.kept.raw_get::<Option<LuaTable>>(old)?
        } else {
            None
        }
    };
    if let Some(held) = held {
        held.raw_set(super::super::instance_value(lua, engine, id)?, LuaValue::Nil)?;
    }
    Ok(())
}

/// Whether `target`'s callback was written on this VM since `writes` read `began`
fn written_since(lua: &Lua, target: &LuaValue, began: u64) -> bool {
    let Some(threads) = lua.app_data_ref::<CallbackThreads>() else { return false };
    if threads.writes.get() == began {
        return false;
    }
    let LuaValue::UserData(target) = target else { return false };
    super::super::raw::instance_of_ud(target).and_then(|id| threads.written.borrow().get(&id).copied()).is_some_and(|at| at > began)
}

/// A callback member (OnInvoke) set to `value` by the running thread: the callback's thread takes that thread's memory category at
/// every run ([`run_own`])
#[doc(hidden)]
pub fn callback_set(lua: &Lua, value: &LuaValue) -> LuaResult<()> {
    if let LuaValue::Function(callback) = value {
        ensure_callback_threads(lua)?;
        let threads = lua.app_data_ref::<CallbackThreads>().expect("callback threads");
        threads.setters.raw_set(callback, lua.current_thread())?;
    }
    Ok(())
}

#[doc(hidden)]
pub fn keep_returned_thread(lua: &Lua, target: &LuaValue, callback: &LuaFunction, held: Option<LuaTable>, began: u64, thread: &LuaThread) -> LuaResult<()> {
    // SAFETY: `thread` returned cleanly; clear its stack so it reads "dead" and can be reused on the next run.
    unsafe { mlua::ffi::lua_settop(thread.state(), 0) };
    if !written_since(lua, target, began) {
        let held = match held {
            Some(held) => held,
            None => {
                let held = lua.create_table()?;
                lua.app_data_ref::<CallbackThreads>().expect("callback threads").kept.raw_set(callback, &held)?;
                held
            }
        };
        held.raw_set(target, thread)?;
    }
    Ok(())
}
