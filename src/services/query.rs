//! Instance query selectors (port of `runtime/engine/query.luau`): Instance:QueryDescendants (Studio has
//! no QueryFirstDescendant: it is not a member) with class (IsA), #Name, .Tag, [Prop = v], [$Attribute = v], the
//! combinators " ", ">>", ">", selector lists and :not(...) / :has(...).
//!
//! A Rust host runs the same selectors through [`Query`], without Luau: [`Query::parse`] reads one as QueryDescendants
//! does (its error is the text QueryDescendants raises), [`Query::descendants`] answers what `root:QueryDescendants(text)`
//! answers (the same instances in the same order, duplicates of a selector list kept), and [`Query::matches`] says
//! whether one instance is among them.
//!
//! ```no_run
//! use r_engine::{Emulator, Engine, Options, mount::ProjectSpec, services::query::Query};
//! let engine = Engine::new(Options { mode: "play".into(), ..Options::default() })?;
//! let emulator = Emulator::start(engine, &ProjectSpec::default())?;
//! emulator.run("Make", "local Model = Instance.new('Model') Instance.new('Part', Model) Model.Parent = workspace")?;
//! let workspace = emulator.engine.world().workspace;
//! let query = Query::parse("Model > Part").map_err(|error| error.to_string())?;
//! let found = query.descendants(&emulator.lua, &emulator.engine, workspace).map_err(|error| error.to_string())?;
//! assert_eq!(found.len(), 1);
//! assert!(query.matches(&emulator.lua, &emulator.engine, workspace, found[0]).map_err(|error| error.to_string())?);
//! assert_eq!(Query::parse("Part)").unwrap_err().message(), "Unexpected trailing character: ')'");
//! # Ok::<(), String>(())
//! ```

use std::{cell::RefCell, rc::Rc};

use mlua::prelude::*;
use rustc_hash::FxHashMap;

use super::{Behaviors, method, values};
use crate::{
    ClassId, Engine, InstanceId, Reflection,
    lua::{Flow, instance::get, instance_value, raise_plain, typeof_value},
    project,
};

#[derive(Debug, Default)]
struct Compound {
    /// Every class filter must hold (a space between filters does not start a new step: "Part Part" is one)
    classes: Vec<String>,
    names: Vec<String>,
    tags: Vec<String>,
    properties: Vec<(String, bool, Option<String>)>,
    not: Vec<Vec<Selector>>,
    has: Vec<Vec<Selector>>,
}

#[derive(Debug)]
struct Step {
    child_only: bool,
    compound: Compound,
}

#[derive(Debug)]
pub(super) struct Selector {
    steps: Vec<Step>,
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn is_name(byte: u8) -> bool {
    is_word(byte) || byte == b'-'
}

fn string(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Studio's selector grammar (measured 2026-10-23 in an empty test place): whitespace is never a combinator, only `>` (a
/// child) and `>>` (a descendant) join steps, whatever surrounds them; filters separated by spaces all apply
/// to the same instance ("Model :has(> Part)", "Part #X"); a selector list answers each selector in turn
/// (tree order within it, duplicates kept); an empty query answers nothing. Malformed queries raise the
/// engine's messages.
struct Parser<'a> {
    text: &'a [u8],
    position: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.position).copied()
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
            self.position += 1;
        }
    }

    fn run(&mut self, predicate: impl Fn(u8) -> bool) -> &[u8] {
        let start = self.position;
        while self.peek().is_some_and(&predicate) {
            self.position += 1;
        }
        &self.text[start..self.position]
    }

    /// Selectors up to the end of the text or a `)`.
    fn list(&mut self) -> Result<Vec<Selector>, String> {
        let mut selectors = vec![self.selector()?];
        self.skip_space();
        while self.peek() == Some(b',') {
            self.position += 1;
            selectors.push(self.selector()?);
            self.skip_space();
        }
        Ok(selectors)
    }

    fn selector(&mut self) -> Result<Selector, String> {
        let mut steps: Vec<Step> = Vec::new();
        let mut pending: Option<bool> = None;
        loop {
            self.skip_space();
            if self.peek() == Some(b'>') {
                if pending.is_some() {
                    return Err("Expected at least one filter".into());
                }
                if self.text[self.position..].starts_with(b">>") {
                    self.position += 2;
                    pending = Some(false);
                } else {
                    self.position += 1;
                    pending = Some(true);
                }
                continue;
            }
            if !self.peek().is_some_and(|byte| is_word(byte) || b"#.[:".contains(&byte)) {
                if pending.is_some() {
                    return Err("Expected at least one filter".into());
                }
                if steps.is_empty() {
                    return Err(if self.peek().is_none() { "Expected at least one combinator or a filter" } else { "Expected at least one filter" }.into());
                }
                return Ok(Selector { steps });
            }
            if pending.is_some() || steps.is_empty() {
                steps.push(Step { child_only: pending.take().unwrap_or(false), compound: Compound::default() });
            }
            let compound = &mut steps.last_mut().expect("a step").compound;
            self.filter(compound)?;
        }
    }

    fn filter(&mut self, compound: &mut Compound) -> Result<(), String> {
        match self.peek() {
            Some(b'#') => {
                self.position += 1;
                let name = self.run(is_name);
                if name.is_empty() {
                    return Err("Expected identifier for a name".into());
                }
                compound.names.push(string(name));
            }
            Some(b'.') => {
                self.position += 1;
                let tag = self.run(is_name);
                if tag.is_empty() {
                    return Err("Expected identifier for a tag name".into());
                }
                compound.tags.push(string(tag));
            }
            Some(b'[') => {
                self.position += 1;
                self.skip_space();
                let attribute = self.peek() == Some(b'$');
                if attribute {
                    self.position += 1;
                }
                let name = string(self.run(is_word));
                if name.is_empty() {
                    return Err("Expected identifier for a property name".into());
                }
                self.skip_space();
                let mut value = None;
                // (an attribute may stand alone: it is tested for existing)
                if !(attribute && self.peek() == Some(b']')) {
                    if self.peek() != Some(b'=') {
                        return Err("comparison operator expected after property name".into());
                    }
                    self.position += 1;
                    self.skip_space();
                    value = Some(if self.peek() == Some(b'"') {
                        self.position += 1;
                        let quoted = string(self.run(|byte| byte != b'"'));
                        if self.peek() != Some(b'"') {
                            return Err("Expected a property value".into());
                        }
                        self.position += 1;
                        quoted
                    } else {
                        let bare = string(self.run(|byte| is_name(byte) || byte == b'.'));
                        if bare.is_empty() {
                            return Err("Expected a property value".into());
                        }
                        bare
                    });
                    self.skip_space();
                }
                if self.peek() != Some(b']') {
                    return Err("Expected ']' to complete a property filter".into());
                }
                self.position += 1;
                compound.properties.push((name, attribute, value));
            }
            Some(b':') => {
                self.position += 1;
                let pseudo = string(self.run(is_name));
                if pseudo.is_empty() {
                    return Err("Expected identifier for a pseudo-class name".into());
                }
                if pseudo != "not" && pseudo != "has" {
                    return Err(format!("Pseudo-class '{pseudo}' filter is not supported"));
                }
                if self.peek() != Some(b'(') {
                    return Err(format!("Expected '(' after pseudo-class '{pseudo}'"));
                }
                self.position += 1;
                let list = self.list()?;
                if self.peek() != Some(b')') {
                    return Err("Expected ')' to complete a pseudo-class filter".into());
                }
                self.position += 1;
                if pseudo == "not" { compound.not.push(list) } else { compound.has.push(list) }
            }
            _ => {
                let class = self.run(is_word);
                compound.classes.push(string(class));
            }
        }
        Ok(())
    }
}

/// The selectors of a query; an empty (or blank) query has none.
fn parse_list(text: &[u8]) -> Result<Vec<Selector>, String> {
    if text.iter().all(|byte| byte.is_ascii_whitespace()) {
        return Ok(Vec::new());
    }
    let mut parser = Parser { text, position: 0 };
    let list = parser.list()?;
    match parser.peek() {
        None => Ok(list),
        Some(byte) => Err(format!("Unexpected trailing character: '{}'", byte as char)),
    }
}

/// A parsed instance query: the selectors `Instance:QueryDescendants` takes, run from Rust on the same code (module docs).
/// Parse once and reuse it: a `Query` holds no engine state.
#[derive(Debug)]
pub struct Query {
    selectors: Vec<Selector>,
    /// (whether a selector tests descendants (`:has(...)`): matching one instance then needs its subtree made)
    has: bool,
    /// (whether any compound, nested `:not(...)` / `:has(...)` included, has a property or attribute filter, which
    /// can read through `lua::instance::get` or `tostring` and lazily create children during the walk)
    has_properties: bool,
}

/// A query QueryDescendants refuses: the message is the text it raises (`pcall` gives it with no position), for a malformed
/// query ("Expected at least one filter") or a comparison Studio does not support ("Property Size of type Vector3 is not
/// supported for comparison").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryError {
    message: String,
}

impl QueryError {
    /// The text QueryDescendants raises.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl std::fmt::Display for QueryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for QueryError {}

impl From<LuaError> for QueryError {
    fn from(error: LuaError) -> Self {
        QueryError { message: crate::scheduler::error_message(&error) }
    }
}

impl Query {
    /// Reads `text` as QueryDescendants reads its selector; an empty or blank query has no selectors and matches nothing.
    pub fn parse(text: &str) -> Result<Query, QueryError> {
        Query::parse_bytes(text.as_bytes())
    }

    fn parse_bytes(text: &[u8]) -> Result<Query, QueryError> {
        let selectors = parse_list(text).map_err(|message| QueryError { message })?;
        let has = has_filter(&selectors);
        let has_properties = has_property_filter(&selectors);
        Ok(Query { selectors, has, has_properties })
    }

    /// What `root:QueryDescendants(text)` answers: each selector of the list in turn, its matches in tree order, an instance
    /// two selectors match listed twice. `lua` is the engine's Luau VM (`Emulator::lua`): property filters read through the
    /// same getters scripts do. Unlike the Luau call, this charges nothing to the work clock.
    pub fn descendants(&self, lua: &Lua, engine: &Rc<Engine>, root: InstanceId) -> Result<Vec<InstanceId>, QueryError> {
        project::materialize_deep(engine, root);
        Ok(query_descendants(&mut Matcher::new(lua, engine), root, &self.selectors)?.0)
    }

    /// Whether `id` is one of the instances [`Query::descendants`] of `root` answers (a descendant of `root` that a
    /// selector matches, its combinators counted within `root`). Pass the DataModel (`engine.world().game`) as `root` to
    /// test an instance against the whole place.
    pub fn matches(&self, lua: &Lua, engine: &Rc<Engine>, root: InstanceId, id: InstanceId) -> Result<bool, QueryError> {
        if self.has {
            project::materialize_deep(engine, id);
        }
        Ok(Matcher::new(lua, engine).matches_list(id, &self.selectors, Some(root))?)
    }
}

/// Whether a selector of `list`, or one in its :not() lists, has a :has() filter.
fn has_filter(list: &[Selector]) -> bool {
    list.iter().any(|selector| {
        selector.steps.iter().any(|step| !step.compound.has.is_empty() || step.compound.not.iter().any(|inner| has_filter(inner)))
    })
}

/// Whether a selector of `list`, or one in its :not() or :has() lists, has a property or attribute filter.
fn has_property_filter(list: &[Selector]) -> bool {
    list.iter().any(|selector| {
        selector.steps.iter().any(|step| {
            !step.compound.properties.is_empty()
                || step.compound.not.iter().chain(&step.compound.has).any(|inner| has_property_filter(inner))
        })
    })
}

/// What `root:QueryDescendants` of `list` answers, `root`'s subtree made already: each selector of a list in turn, in tree
/// order, an instance two of them match listed twice, together with the descendant count from the first selector's walk
/// (`None` when `list` is empty).
fn query_descendants<'a>(matcher: &mut Matcher<'a>, root: InstanceId, list: &'a [Selector]) -> LuaResult<(Vec<InstanceId>, Option<usize>)> {
    let mut result = Vec::new();
    let mut visited = None;
    for selector in list {
        let count = matcher.collect(root, std::slice::from_ref(selector), root, &mut result)?;
        visited.get_or_insert(count);
    }
    Ok((result, visited))
}

const INLINE_CLASSES: usize = 8;

/// Per-query resolved class ids: lives on [`Matcher`] for one query call (no persistent state), resolves each distinct
/// class name against `engine.reflection` at most once on first use, keeps up to [`INLINE_CLASSES`] distinct classes
/// on the stack without allocating, and spills to a hash map for larger queries.
struct ClassCache<'a> {
    /// Most recently matched `(name, id)`; `("", None)` before any class filter runs (parsed class names are non-empty).
    last: (&'a str, Option<ClassId>),
    entries: ClassEntries<'a>,
}

enum ClassEntries<'a> {
    Empty,
    Inline { len: u8, slots: [(&'a str, Option<ClassId>); INLINE_CLASSES] },
    Map(FxHashMap<&'a str, Option<ClassId>>),
}

impl<'a> ClassCache<'a> {
    #[inline]
    fn new() -> Self {
        Self { last: ("", None), entries: ClassEntries::Empty }
    }

    #[inline]
    fn get(&mut self, reflection: &Reflection, name: &'a str) -> Option<ClassId> {
        if std::ptr::eq(self.last.0, name) {
            return self.last.1;
        }
        if let ClassEntries::Inline { len, slots } = &mut self.entries {
            for entry in slots.iter_mut().take(usize::from(*len)) {
                if std::ptr::eq(entry.0, name) {
                    self.last = *entry;
                    return entry.1;
                }
                if entry.0 == name {
                    entry.0 = name;
                    self.last = *entry;
                    return entry.1;
                }
            }
        }
        self.resolve(reflection, name)
    }

    #[inline(never)]
    fn resolve(&mut self, reflection: &Reflection, name: &'a str) -> Option<ClassId> {
        if !self.last.0.is_empty() && self.last.0 == name {
            self.last.0 = name;
            return self.last.1;
        }
        match &mut self.entries {
            ClassEntries::Empty => {
                let id = reflection.class_id(name);
                if self.last.0.is_empty() {
                    self.last = (name, id);
                } else {
                    let mut slots = [("", None); INLINE_CLASSES];
                    slots[0] = self.last;
                    slots[1] = (name, id);
                    self.last = (name, id);
                    self.entries = ClassEntries::Inline { len: 2, slots };
                }
                id
            }
            ClassEntries::Inline { len, slots } => {
                let id = reflection.class_id(name);
                let count = usize::from(*len);
                if let Some(slot) = slots.get_mut(count) {
                    *slot = (name, id);
                    *len += 1;
                } else {
                    let mut map = FxHashMap::with_capacity_and_hasher(INLINE_CLASSES * 2, Default::default());
                    for &(cached_name, cached_id) in slots.iter() {
                        map.insert(cached_name, cached_id);
                    }
                    map.insert(name, id);
                    self.entries = ClassEntries::Map(map);
                }
                self.last = (name, id);
                id
            }
            ClassEntries::Map(map) => {
                let id = *map.entry(name).or_insert_with(|| reflection.class_id(name));
                self.last = (name, id);
                id
            }
        }
    }
}

struct Matcher<'a> {
    lua: &'a Lua,
    engine: &'a Rc<Engine>,
    classes: ClassCache<'a>,
}

impl<'a> Matcher<'a> {
    #[inline]
    fn new(lua: &'a Lua, engine: &'a Rc<Engine>) -> Self {
        Self { lua, engine, classes: ClassCache::new() }
    }

    /// `property` names the property being compared (an attribute has none): Studio compares strings,
    /// numbers, booleans (by their lower-case names) and enums, and raises for any other type.
    fn value_matches(&self, actual: &LuaValue, expected: Option<&str>, property: Option<&str>) -> LuaResult<bool> {
        let Some(expected) = expected else {
            return Ok(!matches!(actual, LuaValue::Nil | LuaValue::Boolean(false)));
        };
        Ok(match actual {
            LuaValue::Number(n) => self.lua.coerce_number(LuaValue::String(self.lua.create_string(expected)?))? == Some(*n),
            LuaValue::Integer(n) => self.lua.coerce_number(LuaValue::String(self.lua.create_string(expected)?))? == Some(*n as f64),
            LuaValue::Boolean(b) => b.to_string() == expected,
            LuaValue::String(s) => s.as_bytes() == expected.as_bytes(),
            other => {
                if typeof_value(self.engine, other) == "EnumItem" {
                    let LuaValue::UserData(ud) = other else { return Ok(false) };
                    let item = ud.borrow::<crate::lua::types::LEnumItem>()?.0;
                    let info = self.engine.reflection.enum_item_info(item);
                    return Ok(&*info.name == expected || self.engine.reflection.enum_item_path(item) == expected);
                }
                if let Some(property) = property {
                    if !matches!(other, LuaValue::Nil) {
                        return Err(LuaError::runtime(format!("Property {property} of type {} is not supported for comparison", typeof_value(self.engine, other))));
                    }
                    return Ok(false);
                }
                let tostring: LuaFunction = self.lua.globals().get("tostring")?;
                tostring.call::<String>(other.clone())? == expected
            }
        })
    }

    fn compound_matches(&mut self, id: InstanceId, compound: &'a Compound) -> LuaResult<bool> {
        let (class, name_ok, tags_ok) = {
            let state = self.engine.state.borrow();
            let instance = state.dom.at(id);
            let class_ok = compound.classes.iter().all(|c| {
                self.classes
                    .get(&self.engine.reflection, c.as_str())
                    .is_some_and(|ancestor| self.engine.reflection.class(instance.class).is_a(ancestor))
            });
            let name_ok = compound.names.iter().all(|n| instance.name.as_bytes() == n.as_bytes());
            let tags_ok = compound.tags.iter().all(|t| instance.cold().tags.iter().any(|x| x.as_bytes() == t.as_bytes()));
            (class_ok, name_ok, tags_ok)
        };
        if !class || !name_ok || !tags_ok {
            return Ok(false);
        }
        for (name, attribute, value) in &compound.properties {
            let actual = if *attribute {
                let stored = self.engine.state.borrow().dom.at(id).attribute(name.as_bytes()).cloned();
                match stored {
                    Some(value) => crate::lua::convert::to_lua(self.lua, self.engine, &value)?,
                    None => LuaValue::Nil,
                }
            } else {
                match get(self.lua, self.engine, id, &LuaValue::String(self.lua.create_string(name)?)) {
                    Ok(value) => value,
                    Err(_) => return Ok(false),
                }
            };
            if !self.value_matches(&actual, value.as_deref(), (!*attribute).then_some(name.as_str()))? {
                return Ok(false);
            }
        }
        for list in &compound.not {
            if self.matches_list(id, list, None)? {
                return Ok(false);
            }
        }
        for list in &compound.has {
            if !self.has_match(id, list)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn parent(&self, id: InstanceId) -> Option<InstanceId> {
        self.engine.state.borrow().dom.at(id).parent
    }

    fn match_from(&mut self, node: InstanceId, steps: &'a [Step], index: usize, scope: Option<InstanceId>) -> LuaResult<bool> {
        let step = &steps[index];
        if !self.compound_matches(node, &step.compound)? {
            return Ok(false);
        }
        let parent = self.parent(node);
        if index == 0 {
            let Some(scope) = scope else { return Ok(true) };
            if step.child_only {
                return Ok(parent == Some(scope));
            }
            let mut current = parent;
            while let Some(c) = current {
                if c == scope {
                    return Ok(true);
                }
                current = self.parent(c);
            }
            return Ok(false);
        }
        if step.child_only {
            return match parent {
                Some(p) if Some(p) != scope => self.match_from(p, steps, index - 1, scope),
                _ => Ok(false),
            };
        }
        let mut current = parent;
        while let Some(c) = current {
            if Some(c) == scope {
                break;
            }
            if self.match_from(c, steps, index - 1, scope)? {
                return Ok(true);
            }
            current = self.parent(c);
        }
        Ok(false)
    }

    fn matches_list(&mut self, id: InstanceId, list: &'a [Selector], scope: Option<InstanceId>) -> LuaResult<bool> {
        for selector in list {
            if !selector.steps.is_empty() && self.match_from(id, &selector.steps, selector.steps.len() - 1, scope)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether a descendant of `id` matches `list` within it (in tree order, the first match ending the walk)
    fn has_match(&mut self, id: InstanceId, list: &'a [Selector]) -> LuaResult<bool> {
        let mut found = false;
        let engine = self.engine;
        walk(engine, id, |child| {
            found = self.matches_list(child, list, Some(id))?;
            Ok(!found)
        })?;
        Ok(found)
    }

    /// The descendants of `node` that match `list` within `scope`, in tree order, added to `result`,
    /// returning how many descendants the walk visited.
    fn collect(&mut self, node: InstanceId, list: &'a [Selector], scope: InstanceId, result: &mut Vec<InstanceId>) -> LuaResult<usize> {
        let mut visited = 0;
        let engine = self.engine;
        walk(engine, node, |child| {
            visited += 1;
            if self.matches_list(child, list, Some(scope))? {
                result.push(child);
            }
            Ok(true)
        })?;
        Ok(visited)
    }
}

/// Calls `visit` on each descendant of `node` in tree order (GetDescendants'), until it returns false or fails. A stack in
/// place of recursion: a script can build a chain deeper than any thread's stack holds frames for.
fn walk(engine: &Engine, node: InstanceId, mut visit: impl FnMut(InstanceId) -> LuaResult<bool>) -> LuaResult<()> {
    let mut stack: Vec<InstanceId> = engine.state.borrow().dom.at(node).children.iter().rev().copied().collect();
    while let Some(child) = stack.pop() {
        if !visit(child)? {
            break;
        }
        stack.extend(engine.state.borrow().dom.at(child).children.iter().rev());
    }
    Ok(())
}

/// A collection's query (services/collections.rs): its selectors, an empty one refused as any other malformed query is
/// ("Expected at least one combinator or a filter", where QueryDescendants answers nothing).
pub(super) fn parse_collection(text: &[u8]) -> Result<Vec<Selector>, String> {
    let mut parser = Parser { text, position: 0 };
    let list = parser.list()?;
    parser.skip_space();
    match parser.peek() {
        None => Ok(list),
        Some(byte) => Err(format!("Unexpected trailing character: '{}'", byte as char)),
    }
}

/// Whether `id` may be one of what `list` matches, by what the instance holds alone (the last step's classes, names and tags; its
/// property, attribute, :not() and :has() tests and the steps above it taken as passing)
pub(super) fn may_match(state: &crate::State, reflection: &crate::reflection::Reflection, id: InstanceId, list: &[Selector]) -> bool {
    let instance = state.dom.at(id);
    list.iter().any(|selector| {
        selector.steps.last().is_some_and(|step| {
            let compound = &step.compound;
            compound.classes.iter().all(|class| reflection.is_a(instance.class, class))
                && compound.names.iter().all(|name| instance.name.as_bytes() == name.as_bytes())
                && compound.tags.iter().all(|tag| instance.cold().tags.iter().any(|held| held.as_bytes() == tag.as_bytes()))
        })
    })
}

/// Whether `id` has every tag the last step of one of `list`'s selectors asks for
pub(super) fn tags_match(state: &crate::State, id: InstanceId, list: &[Selector]) -> bool {
    let tags = &state.dom.at(id).cold().tags;
    list.iter().any(|selector| selector.steps.last().is_some_and(|step| step.compound.tags.iter().all(|tag| tags.iter().any(|held| held.as_bytes() == tag.as_bytes()))))
}

/// Whether `id` is one of the instances `scope:QueryDescendants` of `list` answers.
pub(super) fn matches(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, list: &[Selector], scope: InstanceId) -> LuaResult<bool> {
    Matcher::new(lua, engine).matches_list(id, list, Some(scope))
}

/// What `scope:QueryDescendants` of `list` answers, each instance once (in the order it first comes), raising as it raises.
pub(super) fn collect_once(lua: &Lua, engine: &Rc<Engine>, scope: InstanceId, list: &[Selector]) -> Result<Vec<InstanceId>, Flow> {
    project::materialize_deep(engine, scope);
    let mut result = match query_descendants(&mut Matcher::new(lua, engine), scope, list) {
        Ok((result, _)) => result,
        Err(LuaError::RuntimeError(message)) if message.starts_with("Property ") => return raise_plain(message),
        Err(error) => return Err(error.into()),
    };
    let mut seen = rustc_hash::FxHashSet::default();
    result.retain(|id| seen.insert(*id));
    Ok(result)
}

/// The names `list` compares: whether it has a name filter (#Name), the properties ([Prop]) and the attributes ([$Attribute]) it
/// reads, in its compounds and their :not() / :has() lists.
pub(super) fn compared(list: &[Selector]) -> (bool, Vec<String>, Vec<String>) {
    fn walk(list: &[Selector], names: &mut bool, properties: &mut Vec<String>, attributes: &mut Vec<String>) {
        for selector in list {
            for step in &selector.steps {
                let compound = &step.compound;
                *names |= !compound.names.is_empty();
                for (name, attribute, _) in &compound.properties {
                    let into = if *attribute { &mut *attributes } else { &mut *properties };
                    if !into.contains(name) {
                        into.push(name.clone());
                    }
                }
                for inner in compound.not.iter().chain(&compound.has) {
                    walk(inner, names, properties, attributes);
                }
            }
        }
    }
    let (mut names, mut properties, mut attributes) = (false, Vec::new(), Vec::new());
    walk(list, &mut names, &mut properties, &mut attributes);
    (names, properties, attributes)
}

pub fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = engine.reflection.clone();
    let Some(base) = reflection.class_id("Instance") else { return };
    let cache: Rc<RefCell<FxHashMap<Vec<u8>, Rc<Query>>>> = Rc::default();
    let query = {
        let cache = cache.clone();
        move |lua: &Lua, engine: &Rc<Engine>, id: InstanceId, text: &[u8]| -> Result<(Vec<InstanceId>, Option<usize>), Flow> {
            project::materialize_deep(engine, id);
            let cached = cache.borrow().get(text).cloned();
            let query = match cached {
                Some(query) => query,
                None => {
                    let query = match Query::parse_bytes(text) {
                        Ok(query) => Rc::new(query),
                        Err(error) => return raise_plain(error.message),
                    };
                    cache.borrow_mut().insert(text.to_vec(), query.clone());
                    query
                }
            };
            match query_descendants(&mut Matcher::new(lua, engine), id, &query.selectors) {
                Ok((result, visited)) => Ok((result, if query.has_properties { None } else { visited })),
                // (a comparison Studio does not support raises its own text, with no position)
                Err(LuaError::RuntimeError(message)) if message.starts_with("Property ") => raise_plain(message),
                Err(error) => Err(error.into()),
            }
        }
    };
    let query = Rc::new(query);
    if let Some(name) = reflection.name_id("QueryDescendants") {
        let query = query.clone();
        behaviors.add_method(base, name, method(move |lua, engine, id, args| {
            let text = selector(lua, engine, args)?;
            // (the call's own touch of the root says whether it was cold)
            let cold = engine.state.borrow().sched.touched.borrow_mut().take_last_cold();
            let (found, visited) = query(lua, engine, id, &text)?;
            // (Studio: about 10 ns a descendant looked at and 15 a match, cost.rs; the frame's first query runs its code cold, and a
            // node the frame had not touched is read cold: Path::Query, QUERY_COLD_NODE)
            {
                let state = engine.state.borrow();
                let queried = visited.unwrap_or_else(|| state.dom.descendants(id).len());
                let mut seconds = queried as f64 * crate::cost::QUERIED + found.len() as f64 * crate::cost::QUERY_FOUND;
                let mut touched = state.sched.touched.borrow_mut();
                touched.count(|ops| ops.queries += 1);
                seconds += touched.first_path(crate::cost::Path::Query)
                    + if cold { touched.cold(crate::cost::QUERY_COLD, crate::cost::ColdKey::Instance(id.index, state.dom.at(id).class)) } else { 0.0 };
                drop(touched);
                state.sched.charge(seconds);
                crate::boundary::add_cost(seconds);
            }
            let table = lua.create_table_with_capacity(found.len(), 0)?;
            for id in found {
                table.raw_push(instance_value(lua, engine, id)?)?;
            }
            Ok(values([LuaValue::Table(table)]))
        }));
    }
}

/// QueryDescendants' selector as Luau's own argument check reads it (measured, 0.747, a playing client and a server:
/// tools/parity/probes/service_answers.luau): a string, or a number as its text; anything else raises at the calling line,
/// "invalid argument #2 (string expected, got boolean)", and no argument at all "missing argument #2 (string expected)". Called
/// through the method read as a value, the message names it: "invalid argument #2 to 'QueryDescendants' (...)".
fn selector(lua: &Lua, engine: &Engine, args: &crate::lua::Args) -> Result<Vec<u8>, Flow> {
    let value = args.get(1);
    match value {
        LuaValue::String(text) => return Ok(text.as_bytes().to_vec()),
        LuaValue::Number(_) | LuaValue::Integer(_) => {
            if let Ok(Some(text)) = lua.coerce_string(value.clone()) {
                return Ok(text.as_bytes().to_vec());
            }
        }
        _ => {}
    }
    // (the C function the call runs in: the method's own, named so, when it was read as a value (its callback the frame below);
    // __namecall's for a `:` call)
    let frame = |level: usize| lua.inspect_stack(level, |debug| (debug.names().name.map(|name| name.into_owned()), debug.source().what == "C"));
    let named = match frame(0) {
        Some((Some(name), _)) if name == "QueryDescendants" => true,
        Some((Some(name), _)) if name == "__namecall" => false,
        _ => matches!(frame(1), Some((Some(name), true)) if name == "QueryDescendants"),
    };
    let to = if named { " to 'QueryDescendants'" } else { "" };
    if args.len() < 2 {
        return crate::lua::raise_at_caller(format!("missing argument #2{to} (string expected)"));
    }
    crate::lua::raise_at_caller(format!("invalid argument #2{to} (string expected, got {})", crate::lua::typeof_value(engine, value)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Vec<Selector> {
        parse_list(text.as_bytes()).unwrap()
    }

    fn error(text: &str) -> String {
        parse_list(text.as_bytes()).err().unwrap()
    }

    /// The grammar and the messages Studio gave (an empty test place, 2026-10-23, a handler_order probe).
    #[test]
    fn parses_selectors_as_studio_does() {
        let list = parse("Frame#Main>.Tagged[Visible = true], TextLabel:not(#Skip)");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].steps.len(), 2);
        assert_eq!(list[0].steps[0].compound.classes, ["Frame"]);
        assert_eq!(list[0].steps[0].compound.names, ["Main"]);
        assert!(list[0].steps[1].child_only);
        assert_eq!(list[0].steps[1].compound.tags, ["Tagged"]);
        assert_eq!(list[0].steps[1].compound.properties, vec![("Visible".to_string(), false, Some("true".to_string()))]);
        assert_eq!(list[1].steps[0].compound.not.len(), 1);
        // spaces never make a step: "Model > Part" is a child step, "Part Part" one step with two classes
        assert!(parse("A > B")[0].steps[1].child_only && parse("A  >  B")[0].steps[1].child_only && !parse("A >> B")[0].steps[1].child_only);
        assert_eq!(parse("Part Part")[0].steps.len(), 1);
        assert_eq!(parse("Model :has(> Part)")[0].steps[0].compound.has.len(), 1);
        assert!(parse("").is_empty() && parse("  ").is_empty());
        for (text, message) in [
            ("*", "Expected at least one filter"),
            (",Part", "Expected at least one filter"),
            ("Part,,Part", "Expected at least one filter"),
            ("Part >", "Expected at least one filter"),
            ("Part >> >> Part", "Expected at least one filter"),
            ("Part,", "Expected at least one combinator or a filter"),
            ("Part:not(", "Expected at least one combinator or a filter"),
            ("Part:not()", "Expected at least one filter"),
            ("#", "Expected identifier for a name"),
            (".", "Expected identifier for a tag name"),
            (":", "Expected identifier for a pseudo-class name"),
            ("Part:bad(1)", "Pseudo-class 'bad' filter is not supported"),
            ("Part[", "Expected identifier for a property name"),
            ("[Anchored]", "comparison operator expected after property name"),
            ("Part[Anchored ~= true]", "comparison operator expected after property name"),
            ("Part[Anchored == false]", "Expected a property value"),
            ("Part[Name='P']", "Expected a property value"),
            ("Part[Anchored = false", "Expected ']' to complete a property filter"),
            ("Part)", "Unexpected trailing character: ')'"),
        ] {
            assert_eq!(error(text), message, "{text}");
        }
    }

    fn start_engine(mode: &str) -> (Lua, Rc<Engine>) {
        let engine = Engine::new(crate::Options { mode: mode.into(), ..crate::Options::default() }).expect("engine");
        let lua = Lua::new();
        crate::lua::start(&lua, &engine).expect("start");
        (lua, engine)
    }

    fn add_instance(engine: &Engine, class: &str, name: &str, parent: Option<InstanceId>) -> InstanceId {
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        let id = crate::instance::create_named(&mut state, &engine.reflection, engine.reflection.class_id(class).unwrap(), name);
        if parent.is_some() {
            crate::instance::set_parent(&mut state, &engine.reflection, &hooks, id, parent).unwrap();
        }
        id
    }

    /// `ClassCache` deduplicates distinct allocations of the same class name without spilling for a single class,
    /// caches unknown/wrong-case names as `None`, spills cleanly past `INLINE_CLASSES` for many distinct names,
    /// and `has_property_filter` detects top-level and nested property/attribute filters.
    #[test]
    fn class_cache_deduplicates_spills_and_tracks_property_filters() {
        let engine = Engine::new(crate::Options::default()).expect("engine");
        let reflection = &engine.reflection;
        let part_id = reflection.class_id("Part");
        assert!(part_id.is_some());

        let (part_a, part_b) = (String::from("Part"), String::from("Part"));
        let mut cache = ClassCache::new();
        assert_eq!(cache.get(reflection, &part_a), part_id);
        assert_eq!(cache.get(reflection, &part_b), part_id);
        assert!(matches!(cache.entries, ClassEntries::Empty));

        let (unknown, wrong_case) = (String::from("NotAClass"), String::from("part"));
        assert_eq!(cache.get(reflection, &unknown), None);
        assert_eq!(cache.get(reflection, &wrong_case), None);
        assert!(matches!(cache.entries, ClassEntries::Inline { len: 3, .. }));

        let many: Vec<String> = (1..=256).map(|index| format!("Class{index}")).collect();
        for name in &many {
            assert_eq!(cache.get(reflection, name), None);
        }
        assert!(matches!(cache.entries, ClassEntries::Map(ref map) if map.len() == 259));
        assert_eq!(cache.get(reflection, &part_a), part_id);
        assert_eq!(cache.get(reflection, &unknown), None);

        let large_list = (1..=512).map(|index| format!("Class{index}")).collect::<Vec<_>>().join(",");
        assert_eq!(Query::parse(&large_list).unwrap().selectors.len(), 512);

        for selector in ["", "  ", "Part", "Model > Part", ".Tag#Name", "Model:not(:has(> Part))"] {
            assert!(!Query::parse(selector).unwrap().has_properties, "{selector}");
        }
        for selector in ["Part[Anchored = true]", "[$Flag]", "Part:not([Anchored = true])", "Model:has(Part[Anchored = true])", "Model:not(:has(> Folder[$Flag]))"] {
            assert!(Query::parse(selector).unwrap().has_properties, "{selector}");
        }
    }

    /// A parsed `Query` holds no reflection or class-id state: reusing one across engines with different `Reflection`s
    /// preserves user-defined classes, subclasses, shifted class ids, and unknown classes.
    #[test]
    fn reusing_query_across_reflections_preserves_custom_and_unknown_classes() {
        let dump = br#"{"version": "custom", "enums": [], "classes": [
            {"name": "CustomWidget", "superclass": "Instance", "serialized": true, "properties": []},
            {"name": "CustomChild", "superclass": "CustomWidget", "serialized": true, "properties": []},
            {"name": "BasePart", "superclass": "Instance", "serialized": false, "properties": []},
            {"name": "Part", "superclass": "BasePart", "serialized": true, "properties": []}
        ]}"#;
        let stock = Engine::new(crate::Options::default()).expect("stock engine");
        let mut custom = Engine::new(crate::Options::default()).expect("custom engine");
        Rc::get_mut(&mut custom).expect("unique").reflection =
            std::sync::Arc::new(Reflection::from_dump(dump, None).expect("custom reflection"));
        assert_ne!(stock.reflection.class_id("BasePart"), custom.reflection.class_id("BasePart"));

        let stock_root = add_instance(&stock, "Folder", "Root", None);
        let stock_part = add_instance(&stock, "Part", "P", Some(stock_root));
        let custom_root = add_instance(&custom, "Folder", "Root", None);
        let custom_part = add_instance(&custom, "Part", "P", Some(custom_root));
        let widget = add_instance(&custom, "CustomWidget", "W", Some(custom_root));
        let child = add_instance(&custom, "CustomChild", "C", Some(widget));

        let lua = Lua::new();
        let widget_q = Query::parse("CustomWidget").unwrap();
        let widget_only_q = Query::parse("CustomWidget:not(CustomChild)").unwrap();
        let base_part_q = Query::parse("BasePart").unwrap();
        let unknown_q = Query::parse("DoesNotExist").unwrap();

        assert!(widget_q.descendants(&lua, &stock, stock_root).unwrap().is_empty());
        assert!(!widget_q.matches(&lua, &stock, stock_root, stock_part).unwrap());
        assert_eq!(base_part_q.descendants(&lua, &stock, stock_root).unwrap(), vec![stock_part]);
        assert!(unknown_q.descendants(&lua, &stock, stock_root).unwrap().is_empty());

        assert_eq!(widget_q.descendants(&lua, &custom, custom_root).unwrap(), vec![widget, child]);
        assert!(widget_q.matches(&lua, &custom, custom_root, child).unwrap());
        assert_eq!(widget_only_q.descendants(&lua, &custom, custom_root).unwrap(), vec![widget]);
        assert_eq!(base_part_q.descendants(&lua, &custom, custom_root).unwrap(), vec![custom_part]);
        assert!(unknown_q.descendants(&lua, &custom, custom_root).unwrap().is_empty());

        // Re-running on stock confirms no state leaked from custom reflection.
        assert!(widget_q.descendants(&lua, &stock, stock_root).unwrap().is_empty());
        assert_eq!(base_part_q.descendants(&lua, &stock, stock_root).unwrap(), vec![stock_part]);
    }

    /// Reusing the first walk count keeps work-clock charges exact (empty queries, multi-selector lists, `:has`),
    /// `>8`-class queries and right-to-left property errors stay exact, and property filters (top-level, `:not`, `:has`,
    /// `:not(:has)`) preserve lazy child creation and post-walk work-clock counts.
    #[test]
    fn work_clock_and_property_filter_side_effects() {
        let (lua, engine) = start_engine("play");
        crate::lua::modules::interpret_all(&lua, &engine);
        crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step");

        let root_id = add_instance(&engine, "Folder", "ClockRoot", None);
        for i in 0..10 {
            let model = add_instance(&engine, "Model", &format!("M{i}"), Some(root_id));
            let part = add_instance(&engine, "Part", &format!("P{i}"), Some(model));
            engine.state.borrow_mut().dom.at_mut(part).cold_mut().tags.push(crate::Str::from("T"));
            add_instance(&engine, "Folder", "F", Some(model));
            add_instance(&engine, "Decal", "D", Some(model));
        }
        let empty_id = add_instance(&engine, "Folder", "Empty", None);
        let big_id = add_instance(&engine, "Folder", "Big", None);
        for class in ["Part", "MeshPart", "WedgePart", "TrussPart", "Model", "Folder", "Attachment", "Decal", "Frame", "TextLabel"] {
            add_instance(&engine, class, class, Some(big_id));
        }

        let clock_root = instance_value(&lua, &engine, root_id).unwrap();
        let empty_root = instance_value(&lua, &engine, empty_id).unwrap();
        let big_root = instance_value(&lua, &engine, big_id).unwrap();
        let run_q: LuaFunction = lua.load("return function(root, sel) return #root:QueryDescendants(sel) end").eval().unwrap();
        let try_q: LuaFunction = lua.load("return function(root, sel) local ok, r = pcall(function() return root:QueryDescendants(sel) end) return ok, tostring(r) end").eval().unwrap();

        // >8 distinct classes (Map spill), repeated class name, and right-to-left error semantics.
        assert_eq!(run_q.call::<usize>((big_root.clone(), "Part, MeshPart, WedgePart, TrussPart, Model, Folder, Attachment, Decal, Frame, TextLabel, Part")).unwrap(), 11);
        assert_eq!(run_q.call::<usize>((big_root.clone(), "NotAClass[Size = 1]")).unwrap(), 0);
        let (ok, err): (bool, String) = try_q.call((big_root, "NotAClass > Part[Size = 1]")).unwrap();
        assert!(!ok && err == "Property Size of type Vector3 is not supported for comparison", "{err}");

        let cost = |root: &LuaValue, sel: &str| {
            let s = lua.create_string(sel).unwrap();
            let _: usize = run_q.call((root.clone(), s.clone())).unwrap();
            let before = engine.state.borrow().sched.work_total();
            let count: usize = run_q.call((root.clone(), s)).unwrap();
            (engine.state.borrow().sched.work_total() - before, count)
        };
        let (c_unknown, _) = cost(&clock_root, "NotAClass");
        let (c_empty, _) = cost(&clock_root, "");
        let (c_empty_root, _) = cost(&empty_root, "");
        let (c_part, n_part) = cost(&clock_root, "Part");
        let (c_list, n_list) = cost(&clock_root, "Part, Model");
        let (c_has, n_has) = cost(&clock_root, "Model:has(> Part)");
        let (c_tag, n_tag) = cost(&clock_root, ".T");
        assert_eq!((n_part, n_list, n_has, n_tag), (10, 20, 10, 10));
        assert!((c_empty - c_unknown).abs() < 1e-9);
        assert!(((c_empty - c_empty_root) - 40.0 * crate::cost::QUERIED).abs() < 1e-9);
        assert!(((c_list - c_part) - 10.0 * crate::cost::QUERY_FOUND).abs() < 1e-9);
        assert!((c_has - c_tag).abs() < 1e-9);

        // Property filters (top-level, :not, :has, :not(:has)) still count post-walk descendants when a getter lazily adds children.
        let trigger = Rc::new(std::cell::Cell::new(None::<(InstanceId, InstanceId, usize)>));
        {
            let trigger = trigger.clone();
            let folder_class = engine.reflection.class_id("Folder").unwrap();
            engine.behaviors.borrow_mut().add_getter(
                folder_class,
                crate::K::Archivable as crate::NameId,
                crate::services::getter(move |_, engine, id| {
                    if let Some((host, parent, add_count)) = trigger.get() && host == id {
                        trigger.set(None);
                        let _muted = crate::scheduler::Muted::raise(&engine.state.borrow().sched.muted);
                        for i in 0..add_count {
                            add_instance(engine, "Part", &format!("L{i}"), Some(parent));
                        }
                    }
                    Ok(LuaValue::Boolean(true))
                }),
            );
            engine.clear_member_cache();
        }
        // Keep "Archivable" interned so `compound_matches` never pays `LUAU_NEW_STRING` during measurement.
        let _keep_prop = lua.create_string("Archivable").unwrap();
        let make_lazy_tree = |nested_has: bool| {
            let root = add_instance(&engine, "Folder", "R", None);
            let before = add_instance(&engine, "Part", "B", Some(root));
            let (matched, host) = if nested_has {
                let outer = add_instance(&engine, "Model", "O", Some(root));
                (outer, add_instance(&engine, "Folder", "H", Some(outer)))
            } else {
                let host = add_instance(&engine, "Folder", "H", Some(root));
                (host, host)
            };
            // Pin root and matched userdata wrappers so `instance_value` hits `api.instances` (no `LUAU_CCALL`).
            let root_val = instance_value(&lua, &engine, root).unwrap();
            let matched_val = instance_value(&lua, &engine, matched).unwrap();
            (root_val, matched_val, before, host)
        };
        for (selector, nested_has) in [
            ("Folder[Archivable = true]", false),
            ("Folder:not([Archivable = false])", false),
            ("Model:has(> Folder[Archivable = true])", true),
            ("Model:not(:has(> Folder[Archivable = false]))", true),
        ] {
            let (root_0, _keep_0, before_0, host_0) = make_lazy_tree(nested_has);
            let (root_50, _keep_50, before_50, host_50) = make_lazy_tree(nested_has);
            let sel = lua.create_string(selector).unwrap();
            // Warm the identical selector, roots, member dispatch, getter path, and wrappers before arming triggers.
            assert_eq!(run_q.call::<usize>((root_0.clone(), sel.clone())).unwrap(), 1);
            assert_eq!(run_q.call::<usize>((root_50.clone(), sel.clone())).unwrap(), 1);

            trigger.set(Some((host_0, before_0, 0)));
            let t0 = engine.state.borrow().sched.work_total();
            assert_eq!(run_q.call::<usize>((root_0, sel.clone())).unwrap(), 1);
            let work_0 = engine.state.borrow().sched.work_total() - t0;
            assert!(trigger.get().is_none(), "{selector}: control getter did not fire");

            trigger.set(Some((host_50, before_50, 50)));
            let t1 = engine.state.borrow().sched.work_total();
            assert_eq!(run_q.call::<usize>((root_50.clone(), sel.clone())).unwrap(), 1);
            let work_50 = engine.state.borrow().sched.work_total() - t1;
            assert!(trigger.get().is_none(), "{selector}: lazy getter did not fire");
            assert_eq!(engine.state.borrow().dom.at(before_0).children.len(), 0);
            assert_eq!(engine.state.borrow().dom.at(before_50).children.len(), 50);

            let t2 = engine.state.borrow().sched.work_total();
            assert_eq!(run_q.call::<usize>((root_50, sel)).unwrap(), 1);
            let after_50 = engine.state.borrow().sched.work_total() - t2;

            let expected_delta = 50.0 * crate::cost::QUERIED;
            assert!(work_0 > 0.0 && after_50 >= expected_delta);
            assert!(
                ((work_50 - work_0) - expected_delta).abs() < 1e-9,
                "{selector}: delta={:.3e} expected={expected_delta:.3e} (work_0={work_0:.3e} work_50={work_50:.3e})",
                work_50 - work_0,
            );
            assert!((work_50 - after_50).abs() < 1e-9, "{selector}: lazy={work_50:.3e} after={after_50:.3e}");
        }

        // Real edit-mode `missing_child` lazy creation via nested `:not(...)` property filter.
        let (edit_lua, edit_engine) = start_engine("edit");
        let game_val = instance_value(&edit_lua, &edit_engine, edit_engine.world().game).unwrap();
        let check: LuaFunction = edit_lua
            .load(
                r#"
                return function(game)
                    local players = game:GetService("Players")
                    local lp = players.LocalPlayer
                    assert(lp ~= nil and lp:FindFirstChild("PlayerGui") == nil)
                    local ok, err = pcall(function() return players:QueryDescendants("Player:not([PlayerGui = x])") end)
                    assert(not ok and tostring(err) == "Property PlayerGui of type Instance is not supported for comparison", tostring(err))
                    assert(lp:FindFirstChild("PlayerGui") ~= nil)
                end
            "#,
            )
            .eval()
            .unwrap();
        check.call::<()>(game_val).unwrap();
    }
}
