use crate::{
    bindings::*,
    datatypes::{script_error::invalid_argument, types::*},
    instance::Instance,
    reflection::*,
};
use r_engine_luau::ffi;
use std::{cell::RefCell, collections::HashMap, ffi::CString, rc::Rc};

pub trait Members {
    const MEMBERS: &'static [Member];
}
pub trait Datatype: Members + Clone + 'static {
    const TAG: u8;
    const NAME: &'static str;
    fn read(ud: &LuaAnyUserData) -> LuaResult<Self> {
        ud.with(Clone::clone)
    }
    fn store(self, lua: &Lua) -> LuaResult<LuaAnyUserData> {
        lua.create_userdata(Self::TAG, self)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Get,
    Set,
    Method,
    Meta,
}
type State = *mut ffi::lua_State;

pub enum Primitive {
    Number(f32),
    Vector(glam::Vec3),
}
impl Primitive {
    pub fn value(self) -> LuaValue {
        match self {
            Self::Number(n) => LuaValue::Number(n.into()),
            Self::Vector(v) => native_vector(v),
        }
    }
    unsafe fn push(self, l: State) {
        unsafe {
            match self {
                Self::Number(n) => ffi::lua_pushnumber(l, n.into()),
                Self::Vector(v) => ffi::lua_pushvector(l, v.x, v.y, v.z),
            }
        }
    }
}

// Both paths use the same getter, names and price. Only Copy payloads
// registered by the installer can take the root-free path.
macro_rules! primitive {
    ($ty:ty, $names:expr, $price:expr, $get:expr) => {{
        fn get(v: &$ty) -> Primitive {
            ($get)(v)
        }
        unsafe fn raw(l: *mut r_engine_luau::ffi::lua_State) -> Option<(Primitive, i32)> {
            // SAFETY: index_entry is installed on this type's metatable only.
            let v = unsafe { LuaAnyUserData::copy_tagged::<$ty>(l, 1, <$ty>::TAG) }?;
            Some((get(&v), $price))
        }
        Member::get($names, |lua, args| {
            let v = args.receiver::<$ty>()?;
            crate::datatypes::types::charge_host_nanos(lua, $price);
            get(&v).value().results(lua)
        })
        .with_raw(raw)
    }};
}
pub(crate) use primitive;

unsafe fn index<T: Datatype>(l: State) -> i32 {
    // No Rust drops, VM allocation or host reentry before the fallback.
    // The string is interned, the result fits Luau's reserved C stack.
    unsafe {
        if ffi::lua_type(l, 2) == ffi::LUA_TSTRING {
            let mut size = 0;
            let ptr = ffi::lua_tolstring(l, 2, &mut size);
            let key = std::slice::from_raw_parts(ptr.cast::<u8>(), size);
            for (field, member) in T::MEMBERS.iter().enumerate() {
                // Only a prefix of scalar getters uses the fast path.
                let Some(read) = member.raw else { break };
                if member.names.iter().any(|k| k.as_bytes() == key)
                    && let Some((value, price)) = read(l)
                {
                    ffi::lua_workgetter(l, i32::from(T::TAG), field as i32);
                    if price != 0 {
                        ffi::lua_workhostnanos(l, price);
                    }
                    value.push(l);
                    return 1;
                }
            }
        }
        Lua::host_trampoline()(l)
    }
}
type RawField = unsafe fn(State) -> Option<(Primitive, i32)>;
pub struct Member {
    raw: Option<RawField>,
    names: &'static [&'static str],
    kind: Kind,
    call: Call,
}
impl Member {
    pub const fn with_raw(mut self, getter: RawField) -> Self {
        self.raw = Some(getter);
        self
    }
    pub const fn get(names: &'static [&'static str], call: Call) -> Self {
        Self { raw: None, names, kind: Kind::Get, call }
    }
    pub const fn set(names: &'static [&'static str], call: Call) -> Self {
        Self { raw: None, names, kind: Kind::Set, call }
    }
    pub const fn method(names: &'static [&'static str], call: Call) -> Self {
        Self { raw: None, names, kind: Kind::Method, call }
    }
    pub const fn meta(names: &'static [&'static str], call: Call) -> Self {
        Self { raw: None, names, kind: Kind::Meta, call }
    }
}

#[derive(Default)]
struct Installed {
    registered: u64,
    by_name: HashMap<&'static str, HashMap<Vec<u8>, LuaValue>>,
    enums: HashMap<(&'static str, Option<u32>), LuaAnyUserData>,
    pub exports: Option<LuaTable>,
}
fn intern<T: Datatype>(lua: &Lua, key: (&'static str, Option<u32>), value: T) -> LuaResult<LuaAnyUserData> {
    if let Some(ud) = lua.app_data_ref::<Installed>().and_then(|s| s.enums.get(&key).cloned()) {
        return Ok(ud);
    }
    let ud = lua.create_userdata(T::TAG, value)?;
    lua.app_data_mut::<Installed>()
        .ok_or_else(|| LuaError::message("install datatypes first"))?
        .enums
        .insert(key, ud.clone());
    Ok(ud)
}

// 0 is untyped. 73 belongs to the engine Instance. 128+ are internal.
// The four reflection descriptors are host-only, separate from the public 28.
macro_rules! datatypes {
    ($($tag:ident = $id:literal => $ty:ident $( { $($custom:tt)* } )?),* $(,)?) => {
        pub mod tags { $(pub const $tag:u8=$id;)* }
        $(impl Datatype for $ty {
            const TAG:u8=tags::$tag;
            const NAME:&'static str=stringify!($ty);
            $($($custom)*)?
        })*
        pub fn tag_name(tag:i32)->Option<&'static str>{
            match tag { $($id=>Some($ty::NAME),)* 73=>Some("Instance"), _=>None }
        }
        pub fn install_datatypes(lua:&Lua)->LuaResult<()>{
            if lua.app_data_ref::<Installed>().is_none(){lua.set_app_data(Installed::default())?;}
            $({
                unsafe extern "C-unwind" fn index_entry(l: State) -> i32 {
                    unsafe { index::<$ty>(l) }
                }
                install::<$ty>(lua, index_entry)?;
            })*
            Ok(())
        }
    }
}
datatypes! {
    AXES = 1 => Axes,
    BRICK_COLOR = 2 => BrickColor,
    CFRAME = 3 => CFrame,
    COLOR3 = 4 => Color3,
    COLOR_SEQUENCE = 5 => ColorSequence,
    COLOR_SEQUENCE_KEYPOINT = 6 => ColorSequenceKeypoint,
    CONTENT = 7 => Content,
    ENUM = 8 => Enum {
        fn store(self,lua:&Lua)->LuaResult<LuaAnyUserData>{intern(lua,(self.desc.name,None),self)}
    },
    ENUM_ITEM = 9 => EnumItem {
        fn store(self,lua:&Lua)->LuaResult<LuaAnyUserData>{intern(lua,(self.parent.desc.name,Some(self.value)),self)}
    },
    ENUMS = 10 => Enums,
    FACES = 11 => Faces,
    FONT = 12 => Font {
        fn store(self,lua:&Lua)->LuaResult<LuaAnyUserData>{lua.create_userdata(Self::TAG,RefCell::new(self))}
        fn read(ud:&LuaAnyUserData)->LuaResult<Self>{
            ud.with::<RefCell<Font>,_>(|cell|cell.try_borrow().map(|f| f.clone()).map_err(|_| LuaError::message("Font is borrowed")))?
        }
    },
    NUMBER_RANGE = 13 => NumberRange,
    NUMBER_SEQUENCE = 14 => NumberSequence,
    NUMBER_SEQUENCE_KEYPOINT = 15 => NumberSequenceKeypoint,
    PHYSICAL_PROPERTIES = 16 => PhysicalProperties,
    RAY = 17 => Ray,
    RECT = 18 => Rect,
    REGION3 = 19 => Region3,
    REGION3INT16 = 20 => Region3int16,
    UDIM = 21 => UDim,
    UDIM2 = 22 => UDim2,
    UNIQUE_ID = 23 => UniqueId,
    VECTOR2 = 24 => Vector2,
    VECTOR2INT16 = 25 => Vector2int16,
    VECTOR3 = 26 => Vector3,
    VECTOR3INT16 = 27 => Vector3int16,
    // DOM traversals use into_cached_lua explicitly. Content.Object returns
    // a fresh handle for the same referent, so default storage stays uncached.
    DOM_INSTANCE = 28 => Instance,
    DATABASE = 29 => Database,
    DATABASE_CLASS = 30 => DatabaseClass,
    DATABASE_ENUM = 31 => DatabaseEnum,
    DATABASE_PROPERTY = 32 => DatabaseProperty,
}

pub fn exports(lua: &Lua, make: fn(&Lua) -> LuaResult<LuaTable>) -> LuaResult<LuaTable> {
    install_datatypes(lua)?;
    if let Some(t) = lua.app_data_ref::<Installed>().and_then(|s| s.exports.clone()) {
        return Ok(t);
    }
    let table = make(lua)?;
    lua.app_data_mut::<Installed>().ok_or_else(|| LuaError::message("datatype cache busy"))?.exports =
        Some(table.clone());
    Ok(table)
}

pub fn function(lua: &Lua, owner: &'static str, name: &'static str, call: Call) -> LuaResult<LuaFunction> {
    let debug_name = CString::new(name).unwrap();
    let body = move |lua: &Lua, values: &[LuaValue]| call(lua, Args { lua, values, owner, name, colon: false });
    // Operator metamethods carry their own price. Only an explicit method
    // or constructor call adds the served-call cost.
    if name.starts_with("__") {
        lua.create_function(&debug_name, body)
    } else {
        lua.create_function_with_trampoline(&debug_name, r_engine_luau::CallbackKind::Served, body)
    }
}

fn install<T: Datatype>(lua: &Lua, index_entry: r_engine_luau::CFunction) -> LuaResult<()> {
    let bit = 1u64 << T::TAG;
    if lua.app_data_ref::<Installed>().is_some_and(|s| s.registered & bit != 0) {
        return Ok(());
    }
    let entry = if T::MEMBERS.iter().any(|m| m.raw.is_some()) {
        Some(index_entry)
    } else {
        None
    };
    let mt = metatable(lua, T::TAG, T::NAME, T::MEMBERS, entry)?;
    if T::TAG == tags::FONT {
        lua.register_userdata::<RefCell<Font>>(T::TAG, &mt)?;
    } else {
        lua.register_userdata::<T>(T::TAG, &mt)?;
    }
    lua.app_data_mut::<Installed>().ok_or_else(|| LuaError::message("datatype cache busy"))?.registered |= bit;
    Ok(())
}

// Resolve aliases once per VM. No Lua lookup tables or per-value state.
#[derive(Default)]
struct Entry {
    name: &'static str,
    field: u8,
    get: Option<Call>,
    set: Option<Call>,
    method: Option<Call>,
    cached: Option<LuaFunction>,
}
struct Dispatch {
    tag: u8,
    name: &'static str,
    entries: HashMap<&'static [u8], Entry>,
    quoted: bool,
    fallback: Option<Call>,
    write: Option<Call>,
}
impl Dispatch {
    fn missing(&self, lua: &Lua, key: &str, write: bool, property: bool) -> LuaError {
        charge_host_nanos(lua, 650);
        let name = self.name;
        if property {
            return LuaError::message(format!("{key} member of {name} is read-only and cannot be assigned to"));
        }
        let mut message = String::with_capacity(key.len() + name.len() + 32);
        let quote = if self.quoted && !write { "'" } else { "" };
        message.push_str(quote);
        message.push_str(key);
        message.push_str(quote);
        message.push_str(" is not a valid member of ");
        message.push_str(name);
        LuaError::message(message)
    }
    #[cold]
    fn namecall_miss(&self, lua: &Lua, values: &[LuaValue], key: &[u8]) -> LuaResult<MultiValue> {
        let name = String::from_utf8_lossy(key);
        if !matches!(self.tag, tags::DOM_INSTANCE | tags::ENUM | tags::ENUMS | tags::VECTOR3) {
            return Err(self.missing(lua, &name, false, false));
        }
        // A DOM extension can itself be callable. Enum members and boxed
        // vector fields must produce the VM's ordinary non-function error.
        let read = self.entries.get(key).and_then(|entry| entry.get).or(self.fallback);
        let value = if let Some(read) = read {
            let args = [values[0].clone(), LuaValue::String(lua.create_string(key)?)];
            let results = read(lua, Args { lua, values: &args, owner: self.name, name: "__index", colon: false })?;
            results.first().cloned().unwrap_or_default()
        } else {
            LuaValue::Nil
        };
        match value {
            LuaValue::Function(f) => f.call(values),
            LuaValue::Nil => {
                Err(LuaError::at_caller(format!("attempt to call missing method '{name}' of {}", self.name)))
            }
            other => Err(LuaError::at_caller(format!(
                "attempt to call a {} value",
                crate::datatypes::script_error::type_name(lua, &other)
            ))),
        }
    }
    fn access(&self, lua: &Lua, values: &[LuaValue], write: bool) -> LuaResult<MultiValue> {
        let key = &values[1];
        let fallback = if write { self.write } else { self.fallback };
        let owner = self.name;
        let args = Args { lua, values, owner, name: if write { "__newindex" } else { "__index" }, colon: false };
        let owned;
        let bytes = match key {
            LuaValue::String(_) => {
                // This is the live callback's second stack slot. The argument root
                // keeps its interned bytes alive across nested calls.
                let mut len = 0;
                let ptr = unsafe { ffi::lua_tolstring(lua.state(), 2, &mut len) };
                if ptr.is_null() {
                    return Err(LuaError::Stack);
                }
                unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), len) }
            }
            _ if fallback.is_some() => return fallback.unwrap()(lua, args),
            _ if self.tag == tags::VECTOR3 => return LuaValue::Nil.results(lua),
            LuaValue::Number(_) if self.quoted || write => {
                owned = lua.coerce_string(key)?.ok_or(LuaError::Stack)?.to_bytes()?;
                &owned
            }
            _ => return Err(invalid_argument(lua, 2, None, "string", key)),
        };
        let entry = self.entries.get(bytes);
        if let Some(entry) = entry {
            let name = entry.name;
            if let Some(call) = if write { entry.set } else { entry.get } {
                if !write {
                    unsafe { ffi::lua_workgetter(lua.state(), i32::from(self.tag), i32::from(entry.field)) };
                }
                return call(lua, Args { name, ..args });
            }
            if !write && let Some(call) = entry.method {
                let f = match &entry.cached {
                    Some(f) => f.clone(),
                    None => function(lua, owner, name, call)?,
                };
                return LuaValue::Function(f).results(lua);
            }
        }
        if let Some(call) = fallback {
            if matches!(self.tag, tags::ENUM | tags::ENUMS) {
                let parent = if self.tag == tags::ENUM { args.receiver::<Enum>()?.desc.name } else { "" };
                if let Some(state) = lua.app_data_ref::<Installed>()
                    && let Some(v) = state.by_name.get(parent).and_then(|values| values.get(bytes))
                {
                    return v.clone().results(lua);
                }
                let result = call(lua, args)?;
                if let Some(mut state) = lua.app_data_mut::<Installed>() {
                    state.by_name.entry(parent).or_default().insert(bytes.to_vec(), result[0].clone());
                }
                return Ok(result);
            }
            return call(lua, args);
        }
        if self.tag == tags::VECTOR3 {
            return LuaValue::Nil.results(lua);
        }
        let key = String::from_utf8_lossy(bytes);
        if matches!(self.tag, tags::AXES | tags::FACES | tags::ENUM_ITEM | tags::CONTENT | tags::FONT) {
            let op = if write { "set" } else { "get" };
            return Err(LuaError::message(format!("attempt to {op} an unknown field '{key}'")));
        }
        Err(self.missing(lua, &key, write, entry.is_some_and(|e| e.get.is_some())))
    }
}

fn metatable(
    lua: &Lua,
    tag: u8,
    name: &'static str,
    members: &'static [Member],
    entry: Option<r_engine_luau::CFunction>,
) -> LuaResult<LuaTable> {
    use tags::*;
    let mt = lua.create_table()?;
    mt.set_field("__type", name.into_value(lua)?)?;
    mt.set_field("__metatable", "The metatable is locked".into_value(lua)?)?;
    let fresh = matches!(tag, CFRAME | COLOR3 | UDIM2 | VECTOR2);
    let mut dispatch = Dispatch {
        tag,
        name,
        entries: HashMap::with_capacity(members.len()),
        quoted: !fresh && !matches!(tag, RAY | REGION3),
        fallback: None,
        write: None,
    };
    assert!(members.len() <= 256);
    for (field, m) in members.iter().enumerate() {
        for &key in m.names {
            if m.kind == Kind::Meta {
                match key {
                    "__index" => dispatch.fallback = Some(m.call),
                    "__newindex" => dispatch.write = Some(m.call),
                    _ => mt.set_field(key, LuaValue::Function(function(lua, name, key, m.call)?))?,
                }
                continue;
            }
            let entry =
                dispatch.entries.entry(key.as_bytes()).or_insert_with(|| Entry { name: key, ..Entry::default() });
            match m.kind {
                Kind::Get => {
                    entry.field = field as u8;
                    entry.get = Some(m.call);
                }
                Kind::Set => entry.set = Some(m.call),
                Kind::Method => {
                    entry.method = Some(m.call);
                    if !fresh {
                        entry.cached = Some(function(lua, name, key, m.call)?);
                    }
                }
                Kind::Meta => unreachable!(),
            }
        }
    }
    let dispatch = Rc::new(dispatch);
    for write in [false, true] {
        // With no handler Luau reports its own positioned "attempt to index" error.
        if tag == UNIQUE_ID || write && matches!(tag, AXES | CONTENT | ENUM | ENUM_ITEM | ENUMS | FACES | VECTOR3) {
            continue;
        }
        let d = dispatch.clone();
        let (key, debug) = if write { ("__newindex", c"__newindex") } else { ("__index", c"__index") };
        let dispatch = move |lua: &Lua, args: &[LuaValue]| d.access(lua, args, write);
        let entry = entry.filter(|_| !write).unwrap_or_else(Lua::host_trampoline);
        // SAFETY: both entries preserve the callback upvalue and arguments on fallback.
        let f = unsafe { lua.create_function_with_entry(debug, entry, dispatch)? };
        mt.set_field(key, LuaValue::Function(f))?;
    }
    if members.iter().any(|m| m.kind == Kind::Method) {
        let last = std::cell::Cell::new(None::<(i32, &'static str, Call)>);
        mt.set_field(
            "__namecall",
            LuaValue::Function(lua.create_function(c"__namecall", move |lua, values| {
                let mut atom = -1;
                // The interned name lives on the active thread. No allocation or VM entry before lookup.
                let ptr = unsafe { ffi::lua_namecallatom(lua.state(), &mut atom) };
                if ptr.is_null() {
                    return Err(LuaError::message("invalid namecall"));
                }
                let bytes = unsafe { std::ffi::CStr::from_ptr(ptr) }.to_bytes();
                if let Some((id, name, call)) = last.get()
                    && id == atom
                    && bytes == name.as_bytes()
                {
                    return call(lua, Args { lua, values, owner: dispatch.name, name, colon: true });
                }
                let Some((name, call)) =
                    dispatch.entries.get(bytes).and_then(|entry| entry.method.map(|f| (entry.name, f)))
                else {
                    return dispatch.namecall_miss(lua, values, bytes);
                };
                if (0..=i16::MAX as i32).contains(&atom) {
                    last.set(Some((atom, name, call)))
                }
                call(lua, Args { lua, values, owner: dispatch.name, name, colon: true })
            })?),
        )?;
    }
    Ok(mt)
}
