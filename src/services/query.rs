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

use std::{cell::RefCell, rc::Rc, sync::OnceLock};

use mlua::prelude::*;
use rustc_hash::FxHashMap;

use super::{Behaviors, method, values};
use crate::{
    ClassId, Engine, InstanceId, Reflection,
    lua::{Flow, instance::get, instance_value, raise_plain, typeof_value},
    project,
};

#[cfg(test)]
thread_local! {
    static CLASS_LOOKUPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[derive(Debug)]
struct ClassFilter {
    name: String,
    /// First resolved `(reflection.unique(), class_id)`, misses included; other reflections fall back to `class_id`.
    resolved: OnceLock<(u64, Option<ClassId>)>,
}

impl ClassFilter {
    #[cold]
    #[inline(never)]
    fn lookup(&self, reflection: &Reflection) -> Option<ClassId> {
        #[cfg(test)]
        CLASS_LOOKUPS.with(|n| n.set(n.get() + 1));
        reflection.class_id(&self.name)
    }

    #[inline]
    fn matches(&self, reflection: &Reflection, class: ClassId) -> bool {
        let unique = reflection.unique();
        let &(cached, id) = self.resolved.get_or_init(|| (unique, self.lookup(reflection)));
        let id = if cached == unique { id } else { self.lookup(reflection) };
        id.is_some_and(|ancestor| reflection.class(class).is_a(ancestor))
    }
}

#[derive(Debug, Default)]
struct Compound {
    /// Every class filter must hold (a space between filters does not start a new step: "Part Part" is one)
    classes: Vec<ClassFilter>,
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
                compound.classes.push(ClassFilter { name: string(class), resolved: OnceLock::new() });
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
    /// (whether any compound, nested `:not(...)` / `:has(...)` included, filters a property or attribute, which can mutate the tree)
    has_properties: bool,
}

const _: () = {
    const fn assert_send_sync<T: Send + Sync>(_: &[T]) {}
    assert_send_sync::<Query>(&[]);
};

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
        let (_, properties, attributes) = compared(&selectors);
        Ok(Query { selectors, has, has_properties: !properties.is_empty() || !attributes.is_empty() })
    }

    /// What `root:QueryDescendants(text)` answers: each selector of the list in turn, its matches in tree order, an instance
    /// two selectors match listed twice. `lua` is the engine's Luau VM (`Emulator::lua`): property filters read through the
    /// same getters scripts do. Unlike the Luau call, this charges nothing to the work clock.
    pub fn descendants(&self, lua: &Lua, engine: &Rc<Engine>, root: InstanceId) -> Result<Vec<InstanceId>, QueryError> {
        project::materialize_deep(engine, root);
        Ok(query_descendants(&Matcher { lua, engine }, root, &self.selectors)?.0)
    }

    /// Whether `id` is one of the instances [`Query::descendants`] of `root` answers (a descendant of `root` that a
    /// selector matches, its combinators counted within `root`). Pass the DataModel (`engine.world().game`) as `root` to
    /// test an instance against the whole place.
    pub fn matches(&self, lua: &Lua, engine: &Rc<Engine>, root: InstanceId, id: InstanceId) -> Result<bool, QueryError> {
        if self.has {
            project::materialize_deep(engine, id);
        }
        Ok(Matcher { lua, engine }.matches_list(id, &self.selectors, Some(root))?)
    }
}

/// Whether a selector of `list`, or one in its :not() lists, has a :has() filter.
fn has_filter(list: &[Selector]) -> bool {
    list.iter().any(|selector| {
        selector.steps.iter().any(|step| !step.compound.has.is_empty() || step.compound.not.iter().any(|inner| has_filter(inner)))
    })
}

/// What `root:QueryDescendants` of `list` answers, `root`'s subtree made already: each selector of a list in turn, in tree
/// order, an instance two of them match listed twice, with the first selector's walk count (`None` when `list` is empty).
fn query_descendants(matcher: &Matcher, root: InstanceId, list: &[Selector]) -> LuaResult<(Vec<InstanceId>, Option<usize>)> {
    let mut result = Vec::new();
    let mut visited = None;
    for selector in list {
        let count = matcher.collect(root, std::slice::from_ref(selector), root, &mut result)?;
        visited.get_or_insert(count);
    }
    Ok((result, visited))
}

struct Matcher<'a> {
    lua: &'a Lua,
    engine: &'a Rc<Engine>,
}

impl Matcher<'_> {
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

    fn compound_matches(&self, id: InstanceId, compound: &Compound) -> LuaResult<bool> {
        let (class, name_ok, tags_ok) = {
            let state = self.engine.state.borrow();
            let instance = state.dom.at(id);
            let class_ok = compound.classes.iter().all(|c| c.matches(&self.engine.reflection, instance.class));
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

    fn match_from(&self, node: InstanceId, steps: &[Step], index: usize, scope: Option<InstanceId>) -> LuaResult<bool> {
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

    fn matches_list(&self, id: InstanceId, list: &[Selector], scope: Option<InstanceId>) -> LuaResult<bool> {
        for selector in list {
            if !selector.steps.is_empty() && self.match_from(id, &selector.steps, selector.steps.len() - 1, scope)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether a descendant of `id` matches `list` within it (in tree order, the first match ending the walk)
    fn has_match(&self, id: InstanceId, list: &[Selector]) -> LuaResult<bool> {
        let mut found = false;
        self.walk(id, |child| {
            found = self.matches_list(child, list, Some(id))?;
            Ok(!found)
        })?;
        Ok(found)
    }

    /// The descendants of `node` that match `list` within `scope`, in tree order, added to `result`, returning how many were visited.
    fn collect(&self, node: InstanceId, list: &[Selector], scope: InstanceId, result: &mut Vec<InstanceId>) -> LuaResult<usize> {
        let mut visited = 0;
        self.walk(node, |child| {
            visited += 1;
            if self.matches_list(child, list, Some(scope))? {
                result.push(child);
            }
            Ok(true)
        })?;
        Ok(visited)
    }

    /// Calls `visit` on each descendant of `node` in tree order (GetDescendants'), until it returns false or fails. A stack in
    /// place of recursion: a script can build a chain deeper than any thread's stack holds frames for.
    fn walk(&self, node: InstanceId, mut visit: impl FnMut(InstanceId) -> LuaResult<bool>) -> LuaResult<()> {
        let mut stack: Vec<InstanceId> = self.engine.state.borrow().dom.at(node).children.iter().rev().copied().collect();
        while let Some(child) = stack.pop() {
            if !visit(child)? {
                break;
            }
            stack.extend(self.engine.state.borrow().dom.at(child).children.iter().rev());
        }
        Ok(())
    }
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
            compound.classes.iter().all(|class| class.matches(reflection, instance.class))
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
    Matcher { lua, engine }.matches_list(id, list, Some(scope))
}

/// What `scope:QueryDescendants` of `list` answers, each instance once (in the order it first comes), raising as it raises.
pub(super) fn collect_once(lua: &Lua, engine: &Rc<Engine>, scope: InstanceId, list: &[Selector]) -> Result<Vec<InstanceId>, Flow> {
    project::materialize_deep(engine, scope);
    let mut result = match query_descendants(&Matcher { lua, engine }, scope, list) {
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
            match query_descendants(&Matcher { lua, engine }, id, &query.selectors) {
                Ok((result, visited)) => Ok((result, visited.filter(|_| !query.has_properties))),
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
        assert_eq!(list[0].steps[0].compound.classes.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Frame"]);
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

    fn add(engine: &Engine, class: &str, parent: Option<InstanceId>) -> InstanceId {
        let (hooks, mut state) = (engine.hooks.borrow(), engine.state.borrow_mut());
        let id = crate::instance::create_named(&mut state, &engine.reflection, engine.reflection.class_id(class).unwrap(), class);
        if parent.is_some() {
            crate::instance::set_parent(&mut state, &engine.reflection, &hooks, id, parent).unwrap();
        }
        id
    }

    fn take_lookups() -> u64 {
        CLASS_LOOKUPS.with(|n| n.replace(0))
    }

    /// Class filters cache once per reflection (including misses) across queries, `may_match`, `matches`, and reentrancy,
    /// while the work clock reuses selector 0's walk count unless a property/attribute filter can mutate the tree.
    #[test]
    fn caches_class_lookups_reentrancy_and_work_clock() {
        let lua = Lua::new();
        let engine = Engine::new(crate::Options { mode: "play".into(), ..crate::Options::default() }).expect("engine");
        crate::lua::start(&lua, &engine).expect("start");
        crate::lua::modules::interpret_all(&lua, &engine);
        crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();

        let root_id = add(&engine, "Folder", None);
        let (mut part, mut decal) = (root_id, root_id);
        for _ in 0..10 {
            let model = add(&engine, "Model", Some(root_id));
            part = add(&engine, "Part", Some(model));
            add(&engine, "Folder", Some(model));
            decal = add(&engine, "Decal", Some(model));
        }
        let root = instance_value(&lua, &engine, root_id).unwrap();
        let run_q: LuaFunction = lua.load("return function(r, s) return #r:QueryDescendants(s) end").eval().unwrap();
        let count = |s: &str| run_q.call::<usize>((root.clone(), s)).unwrap();

        take_lookups();
        assert_eq!((count("Part, Model"), take_lookups()), (20, 2));
        assert_eq!((count("Part, Model"), take_lookups()), (20, 0));
        assert_eq!((count("NotAClass"), take_lookups()), (0, 1));
        assert_eq!((count("NotAClass"), take_lookups()), (0, 0));

        let list = parse_collection(b"Part, NotAClass").unwrap();
        assert_eq!((may_match(&engine.state.borrow(), &engine.reflection, decal, &list), take_lookups()), (false, 2));
        assert!(may_match(&engine.state.borrow(), &engine.reflection, part, &list));
        assert!(matches(&lua, &engine, part, &list, root_id).unwrap());
        assert!(!matches(&lua, &engine, decal, &list, root_id).unwrap());
        assert_eq!(take_lookups(), 0);

        let clock_root = add(&engine, "Folder", None);
        let before = add(&engine, "Part", Some(clock_root));
        let outer = add(&engine, "Model", Some(clock_root));
        let host = add(&engine, "Folder", Some(outer));
        let reentered = Rc::new(std::cell::Cell::new(false));
        let mutate = Rc::new(std::cell::Cell::new(false));
        let (re_cb, mut_cb, root_cb, run_cb) = (reentered.clone(), mutate.clone(), root.clone(), run_q.clone());
        let folder = engine.reflection.class_id("Folder").unwrap();
        engine.behaviors.borrow_mut().add_getter(folder, crate::K::Archivable as crate::NameId, crate::services::getter(move |_, engine, id| {
            if id == host {
                if mut_cb.replace(false) {
                    let _muted = crate::scheduler::Muted::raise(&engine.state.borrow().sched.muted);
                    for _ in 0..50 {
                        add(engine, "Part", Some(before));
                    }
                }
            } else if !re_cb.replace(true) {
                assert_eq!(run_cb.call::<usize>((root_cb.clone(), "Folder[Archivable = true]")).unwrap(), 10);
            }
            Ok(LuaValue::Boolean(true))
        }));
        engine.clear_member_cache();
        assert_eq!((count("Folder[Archivable = true]"), reentered.get(), take_lookups()), (10, true, 1));

        let _keep = (lua.create_string("Archivable").unwrap(), instance_value(&lua, &engine, outer).unwrap());
        let clock = instance_value(&lua, &engine, clock_root).unwrap();
        let measure = |sel: &LuaString, expected: usize| -> f64 {
            let t0 = engine.state.borrow().sched.work_total();
            assert_eq!(run_q.call::<usize>((clock.clone(), sel.clone())).unwrap(), expected);
            engine.state.borrow().sched.work_total() - t0
        };
        assert!(Query::parse("[$Flag]").unwrap().has_properties && !Query::parse("Part").unwrap().has_properties);
        let sel = lua.create_string("Model:not(:has(> Folder[Archivable = false]))").unwrap();
        measure(&sel, 1);
        let work_before = measure(&sel, 1);
        mutate.set(true);
        let work_lazy = measure(&sel, 1);
        let work_after = measure(&sel, 1);
        assert!(!mutate.get() && engine.state.borrow().dom.at(before).children.len() == 50);
        assert!(((work_lazy - work_before) - 50.0 * crate::cost::QUERIED).abs() < 1e-9);
        assert!((work_lazy - work_after).abs() < 1e-9);

        let (empty, unknown) = (lua.create_string("").unwrap(), lua.create_string("NotAClass").unwrap());
        measure(&empty, 0);
        measure(&unknown, 0);
        let (c_empty, c_unknown) = (measure(&empty, 0), measure(&unknown, 0));
        assert!(c_unknown >= 53.0 * crate::cost::QUERIED && (c_unknown - c_empty).abs() < 1e-9);
    }

    /// Reusing one `Query` across distinct `Reflection`s pins the first reflection and falls back cleanly for others.
    #[test]
    fn reusing_query_across_reflections_preserves_custom_and_shifted_classes() {
        let dump = br#"{"version":"custom","enums":[],"classes":[
            {"name":"CustomWidget","superclass":"Instance","serialized":true,"properties":[]},
            {"name":"CustomChild","superclass":"CustomWidget","serialized":true,"properties":[]},
            {"name":"BasePart","superclass":"Instance","serialized":false,"properties":[]},
            {"name":"Part","superclass":"BasePart","serialized":true,"properties":[]}
        ]}"#;
        let stock = Engine::new(crate::Options::default()).unwrap();
        let mut custom = Engine::new(crate::Options::default()).unwrap();
        Rc::get_mut(&mut custom).unwrap().reflection = std::sync::Arc::new(Reflection::from_dump(dump, None).unwrap());
        assert_ne!(stock.reflection.class_id("BasePart"), custom.reflection.class_id("BasePart"));

        let (sr, cr) = (add(&stock, "Folder", None), add(&custom, "Folder", None));
        let (sp, cp) = (add(&stock, "Part", Some(sr)), add(&custom, "Part", Some(cr)));
        let widget = add(&custom, "CustomWidget", Some(cr));
        let child = add(&custom, "CustomChild", Some(widget));

        let lua = Lua::new();
        let find = |q: &Query, e: &Rc<Engine>, r: InstanceId| q.descendants(&lua, e, r).unwrap();
        let (widget_q, base_q) = (Query::parse("CustomWidget").unwrap(), Query::parse("BasePart").unwrap());
        take_lookups();
        assert!(find(&widget_q, &stock, sr).is_empty() && find(&base_q, &stock, sr) == [sp]);
        assert_eq!(take_lookups(), 2);
        // Second reflection misses the pinned first-reflection OnceLock and falls back cleanly.
        assert_eq!(find(&widget_q, &custom, cr), [widget, child]);
        assert!(widget_q.matches(&lua, &custom, cr, child).unwrap());
        assert_eq!(take_lookups(), 4);
        assert_eq!(find(&base_q, &custom, cr), [cp]);
        assert_eq!(take_lookups(), 3);
        // Returning to the first reflection still hits the pinned OnceLock with zero lookups.
        assert!(find(&widget_q, &stock, sr).is_empty() && find(&base_q, &stock, sr) == [sp]);
        assert_eq!(take_lookups(), 0);
    }
}
