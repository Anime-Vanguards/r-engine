//! Standalone Lune-compatible Luau runner (`r-engine lune <script.luau> [args...]` and `r-engine lune --batch <jobs.json>`).
//!
//! Runs Luau scripts against the seven core `@lune/*` built-in libraries (`@lune/fs`, `@lune/luau`,
//! `@lune/process`, `@lune/roblox`, `@lune/serde`, `@lune/stdio`, `@lune/task`) using `r-engine`'s
//! patched Luau JIT VM, hybrid fast `longjmp` error recovery, native SIMD `Vector3`, thread-local
//! `lune-roblox` DOM, and `mimalloc`. In `--batch` mode, worker threads share compiled bytecode
//! and immutable `git show <hash>:<path>` results across every job in one process and emit a
//! sound read-set trace (`cacheable`, `files`, `dirs`, `stats`, `env`, `gitShows`) per job.

#[path = "atan2.rs"]
mod atan2;

use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{BTreeSet, VecDeque},
    ffi::{c_int, c_void},
    fs,
    hash::{Hash, Hasher},
    io::Write,
    path::Path,
    process::{Command, Stdio},
    rc::Rc,
    sync::{
        Arc, Mutex, OnceLock, RwLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant, UNIX_EPOCH},
};

use crate::luau::{ffi, prelude::*};
use rustc_hash::{FxHashMap, FxHashSet};
use serde::Deserialize;
use serde_json::{Map as JsonMap, Value as Json, json};

mod query;

use lune_roblox::{
    datatypes::types as rbx_types,
    document::{Document, DocumentFormat, DocumentKind},
    instance::{Instance as RbxInstance, registry::InstanceRegistry, reset_internal_dom},
    reflection::{Database as ReflectionDatabase, DatabaseClass, DatabaseEnum, DatabaseProperty},
};

unsafe extern "C-unwind" {
    fn lua_setworkcounting(L: *mut ffi::lua_State, enabled: c_int);
}

/// Lightweight userdata wrapper for `@lune/roblox`'s reflection database.
///
/// Returning `lune_roblox::reflection::Database` directly instantiates `lune-roblox`'s
/// `DomValueToLua` and `crate::luau::UserDataRegistry` for every Roblox datatype inside this crate.
/// Delegating to `lune-roblox`'s compiled database methods and `lune_roblox::datatypes::create`
/// preserves the exact Lua API while instantiating only this single userdata type.
#[derive(Clone)]
enum ReflHandle {
    Db(ReflectionDatabase, LuaValue),
    Class(DatabaseClass, LuaValue),
    Enum(DatabaseEnum),
    Prop(DatabaseProperty),
}

fn lune_enum_value(enums: &LuaValue, enum_name: &str, value: u32) -> Option<LuaValue> {
    let db = rbx_reflection_database::get().ok()?;
    let desc = db.enums.get(enum_name)?;
    let (item_name, _) = desc.items.iter().find(|(_, v)| **v == value)?;
    let enum_val: LuaValue = match enums {
        LuaValue::UserData(ud) => ud.field(enum_name).ok()?,
        LuaValue::Table(tbl) => tbl.lookup(enum_name).ok()?,
        _ => return None,
    };
    match enum_val {
        LuaValue::UserData(ud) => ud.field(item_name).ok(),
        LuaValue::Table(tbl) => tbl.lookup(*item_name).ok(),
        _ => None,
    }
}

fn lune_dom_variant_to_lua(lua: &Lua, enums: &LuaValue, variant: &rbx_dom_weak::types::Variant) -> Option<LuaValue> {
    use rbx_dom_weak::types::{self as dom, Variant as DomVariant};

    let result: LuaResult<LuaValue> = match variant {
        DomVariant::Vector3(v) => Ok(LuaValue::Vector([v.x, v.y, v.z])),
        DomVariant::Bool(b) => Ok(LuaValue::Boolean(*b)),
        DomVariant::Int64(i) => Ok(LuaValue::Number(*i as f64)),
        DomVariant::Int32(i) => Ok(LuaValue::Number(*i as f64)),
        DomVariant::Float64(n) => Ok(LuaValue::Number(*n)),
        DomVariant::Float32(n) => Ok(LuaValue::Number(*n as f64)),
        DomVariant::String(s) => lua.create_string(s).map(LuaValue::String),
        DomVariant::BinaryString(s) => lua.create_string(s).map(LuaValue::String),
        DomVariant::ContentId(s) => lua.create_string(AsRef::<str>::as_ref(s)).map(LuaValue::String),
        DomVariant::Ref(value) => match RbxInstance::new_opt(*value) {
            Some(inst) => inst.into_cached_lua(lua),
            None => Ok(LuaValue::Nil),
        },
        DomVariant::OptionalCFrame(None) | DomVariant::PhysicalProperties(dom::PhysicalProperties::Default) => Ok(LuaValue::Nil),
        DomVariant::Axes(v) => lune_roblox::Datatype::store(rbx_types::Axes::from(*v), lua).map(LuaValue::UserData),
        DomVariant::BrickColor(v) => lune_roblox::Datatype::store(rbx_types::BrickColor::from(*v), lua).map(LuaValue::UserData),
        DomVariant::CFrame(v) | DomVariant::OptionalCFrame(Some(v)) => {
            lune_roblox::Datatype::store(rbx_types::CFrame::from(*v), lua).map(LuaValue::UserData)
        }
        DomVariant::Color3(v) => lune_roblox::Datatype::store(rbx_types::Color3::from(*v), lua).map(LuaValue::UserData),
        DomVariant::Color3uint8(v) => lune_roblox::Datatype::store(rbx_types::Color3::from(*v), lua).map(LuaValue::UserData),
        DomVariant::ColorSequence(v) => {
            lune_roblox::Datatype::store(rbx_types::ColorSequence::from(v.clone()), lua).map(LuaValue::UserData)
        }
        DomVariant::Content(v) => lune_roblox::Datatype::store(rbx_types::Content::from(v.clone()), lua).map(LuaValue::UserData),
        DomVariant::EnumItem(v) => return lune_enum_value(enums, &v.ty, v.value),
        DomVariant::Faces(v) => lune_roblox::Datatype::store(rbx_types::Faces::from(*v), lua).map(LuaValue::UserData),
        DomVariant::Font(v) => lune_roblox::Datatype::store(rbx_types::Font::from(v.clone()), lua).map(LuaValue::UserData),
        DomVariant::NumberRange(v) => lune_roblox::Datatype::store(rbx_types::NumberRange::from(*v), lua).map(LuaValue::UserData),
        DomVariant::NumberSequence(v) => {
            lune_roblox::Datatype::store(rbx_types::NumberSequence::from(v.clone()), lua).map(LuaValue::UserData)
        }
        DomVariant::PhysicalProperties(dom::PhysicalProperties::Custom(v)) => {
            lune_roblox::Datatype::store(rbx_types::PhysicalProperties::from(*v), lua).map(LuaValue::UserData)
        }
        DomVariant::Ray(v) => lune_roblox::Datatype::store(rbx_types::Ray::from(*v), lua).map(LuaValue::UserData),
        DomVariant::Rect(v) => lune_roblox::Datatype::store(rbx_types::Rect::from(*v), lua).map(LuaValue::UserData),
        DomVariant::Region3(v) => lune_roblox::Datatype::store(rbx_types::Region3::from(*v), lua).map(LuaValue::UserData),
        DomVariant::Region3int16(v) => {
            lune_roblox::Datatype::store(rbx_types::Region3int16::from(*v), lua).map(LuaValue::UserData)
        }
        DomVariant::UDim(v) => lune_roblox::Datatype::store(rbx_types::UDim::from(*v), lua).map(LuaValue::UserData),
        DomVariant::UDim2(v) => lune_roblox::Datatype::store(rbx_types::UDim2::from(*v), lua).map(LuaValue::UserData),
        DomVariant::UniqueId(v) => lune_roblox::Datatype::store(rbx_types::UniqueId::from(*v), lua).map(LuaValue::UserData),
        DomVariant::Vector2(v) => lune_roblox::Datatype::store(rbx_types::Vector2::from(*v), lua).map(LuaValue::UserData),
        DomVariant::Vector2int16(v) => {
            lune_roblox::Datatype::store(rbx_types::Vector2int16::from(*v), lua).map(LuaValue::UserData)
        }
        DomVariant::Vector3int16(v) => {
            lune_roblox::Datatype::store(rbx_types::Vector3int16::from(*v), lua).map(LuaValue::UserData)
        }
        _ => return None,
    };
    result.ok()
}

fn lune_default_properties(lua: &Lua, class: DatabaseClass, enums: &LuaValue) -> LuaResult<LuaTable> {
    let class_name = class.get_name();
    let rbx_db = rbx_reflection_database::get().ok();
    let class_desc = rbx_db.and_then(|d| d.classes.get(class_name.as_str()));
    let defaults = class.get_defaults();
    let out = lua.create_table_with_capacity(0, defaults.len())?;
    for (name, prop) in defaults {
        let value = if let rbx_dom_weak::types::Variant::Enum(enum_value) = prop {
            class_desc.and_then(|cd| {
                let prop_desc = cd.properties.get(name.as_str())?;
                if let rbx_reflection::DataType::Enum(enum_name) = &prop_desc.data_type {
                    lune_enum_value(enums, enum_name, enum_value.to_u32())
                } else {
                    None
                }
            })
        } else {
            lune_dom_variant_to_lua(lua, enums, &prop)
        };
        if let Some(value) = value {
            out.raw_put(name, value)?;
        }
    }
    Ok(out)
}

const REFLECTION: u8 = 54;

fn install_reflection(lua: &Lua) -> LuaResult<()> {
    use crate::luau::Scalar;
    let mt = lua.create_table()?;
    mt.raw_put("__metatable", "The metatable is locked")?;
    mt.raw_put("__eq", lua.create_scalar(c"__eq", |_, args| {
            let this = args[0].as_userdata()?.view::<ReflHandle>()?;
            let other = args[1].as_userdata()?;
            let Ok(other) = other.view::<ReflHandle>() else {
                return Ok(false);
            };
            Ok(match (&*this, &*other) {
                (ReflHandle::Db(_, _), ReflHandle::Db(_, _)) => true,
                (ReflHandle::Class(a, _), ReflHandle::Class(b, _)) => a == b,
                (ReflHandle::Enum(a), ReflHandle::Enum(b)) => a == b,
                (ReflHandle::Prop(a), ReflHandle::Prop(b)) => a == b,
                _ => false,
            })
        })?)?;
    mt.raw_put("__tostring", lua.create_scalar(c"__tostring", |_, args| {
            let this = args[0].as_userdata()?.view::<ReflHandle>()?;
            Ok(match &*this {
                ReflHandle::Db(db, _) => db.to_string(),
                ReflHandle::Class(c, _) => c.to_string(),
                ReflHandle::Enum(e) => e.to_string(),
                ReflHandle::Prop(p) => p.to_string(),
            })
        })?)?;
    mt.raw_put("__index", lua.create_function_one(c"__index", |lua, args| {
        let this = args[0].as_userdata()?.view::<ReflHandle>()?;
        let key = LuaValue::argument::<String>(args, 1)?;
        match &*this {
            ReflHandle::Db(db, enums) => {
                let db = *db;
                match key.as_str() {
                    "Version" => db.get_version().value(lua),
                    "GetEnumNames" => lua.create_scalar(c"", move |lua, input| {
                        let _self = input.first().cloned().unwrap_or_default();
                        lua.sequence(db.get_enum_names()).map(LuaValue::Table)
                    })
                        .map(LuaValue::Function),
                    "GetClassNames" => lua.create_scalar(c"", move |lua, input| {
                        let _self = input.first().cloned().unwrap_or_default();
                        lua.sequence(db.get_class_names()).map(LuaValue::Table)
                    })
                        .map(LuaValue::Function),
                    "GetEnum" => lua.create_scalar(c"", move |lua, input| {
                        let _self = input.first().cloned().unwrap_or_default();
                        let name = LuaValue::argument::<String>(input, 1)?;
                        match db.get_enum(name) {
                        Some(e) => lua.create_userdata(REFLECTION, ReflHandle::Enum(e)).map(LuaValue::UserData),
                        None => Ok(LuaValue::Nil),
                    }
                    })
                    .map(LuaValue::Function),
                    "GetClass" => {
                        let enums = enums.clone();
                        lua.create_scalar(c"", move |lua, input| {
                            let _self = input.first().cloned().unwrap_or_default();
                            let name = LuaValue::argument::<String>(input, 1)?;
                            match db.get_class(name) {
                            Some(c) => lua.create_userdata(REFLECTION, ReflHandle::Class(c, enums.clone())).map(LuaValue::UserData),
                            None => Ok(LuaValue::Nil),
                        }
                        })
                        .map(LuaValue::Function)
                    }
                    "FindEnum" => lua.create_scalar(c"", move |lua, input| {
                        let _self = input.first().cloned().unwrap_or_default();
                        let name = LuaValue::argument::<String>(input, 1)?;
                        match db.find_enum(name) {
                        Some(e) => lua.create_userdata(REFLECTION, ReflHandle::Enum(e)).map(LuaValue::UserData),
                        None => Ok(LuaValue::Nil),
                    }
                    })
                    .map(LuaValue::Function),
                    "FindClass" => {
                        let enums = enums.clone();
                        lua.create_scalar(c"", move |lua, input| {
                            let _self = input.first().cloned().unwrap_or_default();
                            let name = LuaValue::argument::<String>(input, 1)?;
                            match db.find_class(name) {
                            Some(c) => lua.create_userdata(REFLECTION, ReflHandle::Class(c, enums.clone())).map(LuaValue::UserData),
                            None => Ok(LuaValue::Nil),
                        }
                        })
                        .map(LuaValue::Function)
                    }
                    _ => Ok(LuaValue::Nil),
                }
            }
            ReflHandle::Enum(e) => match key.as_str() {
                "Name" => e.get_name().value(lua),
                "Items" => {
                    let items = e.get_items();
                    let tbl = lua.create_table_with_capacity(0, items.len())?;
                    for (name, val) in items {
                        tbl.raw_put(name, val)?;
                    }
                    Ok(LuaValue::Table(tbl))
                }
                _ => Ok(LuaValue::Nil),
            },
            ReflHandle::Class(c, enums) => match key.as_str() {
                "Name" => c.get_name().value(lua),
                "Superclass" => c.get_superclass().value(lua),
                "Tags" => lua.sequence(c.get_tags_str()).map(LuaValue::Table),
                "Properties" => {
                    let props = c.get_properties();
                    let tbl = lua.create_table_with_capacity(0, props.len())?;
                    for (name, prop) in props {
                        tbl.raw_put(name, lua.create_userdata(REFLECTION, ReflHandle::Prop(prop))?)?;
                    }
                    Ok(LuaValue::Table(tbl))
                }
                "DefaultProperties" => lune_default_properties(lua, *c, enums).map(LuaValue::Table),
                _ => Ok(LuaValue::Nil),
            },
            ReflHandle::Prop(p) => match key.as_str() {
                "Name" => p.get_name().value(lua),
                "Datatype" => p.get_datatype_name().value(lua),
                "Scriptability" => p.get_scriptability_str().value(lua),
                "Tags" => lua.sequence(p.get_tags_str()).map(LuaValue::Table),
                _ => Ok(LuaValue::Nil),
            },
        }
    })?)?;
    lua.register_userdata::<ReflHandle>(REFLECTION, &mt)
}

// Process-wide shared caches across `--batch` workers

#[derive(Clone)]
struct CachedBytecode {
    source: Arc<[u8]>,
    opt: u8,
    dbg: u8,
    cov: u8,
    bytecode: Arc<[u8]>,
}

static BYTECODE_CACHE: OnceLock<RwLock<FxHashMap<u64, Vec<CachedBytecode>>>> = OnceLock::new();

#[derive(Clone)]
struct CachedProcessOutput {
    ok: bool,
    pub code: i32,
    stdout: Arc<[u8]>,
    stderr: Arc<[u8]>,
}

static GIT_SHOW_CACHE: OnceLock<RwLock<FxHashMap<String, CachedProcessOutput>>> = OnceLock::new();

// 64-way sharded read-only filesystem cache scoped to a single `r-engine lune --batch` run.
// Avoids repeating hundreds of thousands of Windows NTFS opens across repo-walking census tests.
// Automatically disabled if any job writes/removes/moves inside the repository.
const FS_CACHE_SHARDS: usize = 64;
const FS_CACHE_MAX_BYTES: usize = 256 * 1024 * 1024;

#[derive(Clone, Copy)]
enum CachedStat {
    File,
    Dir,
    Missing,
}

impl CachedStat {
    #[doc(hidden)]
    pub fn as_str(self) -> &'static str {
        match self {
            CachedStat::File => "file",
            CachedStat::Dir => "dir",
            CachedStat::Missing => "missing",
        }
    }
}

#[doc(hidden)]
pub struct BatchFsCache {
    #[doc(hidden)]
    pub disabled: AtomicBool,
    cached_bytes: AtomicUsize,
    files: [RwLock<FxHashMap<String, Option<Arc<[u8]>>>>; FS_CACHE_SHARDS],
    dirs: [RwLock<FxHashMap<String, Option<Arc<[String]>>>>; FS_CACHE_SHARDS],
    stats: [RwLock<FxHashMap<String, CachedStat>>; FS_CACHE_SHARDS],
}

impl BatchFsCache {
    #[doc(hidden)]
    pub fn new() -> Self {
        Self {
            disabled: AtomicBool::new(false),
            cached_bytes: AtomicUsize::new(0),
            files: std::array::from_fn(|_| RwLock::new(FxHashMap::default())),
            dirs: std::array::from_fn(|_| RwLock::new(FxHashMap::default())),
            stats: std::array::from_fn(|_| RwLock::new(FxHashMap::default())),
        }
    }

    fn shard_of(key: &str) -> usize {
        let mut h = rustc_hash::FxHasher::default();
        key.hash(&mut h);
        (h.finish() as usize) & (FS_CACHE_SHARDS - 1)
    }

    #[doc(hidden)]
    pub fn invalidate_if_repo_path(&self, raw_path: &str) {
        if touches_repo(raw_path) {
            self.disable();
        }
    }

    /// Every read goes to the disk from now on: a job may have changed what an earlier one read
    fn disable(&self) {
        self.disabled.store(true, Ordering::Release);
    }

    fn stat(&self, norm: &str, raw_path: &str) -> CachedStat {
        if self.disabled.load(Ordering::Acquire) || !is_inside_repo(norm) {
            return os_stat(raw_path);
        }
        let shard = Self::shard_of(norm);
        if let Ok(guard) = self.stats[shard].read()
            && let Some(&hit) = guard.get(norm)
        {
            return hit;
        }
        let val = os_stat(raw_path);
        if !self.disabled.load(Ordering::Acquire)
            && let Ok(mut guard) = self.stats[shard].write()
        {
            guard.insert(norm.to_string(), val);
        }
        val
    }

    fn read_file(&self, norm: &str, raw_path: &str) -> std::io::Result<Arc<[u8]>> {
        if self.disabled.load(Ordering::Acquire) || !is_inside_repo(norm) {
            return fs::read(raw_path).map(|v| Arc::from(v.as_slice()));
        }
        let shard = Self::shard_of(norm);
        if let Ok(guard) = self.files[shard].read()
            && let Some(hit) = guard.get(norm)
        {
            return match hit {
                Some(bytes) => Ok(bytes.clone()),
                None => Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("cached missing file: {raw_path}"),
                )),
            };
        }
        match fs::read(raw_path) {
            Ok(bytes) => {
                let arc: Arc<[u8]> = Arc::from(bytes.as_slice());
                let prev = self.cached_bytes.fetch_add(arc.len(), Ordering::Relaxed);
                if prev + arc.len() <= FS_CACHE_MAX_BYTES
                    && !self.disabled.load(Ordering::Acquire)
                    && let Ok(mut guard) = self.files[shard].write()
                {
                    guard.insert(norm.to_string(), Some(arc.clone()));
                } else {
                    self.cached_bytes.fetch_sub(arc.len(), Ordering::Relaxed);
                }
                Ok(arc)
            }
            Err(e) => {
                if e.kind() == std::io::ErrorKind::NotFound
                    && !self.disabled.load(Ordering::Acquire)
                    && let Ok(mut guard) = self.files[shard].write()
                {
                    guard.insert(norm.to_string(), None);
                }
                Err(e)
            }
        }
    }

    fn read_dir(&self, norm: &str, raw_path: &str) -> std::io::Result<Arc<[String]>> {
        if self.disabled.load(Ordering::Acquire) || !is_inside_repo(norm) {
            return os_read_dir(raw_path).map(|v| Arc::from(v.into_boxed_slice()));
        }
        let shard = Self::shard_of(norm);
        if let Ok(guard) = self.dirs[shard].read()
            && let Some(hit) = guard.get(norm)
        {
            return match hit {
                Some(entries) => Ok(entries.clone()),
                None => Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("cached missing dir: {raw_path}"),
                )),
            };
        }
        match os_read_dir(raw_path) {
            Ok(entries) => {
                let arc: Arc<[String]> = Arc::from(entries.into_boxed_slice());
                if !self.disabled.load(Ordering::Acquire)
                    && let Ok(mut guard) = self.dirs[shard].write()
                {
                    guard.insert(norm.to_string(), Some(arc.clone()));
                }
                Ok(arc)
            }
            Err(e) => {
                if e.kind() == std::io::ErrorKind::NotFound
                    && !self.disabled.load(Ordering::Acquire)
                    && let Ok(mut guard) = self.dirs[shard].write()
                {
                    guard.insert(norm.to_string(), None);
                }
                Err(e)
            }
        }
    }
}

fn os_stat(raw_path: &str) -> CachedStat {
    stat_kind(&fs::metadata(raw_path))
}

fn stat_kind(meta: &std::io::Result<fs::Metadata>) -> CachedStat {
    match meta {
        Ok(m) if m.is_file() => CachedStat::File,
        Ok(m) if m.is_dir() => CachedStat::Dir,
        _ => CachedStat::Missing,
    }
}

fn os_read_dir(raw_path: &str) -> std::io::Result<Vec<String>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(raw_path)? {
        let entry = entry?;
        entries.push(entry.file_name().to_string_lossy().into_owned());
    }
    Ok(entries)
}

fn hash_bytes(bytes: &[u8], opt: u8, dbg: u8, cov: u8) -> u64 {
    let mut hasher = rustc_hash::FxHasher::default();
    bytes.hash(&mut hasher);
    opt.hash(&mut hasher);
    dbg.hash(&mut hasher);
    cov.hash(&mut hasher);
    hasher.finish()
}

fn compile_cached(source: &[u8], opt: u8, dbg: u8, cov: u8) -> LuaResult<Arc<[u8]>> {
    let cache = BYTECODE_CACHE.get_or_init(|| RwLock::new(FxHashMap::default()));
    let key = hash_bytes(source, opt, dbg, cov);
    if let Ok(guard) = cache.read()
        && let Some(bucket) = guard.get(&key)
        && let Some(entry) = bucket.iter().find(|e| e.opt == opt && e.dbg == dbg && e.cov == cov && e.source.as_ref() == source)
    {
        return Ok(entry.bytecode.clone());
    }
    let compiled = crate::luau::Compiler { optimization: opt, debug: dbg, coverage: cov, ..Default::default() }.compile(source)?;
    let bytecode: Arc<[u8]> = compiled.into_bytes().into();
    let entry = CachedBytecode {
        source: Arc::from(source),
        opt,
        dbg,
        cov,
        bytecode: bytecode.clone(),
    };
    if let Ok(mut guard) = cache.write() {
        let bucket = guard.entry(key).or_default();
        if !bucket.iter().any(|e| e.opt == opt && e.dbg == dbg && e.cov == cov && e.source.as_ref() == source) {
            bucket.push(entry);
        }
    }
    Ok(bytecode)
}

fn is_luau_bytecode(bytes: &[u8]) -> bool {
    matches!(bytes, [3, ..] | [4..=20, 1..=3, ..])
}

fn apply_codegen(lua: &Lua, func: &LuaFunction, enabled: bool) {
    if !enabled {
        return;
    }
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    let _ = func.compile_native();
    let _ = (lua, func);
}

// Path normalization & sound read-set tracer (matches tools/lune-trace.luau)

#[derive(Default)]
#[doc(hidden)]
pub struct TraceState {
    enabled: bool,
    #[doc(hidden)]
    pub cacheable: bool,
    files: FxHashSet<String>,
    dirs: FxHashSet<String>,
    stats: FxHashMap<String, &'static str>,
    env: FxHashMap<String, Option<String>>,
    git_shows: FxHashSet<String>,
}

impl TraceState {
    #[doc(hidden)]
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            cacheable: true,
            ..Self::default()
        }
    }

    fn record_stat_known(&mut self, norm: String, kind: CachedStat) {
        if !self.enabled {
            return;
        }
        if !is_inside_repo(&norm) {
            self.cacheable = false;
            return;
        }
        self.stats.entry(norm).or_insert_with(|| kind.as_str());
    }

    fn record_file_read_norm(&mut self, norm: &str) {
        if !self.enabled {
            return;
        }
        if !is_inside_repo(norm) {
            self.cacheable = false;
            return;
        }
        if !self.files.contains(norm) {
            self.files.insert(norm.to_string());
        }
    }

    fn record_dir_read_norm(&mut self, norm: &str) {
        if !self.enabled {
            return;
        }
        if !is_inside_repo(norm) {
            self.cacheable = false;
            return;
        }
        if !self.dirs.contains(norm) {
            self.dirs.insert(norm.to_string());
        }
    }

    fn record_env(&mut self, key: &str, value: Option<String>) {
        if !self.enabled {
            return;
        }
        self.env.entry(key.to_string()).or_insert(value);
    }

    #[doc(hidden)]
    pub fn taint(&mut self) {
        if self.enabled {
            self.cacheable = false;
        }
    }

    fn to_json(&self, passed: bool) -> Json {
        let mut env_rows: Vec<(&String, &Option<String>)> = self.env.iter().collect();
        crate::sort::by(&mut env_rows, |a, b| a.0.cmp(b.0));
        let env_pairs: Vec<Json> = env_rows
            .into_iter()
            .map(|(k, v)| match v {
                Some(s) => json!([k, s]),
                None => json!([k, false]),
            })
            .collect();
        let mut files: Vec<&String> = self.files.iter().collect();
        crate::sort::ord(&mut files);
        let mut dirs: Vec<&String> = self.dirs.iter().collect();
        crate::sort::ord(&mut dirs);
        let mut git_shows: Vec<&String> = self.git_shows.iter().collect();
        crate::sort::ord(&mut git_shows);
        let mut stats_rows: Vec<(&String, &&'static str)> = self.stats.iter().collect();
        crate::sort::by(&mut stats_rows, |a, b| a.0.cmp(b.0));
        let mut stats = JsonMap::with_capacity(stats_rows.len());
        for (k, v) in stats_rows {
            stats.insert(k.clone(), Json::String((*v).to_string()));
        }
        json!({
            "cacheable": passed && self.cacheable,
            "files": files,
            "dirs": dirs,
            "stats": Json::Object(stats),
            "env": env_pairs,
            "gitShows": git_shows,
        })
    }
}

#[doc(hidden)]
pub fn normalize_path(raw: &str) -> String {
    let mut path = raw.replace('\\', "/");
    let prefix = if path.starts_with('/') {
        "/".to_string()
    } else if path.len() >= 3
        && path.as_bytes()[0].is_ascii_alphabetic()
        && path.as_bytes()[1] == b':'
        && path.as_bytes()[2] == b'/'
    {
        let p = path[..3].to_string();
        path = path[3..].to_string();
        p
    } else {
        String::new()
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." {
            continue;
        } else if part == ".." {
            if let Some(&last) = parts.last()
                && last != ".."
            {
                parts.pop();
            } else if prefix.is_empty() {
                parts.push("..");
            }
        } else {
            parts.push(part);
        }
    }
    if parts.is_empty() {
        return if prefix.is_empty() { ".".to_string() } else { prefix };
    }
    format!("{prefix}{}", parts.join("/"))
}

fn dir_name(normalized: &str) -> String {
    match normalized.rfind('/') {
        Some(0) => "/".to_string(),
        Some(pos) => normalized[..pos].to_string(),
        None => ".".to_string(),
    }
}

fn join_norm(base_dir: &str, rel: &str) -> String {
    if base_dir.is_empty() || base_dir == "." {
        normalize_path(rel)
    } else {
        normalize_path(&format!("{base_dir}/{rel}"))
    }
}

#[doc(hidden)]
pub fn is_inside_repo(normalized: &str) -> bool {
    if normalized.starts_with('/') {
        return false;
    }
    let bytes = normalized.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'/' {
        return false;
    }
    if normalized == ".." || normalized.starts_with("../") {
        return false;
    }
    true
}

/// Whether a write to `raw_path`, relative or absolute, can change what a path [`is_inside_repo`] reads: the working folder,
/// what is in it, or a folder that holds it
fn touches_repo(raw_path: &str) -> bool {
    let absolute = |path: &Path| {
        let path = normalize_path(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).to_string_lossy());
        if cfg!(windows) { path.to_lowercase() } else { path }
    };
    let holds = |folder: &str, path: &str| path.strip_prefix(folder.trim_end_matches('/')).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    let (written, repo) = (absolute(Path::new(raw_path)), absolute(Path::new(".")));
    holds(&repo, &written) || holds(&written, &repo)
}

#[doc(hidden)]
pub fn parse_immutable_git_show(program: &str, args: &[String]) -> Option<String> {
    if program != "git" {
        return None;
    }
    let start = if args.len() >= 2 && args[0] == "-C" && args[1] == "." { 2 } else { 0 };
    if args.len() != start + 2 || args[start] != "show" {
        return None;
    }
    let spec = &args[start + 1];
    let (commit, file_path) = spec.split_once(':')?;
    if !(7..=40).contains(&commit.len())
        || !commit.bytes().all(|b| b.is_ascii_hexdigit())
        || file_path.is_empty()
    {
        return None;
    }
    Some(format!("{commit}:{file_path}"))
}

// Output sink & per-VM runtime state

/// The most a batch's job keeps of its output; past it, the start is cut
const MAX_CAPTURE: usize = 512 * 1024;

#[doc(hidden)]
pub struct OutputSink {
    capture: bool,
    #[doc(hidden)]
    pub buf: RefCell<Vec<u8>>,
    /// The start of a captured output was dropped, which [`OutputSink::take`] says
    cut: Cell<bool>,
}

impl OutputSink {
    #[doc(hidden)]
    pub fn new(capture: bool) -> Self {
        Self {
            capture,
            buf: RefCell::new(Vec::new()),
            cut: Cell::new(false),
        }
    }

    /// Writes bytes as they are (a Luau string need not be UTF-8)
    #[doc(hidden)]
    pub fn write_stdout(&self, bytes: impl AsRef<[u8]>) {
        let bytes = bytes.as_ref();
        if self.capture {
            self.append(bytes);
        } else {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(bytes);
        }
    }

    fn write_stderr(&self, bytes: impl AsRef<[u8]>) {
        let bytes = bytes.as_ref();
        if self.capture {
            self.append(bytes);
        } else {
            let mut err = std::io::stderr().lock();
            let _ = err.write_all(bytes);
        }
    }

    fn append(&self, bytes: &[u8]) {
        let mut buf = self.buf.borrow_mut();
        buf.extend_from_slice(bytes);
        if buf.len() > MAX_CAPTURE {
            let mut cut = buf.len() - MAX_CAPTURE / 2;
            // (not inside a character)
            while buf.get(cut).is_some_and(|byte| byte & 0xC0 == 0x80) {
                cut += 1;
            }
            buf.drain(..cut);
            self.cut.set(true);
        }
    }

    /// What was captured, as text; its first line says so when the start was dropped
    #[doc(hidden)]
    pub fn take(&self) -> String {
        let bytes = std::mem::take(&mut *self.buf.borrow_mut());
        let text = String::from_utf8_lossy(&bytes);
        if self.cut.get() {
            format!("[r-engine lune: the output passed {} KiB, its start was cut]\n{text}", MAX_CAPTURE / 1024)
        } else {
            text.into_owned()
        }
    }
}

#[doc(hidden)]
pub struct TimerEntry {
    #[doc(hidden)]
    pub deadline: Instant,
    #[doc(hidden)]
    pub started: Instant,
    #[doc(hidden)]
    pub thread: LuaThread,
    #[doc(hidden)]
    pub args: Vec<LuaValue>,
    #[doc(hidden)]
    pub is_wait: bool,
}

#[derive(Default)]
#[doc(hidden)]
pub struct TimerQueue {
    entries: Vec<TimerEntry>,
    #[doc(hidden)]
    pub by_deadline: BTreeSet<(Instant, usize)>,
}

impl TimerQueue {
    #[doc(hidden)]
    pub fn push(&mut self, timer: TimerEntry) {
        if !self.by_deadline.is_empty() {
            self.by_deadline.insert((timer.deadline, self.entries.len()));
        }
        self.entries.push(timer);
    }

    #[doc(hidden)]
    pub fn pop(&mut self) -> Option<TimerEntry> {
        // Small queues are cheaper to scan. Build the index on the first large drain
        // and maintain it until empty, even if callbacks schedule more timers.
        if self.by_deadline.is_empty() {
            if self.entries.len() < 128 {
                let (slot, _) = self.entries.iter().enumerate().min_by_key(|(_, timer)| timer.deadline)?;
                return Some(self.entries.swap_remove(slot));
            }
            self.by_deadline.extend(self.entries.iter().enumerate().map(|(i, timer)| (timer.deadline, i)));
        }

        // The scan breaks ties by current slot, not insertion order. Keep the key
        // of the timer moved from the end in sync with swap_remove.
        let (_, slot) = self.by_deadline.pop_first()?;
        let timer = self.entries.swap_remove(slot);
        if let Some(moved) = self.entries.get(slot) {
            self.by_deadline.remove(&(moved.deadline, self.entries.len()));
            self.by_deadline.insert((moved.deadline, slot));
        }
        Some(timer)
    }
}

struct TaskQueue {
    deferred: VecDeque<(LuaThread, Vec<LuaValue>)>,
    timers: TimerQueue,
    /// The threads that cancelled themselves, or one that resumed them, while they ran (`task.cancel` closes any other): the next
    /// time one is due it is passed over. Held, so no later thread takes the address of one that ended since.
    cancelled: FxHashMap<*const c_void, LuaThread>,
}

impl TaskQueue {
    fn new() -> Self {
        Self {
            deferred: VecDeque::new(),
            timers: TimerQueue::default(),
            cancelled: FxHashMap::default(),
        }
    }
}

struct EntryFailure {
    error: LuaError,
    /// A yielding finalizer rethrows the entry error when its runner finishes.
    runner: Option<LuaThread>,
    deadline: Instant,
}

struct LuneRuntime {
    trace: RefCell<TraceState>,
    pub output: OutputSink,
    exit_code: Cell<Option<i32>>,
    /// A thread raised an error nothing caught: the run exits 1 unless the script names a code ([`LuneRuntime::code`])
    errored: Cell<bool>,
    entry: OnceCell<LuaThread>,
    entry_failure: OnceCell<EntryFailure>,
    tasks: RefCell<TaskQueue>,
    require_factory: OnceCell<LuaFunction>,
    env_helpers: RefCell<Option<Rc<EnvHelpers>>>,
    fs_cache: Option<Arc<BatchFsCache>>,
    jit_loads_remaining: Cell<usize>,
    bytecode_loads: RefCell<FxHashMap<u64, u32>>,
    pub args: Vec<String>,
    cwd: String,
    /// What the script set in `process.env` (None: removed), by [`env_key`]: its own reads and the programs it starts see it, the
    /// process's other jobs do not
    env: RefCell<FxHashMap<String, (String, Option<String>)>>,
    /// The programs `process.create` started
    children: RefCell<Vec<Rc<RefCell<std::process::Child>>>>,
}

impl LuneRuntime {
    fn cached_stat(&self, raw_path: &str) -> (String, CachedStat) {
        let norm = normalize_path(raw_path);
        let kind = match &self.fs_cache {
            Some(c) => c.stat(&norm, raw_path),
            None => os_stat(raw_path),
        };
        (norm, kind)
    }

    /// Reads a file, for the trace too
    fn cached_read_file(&self, raw_path: &str) -> std::io::Result<(String, Arc<[u8]>)> {
        let norm = normalize_path(raw_path);
        let read = match &self.fs_cache {
            Some(c) => c.read_file(&norm, raw_path),
            None => fs::read(raw_path).map(|bytes| Arc::from(bytes.as_slice())),
        };
        match read {
            Ok(bytes) => {
                self.trace.borrow_mut().record_file_read_norm(&norm);
                Ok((norm, bytes))
            }
            Err(error) => Err(self.read_failed(raw_path, CachedStat::File, error)),
        }
    }

    /// Lists a folder, for the trace too
    fn cached_read_dir(&self, raw_path: &str) -> std::io::Result<Arc<[String]>> {
        let norm = normalize_path(raw_path);
        let read = match &self.fs_cache {
            Some(c) => c.read_dir(&norm, raw_path),
            None => os_read_dir(raw_path).map(|entries| Arc::from(entries.into_boxed_slice())),
        };
        match read {
            Ok(entries) => {
                self.trace.borrow_mut().record_dir_read_norm(&norm);
                Ok(entries)
            }
            Err(error) => Err(self.read_failed(raw_path, CachedStat::Dir, error)),
        }
    }

    /// A read of `raw_path` as `wanted` that failed: a result that rests on it holds while the path is still missing, or of the other
    /// kind; for any other reason (no access) there is nothing the trace could name
    fn read_failed(&self, raw_path: &str, wanted: CachedStat, error: std::io::Error) -> std::io::Error {
        let (norm, kind) = self.cached_stat(raw_path);
        let mut trace = self.trace.borrow_mut();
        if kind.as_str() == wanted.as_str() {
            trace.taint();
        } else {
            trace.record_stat_known(norm, kind);
        }
        error
    }

    /// Runs a thread of the task library until it yields or ends. Every task is resumed here, so an error nothing caught is always
    /// printed and counted, and the other tasks go on; a thread that runs or has ended is passed over. Lune 0.10.2 does the same
    /// (lune-org/lune v0.10.2: the error callback of crates/lune/src/rt/runtime.rs).
    /// Err only for `process.exit`, which ends the threads waiting for this one too.
    fn run_thread(&self, lua: &Lua, thread: &LuaThread, args: LuaMultiValue) -> LuaResult<()> {
        if !matches!(thread.status(), Ok(crate::luau::ffi::LUA_COSUS))
            || self.tasks.borrow_mut().cancelled.remove(&thread.identity()).is_some()
        {
            return Ok(());
        }
        let is_entry = self.entry.get() == Some(thread);
        let mut runner = None;
        let result = if is_entry { thread.resume_tracking_error(&args, &mut runner) } else { thread.resume(&args) };
        let Err(err) = result else { return Ok(()) };
        if self.exit_code.get().is_some() {
            return Err(err);
        }
        if is_entry {
            self.fail_entry(lua, err, runner);
            return Ok(());
        }
        if let Some(EntryFailure { runner: Some(runner), error: LuaError::Raised(original), .. }) = self.entry_failure.get()
            && runner == thread && matches!(&err, LuaError::Raised(value) if original == value)
        {
            return Ok(());
        }
        self.uncaught(&err);
        Ok(())
    }

    fn fail_entry(&self, lua: &Lua, error: LuaError, runner: Option<LuaThread>) {
        // Bound both the scheduler's waits and cleanup tasks that never yield.
        let end = Instant::now() + Duration::from_secs_f64(r_engine_vm::watchdog::DEFAULT_SCRIPT_TIMEOUT);
        let interrupt = lua.set_interrupt(move || (Instant::now() >= end).then_some(r_engine_vm::watchdog::TIMEOUT_MESSAGE));
        let deadline = if interrupt.is_ok() { end } else { Instant::now() };
        let _ = self.entry_failure.set(EntryFailure { error, runner, deadline });
    }

    fn uncaught(&self, err: &LuaError) {
        self.output.write_stderr(format!("{err}\n"));
        self.errored.set(true);
    }

    /// The run's exit code: the one `process.exit` was given, else 1 after an error nothing caught, else 0.
    fn code(&self) -> i32 {
        self.exit_code.get().unwrap_or(i32::from(self.errored.get()))
    }

    /// The run is over: what `process.create` started and still runs ends with it
    fn end_children(&self) {
        for child in self.children.borrow_mut().drain(..) {
            let mut child = child.borrow_mut();
            if matches!(child.try_wait(), Ok(None)) && child.kill().is_ok() {
                let _ = child.wait();
            }
        }
    }

    /// A write to `path`: the script's result can't be cached, nor the batch's reads if it is in the repository
    fn wrote(&self, path: &str) {
        self.trace.borrow_mut().taint();
        if let Some(cache) = &self.fs_cache {
            cache.invalidate_if_repo_path(path);
        }
    }
}

#[derive(Debug)]
struct ExitSignal(i32);

impl std::fmt::Display for ExitSignal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "process.exit({})", self.0)
    }
}

impl std::error::Error for ExitSignal {}

// Native SIMD Vector3 & @lune/roblox setup

fn install_typeof(lua: &Lua) -> LuaResult<()> {
    let registry = lua.create_table()?;
    let typeof_fn = crate::lua::raw::typeof_function(lua, registry)?;
    lua.globals()?.raw_put("typeof", typeof_fn)?;
    Ok(())
}

fn install_native_vector3(lua: &Lua, roblox: &LuaTable) -> LuaResult<()> {
    let methods = crate::lua::vector_methods::methods(lua)?;

    let fuzzy_eq = lua.create_scalar(c"", |lua, input| {
        let args = input.iter().cloned().collect::<LuaMultiValue>();
        let Some(LuaValue::Vector(a)) = args.first() else {
            return Err(LuaError::message("invalid argument #1 to 'FuzzyEq' (Vector3 expected)"));
        };
        let Some(LuaValue::Vector(b)) = args.get(1) else {
            return Err(LuaError::message("invalid argument #2 to 'FuzzyEq' (Vector3 expected)"));
        };
        let eps = match args.get(2) {
            None | Some(LuaValue::Nil) => 1e-5f32,
            Some(v) => lua.coerce_number(v)?.unwrap_or(1e-5) as f32,
        };
        Ok((a[0] - b[0]).abs() <= eps
            && (a[1] - b[1]).abs() <= eps
            && (a[2] - b[2]).abs() <= eps)
    })?;

    let angle = lua.create_scalar(c"", |_, input| {
        let args = input.iter().cloned().collect::<LuaMultiValue>();
        if args.len() < 2 {
            return Err(LuaError::message(format!(
                "Invalid number of arguments: {}, Vector3.Angle expect 2 or 3",
                args.len()
            )));
        }
        let Some(LuaValue::Vector(a)) = args.first() else {
            return Err(LuaError::message("invalid argument #1 to 'Angle' (Vector3 expected)"));
        };
        let Some(LuaValue::Vector(b)) = args.get(1) else {
            return Err(LuaError::message("invalid argument #2 to 'Angle' (Vector3 expected)"));
        };
        let (ax, ay, az) = (a[0], a[1], a[2]);
        let (bx, by, bz) = (b[0], b[1], b[2]);
        let cx = ay * bz - az * by;
        let cy = az * bx - ax * bz;
        let cz = ax * by - ay * bx;
        let cross_mag = (cx * cx + cy * cy + cz * cz).sqrt();
        let dot = ax * bx + ay * by + az * bz;
        let mut rad = atan2::atan2(cross_mag, dot);
        if let Some(LuaValue::Vector(axis)) = args.get(2)
            && cx * axis[0] + cy * axis[1] + cz * axis[2] < 0.0
        {
            rad = -rad;
        }
        Ok(f64::from(rad))
    })?;

    methods.raw_put("FuzzyEq", fuzzy_eq.clone())?;
    methods.raw_put("Angle", angle.clone())?;

    let extras = lua.create_table()?;
    extras.raw_put("FuzzyEq", fuzzy_eq)?;
    extras.raw_put("Angle", angle)?;

    let methods_mt = lua.create_table()?;
    methods_mt.raw_put(
        "__index",
        lua.create_action(c"", |_, input| {
            let key = input.get(1).cloned().unwrap_or_default();
            match key {
                LuaValue::String(s) => Err(LuaError::message(format!(
                    "{} is not a valid member of Vector3",
                    s.to_string_lossy()
                ))),
                other => Err(LuaError::message(format!(
                    "invalid argument #2 (string expected, got {})",
                    other.type_name()
                ))),
            }
        })?,
    )?;
    methods.set_metatable(Some(&methods_mt))?;

    let vec_mt = lua.create_table()?;
    vec_mt.raw_put("__index", methods)?;
    vec_mt.raw_put("__namecall", crate::lua::vector_methods::namecall(lua, extras)?)?;
    vec_mt.raw_put(
        "__newindex",
        lua.create_action(c"", |_, input| {
            let key = input.get(1).cloned().unwrap_or_default();
            Err(LuaError::message(format!("{} cannot be assigned to", key.to_str()?)))
        })?,
    )?;
    vec_mt.raw_put("__metatable", "The metatable is locked")?;
    vec_mt.raw_put("__type", "Vector3")?;
    lua.set_vector_metatable(&vec_mt)?;

    let vector_lib: LuaTable = lua.globals()?.read("vector")?;
    let v3 = lua.create_table()?;
    v3.raw_put(
        "new",
        lua.create_scalar(c"", |_, input| {
            let x = LuaValue::argument::<Option<f32>>(input, 0)?;
            let y = LuaValue::argument::<Option<f32>>(input, 1)?;
            let z = LuaValue::argument::<Option<f32>>(input, 2)?;
            Ok(LuaValue::Vector([
                x.unwrap_or(0.0),
                y.unwrap_or(0.0),
                z.unwrap_or(0.0),
            ]))
        })?,
    )?;
    v3.raw_put("zero", LuaValue::Vector([0.0, 0.0, 0.0]))?;
    v3.raw_put("one", LuaValue::Vector([1.0, 1.0, 1.0]))?;
    v3.raw_put("xAxis", LuaValue::Vector([1.0, 0.0, 0.0]))?;
    v3.raw_put("yAxis", LuaValue::Vector([0.0, 1.0, 0.0]))?;
    v3.raw_put("zAxis", LuaValue::Vector([0.0, 0.0, 1.0]))?;
    v3.raw_put("min", vector_lib.lookup("min")?)?;
    v3.raw_put("max", vector_lib.lookup("max")?)?;

    let from_normal_id = lua.create_scalar(c"", |_lua, input| {
        let arg = input.first().cloned().unwrap_or_default();
        let name: String = match &arg {
            LuaValue::UserData(ud) => {
                let dom: rbx_dom_weak::types::EnumItem = ud.view::<rbx_types::EnumItem>()?.clone().into();
                if dom.ty != "NormalId" {
                    return Err(LuaError::message(format!("Unable to cast {} to NormalId", dom.ty)));
                }
                ud.field("Name")?.to_str()?
            }
            LuaValue::Number(_) => match arg.as_number()?.trunc() as i64 {
                0 => "Right".into(),
                1 => "Top".into(),
                2 => "Back".into(),
                3 => "Left".into(),
                4 => "Bottom".into(),
                5 => "Front".into(),
                _ => return Err(LuaError::message("Invalid NormalId")),
            },
            LuaValue::String(s) => s.to_str()?.to_string(),
            _ => return Err(LuaError::message("invalid argument #1 to 'FromNormalId' (NormalId expected)")),
        };
        let v = match name.as_str() {
            "Right" => [1.0, 0.0, 0.0],
            "Left" => [-1.0, 0.0, 0.0],
            "Top" => [0.0, 1.0, 0.0],
            "Bottom" => [0.0, -1.0, 0.0],
            "Back" => [0.0, 0.0, 1.0],
            "Front" => [0.0, 0.0, -1.0],
            _ => return Err(LuaError::message(format!("Invalid NormalId '{name}'"))),
        };
        Ok(LuaValue::Vector(v))
    })?;
    v3.raw_put("FromNormalId", from_normal_id.clone())?;
    v3.raw_put("fromNormalId", from_normal_id)?;

    let from_axis = lua.create_scalar(c"", |_lua, input| {
        let arg = input.first().cloned().unwrap_or_default();
        let name: String = match &arg {
            LuaValue::UserData(ud) => {
                let dom: rbx_dom_weak::types::EnumItem = ud.view::<rbx_types::EnumItem>()?.clone().into();
                if dom.ty != "Axis" {
                    return Err(LuaError::message(format!("Unable to cast {} to Axis", dom.ty)));
                }
                ud.field("Name")?.to_str()?
            }
            LuaValue::Number(_) => match arg.as_number()?.trunc() as i64 {
                0 => "X".into(),
                1 => "Y".into(),
                2 => "Z".into(),
                _ => return Err(LuaError::message("Invalid Axis")),
            },
            LuaValue::String(s) => s.to_str()?.to_string(),
            _ => return Err(LuaError::message("invalid argument #1 to 'FromAxis' (Axis expected)")),
        };
        let v = match name.as_str() {
            "X" => [1.0, 0.0, 0.0],
            "Y" => [0.0, 1.0, 0.0],
            "Z" => [0.0, 0.0, 1.0],
            _ => return Err(LuaError::message(format!("Invalid Axis '{name}'"))),
        };
        Ok(LuaValue::Vector(v))
    })?;
    v3.raw_put("FromAxis", from_axis.clone())?;
    v3.raw_put("fromAxis", from_axis)?;
    v3.set_readonly(true)?;

    roblox.raw_put("Vector3", v3)?;
    Ok(())
}

/// The standalone place or model behind `bytes`: a Roblox archive (.rbx) flattened first, since the parser would read
/// its stored scene without the values it keeps outside it (crate::project::decode_model). What the archive's reader
/// noted goes to stderr, as `r-engine lune`'s other warnings do; an archive it refuses is the call's error, and so is a binary file
/// that is cut short or damaged (crate::project::check_binary: here, since the vendored Lune reads the bytes itself).
fn unwrap_archive(bytes: Vec<u8>, function: &str) -> LuaResult<Vec<u8>> {
    let flattened = match r_object_archive::unwrap(&bytes) {
        Ok(scene) if scene.package.is_none() => None,
        Ok(scene) => {
            for note in crate::project::archive_notes(&scene.report) {
                eprintln!("roblox.{function}: {note}");
            }
            Some(scene.bytes.into_owned())
        }
        // (not a Roblox file or an archive: the parser's error says so)
        Err(r_object_archive::Error::NotArchive) => None,
        Err(error) => return Err(LuaError::message(format!("roblox.{function}: Roblox archive: {error}"))),
    };
    let bytes = flattened.unwrap_or(bytes);
    crate::project::check_binary(&bytes).map_err(|error| LuaError::message(format!("roblox.{function}: {error}")))?;
    Ok(bytes)
}

fn bytes_from_lua(val: &LuaValue) -> LuaResult<Vec<u8>> {
    match val {
        LuaValue::String(s) => Ok(s.bytes()?.to_vec()),
        LuaValue::Buffer(b) => b.to_bytes(),
        other => Err(LuaError::message(format!(
            "expected string or buffer, got {}",
            other.type_name()
        ))),
    }
}

/// The value a 0.747 client gives the item `item_name` of `enum_name`: one of its items, or a legacy name it resolves to
/// one (reflection.rs ITEM_ALIASES). Lune's Enum asks for the names rbx-dom's database does not list, so a script reads
/// what a client does where the database renamed an item: since 741 it lists KeyCode's value 0 as None, 700 had Unknown,
/// and a client takes both (`lune_enum_answers_every_item_name_the_engine_does`).
fn engine_item_value(enum_name: &str, item_name: &str) -> Option<u32> {
    let reflection = crate::reflection::Reflection::shared().ok()?;
    let value = reflection.enum_item_info(reflection.enum_item(enum_name, item_name)?).value;
    (value.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&value)).then_some(value as u32)
}

fn build_roblox_module(lua: &Lua) -> LuaResult<LuaTable> {
    install_reflection(lua)?;
    rbx_types::EnumItem::set_host_names(engine_item_value);
    InstanceRegistry::set_host_query(query::descendants);
    let base = lune_roblox::module(lua)?;
    let module = lua.create_table()?;
    for (k, v) in base.pairs()? {
        module.raw_put(k, v)?;
    }

    install_native_vector3(lua, &module)?;

    module.raw_put(
        "deserializeModel",
        lua.create_scalar(c"", |lua, input| {
            let data = input.first().cloned().unwrap_or_default();
            let bytes = unwrap_archive(bytes_from_lua(&data)?, "deserializeModel")?;
            let doc = Document::from_bytes(bytes, DocumentKind::Model).map_err(|error| LuaError::message(error.to_string()))?;
            let instances = doc.into_instance_array().map_err(|error| LuaError::message(error.to_string()))?;
            RbxInstance::vec_into_cached_lua(instances, lua)
        })?,
    )?;
    module.raw_put(
        "deserializePlace",
        lua.create_scalar(c"", |lua, input| {
            let data = input.first().cloned().unwrap_or_default();
            let bytes = unwrap_archive(bytes_from_lua(&data)?, "deserializePlace")?;
            let doc = Document::from_bytes(bytes, DocumentKind::Place).map_err(|error| LuaError::message(error.to_string()))?;
            let dm = doc.into_data_model_instance().map_err(|error| LuaError::message(error.to_string()))?;
            dm.into_cached_lua(lua)
        })?,
    )?;
    module.raw_put(
        "serializeModel",
        lua.create_scalar(c"", |lua, input| {
            let instances_tbl = LuaValue::argument::<LuaTable>(input, 0)?;
            let xml = LuaValue::argument::<Option<bool>>(input, 1)?;
            let mut instances = Vec::new();
            for item in instances_tbl.sequence::<LuaAnyUserData>() {
                let ud = item?;
                instances.push(*ud.view::<RbxInstance>()?);
            }
            let doc = Document::from_instance_array(instances).map_err(|error| LuaError::message(error.to_string()))?;
            let fmt = if xml.unwrap_or(false) { DocumentFormat::Xml } else { DocumentFormat::Binary };
            let bytes = doc.to_bytes_with_format(fmt).map_err(|error| LuaError::message(error.to_string()))?;
            lua.create_string(&bytes)
        })?,
    )?;
    module.raw_put(
        "serializePlace",
        lua.create_scalar(c"", |lua, input| {
            let dm_ud = LuaValue::argument::<LuaAnyUserData>(input, 0)?;
            let xml = LuaValue::argument::<Option<bool>>(input, 1)?;
            let dm = *dm_ud.view::<RbxInstance>()?;
            let doc = Document::from_data_model_instance(dm).map_err(|error| LuaError::message(error.to_string()))?;
            let fmt = if xml.unwrap_or(false) { DocumentFormat::Xml } else { DocumentFormat::Binary };
            let bytes = doc.to_bytes_with_format(fmt).map_err(|error| LuaError::message(error.to_string()))?;
            lua.create_string(&bytes)
        })?,
    )?;
    let raw_enums: LuaValue = base.raw_lookup("Enum")?;
    module.raw_put(
        "getReflectionDatabase",
        lua.create_scalar(c"", move |lua, _| lua.create_userdata(REFLECTION, ReflHandle::Db(ReflectionDatabase::new(), raw_enums.clone())).map(LuaValue::UserData))?,
    )?;
    module.raw_put(
        "implementMethod",
        lua.create_action(c"", |lua, input| {
            let class_name = LuaValue::argument::<String>(input, 0)?;
            let method_name = LuaValue::argument::<String>(input, 1)?;
            let callback = LuaValue::argument::<LuaFunction>(input, 2)?;
            InstanceRegistry::insert_method(lua, &class_name, &method_name, callback)
                .map_err(|error| LuaError::message(error.to_string()))
        })?,
    )?;
    module.raw_put(
        "implementProperty",
        lua.create_action(c"", |lua, input| {
            let class_name = LuaValue::argument::<String>(input, 0)?;
            let prop_name = LuaValue::argument::<String>(input, 1)?;
            let getter = LuaValue::argument::<LuaFunction>(input, 2)?;
            let setter = LuaValue::argument::<Option<LuaFunction>>(input, 3)?;
            InstanceRegistry::insert_property_getter(lua, &class_name, &prop_name, getter)
                    .map_err(|error| LuaError::message(error.to_string()))?;
                if let Some(setter) = setter {
                    InstanceRegistry::insert_property_setter(lua, &class_name, &prop_name, setter)
                        .map_err(|error| LuaError::message(error.to_string()))?;
                }
                Ok(())
        })?,
    )?;

    // Lune 0.10.5 NumberRange.new(min, max) swaps reversed bounds rather than raising.
    let nr_tbl = lua.create_table_with_capacity(0, 1)?;
    let orig_nr: LuaTable = module.raw_read("NumberRange")?;
    let orig_nr_new: LuaFunction = orig_nr.raw_read("new")?;
    nr_tbl.raw_put(
        "new",
        lua.create_scalar(c"", move |_, input| {
            let a = LuaValue::argument::<f64>(input, 0)?;
            let b = LuaValue::argument::<Option<f64>>(input, 1)?;
            match b {
                Some(b_val) if a > b_val => orig_nr_new.call_one(&[b_val.into(), a.into()]),
                Some(b_val) => orig_nr_new.call_one(&[a.into(), b_val.into()]),
                None => orig_nr_new.call_one(&[a.into()]),
            }
        })?,
    )?;
    nr_tbl.set_readonly(true)?;
    module.raw_put("NumberRange", nr_tbl)?;

    let real_enums: LuaValue = module.raw_lookup("Enum")?;
    let enum_wrapper: LuaValue = lua
        .load("=lune",
            r#"
            local real = ...
            return setmetatable({}, {
                __type = "Enums",
                __tostring = function() return "Enum" end,
                __index = function(self, key)
                    if key == "GetEnums" then
                        local fn = function() return real:GetEnums() end
                        rawset(self, key, fn)
                        return fn
                    end
                    local ok, val = pcall(function() return real[key] end)
                    if ok then
                        rawset(self, key, val)
                        return val
                    end
                    error(val, 2)
                end,
            })
            "#,
        )?
        .call_one(&[real_enums])?;
    module.raw_put("Enum", enum_wrapper)?;

    module.set_readonly(true)?;
    Ok(module)
}

// @lune/fs

fn copy_recursive(from: &Path, to: &Path, overwrite: bool) -> std::io::Result<()> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let dest = to.join(entry.file_name());
            copy_recursive(&entry.path(), &dest, overwrite)?;
        }
        Ok(())
    } else {
        if !overwrite && to.exists() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!("destination already exists: {}", to.display()),
            ));
        }
        if let Some(parent) = to.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        fs::copy(from, to)?;
        Ok(())
    }
}

fn overwrite_option(val: Option<LuaValue>) -> LuaResult<bool> {
    match val {
        None | Some(LuaValue::Nil) => Ok(false),
        Some(LuaValue::Boolean(b)) => Ok(b),
        Some(LuaValue::Table(t)) => Ok(t.read::<Option<bool>>("overwrite")?.unwrap_or(false)),
        _ => Ok(false),
    }
}

fn build_fs_module(lua: &Lua, rt: &Rc<LuneRuntime>) -> LuaResult<LuaTable> {
    let m = lua.create_table()?;

    let r = rt.clone();
    m.raw_put(
        "readFile",
        lua.create_scalar(c"", move |lua, input| {
            let path = LuaValue::argument::<String>(input, 0)?;
            let (_, bytes) = r
                .cached_read_file(&path)
                .map_err(|e| LuaError::message(format!("fs.readFile({path}): {e}")))?;
            lua.create_string(&*bytes)
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "readDir",
        lua.create_scalar(c"", move |lua, input| {
            let path = LuaValue::argument::<String>(input, 0)?;
            let entries = r
                .cached_read_dir(&path)
                .map_err(|e| LuaError::message(format!("fs.readDir({path}): {e}")))?;
            let tbl = lua.create_table_with_capacity(entries.len(), 0)?;
            for (idx, name) in entries.iter().enumerate() {
                tbl.raw_put(idx + 1, name.as_str())?;
            }
            Ok(tbl)
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "isFile",
        lua.create_scalar(c"", move |_, input| {
            let path = LuaValue::argument::<String>(input, 0)?;
            let (norm, kind) = r.cached_stat(&path);
            r.trace.borrow_mut().record_stat_known(norm, kind);
            Ok(matches!(kind, CachedStat::File))
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "isDir",
        lua.create_scalar(c"", move |_, input| {
            let path = LuaValue::argument::<String>(input, 0)?;
            let (norm, kind) = r.cached_stat(&path);
            r.trace.borrow_mut().record_stat_known(norm, kind);
            Ok(matches!(kind, CachedStat::Dir))
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "metadata",
        lua.create_scalar(c"", move |lua, input| {
            let path = LuaValue::argument::<String>(input, 0)?;
            let meta = fs::metadata(&path);
            r.trace.borrow_mut().record_stat_known(normalize_path(&path), stat_kind(&meta));
            let tbl = lua.create_table()?;
            match meta {
                Ok(meta) => {
                    // (its times and its read-only flag, which the trace does not hold)
                    r.trace.borrow_mut().taint();
                    tbl.raw_put("exists", true)?;
                    let kind = if meta.is_file() {
                        LuaValue::String(lua.create_string("file")?)
                    } else if meta.is_dir() {
                        LuaValue::String(lua.create_string("dir")?)
                    } else {
                        LuaValue::Nil
                    };
                    tbl.raw_put("kind", kind)?;
                    let secs = |res: std::io::Result<std::time::SystemTime>| -> LuaValue {
                        res.ok()
                            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                            .map_or(LuaValue::Nil, |d| LuaValue::Number(d.as_secs_f64()))
                    };
                    tbl.raw_put("createdAt", secs(meta.created()))?;
                    tbl.raw_put("modifiedAt", secs(meta.modified()))?;
                    tbl.raw_put("accessedAt", secs(meta.accessed()))?;
                    let perms = lua.create_table()?;
                    perms.raw_put("readOnly", meta.permissions().readonly())?;
                    tbl.raw_put("permissions", perms)?;
                }
                Err(_) => {
                    tbl.raw_put("exists", false)?;
                    let perms = lua.create_table()?;
                    perms.raw_put("readOnly", false)?;
                    tbl.raw_put("permissions", perms)?;
                }
            }
            Ok(tbl)
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "writeFile",
        lua.create_action(c"", move |_, input| {
            let path = LuaValue::argument::<String>(input, 0)?;
            let contents = input.get(1).cloned().unwrap_or_default();
            r.wrote(&path);
            let bytes = bytes_from_lua(&contents)?;
            fs::write(&path, &bytes).map_err(|e| LuaError::message(format!("fs.writeFile({path}): {e}")))?;
            Ok(())
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "writeDir",
        lua.create_action(c"", move |_, input| {
            let path = LuaValue::argument::<String>(input, 0)?;
            r.wrote(&path);
            fs::create_dir_all(&path).map_err(|e| LuaError::message(format!("fs.writeDir({path}): {e}")))?;
            Ok(())
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "removeFile",
        lua.create_action(c"", move |_, input| {
            let path = LuaValue::argument::<String>(input, 0)?;
            r.wrote(&path);
            fs::remove_file(&path).map_err(|e| LuaError::message(format!("fs.removeFile({path}): {e}")))?;
            Ok(())
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "removeDir",
        lua.create_action(c"", move |_, input| {
            let path = LuaValue::argument::<String>(input, 0)?;
            r.wrote(&path);
            fs::remove_dir_all(&path).map_err(|e| LuaError::message(format!("fs.removeDir({path}): {e}")))?;
            Ok(())
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "copy",
        lua.create_action(c"", move |_, input| {
            let from = LuaValue::argument::<String>(input, 0)?;
            let to = LuaValue::argument::<String>(input, 1)?;
            let opts = LuaValue::argument::<Option<LuaValue>>(input, 2)?;
            r.wrote(&to);
            let overwrite = overwrite_option(opts)?;
            copy_recursive(Path::new(&from), Path::new(&to), overwrite)
                .map_err(|e| LuaError::message(format!("fs.copy({from} -> {to}): {e}")))?;
            Ok(())
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "move",
        lua.create_action(c"", move |_, input| {
            let from = LuaValue::argument::<String>(input, 0)?;
            let to = LuaValue::argument::<String>(input, 1)?;
            let opts = LuaValue::argument::<Option<LuaValue>>(input, 2)?;
            r.wrote(&from);
            r.wrote(&to);
            let overwrite = overwrite_option(opts)?;
            let to_path = Path::new(&to);
            if !overwrite && to_path.exists() {
                return Err(LuaError::message(format!("fs.move: destination exists: {to}")));
            }
            if overwrite && to_path.exists() {
                if to_path.is_dir() {
                    let _ = fs::remove_dir_all(to_path);
                } else {
                    let _ = fs::remove_file(to_path);
                }
            }
            fs::rename(&from, &to).map_err(|e| LuaError::message(format!("fs.move({from} -> {to}): {e}")))?;
            Ok(())
        })?,
    )?;

    m.set_readonly(true)?;
    Ok(m)
}

// @lune/process

/// Runs a program to its end, `stdin` written to its standard input
fn output_of(cmd: &mut Command, program: &str, stdin: Option<Vec<u8>>) -> LuaResult<CachedProcessOutput> {
    let failed = |e: std::io::Error| LuaError::message(format!("process({program}): {e}"));
    let mut child = cmd
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    if let Some((bytes, mut pipe)) = stdin.zip(child.stdin.take()) {
        // (beside the reading of its output, which the program may wait on; one that reads no input ends the write)
        std::thread::spawn(move || {
            let _ = pipe.write_all(&bytes);
        });
    }
    let output = child.wait_with_output().map_err(failed)?;
    Ok(CachedProcessOutput {
        ok: output.status.success(),
        code: output.status.code().unwrap_or(1),
        stdout: Arc::from(output.stdout.as_slice()),
        stderr: Arc::from(output.stderr.as_slice()),
    })
}

fn run_subprocess(
    rt: &LuneRuntime,
    program: &str,
    args: &[String],
    options: Option<&LuaTable>,
) -> LuaResult<CachedProcessOutput> {
    let git_spec = if options.is_none() && rt.env.borrow().is_empty() {
        parse_immutable_git_show(program, args)
    } else {
        None
    };

    if let Some(ref spec) = git_spec {
        {
            let mut tr = rt.trace.borrow_mut();
            if tr.enabled {
                tr.git_shows.insert(spec.clone());
            }
        }
        let cache = GIT_SHOW_CACHE.get_or_init(|| RwLock::new(FxHashMap::default()));
        if let Ok(guard) = cache.read()
            && let Some(hit) = guard.get(spec)
        {
            return Ok(hit.clone());
        }
        let cached = output_of(Command::new(program).args(args), program, None)?;
        if let Ok(mut guard) = cache.write() {
            guard.insert(spec.clone(), cached.clone());
        }
        return Ok(cached);
    }

    let mut cmd = command(rt, program, args, options)?;
    let stdin = match option(options, "stdin")? {
        LuaValue::Nil => None,
        text @ (LuaValue::String(_) | LuaValue::Buffer(_)) => Some(bytes_from_lua(&text)?),
        other => return Err(wrong_option("stdin", "string or buffer", &other)),
    };
    let (stdout, stderr) = (Captured::of(options, "stdout")?, Captured::of(options, "stderr")?);
    let mut output = output_of(&mut cmd, program, stdin)?;
    output.stdout = stdout.pass(output.stdout, |bytes| rt.output.write_stdout(bytes));
    output.stderr = stderr.pass(output.stderr, |bytes| rt.output.write_stderr(bytes));
    Ok(output)
}

/// An option of `process.exec` or `process.create`, Nil without one
fn option(options: Option<&LuaTable>, name: &str) -> LuaResult<LuaValue> {
    options.map_or(Ok(LuaValue::Nil), |options| options.lookup(name))
}

fn wrong_option(name: &str, expected: &str, got: &LuaValue) -> LuaError {
    LuaError::message(format!("Invalid type for option '{name}' - expected {expected}, got '{}'", got.type_name()))
}

/// Lune's kinds of `stdio`, for one of a program's outputs. What a script's own output gets of it comes once the program has ended.
#[derive(Clone, Copy)]
enum Captured {
    /// In the result
    Default,
    /// In the result and in the script's own output
    Forward,
    /// In the script's own output alone
    Inherit,
    /// Dropped
    None,
}

impl Captured {
    fn of(options: Option<&LuaTable>, stream: &str) -> LuaResult<Self> {
        let kind = match option(options, "stdio")? {
            LuaValue::Table(streams) => streams.lookup(stream)?,
            kind => kind,
        };
        match &kind {
            LuaValue::Nil => Ok(Self::Default),
            LuaValue::String(name) => match &*name.to_str()? {
                "default" => Ok(Self::Default),
                "forward" => Ok(Self::Forward),
                "inherit" => Ok(Self::Inherit),
                "none" => Ok(Self::None),
                other => Err(LuaError::message(format!("Invalid value for option 'stdio' - '{other}' is not default, forward, inherit or none"))),
            },
            other => Err(wrong_option("stdio", "string or table", other)),
        }
    }

    fn pass(self, bytes: Arc<[u8]>, print: impl FnOnce(&[u8])) -> Arc<[u8]> {
        if matches!(self, Self::Forward | Self::Inherit) {
            print(&bytes);
        }
        if matches!(self, Self::Default | Self::Forward) { bytes } else { Arc::from([]) }
    }
}

/// The command of a `process.exec` or `process.create`, its `shell`, `cwd` and `env` applied. What it does is unknown: the script's
/// result can't be cached, nor the batch's reads.
fn command(rt: &LuneRuntime, program: &str, args: &[String], options: Option<&LuaTable>) -> LuaResult<Command> {
    rt.trace.borrow_mut().taint();
    if let Some(cache) = &rt.fs_cache {
        cache.disable();
    }
    let shell = match option(options, "shell")? {
        LuaValue::Nil | LuaValue::Boolean(false) => None,
        LuaValue::Boolean(true) => Some(if cfg!(windows) { "cmd".to_string() } else { "sh".to_string() }),
        LuaValue::String(name) => Some(name.to_str()?.to_string()),
        other => return Err(wrong_option("shell", "string or boolean", &other)),
    };
    let mut cmd = match shell {
        None => {
            let mut c = Command::new(program);
            c.args(args);
            c
        }
        Some(shell) if matches!(shell.to_ascii_lowercase().as_str(), "cmd" | "cmd.exe") => {
            let mut c = Command::new(shell);
            c.arg("/C").arg(program).args(args);
            c
        }
        Some(shell) => {
            let mut full = program.to_string();
            for a in args {
                full.push(' ');
                full.push_str(a);
            }
            let mut c = Command::new(shell);
            c.arg("-c").arg(full);
            c
        }
    };
    match option(options, "cwd")? {
        LuaValue::Nil => {}
        LuaValue::String(cwd) => {
            cmd.current_dir(&*cwd.to_str()?);
        }
        other => return Err(wrong_option("cwd", "string", &other)),
    }
    // (the script's own process.env first)
    for (name, value) in rt.env.borrow().values() {
        match value {
            Some(value) => cmd.env(name, value),
            None => cmd.env_remove(name),
        };
    }
    match option(options, "env")? {
        LuaValue::Nil => {}
        LuaValue::Table(env) => {
            for (name, value) in env.pairs()? {
                cmd.env(name.to_str()?, value.to_str()?);
            }
        }
        other => return Err(wrong_option("env", "table", &other)),
    }
    Ok(cmd)
}

/// What a program that runs beside the script ([`create_process`]) writes to one of its outputs, read on a thread of its own so
/// the program never waits for the script to read it: the bytes not read yet, and whether it is closed
struct ChildOutput(Mutex<(Vec<u8>, bool)>);

impl ChildOutput {
    fn of(mut pipe: impl std::io::Read + Send + 'static) -> Arc<Self> {
        let output = Arc::new(Self(Mutex::new((Vec::new(), false))));
        let written = output.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 8192];
            loop {
                match pipe.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(count) => written.0.lock().unwrap().0.extend_from_slice(&chunk[..count]),
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            written.0.lock().unwrap().1 = true;
        });
        output
    }

    /// Its reader as a script has it: `read` gives what is there, at most `size` bytes, and nil at the end; `readToEnd` all of it
    fn reader(self: Arc<Self>, lua: &Lua, waiting: &LuaFunction) -> LuaResult<LuaTable> {
        let reader = lua.create_table()?;
        let output = self.clone();
        let read = lua.create_function(c"", move |lua, input| {
            let size = LuaValue::argument::<Option<usize>>(input, 1)?;
            let mut state = output.0.lock().unwrap();
            if state.0.is_empty() {
                return Ok(LuaMultiValue::from([LuaValue::Boolean(state.1), LuaValue::Nil]));
            }
            let count = size.unwrap_or(usize::MAX).min(state.0.len());
            let bytes: Vec<u8> = state.0.drain(..count).collect();
            Ok(LuaMultiValue::from([LuaValue::Boolean(true), LuaValue::String(lua.create_string(&bytes)?)]))
        })?;
        reader.raw_put("read", waiting.call_one(&[read.into()])?)?;
        let read_to_end = lua.create_function(c"", move |lua, _| {
            let mut state = self.0.lock().unwrap();
            if !state.1 {
                return Ok(LuaMultiValue::from([LuaValue::Boolean(false), LuaValue::Nil]));
            }
            let bytes = std::mem::take(&mut state.0);
            Ok(LuaMultiValue::from([LuaValue::Boolean(true), LuaValue::String(lua.create_string(&bytes)?)]))
        })?;
        reader.raw_put("readToEnd", waiting.call_one(&[read_to_end.into()])?)?;
        Ok(reader)
    }
}

/// `process.create`: a program that runs beside the script. A call that waits for it (`status`, a read) lets the script's other
/// tasks run; it is ended with the run at the latest ([`LuneRuntime::end_children`]).
fn create_process(lua: &Lua, rt: &Rc<LuneRuntime>, waiting: &LuaFunction, program: &str, args: &[String], options: Option<&LuaTable>) -> LuaResult<LuaTable> {
    let mut running = command(rt, program, args, options)?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| LuaError::message(format!("process({program}): {e}")))?;
    let table = lua.create_table()?;
    table.raw_put("pid", running.id())?;
    if let Some(pipe) = running.stdout.take() {
        table.raw_put("stdout", ChildOutput::of(pipe).reader(lua, waiting)?)?;
    }
    if let Some(pipe) = running.stderr.take() {
        table.raw_put("stderr", ChildOutput::of(pipe).reader(lua, waiting)?)?;
    }
    let stdin = lua.create_table()?;
    let pipe = Rc::new(RefCell::new(running.stdin.take()));
    let writes = pipe.clone();
    stdin.raw_put(
        "write",
        lua.create_action(c"", move |_, input| {
            let data = input.get(1).cloned().unwrap_or_default();
            let bytes = bytes_from_lua(&data)?;
            match writes.borrow_mut().as_mut() {
                Some(pipe) => pipe.write_all(&bytes).and_then(|()| pipe.flush()).map_err(|error| LuaError::message(error.to_string())),
                None => Err(LuaError::message("stdin is closed")),
            }
        })?,
    )?;
    stdin.raw_put(
        "close",
        lua.create_action(c"", move |_, _| {
            pipe.borrow_mut().take();
            Ok(())
        })?,
    )?;
    table.raw_put("stdin", stdin)?;
    let child = Rc::new(RefCell::new(running));
    rt.children.borrow_mut().push(child.clone());
    let ended = child.clone();
    let status = lua.create_function(c"", move |lua, _| {
        let Some(status) = ended.borrow_mut().try_wait().map_err(|error| LuaError::message(error.to_string()))? else {
            return Ok(LuaMultiValue::from([LuaValue::Boolean(false), LuaValue::Nil]));
        };
        let result = lua.create_table_with_capacity(0, 2)?;
        result.raw_put("ok", status.success())?;
        result.raw_put("code", status.code().unwrap_or(1))?;
        Ok(LuaMultiValue::from([LuaValue::Boolean(true), LuaValue::Table(result)]))
    })?;
    table.raw_put("status", waiting.call_one(&[status.into()])?)?;
    table.raw_put(
        "kill",
        lua.create_action(c"", move |_, _| child.borrow_mut().kill().map_err(|error| LuaError::message(error.to_string())))?,
    )?;
    Ok(table)
}

fn parse_string_args(val: Option<LuaValue>) -> LuaResult<Vec<String>> {
    match val {
        None | Some(LuaValue::Nil) => Ok(Vec::new()),
        Some(LuaValue::Table(t)) => {
            let mut out = Vec::new();
            for item in t.sequence::<String>() {
                out.push(item?);
            }
            Ok(out)
        }
        Some(other) => Err(LuaError::message(format!(
            "expected table of strings for process args, got {}",
            other.type_name()
        ))),
    }
}

/// What two spellings of one environment variable share: Windows does not tell their case apart
fn env_key(name: &str) -> String {
    if cfg!(windows) { name.to_uppercase() } else { name.to_string() }
}

fn build_process_module(lua: &Lua, rt: &Rc<LuneRuntime>) -> LuaResult<LuaTable> {
    let m = lua.create_table()?;
    let args_tbl = lua.create_table_with_capacity(rt.args.len(), 0)?;
    for (idx, arg) in rt.args.iter().enumerate() {
        args_tbl.raw_put(idx + 1, arg.as_str())?;
    }
    m.raw_put("args", args_tbl)?;
    m.raw_put("cwd", rt.cwd.as_str())?;
    m.raw_put(
        "os",
        if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        },
    )?;
    m.raw_put(
        "arch",
        if cfg!(target_arch = "x86_64") {
            "x86_64"
        } else if cfg!(target_arch = "aarch64") {
            "aarch64"
        } else {
            std::env::consts::ARCH
        },
    )?;
    m.raw_put(
        "endianness",
        if cfg!(target_endian = "little") { "little" } else { "big" },
    )?;

    // Traced env proxy
    let env_proxy = lua.create_table()?;
    let env_mt = lua.create_table()?;
    let r = rt.clone();
    env_mt.raw_put(
        "__index",
        lua.create_scalar(c"", move |lua, input| {
            let key = input.get(1).cloned().unwrap_or_default();
            match key {
                LuaValue::String(s) => {
                    let k = s.to_str()?;
                    let set = r.env.borrow().get(&env_key(&k)).map(|(_, value)| value.clone());
                    let val = set.unwrap_or_else(|| {
                        let value = std::env::var(&*k).ok();
                        r.trace.borrow_mut().record_env(&k, value.clone());
                        value
                    });
                    match val {
                        Some(v) => Ok(LuaValue::String(lua.create_string(&v)?)),
                        None => Ok(LuaValue::Nil),
                    }
                }
                _ => {
                    r.trace.borrow_mut().taint();
                    Ok(LuaValue::Nil)
                }
            }
        })?,
    )?;
    let r = rt.clone();
    env_mt.raw_put(
        "__newindex",
        lua.create_action(c"", move |_, input| {
            let name = LuaValue::argument::<String>(input, 1)?;
            let value = LuaValue::argument::<Option<String>>(input, 2)?;
            r.trace.borrow_mut().taint();
            // (what the system refuses, which Lune refuses too)
            if name.is_empty() || name.contains(['=', '\0']) || value.as_ref().is_some_and(|value| value.contains('\0')) {
                return Err(LuaError::message(format!("process.env: '{name}' cannot be set: a name is not empty and holds no '=', and neither holds a NUL character")));
            }
            r.env.borrow_mut().insert(env_key(&name), (name, value));
            Ok(())
        })?,
    )?;
    let r = rt.clone();
    env_mt.raw_put(
        "__iter",
        lua.create_function(c"", move |lua, _| {
            r.trace.borrow_mut().taint();
            let snapshot = lua.create_table()?;
            let set = r.env.borrow();
            for (k, v) in std::env::vars().filter(|(k, _)| !set.contains_key(&env_key(k))) {
                snapshot.raw_put(k, v)?;
            }
            for (k, v) in set.values() {
                snapshot.raw_put(k.as_str(), v.as_deref())?;
            }
            let next_fn: LuaFunction = lua.globals()?.read("next")?;
            let mut out = LuaMultiValue::new();
            out.push(LuaValue::Function(next_fn));
            out.push(LuaValue::Table(snapshot));
            out.push(LuaValue::Nil);
            Ok(out)
        })?,
    )?;
    env_proxy.set_metatable(Some(&env_mt))?;
    m.raw_put("env", env_proxy)?;

    let r = rt.clone();
    m.raw_put(
        "exit",
        lua.create_action(c"", move |lua, input| {
            let code = LuaValue::argument::<Option<i32>>(input, 0)?;
            let code = r.exit_code.get().or(code).unwrap_or(0);
            r.exit_code.set(Some(code));
            // (the script never runs on after it, as in Lune: a pcall that catches the error gets no further than its next call or
            // loop, where the interrupt raises it again)
            lua.set_interrupt(|| Some("process.exit"))?;
            Err(LuaError::message(ExitSignal(code).to_string()))
        })?,
    )?;

    let r = rt.clone();
    let exec_fn = lua.create_scalar(c"", move |lua, input| {
        let program = LuaValue::argument::<String>(input, 0)?;
        let args = LuaValue::argument::<Option<LuaValue>>(input, 1)?;
        let opts = LuaValue::argument::<Option<LuaTable>>(input, 2)?;
        let argv = parse_string_args(args)?;
            let out = run_subprocess(&r, &program, &argv, opts.as_ref())?;
            let tbl = lua.create_table_with_capacity(0, 4)?;
            tbl.raw_put("ok", out.ok)?;
            tbl.raw_put("code", out.code)?;
            tbl.raw_put("stdout", lua.create_string(&*out.stdout)?)?;
            tbl.raw_put("stderr", lua.create_string(&*out.stderr)?)?;
            Ok(tbl)
    })?;
    m.raw_put("exec", exec_fn.clone())?;
    m.raw_put("spawn", exec_fn)?;

    // (waiting(poll): a function that asks poll, given its own arguments, until its first result is true, and returns the second)
    let waiting_factory: LuaFunction = lua
        .load("=lune",
            r#"
            local wait = ...
            return function(poll)
                return function(...)
                    local ready, value = poll(...)
                    while not ready do
                        wait(0.002)
                        ready, value = poll(...)
                    end
                    return value
                end
            end
            "#,
        )?;
    let waiting: LuaFunction = waiting_factory.call_one(&[wait_function(lua, rt)?.into()])?.read()?;
    let r = rt.clone();
    m.raw_put(
        "create",
        lua.create_scalar(c"", move |lua, input| {
            let program = LuaValue::argument::<String>(input, 0)?;
            let args = LuaValue::argument::<Option<LuaValue>>(input, 1)?;
            let opts = LuaValue::argument::<Option<LuaTable>>(input, 2)?;
            let argv = parse_string_args(args)?;
                create_process(lua, &r, &waiting, &program, &argv, opts.as_ref())
        })?,
    )?;

    m.set_readonly(true)?;
    Ok(m)
}

// @lune/luau

struct EnvHelpers {
    globals_mt: LuaTable,
    merge_with_globals: LuaFunction,
    clone_table: LuaFunction,
}

/// Standalone Lune scripts can drive collection. The Roblox environment
/// installs its own count-only function.
unsafe extern "C-unwind" fn collect_garbage(state: *mut ffi::lua_State) -> i32 {
    // SAFETY: the VM owns this call frame. Argument checks can raise before
    // we change the collector, and no Rust values require cleanup on error.
    unsafe {
        let option = ffi::luaL_optlstring(state, 1, c"collect".as_ptr(), std::ptr::null_mut());
        let amount = ffi::luaL_optinteger(state, 2, 0);
        let operation = match std::ffi::CStr::from_ptr(option).to_bytes() {
            b"count" => {
                ffi::lua_pushnumber(state, ffi::lua_totalbytes(state, -1) as f64 / 1024.0);
                return 1;
            }
            b"stop" => ffi::LUA_GCSTOP,
            b"restart" => ffi::LUA_GCRESTART,
            b"collect" => ffi::LUA_GCCOLLECT,
            b"step" => ffi::LUA_GCSTEP,
            b"isrunning" => ffi::LUA_GCISRUNNING,
            _ => ffi::luaL_error(state, c"collectgarbage called with invalid option".as_ptr()),
        };
        let result = ffi::lua_gc(state, operation, amount);
        if matches!(operation, ffi::LUA_GCSTEP | ffi::LUA_GCISRUNNING) {
            ffi::lua_pushboolean(state, result);
            return 1;
        }
        0
    }
}

fn create_env_helpers(lua: &Lua, globals_mt: LuaTable) -> LuaResult<EnvHelpers> {
    let factory: LuaFunction = lua
        .load("=lune",
            r#"
            local globals, globals_mt = ...
            local clone = table.clone
            local setmt = setmetatable
            local function merge_with_globals(env, parent)
                local merged = clone(globals)
                if parent ~= nil then
                    for k, v in parent do
                        merged[k] = v
                    end
                end
                for k, v in env do
                    merged[k] = v
                end
                return setmt(merged, globals_mt)
            end
            return merge_with_globals, clone
            "#,
        )?;
    apply_codegen(lua, &factory, true);
    let helpers = factory.call(&[lua.globals()?.into(), (&globals_mt).into()])?;
    let merge_with_globals = LuaValue::argument(&helpers, 0)?;
    let clone_table = LuaValue::argument(&helpers, 1)?;
    Ok(EnvHelpers {
        globals_mt,
        merge_with_globals,
        clone_table,
    })
}

fn build_chunk_env(lua: &Lua, env: LuaTable, inject_globals: bool, helpers: &EnvHelpers) -> LuaResult<LuaTable> {
    let env_mt = env.metatable()?;
    let (has_fn_index, parent_tbl) = match env_mt.as_ref().and_then(|mt| mt.raw_lookup("__index").ok()) {
        Some(LuaValue::Function(_)) => (true, None),
        Some(LuaValue::Table(parent)) => (false, Some(parent)),
        _ => (false, None),
    };
    let has_custom_iter = env_mt
        .as_ref()
        .and_then(|mt| mt.raw_lookup("__iter").ok())
        .is_some_and(|v| !matches!(v, LuaValue::Nil));

    if inject_globals && has_fn_index {
        let merged = lua.create_table_with_capacity(0, 16)?;
        for (k, v) in env.pairs()? {
            merged.raw_put(k, v)?;
        }
        let globals = lua.globals()?;
        let chain_mt = lua.create_table_with_capacity(0, 1)?;
        chain_mt.raw_put(
            "__index",
            lua.create_scalar(c"", move |_, input| {
                let key = input.get(1).cloned().unwrap_or_default();
                let v: LuaValue = env.get(&key)?;
                if !matches!(v, LuaValue::Nil) {
                    return Ok(v);
                }
                globals.raw_lookup(key)
            })?,
        )?;
        merged.set_metatable(Some(&chain_mt))?;
        return Ok(merged);
    }

    if inject_globals && !has_custom_iter {
        let parent_val = parent_tbl.map_or(LuaValue::Nil, LuaValue::Table);
        return helpers.merge_with_globals.call_one(&[env.into(), parent_val])?.read();
    }

    if inject_globals {
        let merged: LuaTable = helpers.clone_table.call_one(&[lua.globals()?.into()])?.read()?;
        if let Some(parent) = parent_tbl {
            for (k, v) in parent.pairs()? {
                merged.raw_put(k, v)?;
            }
        }
        for (k, v) in env.pairs()? {
            merged.raw_put(k, v)?;
        }
        merged.set_metatable(Some(&helpers.globals_mt))?;
        return Ok(merged);
    }

    let merged: LuaTable = helpers.clone_table.call_one(&[env.into()])?.read()?;
    if let Some(mt) = env_mt {
        merged.set_metatable(Some(&mt))?;
    }
    Ok(merged)
}

fn build_luau_module(lua: &Lua, helpers: Rc<EnvHelpers>, rt: &Rc<LuneRuntime>) -> LuaResult<LuaTable> {
    let m = lua.create_table()?;

    m.raw_put(
        "compile",
        lua.create_scalar(c"", |lua, input| {
            let source = LuaValue::argument::<LuaString>(input, 0)?;
            let options = LuaValue::argument::<Option<LuaTable>>(input, 1)?;
            let (mut opt, mut dbg, mut cov) = (1u8, 1u8, 0u8);
            if let Some(opts) = options {
                if let Some(v) = opts.read::<Option<u8>>("optimizationLevel")? {
                    opt = v;
                }
                if let Some(v) = opts.read::<Option<u8>>("debugLevel")? {
                    dbg = v;
                }
                if let Some(v) = opts.read::<Option<u8>>("coverageLevel")? {
                    cov = v;
                }
            }
            let bc = compile_cached(&source.bytes()?, opt, dbg, cov)?;
            lua.create_string(&*bc)
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "load",
        lua.create_scalar(c"", move |lua, input| {
            let chunk = LuaValue::argument::<LuaString>(input, 0)?;
            let options = LuaValue::argument::<Option<LuaTable>>(input, 1)?;
            let bytes = chunk.bytes()?;
            let mut debug_name = String::from("luau.load(...)");
            let mut env: Option<LuaTable> = None;
            let mut inject_globals = true;
            let mut codegen_opt: Option<bool> = None;
            if let Some(opts) = options {
                if let Some(name) = opts.read::<Option<String>>("debugName")? {
                    debug_name = name;
                }
                if let Some(e) = opts.read::<Option<LuaTable>>("environment")? {
                    env = Some(e);
                }
                if let Some(ig) = opts.read::<Option<bool>>("injectGlobals")? {
                    inject_globals = ig;
                }
                if let Some(cg) = opts.read::<Option<bool>>("codegenEnabled")? {
                    codegen_opt = Some(cg);
                }
            }

            let compiled_buf;
            let bc: &[u8] = if is_luau_bytecode(&bytes) {
                // A version header alone cannot establish that an input is valid bytecode.
                compiled_buf = BYTECODE_CACHE.get().and_then(|cache| cache.read().ok()).and_then(|cache| {
                    cache.values().flatten().find(|entry| entry.bytecode.as_ref() == &*bytes).map(|entry| entry.bytecode.clone())
                }).ok_or_else(|| LuaError::message("untrusted Luau bytecode"))?;
                &compiled_buf
            } else {
                compiled_buf = compile_cached(&bytes, 1, 1, 0)?;
                &compiled_buf
            };

            // Tiered JIT budget: explicit codegenEnabled is always honored; when omitted, JIT-compile
            // long-lived modules (up to 64 per VM and at most 4 loads of any identical bytecode), while
            // letting repeated throwaway sandbox/mutation loads run directly in the interpreter.
            let should_codegen = match codegen_opt {
                Some(explicit) => explicit,
                None => {
                    let bc_hash = hash_bytes(bc, 0, 0, 0);
                    let mut counts = r.bytecode_loads.borrow_mut();
                    let count = counts.entry(bc_hash).or_insert(0);
                    *count = count.saturating_add(1);
                    let rem = r.jit_loads_remaining.get();
                    if *count <= 4 && rem > 0 {
                        r.jit_loads_remaining.set(rem - 1);
                        true
                    } else {
                        false
                    }
                }
            };

            let load = |env: Option<&LuaTable>| unsafe { lua.load_trusted(&debug_name, bc, env) };
            let func = match env {
                Some(e) => {
                    let target = build_chunk_env(lua, e, inject_globals, &helpers)?;
                    load(Some(&target))?
                }
                None if codegen_opt == Some(true) => load(None)?,
                None => {
                    // Fresh isolated environment inheriting globals so getfenv(fn).x = ... mutates
                    // only this chunk's env (matching Lune 0.10.5) without clobbering lua.globals().
                    let child_env = lua.create_table()?;
                    child_env.set_metatable(Some(&helpers.globals_mt))?;
                    if should_codegen {
                        unsafe {
                            lua.with_state(1, |state| {
                                lua.push_value(&LuaValue::from(&child_env))?;
                                ffi::lua_setsafeenv(state, -1, 1);
                                Ok::<_, LuaError>(())
                            })??;
                        }
                    }
                    load(Some(&child_env))?
                }
            };
            apply_codegen(lua, &func, should_codegen);
            Ok(func)
        })?,
    )?;

    m.set_readonly(true)?;
    Ok(m)
}

// @lune/serde

fn json_to_lua(lua: &Lua, val: &Json) -> LuaResult<LuaValue> {
    match val {
        Json::Null => Ok(LuaValue::Nil),
        Json::Bool(b) => Ok(LuaValue::Boolean(*b)),
        Json::Number(n) => Ok(LuaValue::Number(n.as_f64().unwrap_or(0.0))),
        Json::String(s) => Ok(LuaValue::String(lua.create_string(s)?)),
        Json::Array(arr) => {
            let tbl = lua.create_table_with_capacity(arr.len(), 0)?;
            for (i, item) in arr.iter().enumerate() {
                tbl.raw_put(i + 1, json_to_lua(lua, item)?)?;
            }
            Ok(LuaValue::Table(tbl))
        }
        Json::Object(map) => {
            let tbl = lua.create_table_with_capacity(0, map.len())?;
            for (k, v) in map {
                tbl.raw_put(k.as_str(), json_to_lua(lua, v)?)?;
            }
            Ok(LuaValue::Table(tbl))
        }
    }
}

fn lua_to_json(val: &LuaValue, depth: usize) -> LuaResult<Json> {
    if depth > 128 {
        return Err(LuaError::message("serde.encode: recursion limit exceeded"));
    }
    match val {
        LuaValue::Nil => Ok(Json::Null),
        LuaValue::Boolean(b) => Ok(Json::Bool(*b)),
        LuaValue::Number(n) if n.fract() == 0.0 && *n >= i64::MIN as f64 && *n < -(i64::MIN as f64) => Ok(Json::Number((*n as i64).into())),
        LuaValue::Number(n) => Ok(serde_json::Number::from_f64(*n).map_or(Json::Null, Json::Number)),
        LuaValue::String(s) => Ok(Json::String(s.to_string_lossy())),
        LuaValue::Table(t) => {
            let len = t.raw_len()?;
            let pairs = t.pairs()?;
            let count = pairs.len();
            let all_array = pairs.iter().all(|(key, _)| matches!(key, LuaValue::Number(n) if n.fract() == 0.0 && *n >= 1.0 && *n <= len as f64));
            if all_array && count == len {
                let mut arr = Vec::with_capacity(len);
                for i in 1..=len {
                    let v: LuaValue = t.raw_lookup(i)?;
                    arr.push(lua_to_json(&v, depth + 1)?);
                }
                Ok(Json::Array(arr))
            } else {
                let mut map = JsonMap::with_capacity(count);
                for (k, v) in pairs {
                    let key_str = match k {
                        LuaValue::String(s) => s.to_string_lossy(),
                        LuaValue::Number(n) => n.to_string(),
                        other => return Err(LuaError::message(format!("serde.encode: unsupported key type {}", other.type_name()))),
                    };
                    map.insert(key_str, lua_to_json(&v, depth + 1)?);
                }
                Ok(Json::Object(map))
            }
        }
        other => Err(LuaError::message(format!(
            "serde.encode: unsupported value type {}",
            other.type_name()
        ))),
    }
}

fn build_serde_module(lua: &Lua) -> LuaResult<LuaTable> {
    let m = lua.create_table()?;

    m.raw_put(
        "encode",
        lua.create_scalar(c"", |_, input| {
            let fmt = LuaValue::argument::<String>(input, 0)?;
            let val = input.get(1).cloned().unwrap_or_default();
            let pretty = LuaValue::argument::<Option<bool>>(input, 2)?;
            match fmt.as_str() {
            "json" => {
                let json = lua_to_json(&val, 0)?;
                if pretty.unwrap_or(false) {
                    serde_json::to_string_pretty(&json).map_err(|error| LuaError::message(error.to_string()))
                } else {
                    serde_json::to_string(&json).map_err(|error| LuaError::message(error.to_string()))
                }
            }
            other => Err(LuaError::message(format!("serde.encode: unsupported format '{other}'"))),
        }
        })?,
    )?;

    m.raw_put(
        "decode",
        lua.create_scalar(c"", |lua, input| {
            let fmt = LuaValue::argument::<String>(input, 0)?;
            let text = input.get(1).cloned().unwrap_or_default();
            let bytes = bytes_from_lua(&text)?;
            let s = String::from_utf8(bytes).map_err(|e| LuaError::message(format!("serde.decode: invalid utf-8: {e}")))?;
            match fmt.as_str() {
                "json" => {
                    let parsed = crate::lune_json::decode(&s)
                        .map_err(|e| LuaError::message(format!("serde.decode(json): {e}")))?;
                    json_to_lua(lua, &parsed)
                }
                other => Err(LuaError::message(format!("serde.decode: unsupported format '{other}'"))),
            }
        })?,
    )?;

    m.raw_put(
        "compress",
        lua.create_scalar(c"", |lua, input| {
            let fmt = LuaValue::argument::<String>(input, 0)?;
            let data = input.get(1).cloned().unwrap_or_default();
            let level = LuaValue::argument::<Option<i32>>(input, 2)?;
            let bytes = bytes_from_lua(&data)?;
            match fmt.as_str() {
                "zstd" => {
                    let lvl = level.unwrap_or(0);
                    let compressed = zstd::bulk::compress(&bytes, lvl).map_err(|error| LuaError::message(error.to_string()))?;
                    lua.create_string(&compressed)
                }
                other => Err(LuaError::message(format!("serde.compress: unsupported format '{other}'"))),
            }
        })?,
    )?;

    m.raw_put(
        "decompress",
        lua.create_scalar(c"", |lua, input| {
            let fmt = LuaValue::argument::<String>(input, 0)?;
            let data = input.get(1).cloned().unwrap_or_default();
            let bytes = bytes_from_lua(&data)?;
            match fmt.as_str() {
                "zstd" => {
                    let decompressed = zstd::stream::decode_all(&bytes[..]).map_err(|error| LuaError::message(error.to_string()))?;
                    lua.create_string(&decompressed)
                }
                other => Err(LuaError::message(format!("serde.decompress: unsupported format '{other}'"))),
            }
        })?,
    )?;

    m.raw_put(
        "hash",
        lua.create_scalar(c"", |_, input| {
            let algo = LuaValue::argument::<String>(input, 0)?;
            let data = input.get(1).cloned().unwrap_or_default();
            let bytes = bytes_from_lua(&data)?;
            match algo.as_str() {
                "sha1" => Ok(crate::serve::token::hex(&crate::services::encoding::digest::sha1(&bytes))),
                "sha256" => {
                    use sha2::Digest;
                    Ok(crate::serve::token::hex(&sha2::Sha256::digest(&bytes)))
                }
                other => Err(LuaError::message(format!("serde.hash: unsupported algorithm '{other}'"))),
            }
        })?,
    )?;

    m.set_readonly(true)?;
    Ok(m)
}

// @lune/stdio

fn build_stdio_module(lua: &Lua, rt: &Rc<LuneRuntime>) -> LuaResult<LuaTable> {
    let m = lua.create_table()?;
    let r = rt.clone();
    m.raw_put(
        "write",
        lua.create_action(c"", move |_, input| {
            let text = LuaValue::argument::<LuaString>(input, 0)?;
            r.output.write_stdout(text.bytes()?);
            Ok(())
        })?,
    )?;
    let r = rt.clone();
    m.raw_put(
        "ewrite",
        lua.create_action(c"", move |_, input| {
            let text = LuaValue::argument::<LuaString>(input, 0)?;
            r.output.write_stderr(text.bytes()?);
            Ok(())
        })?,
    )?;
    m.raw_put("color", lua.create_scalar(c"", |_, _| Ok(""))?)?;
    m.raw_put("style", lua.create_scalar(c"", |_, _| Ok(""))?)?;
    m.set_readonly(true)?;
    Ok(m)
}

// @lune/task

fn to_thread(lua: &Lua, val: LuaValue, fn_name: &str) -> LuaResult<LuaThread> {
    match val {
        LuaValue::Function(f) => lua.create_thread(&f),
        LuaValue::Thread(t) => Ok(t),
        other => Err(LuaError::message(format!(
            "invalid argument #1 to 'task.{fn_name}' (function or thread expected, got {})",
            other.type_name()
        ))),
    }
}

/// When a wait of `secs` from `now` is over. None: never within what a clock counts (`math.huge`), so nothing is queued and the
/// thread stays as one that yielded: the run does not wait for it.
fn due(now: Instant, secs: f64) -> Option<Instant> {
    now.checked_add(Duration::try_from_secs_f64(secs).ok()?)
}

/// `task.wait`
fn wait_function(lua: &Lua, rt: &Rc<LuneRuntime>) -> LuaResult<LuaFunction> {
    let r = rt.clone();
    let register_wait = lua.create_action(c"", move |_, input| {
        let thread = LuaValue::argument::<LuaThread>(input, 0)?;
        let secs = LuaValue::argument::<Option<f64>>(input, 1)?;
        let now = Instant::now();
        if let Some(deadline) = due(now, secs.unwrap_or(0.0).max(0.0)) {
            r.tasks.borrow_mut().timers.push(TimerEntry {
                deadline,
                started: now,
                thread,
                args: Vec::new(),
                is_wait: true,
            });
        }
        Ok(())
    })?;
    let wait_factory: LuaFunction = lua
        .load("=lune",
            r#"
            local reg = ...
            local running, yieldable, yield = coroutine.running, coroutine.isyieldable, coroutine.yield
            return function(secs)
                if yieldable() then reg(running(), secs) end
                return yield()
            end
            "#,
        )?;
    wait_factory.call_one(&[register_wait.into()])?.read()
}

fn build_task_module(lua: &Lua, rt: &Rc<LuneRuntime>) -> LuaResult<LuaTable> {
    let m = lua.create_table()?;

    let r = rt.clone();
    m.raw_put(
        "spawn",
        lua.create_scalar(c"", move |lua, input| {
            let mut args = input.iter().cloned();
            let Some(target) = args.next() else {
                return Err(LuaError::message("missing argument #1 to 'task.spawn'"));
            };
            let thread = to_thread(lua, target, "spawn")?;
            r.run_thread(lua, &thread, args.collect())?;
            Ok(thread)
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "defer",
        lua.create_scalar(c"", move |lua, input| {
            let mut args = input.iter().cloned();
            let Some(target) = args.next() else {
                return Err(LuaError::message("missing argument #1 to 'task.defer'"));
            };
            let thread = to_thread(lua, target, "defer")?;
            let rest: Vec<LuaValue> = args.into_iter().collect();
            r.tasks.borrow_mut().deferred.push_back((thread.clone(), rest));
            Ok(thread)
        })?,
    )?;

    let r = rt.clone();
    m.raw_put(
        "delay",
        lua.create_scalar(c"", move |lua, input| {
            let mut args = input.iter().cloned();
            let secs = match args.next() {
                Some(LuaValue::Number(n)) => n.max(0.0),
                Some(LuaValue::Nil) | None => 0.0,
                Some(other) => {
                    return Err(LuaError::message(format!(
                        "invalid argument #1 to 'task.delay' (number expected, got {})",
                        other.type_name()
                    )));
                }
            };
            let Some(target) = args.next() else {
                return Err(LuaError::message("missing argument #2 to 'task.delay'"));
            };
            let thread = to_thread(lua, target, "delay")?;
            let now = Instant::now();
            let rest: Vec<LuaValue> = args.into_iter().collect();
            if let Some(deadline) = due(now, secs) {
                r.tasks.borrow_mut().timers.push(TimerEntry {
                    deadline,
                    started: now,
                    thread: thread.clone(),
                    args: rest,
                    is_wait: false,
                });
            }
            Ok(thread)
        })?,
    )?;

    m.raw_put("wait", wait_function(lua, rt)?)?;

    let r = rt.clone();
    let cancel_mark = lua.create_action(c"", move |_, input| {
        let thread = LuaValue::argument::<LuaThread>(input, 0)?;
        r.tasks.borrow_mut().cancelled.insert(thread.identity(), thread);
        Ok(())
    })?;
    let cancel_factory: LuaFunction = lua
        .load("=lune",
            r#"
            local mark = ...
            return function(th)
                local status = coroutine.status(th)
                if status == "suspended" then
                    pcall(coroutine.close, th)
                elseif status ~= "dead" then
                    mark(th)
                end
            end
            "#,
        )?;
    let cancel_fn: LuaFunction = cancel_factory.call_one(&[cancel_mark.into()])?.read()?;
    m.raw_put("cancel", cancel_fn)?;

    m.set_readonly(true)?;
    Ok(m)
}

fn drain_tasks(lua: &Lua, rt: &LuneRuntime) -> LuaResult<()> {
    loop {
        let deadline = rt.entry_failure.get().map(|failure| failure.deadline);
        if rt.exit_code.get().is_some() || deadline.is_some_and(|end| Instant::now() >= end) {
            return Ok(());
        }
        let next_deferred = rt.tasks.borrow_mut().deferred.pop_front();
        if let Some((thread, args)) = next_deferred {
            rt.run_thread(lua, &thread, LuaMultiValue::from(args))?;
            continue;
        }
        let next_timer = rt.tasks.borrow_mut().timers.pop();
        let Some(timer) = next_timer else {
            break;
        };
        if deadline.is_some_and(|end| timer.deadline > end) {
            break;
        }
        let cancelled = rt.tasks.borrow_mut().cancelled.remove(&timer.thread.identity()).is_some();
        if cancelled || !matches!(timer.thread.status(), Ok(crate::luau::ffi::LUA_COSUS)) {
            continue;
        }
        let now = Instant::now();
        if timer.deadline > now {
            std::thread::sleep(timer.deadline - now);
        }
        let mv = if timer.is_wait {
            let mut v = LuaMultiValue::new();
            v.push(LuaValue::Number(timer.started.elapsed().as_secs_f64()));
            v
        } else {
            LuaMultiValue::from(timer.args)
        };
        rt.run_thread(lua, &timer.thread, mv)?;
    }
    Ok(())
}

// Module loading & require resolution

/// `source` as it compiles inside a function, where `export type` is refused: the `export` of one that begins a line is blanked.
/// Strings and comments stay as they are.
#[doc(hidden)]
pub fn sanitize_for_wrapper(source: &str) -> String {
    let source = source.replace("\r\n", "\n");
    if !source.contains("export") {
        return source;
    }
    let mut out = source.into_bytes();
    let mut line_start = true;
    // the braces open here: true for one that holds an interpolated string's expression
    let mut braces: Vec<bool> = Vec::new();
    let mut at = 0;
    while at < out.len() {
        let byte = out[at];
        if byte == b'\n' {
            line_start = true;
            at += 1;
            continue;
        }
        if byte == b' ' || byte == b'\t' {
            at += 1;
            continue;
        }
        if std::mem::take(&mut line_start) && exports_type(&out[at..]) {
            out[at..at + EXPORT.len()].fill(b' ');
            at += EXPORT.len();
            continue;
        }
        let interpolated = match byte {
            b'{' => {
                braces.push(false);
                false
            }
            b'}' => braces.pop() == Some(true),
            b'`' => true,
            _ => false,
        };
        at = if interpolated {
            let (end, expression) = interpolated_end(&out, at + 1);
            if expression {
                braces.push(true);
            }
            end
        } else if byte == b'"' || byte == b'\'' {
            quoted_end(&out, at + 1, byte)
        } else if out[at..].starts_with(b"--") {
            let text = at + 2;
            long_end(&out, text).unwrap_or_else(|| out[text..].iter().position(|&byte| byte == b'\n').map_or(out.len(), |line| text + line))
        } else {
            long_end(&out, at).unwrap_or(at + 1)
        };
    }
    String::from_utf8(out).expect("only whole ASCII words were blanked")
}

const EXPORT: &[u8] = b"export";

/// Whether `code` begins with `export type`
fn exports_type(code: &[u8]) -> bool {
    let Some(rest) = code.strip_prefix(EXPORT) else { return false };
    let name = rest.trim_ascii_start();
    name.len() < rest.len() && !rest[..rest.len() - name.len()].contains(&b'\n') && name.strip_prefix(b"type").is_some_and(|after| after.first().is_none_or(|byte| !byte.is_ascii_alphanumeric() && *byte != b'_'))
}

/// Where the long bracket (`[[`, `[=[`) at `at` ends; None when there is none
fn long_end(code: &[u8], at: usize) -> Option<usize> {
    let rest = code.get(at..)?.strip_prefix(b"[")?;
    let level = rest.iter().take_while(|&&byte| byte == b'=').count();
    if rest.get(level) != Some(&b'[') {
        return None;
    }
    let close: Vec<u8> = [b"]".as_slice(), &b"=".repeat(level), b"]"].concat();
    let text = at + level + 2;
    Some(code[text..].windows(close.len()).position(|bytes| bytes == close).map_or(code.len(), |end| text + end + close.len()))
}

/// Where the string whose text begins at `at` ends (at a line's end, where it is malformed)
fn quoted_end(code: &[u8], mut at: usize, quote: u8) -> usize {
    while let Some(&byte) = code.get(at) {
        match byte {
            // (`\z` takes the space after it along, lines too)
            b'\\' if code.get(at + 1) == Some(&b'z') => at += 2 + code[at + 2..].iter().take_while(|byte| byte.is_ascii_whitespace()).count(),
            b'\\' => at += 2,
            b'\n' => return at,
            _ if byte == quote => return at + 1,
            _ => at += 1,
        }
    }
    code.len()
}

/// Where the part of an interpolated string that begins at `at` ends, and whether an expression follows it
fn interpolated_end(code: &[u8], mut at: usize) -> (usize, bool) {
    while let Some(&byte) = code.get(at) {
        match byte {
            // (`\u{...}` is no expression)
            b'\\' if code[at..].starts_with(b"\\u{") => at += 3,
            b'\\' => at += 2,
            b'`' => return (at + 1, false),
            b'{' => return (at + 1, true),
            _ => at += 1,
        }
    }
    (code.len(), false)
}

fn module_bases(module_path: &str) -> (String, String) {
    let file_name = module_path.rsplit('/').next().unwrap_or(module_path);
    let file_dir = dir_name(module_path);
    if file_name == "init.luau" || file_name == "init.lua" {
        (dir_name(&file_dir), file_dir)
    } else {
        let stem = module_path
            .strip_suffix(".luau")
            .or_else(|| module_path.strip_suffix(".lua"))
            .unwrap_or(module_path)
            .to_string();
        (file_dir, stem)
    }
}

fn resolve_relative_module(rt: &LuneRuntime, base_dir: &str, target: &str) -> LuaResult<String> {
    let base = join_norm(base_dir, target);
    let candidates: Vec<String> = if base.ends_with(".luau") || base.ends_with(".lua") {
        vec![base]
    } else {
        vec![
            format!("{base}.luau"),
            format!("{base}.lua"),
            format!("{base}/init.luau"),
            format!("{base}/init.lua"),
        ]
    };
    for candidate in &candidates {
        let (norm, kind) = rt.cached_stat(candidate);
        rt.trace.borrow_mut().record_stat_known(norm, kind);
        if matches!(kind, CachedStat::File) {
            return Ok(candidate.clone());
        }
    }
    Err(LuaError::message(format!(
        "could not resolve module '{target}' from '{base_dir}'"
    )))
}

/// Resolution and compilation stay here. Calling a module that might yield belongs to the task library.
fn require_factory(lua: &Lua, rt: &Rc<LuneRuntime>, builtins: LuaTable) -> LuaResult<LuaFunction> {
    let rt = rt.clone();
    let load = lua.create_scalar(c"", move |lua, input| {
        let path = LuaValue::argument::<String>(input, 0)?;
        if path == "@r-engine/testing" {
            compile_chunk(lua, &rt, &path, include_str!("lune_run/testing.luau"))
        } else {
            load_file_chunk(lua, &rt, &path)
        }
    })?;
    let bc = compile_cached(include_bytes!("lune_run/require.luau"), 2, 1, 0)?;
    unsafe { lua.load_trusted("=require", &bc, None) }?.call_one(&[builtins.into(), load.into()])?.read()
}

fn make_require(lua: &Lua, rt: &Rc<LuneRuntime>, module_path: String) -> LuaResult<LuaFunction> {
    let (parent_dir, self_dir) = module_bases(&module_path);
    let factory = rt.require_factory.get().expect("require factory initialized");
    let rt = rt.clone();
    let resolve = lua.create_scalar(c"", move |_, input| {
        let target = LuaValue::argument::<String>(input, 0)?;
        if target == "@r-engine/testing" {
            Ok(target)
        } else if target.starts_with("./") || target.starts_with("../") {
            resolve_relative_module(&rt, &parent_dir, &target)
        } else if target == "@self" {
            resolve_relative_module(&rt, &self_dir, ".")
        } else if let Some(rest) = target.strip_prefix("@self/") {
            resolve_relative_module(&rt, &self_dir, rest)
        } else {
            Err(LuaError::message(format!("unsupported module '{target}'")))
        }
    })?;
    factory.call_one(&[resolve.into()])?.read()
}

fn load_file_chunk(lua: &Lua, rt: &Rc<LuneRuntime>, file_path: &str) -> LuaResult<LuaFunction> {
    let (norm, raw_bytes) = rt
        .cached_read_file(file_path)
        .map_err(|e| LuaError::message(format!("cannot read '{file_path}': {e}")))?;
    compile_chunk(lua, rt, &norm, &String::from_utf8_lossy(&raw_bytes))
}

fn compile_chunk(lua: &Lua, rt: &Rc<LuneRuntime>, norm: &str, source: &str) -> LuaResult<LuaFunction> {
    let child_require = make_require(lua, rt, norm.to_owned())?;

    // Keep Luau safeenv + native JIT by binding `local require = ...` whenever getfenv/setfenv are absent.
    if !source.contains("getfenv") && !source.contains("setfenv") {
        let wrapped = format!(
            "local require=...;return function(...){}\nend",
            sanitize_for_wrapper(source)
        );
        if let Ok(bc) = compile_cached(wrapped.as_bytes(), 2, 1, 0)
            && let Ok(factory) = unsafe { lua.load_trusted(&format!("={norm}"), &bc, None) }
        {
            apply_codegen(lua, &factory, true);
            let chunk: LuaFunction = factory.call_one(&[child_require.clone().into()])?.read()?;
            return Ok(chunk);
        }
    }

    let bc = compile_cached(source.as_bytes(), 2, 1, 0)?;
    let env = lua.create_table_with_capacity(0, 1)?;
    env.raw_put("require", child_require)?;
    let env_helpers = rt.env_helpers.borrow().clone().expect("env_helpers initialized");
    let merged = build_chunk_env(lua, env, true, &env_helpers)?;
    let chunk = unsafe { lua.load_trusted(&format!("={norm}"), &bc, Some(&merged)) }?;
    apply_codegen(lua, &chunk, true);
    Ok(chunk)
}

fn run_entry(lua: &Lua, rt: &Rc<LuneRuntime>, script: &str) -> LuaResult<()> {
    let chunk = load_file_chunk(lua, rt, script)?;
    let mut args = LuaMultiValue::new();
    for a in &rt.args {
        args.push(LuaValue::String(lua.create_string(a)?));
    }
    let thread = lua.create_thread(&chunk)?;
    rt.entry.set(thread.clone()).expect("one entry per job");
    rt.run_thread(lua, &thread, args)
}

// Single script execution

#[doc(hidden)]
pub struct RunOutcome {
    #[doc(hidden)]
    pub code: i32,
    #[doc(hidden)]
    pub output: String,
    #[doc(hidden)]
    pub trace: Option<Json>,
}

fn format_print_args(lua: &Lua, args: &[LuaValue]) -> String {
    let mut line = String::new();
    let tostring_fn: Option<LuaFunction> = lua.globals().ok().and_then(|g| g.read("tostring").ok());
    for (idx, val) in args.iter().enumerate() {
        if idx > 0 {
            line.push('\t');
        }
        if let Some(ref f) = tostring_fn
            && let Ok(s) = f.call_one(std::slice::from_ref(val)).and_then(|v| v.read::<LuaString>())
        {
            line.push_str(&s.to_string_lossy());
        } else {
            line.push_str(&LuaError::Raised(val.clone()).to_string());
        }
    }
    line.push('\n');
    line
}

#[doc(hidden)]
pub fn run_one(
    script: &str,
    args: Vec<String>,
    capture_output: bool,
    trace_enabled: bool,
    fs_cache: Option<Arc<BatchFsCache>>,
) -> RunOutcome {
    reset_internal_dom();
    let cwd = std::env::current_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| ".".to_string());
    let rt = Rc::new(LuneRuntime {
        trace: RefCell::new(TraceState::new(trace_enabled)),
        output: OutputSink::new(capture_output),
        exit_code: Cell::new(None),
        errored: Cell::new(false),
        entry: OnceCell::new(),
        entry_failure: OnceCell::new(),
        tasks: RefCell::new(TaskQueue::new()),
        require_factory: OnceCell::new(),
        env_helpers: RefCell::new(None),
        fs_cache,
        jit_loads_remaining: Cell::new(64),
        bytecode_loads: RefCell::new(FxHashMap::default()),
        args,
        cwd,
        env: RefCell::new(FxHashMap::default()),
        children: RefCell::new(Vec::new()),
    });

    let lua = match Lua::new() {
        Ok(lua) => lua,
        Err(error) => {
            rt.uncaught(&error);
            return RunOutcome { code: 1, output: rt.output.take(), trace: None };
        }
    };
    // Disable implicit JIT on every lua.load() call so throwaway luau.load chunks with custom
    // environments do not pay x86-64 codegen cost; entry files and codegenEnabled=true chunks
    // explicitly invoke apply_codegen().
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    lua.set_eager_jit(false);
    unsafe {
        let _ = lua.with_state(16, |state| {
            lua_setworkcounting(state, 0);
        });
    }

    let setup_result: LuaResult<()> = (|| {
        install_typeof(&lua)?;
        let globals = lua.globals()?;
        // SAFETY: collect_garbage is a native callback with no upvalues.
        let collector = unsafe { lua.create_c_function(c"collectgarbage", collect_garbage, &[], None)? };
        globals.raw_put("collectgarbage", collector)?;

        // Clear safeenv on any environment returned by getfenv(fn) so post-load monkey-patching
        // like `getfenv(mod.Fn).os = { clock = ... }` takes effect on GETIMPORT sites.
        let orig_getfenv: LuaFunction = globals.raw_read("getfenv")?;
        let wrapped_getfenv = lua.create_function_one(c"getfenv", move |lua, args| {
            let env: LuaValue = orig_getfenv.call_one(args)?;
            if let LuaValue::Table(ref tbl) = env {
                unsafe {
                    lua.with_state(1, |state| {
                        lua.push_value(&LuaValue::from(tbl))?;
                        ffi::lua_setsafeenv(state, -1, 0);
                        Ok::<_, LuaError>(())
                    })??;
                }
            }
            Ok(env)
        })?;
        globals.raw_put("getfenv", wrapped_getfenv)?;

        let globals_mt = lua.create_table_with_capacity(0, 1)?;
        globals_mt.raw_put("__index", globals.clone())?;
        globals_mt.set_readonly(true)?;
        let env_helpers = Rc::new(create_env_helpers(&lua, globals_mt)?);
        *rt.env_helpers.borrow_mut() = Some(env_helpers.clone());

        let r = rt.clone();
        globals.raw_put(
            "print",
            lua.create_action(c"", move |lua, args| {
                r.output.write_stdout(format_print_args(lua, args));
                Ok(())
            })?,
        )?;
        let r = rt.clone();
        globals.raw_put(
            "warn",
            lua.create_action(c"", move |lua, args| {
                r.output.write_stderr(format_print_args(lua, args));
                Ok(())
            })?,
        )?;

        let builtins = lua.create_table()?;
        builtins.raw_put("@lune/fs", build_fs_module(&lua, &rt)?)?;
        builtins.raw_put("@lune/luau", build_luau_module(&lua, env_helpers, &rt)?)?;
        builtins.raw_put("@lune/process", build_process_module(&lua, &rt)?)?;
        builtins.raw_put("@lune/roblox", build_roblox_module(&lua)?)?;
        builtins.raw_put("@lune/serde", build_serde_module(&lua)?)?;
        builtins.raw_put("@lune/stdio", build_stdio_module(&lua, &rt)?)?;
        builtins.raw_put("@lune/task", build_task_module(&lua, &rt)?)?;
        builtins.set_readonly(true)?;
        rt.require_factory.set(require_factory(&lua, &rt, builtins)?).expect("set once per job");

        let entry_norm = normalize_path(script);
        let root_require = make_require(&lua, &rt, entry_norm)?;
        globals.raw_put("require", root_require)?;

        // Enable safeenv on the globals table so wrapped chunks run with VM fastcalls + native codegen.
        unsafe {
            lua.with_state(16, |state| {
                ffi::lua_setsafeenv(state, ffi::LUA_GLOBALSINDEX, 1);
            })?;
        }
        Ok(())
    })();

    let code = match setup_result {
        Err(err) => {
            rt.output.write_stderr(format!("r-engine lune setup error: {err}\n"));
            1
        }
        Ok(()) => {
            // Run entry script inside a coroutine so top-level `task.wait()` works cleanly.
            if let Err(err) = run_entry(&lua, &rt, script)
                && rt.exit_code.get().is_none()
            {
                rt.fail_entry(&lua, err, None);
            }
            if let Err(err) = drain_tasks(&lua, &rt)
                && rt.exit_code.get().is_none()
            {
                rt.uncaught(&err);
            }
            if let Some(failure) = rt.entry_failure.get() {
                rt.uncaught(&failure.error);
                1
            } else {
                rt.code()
            }
        }
    };

    rt.end_children();

    let trace = if trace_enabled {
        Some(rt.trace.borrow().to_json(code == 0))
    } else {
        None
    };
    let output = rt.output.take();
    // Drop the VM before resetting the thread-local DOM so Lua userdata referencing the DOM are gone first.
    drop(lua);
    reset_internal_dom();

    RunOutcome { code, output, trace }
}

// CLI entrypoints: `r-engine lune <script> [args...]` and `r-engine lune --batch <jobs.json>`

#[derive(Deserialize)]
struct LuneBatchSpec {
    workers: Option<usize>,
    jobs: Vec<LuneBatchJob>,
}

#[derive(Deserialize)]
struct LuneBatchJob {
    id: String,
    script: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    trace: bool,
}

pub fn cli(argv: &[String]) -> i32 {
    if argv.is_empty() || argv[0] == "--help" || argv[0] == "-h" {
        println!(
            "usage: r-engine lune <script.luau> [--] [args...]\n       r-engine lune --batch <jobs.json>"
        );
        return if argv.is_empty() { 2 } else { 0 };
    }
    if argv[0] == "--batch" || argv[0].starts_with("--batch=") {
        let path = if let Some(rest) = argv[0].strip_prefix("--batch=") {
            rest.to_string()
        } else if let Some(next) = argv.get(1) {
            next.clone()
        } else {
            eprintln!("r-engine lune --batch: <jobs.json> is required");
            return 2;
        };
        return batch_cli(&path);
    }

    let script = &argv[0];
    let mut script_args: Vec<String> = Vec::new();
    let rest = &argv[1..];
    let start = if rest.first().map(String::as_str) == Some("--") { 1 } else { 0 };
    script_args.extend_from_slice(&rest[start..]);

    let outcome = run_one(script, script_args, false, false, None);
    outcome.code
}

fn batch_cli(spec_path: &str) -> i32 {
    let text = match fs::read_to_string(spec_path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("r-engine lune --batch: {spec_path}: {e}");
            return 2;
        }
    };
    let spec: LuneBatchSpec = match serde_json::from_str(&text) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("r-engine lune --batch: {spec_path}: {e}");
            return 2;
        }
    };

    let total = spec.jobs.len();
    if total == 0 {
        println!("{{\"results\":[]}}");
        return 0;
    }

    let workers = spec
        .workers
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
        .clamp(1, total);

    let queue = Arc::new(Mutex::new(spec.jobs.into_iter().enumerate().collect::<VecDeque<_>>()));
    let results: Arc<Mutex<Vec<Option<Json>>>> = Arc::new(Mutex::new(vec![None; total]));
    let fs_cache = Arc::new(BatchFsCache::new());
    let mut handles = Vec::with_capacity(workers);

    for worker_idx in 0..workers {
        let queue = queue.clone();
        let results = results.clone();
        let fs_cache = fs_cache.clone();
        let handle = std::thread::Builder::new()
            .name(format!("r-engine-lune-{worker_idx}"))
            .stack_size(64 << 20)
            .spawn(move || loop {
                let next = queue.lock().ok().and_then(|mut q| q.pop_front());
                let Some((index, job)) = next else { break };
                let started = Instant::now();
                let outcome = run_one(&job.script, job.args, true, job.trace, Some(fs_cache.clone()));
                let wall = started.elapsed().as_secs_f64();
                let mut obj = json!({
                    "id": job.id,
                    "code": outcome.code,
                    "wallSeconds": wall,
                    "output": outcome.output,
                });
                if let Some(trace) = outcome.trace {
                    obj["trace"] = trace;
                }
                results.lock().unwrap()[index] = Some(obj);
            });
        match handle {
            Ok(h) => handles.push(h),
            Err(e) => {
                eprintln!("r-engine lune --batch: failed to spawn worker {worker_idx}: {e}");
                return 1;
            }
        }
    }

    for h in handles {
        if h.join().is_err() {
            eprintln!("r-engine lune --batch: worker panicked");
            return 1;
        }
    }

    let final_results: Vec<Json> = results.lock().unwrap().drain(..).map(|slot| slot.expect("every job was run")).collect();
    println!("{}", json!({ "results": final_results }));
    0
}
