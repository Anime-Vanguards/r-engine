//! Require aliases from `.config` ModuleScripts (`require("@Name/...")`), as Roblox resolves them (measured, Studio 0.747 and
//! 0.749, a playing client and a server: tools/parity/probes/require_aliases.luau, require_alias_values.luau and
//! require_alias_configs.luau).
//!
//! A path `@Name/...` that is neither `@self` nor `@game` is looked up from the requiring script's parent upwards: in each
//! directory the first child named exactly `.config` is the one read, and only when it is a ModuleScript. Its source runs in a reduced
//! environment, once per source text; what it returns must be a table of the shape [`parse`] checks, else it defines nothing
//! (silently). Its `luau.aliases` names the paths; the nearest config that defines the name (in any case) wins.

use std::{collections::BTreeMap, rc::Rc};

use crate::luau::{
    Compiler, Resume,
    prelude::*,
};

use super::source_rc;
use crate::runtime::{Engine, InstanceId};

#[doc(hidden)]
pub use r_engine_kinds::lua::modules::aliases::in_kinds;
pub(crate) use in_kinds::AliasTable;

/// The name a configuration ModuleScript has
#[doc(hidden)]
pub const CONFIG_NAME: &[u8] = b".config";

/// What a lookup of an alias found
#[doc(hidden)]
pub enum Lookup {
    /// The config that defines it, and what it stands for
    Found { value: String, config: InstanceId },
    /// No config above defines it: whether any `.config` ModuleScript was read on the way up decides the error
    Missing { any_config: bool },
}

#[doc(hidden)]
pub fn parent_of(engine: &Engine, id: InstanceId) -> Option<InstanceId> {
    engine.state.borrow().dom.at(id).parent
}

/// Whether `module` is named `.config`: a ModuleScript of that name is no module to require
#[doc(hidden)]
pub fn is_config_name(engine: &Engine, module: InstanceId) -> bool {
    engine.state.borrow().dom.at(module).name.as_bytes() == CONFIG_NAME
}

/// The aliases `config` defines now. A source text is run once (the result is kept by the text, so a config that returns
/// `os.clock()` keeps the value it first had, whichever instance holds the text, however it moves or is renamed; measured), and
/// a changed Source applies to the next lookup.
#[doc(hidden)]
pub fn table_of(lua: &Lua, engine: &Rc<Engine>, config: InstanceId) -> Option<Rc<AliasTable>> {
    let source = source_rc(engine, config)?;
    if let Some(known) = engine.modules.borrow().alias_configs.get(&*source) {
        return known.clone();
    }
    let table = evaluate(lua, &source).map(Rc::new);
    engine.modules.borrow_mut().alias_configs.insert(Rc::from(&*source), table.clone());
    table
}

/// Runs a config's source and checks what it returned: None for a source that does not compile, raises, yields (it runs on a thread
/// of its own, where it may yield as far as it can tell, and a yield ends it, through `pcall` too), or does not return exactly one
/// value of the right shape. Compiled with no vector constructor: `Vector3.new` is a global the config does not have.
fn evaluate(lua: &Lua, source: &[u8]) -> Option<AliasTable> {
    let bytecode = Compiler::default().compile(source).ok()?;
    let environment = environment(lua).ok()?;
    let chunk = lua.load_bytecode("=config", &bytecode, Some(&environment)).ok()?;
    let thread = lua.create_thread(&chunk).ok()?;
    let Resume::Returned(returned) = thread.resume(&[]).ok()? else { return None };
    if returned.len() != 1 {
        return None;
    }
    parse(returned.into_iter().next()?)
}

/// The globals a config sees (measured): the standard libraries and the base functions, `_G` the environment itself, `print`
/// printing nowhere, `typeof` naming a vector `vector`, and no `game`, `script`, `require`, `task`, `Instance`, datatype
/// constructors, `warn`, `shared`, `loadstring` or time functions; `os` and `debug` keep what a config reads of them. The
/// environment is read-only.
fn environment(lua: &Lua) -> LuaResult<LuaTable> {
    const GLOBALS: &[&str] = &[
        "_VERSION",
        "assert",
        "bit32",
        "buffer",
        "coroutine",
        "error",
        "gcinfo",
        "getfenv",
        "getmetatable",
        "ipairs",
        "math",
        "newproxy",
        "next",
        "pairs",
        "pcall",
        "rawequal",
        "rawget",
        "rawlen",
        "rawset",
        "select",
        "setfenv",
        "setmetatable",
        "string",
        "table",
        "tonumber",
        "tostring",
        "type",
        "unpack",
        "utf8",
        "vector",
        "xpcall",
    ];
    let globals = lua.globals()?;
    let environment = lua.create_table()?;
    for name in GLOBALS {
        environment.raw_put(*name, globals.raw_lookup(*name)?)?;
    }
    for (library, names) in [("os", &["clock", "date", "difftime", "time"][..]), ("debug", &["info", "traceback"][..])] {
        let kept = lua.create_table()?;
        if let LuaValue::Table(full) = globals.raw_lookup(library)? {
            for name in names {
                kept.raw_put(*name, full.raw_lookup(*name)?)?;
            }
        }
        environment.raw_put(library, kept)?;
    }
    environment.raw_put("print", lua.create_function(c"", |_, _| Ok(LuaMultiValue::new()))?)?;
    // (the game's typeof names a vector Vector3; a config's does not)
    let game_typeof = globals.raw_read::<LuaFunction>("typeof")?;
    let config_typeof = lua.create_function_one(c"typeof", move |lua, args| match args.first().cloned().unwrap_or_default() {
        LuaValue::Vector(_) => Ok(LuaValue::String(lua.create_string("vector")?)),
        other => Ok(game_typeof.call(&[other])?.first_value()),
    })?;
    environment.raw_put("typeof", config_typeof)?;
    environment.raw_put("_G", environment.clone())?;
    environment.set_readonly(true)?;
    Ok(environment)
}

/// What a config returned, as a table of aliases (measured, 0.749: tools/parity/probes/require_alias_configs.luau). The value must
/// be a table whose string and number keys hold values a JSON document can (no function, thread, userdata, vector or buffer; no key
/// of another type), and whose `luau` key is a table. In it: every key is a string; `aliases` is a table of string names (shaped as
/// [`valid_name`] says) and string values; `languagemode` is `strict`, `nonstrict` or `nocheck`; `lint` is a table of rule names
/// to booleans; `globals` is an array of strings; any other key (`languageMode` and `lintErrors` among them) holds any such value.
/// Anything else makes the whole config define nothing. The tables are read raw.
fn parse(value: LuaValue) -> Option<AliasTable> {
    let LuaValue::Table(root) = value else { return None };
    for pair in root.pairs().ok()? {
        let (key, value) = pair;
        if !matches!(key, LuaValue::String(_) | LuaValue::Number(_)) || !convertible(&value, 0) {
            return None;
        }
    }
    let LuaValue::Table(luau) = root.raw_lookup("luau").ok()? else { return None };
    let mut names = BTreeMap::new();
    for pair in luau.pairs().ok()? {
        let (key, value) = pair;
        let LuaValue::String(key) = key else { return None };
        match &*key.bytes().expect("live string") {
            b"aliases" => names = aliases_of(&value)?,
            b"languagemode" => match &value {
                LuaValue::String(mode) if matches!(&*mode.bytes().expect("live string"), b"strict" | b"nonstrict" | b"nocheck") => {}
                _ => return None,
            },
            b"lint" => lint_ok(&value)?,
            b"globals" => globals_ok(&value)?,
            // (any value the root's check took)
            _ => {}
        }
    }
    Some(AliasTable { names })
}

/// Whether a JSON document holds the value: nothing but booleans, numbers, strings and tables whose keys are strings or numbers
fn convertible(value: &LuaValue, depth: usize) -> bool {
    match value {
        LuaValue::Nil | LuaValue::Boolean(_) | LuaValue::Number(_) | LuaValue::String(_) => true,
        LuaValue::Table(table) if depth < 100 => table.pairs().is_ok_and(|pairs| pairs.into_iter().all(|(key, value)| {
            matches!(key, LuaValue::String(_) | LuaValue::Number(_)) && convertible(&value, depth + 1)
        })),
        _ => false,
    }
}

/// The text up to its first NUL
fn c_string(bytes: &[u8]) -> &[u8] {
    &bytes[..bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len())]
}

/// An alias name a config may define (measured): not empty, not `.` or `..`, made of ASCII letters, digits, `_`, `-` and `.`,
/// with one `@` allowed at the start (a name that is just `@` too)
fn valid_name(name: &[u8]) -> bool {
    if name == b"@" {
        return true;
    }
    if name.is_empty() || name == b"." || name == b".." {
        return false;
    }
    let rest = name.strip_prefix(b"@").unwrap_or(name);
    rest.iter().all(|&byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}

/// A config's `aliases` table. Names that differ only in case are one alias: the one that sorts first by its bytes defines it
/// (measured: `AB` over `Ab`, `aB`, `ab`; `B` over `b`).
fn aliases_of(value: &LuaValue) -> Option<BTreeMap<String, String>> {
    let LuaValue::Table(table) = value else { return None };
    let mut entries: Vec<(Vec<u8>, String)> = Vec::new();
    for pair in table.pairs().ok()? {
        let (LuaValue::String(name), LuaValue::String(path)) = pair else { return None };
        let name = c_string(&name.bytes().expect("live string")).to_vec();
        if !valid_name(&name) {
            return None;
        }
        entries.push((name, String::from_utf8_lossy(c_string(&path.bytes().expect("live string"))).into_owned()));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut names = BTreeMap::new();
    for (name, path) in entries {
        names.entry(String::from_utf8_lossy(&name).to_ascii_lowercase()).or_insert(path);
    }
    Some(names)
}

/// The lint rules a config's `lint` table may name (measured: these and `*` are accepted, any other name voids the config)
const LINT_RULES: &[&str] = &[
    "*",
    "UnknownGlobal",
    "DeprecatedGlobal",
    "GlobalUsedAsLocal",
    "LocalShadow",
    "SameLineStatement",
    "MultiLineStatement",
    "LocalUnused",
    "FunctionUnused",
    "ImportUnused",
    "BuiltinGlobalWrite",
    "PlaceholderRead",
    "UnreachableCode",
    "UnknownType",
    "ForRange",
    "UnbalancedAssignment",
    "ImplicitReturn",
    "DuplicateLocal",
    "FormatString",
    "TableLiteral",
    "UninitializedLocal",
    "DuplicateFunction",
    "DeprecatedApi",
    "TableOperations",
    "DuplicateCondition",
    "MisleadingAndOr",
    "CommentDirective",
    "IntegerParsing",
    "ComparisonPrecedence",
    "RedundantNativeAttribute",
];

fn lint_ok(value: &LuaValue) -> Option<()> {
    let LuaValue::Table(table) = value else { return None };
    for pair in table.pairs().ok()? {
        let (LuaValue::String(rule), LuaValue::Boolean(_)) = pair else { return None };
        if !LINT_RULES.iter().any(|known| known.as_bytes() == &*rule.bytes().expect("live string")) {
            return None;
        }
    }
    Some(())
}

fn globals_ok(value: &LuaValue) -> Option<()> {
    let LuaValue::Table(table) = value else { return None };
    let length = table.raw_len().ok()?;
    let mut count = 0;
    for pair in table.pairs().ok()? {
        let (LuaValue::Number(index), LuaValue::String(_)) = pair else { return None };
        if index.fract() != 0.0 || index < 1.0 || index as usize > length {
            return None;
        }
        count += 1;
    }
    (count == length).then_some(())
}

/// What an alias no config defines raises: `could not resolve alias "<name>"` when a `.config` was read on the way up (an invalid
/// one counts), else `@<name> is not a valid alias`
#[doc(hidden)]
pub fn missing(name: &str, any_config: bool) -> String {
    if any_config { format!("could not resolve alias \"{name}\"") } else { format!("@{name} is not a valid alias") }
}
