//! Instance query selectors (port of `runtime/engine/query.luau`): Instance:QueryDescendants (Studio has
//! no QueryFirstDescendant: it is not a member) with class (IsA), #Name, .Tag, [Prop = v], [$Attribute = v], the
//! combinators " ", ">>", ">", selector lists and :not(...) / :has(...).
//!
//! A Rust host runs the same selectors through [`Query`], without Luau: [`Query::parse`] reads one as QueryDescendants
//! does (its error is the text QueryDescendants raises), [`Query::descendants`] answers what `root:QueryDescendants(text)`
//! answers (the same instances in the same order, duplicates of a selector list kept), and [`Query::matches`] says
//! whether one instance is among them.
//!
//! A selector may nest at most 64 :not() and :has() lists and have at most 256 steps, those of its nested lists counted where a
//! match goes on into them; more is an error as a malformed one is.
//!
#![cfg_attr(not(doctest), doc = include_str!("../../docs/examples/query.md"))]

use std::{cell::{Cell, RefCell}, rc::Rc, sync::OnceLock};

use mlua::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{Behaviors, method, values};
use crate::{Engine, InstanceId, lua::{Flow, instance::get, instance_value, raise, typeof_value}, project};

#[doc(hidden)]
pub use r_engine_kinds::services::query::in_kinds;
#[doc(hidden)]
pub use r_engine_world::services::query::in_world;
#[doc(hidden)]
pub use r_engine_gui::services::query::in_gui;
use in_kinds::ClassFilter;
#[doc(hidden)]
pub use in_kinds::{Compound, Selector, Step};
#[doc(hidden)]
pub use in_world::{CLASS_LOOKUPS, ClassFilterInWorld, may_match};
#[doc(hidden)]
pub use in_gui::MAX_STEPS;

/// The most :not() and :has() lists a selector may nest (r-engine's own limit)
#[doc(hidden)]
pub const MAX_NESTED: usize = 64;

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
    /// How many :not() and :has() lists hold the position
    nested: usize,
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
        let mut reach = 0;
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
                return Ok(Selector { steps, reach });
            }
            if pending.is_some() || steps.is_empty() {
                steps.push(Step { child_only: pending.take().unwrap_or(false), compound: Compound::default() });
                // (a match is in this step on its way to each before it)
                reach += 1;
            }
            let compound = &mut steps.last_mut().expect("a step").compound;
            reach = reach.max(1 + self.filter(compound)?);
            if reach > MAX_STEPS {
                return Err(format!("A selector may have at most {MAX_STEPS} steps"));
            }
        }
    }

    /// One filter, added to `compound`: the [`Selector::reach`] of the list it nests, 0 for none
    fn filter(&mut self, compound: &mut Compound) -> Result<usize, String> {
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
                    let missing = if attribute { "Expected an attribute value" } else { "Expected a property value" };
                    value = Some(if self.peek() == Some(b'"') {
                        self.position += 1;
                        let quoted = string(self.run(|byte| byte != b'"'));
                        if self.peek() != Some(b'"') {
                            return Err(missing.into());
                        }
                        self.position += 1;
                        quoted
                    } else {
                        let bare = string(self.run(|byte| is_name(byte) || byte == b'.'));
                        if bare.is_empty() {
                            return Err(missing.into());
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
                if self.nested == MAX_NESTED {
                    return Err(format!("A selector may nest at most {MAX_NESTED} :not() and :has() lists"));
                }
                self.nested += 1;
                let list = self.list()?;
                self.nested -= 1;
                if self.peek() != Some(b')') {
                    return Err("Expected ')' to complete a pseudo-class filter".into());
                }
                self.position += 1;
                let reach = list.iter().map(|selector| selector.reach).max().unwrap_or(0);
                if pseudo == "not" { compound.not.push(list) } else { compound.has.push(list) }
                return Ok(reach);
            }
            _ => {
                let class = self.run(is_word);
                compound.classes.push(ClassFilter { name: string(class), resolved: OnceLock::new() });
            }
        }
        Ok(0)
    }
}

/// The selectors of a query; an empty (or blank) query has none.
#[doc(hidden)]
pub fn parse_list(text: &[u8]) -> Result<Vec<Selector>, String> {
    if text.iter().all(|byte| byte.is_ascii_whitespace()) {
        return Ok(Vec::new());
    }
    let mut parser = Parser { text, position: 0, nested: 0 };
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
    #[doc(hidden)]
    pub has_properties: bool,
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
        let has_properties = has_property_filter(&selectors);
        Ok(Query { selectors, has, has_properties })
    }

    /// What `root:QueryDescendants(text)` answers: each selector of the list in turn, its matches in tree order, an instance
    /// two selectors match listed twice. `lua` is the engine's Luau VM (`Emulator::lua`): property filters read through the
    /// same getters scripts do. Unlike the Luau call, this charges nothing to the work clock.
    pub fn descendants(&self, lua: &Lua, engine: &Rc<Engine>, root: InstanceId) -> Result<Vec<InstanceId>, QueryError> {
        project::materialize_deep(engine, root);
        Ok(query_descendants(lua, engine, root, &self.selectors)?.0)
    }

    /// Whether `id` is one of the instances [`Query::descendants`] of `root` answers (a descendant of `root` that a
    /// selector matches, its combinators counted within `root`). Pass the DataModel (`engine.world().game`) as `root` to
    /// test an instance against the whole place.
    pub fn matches(&self, lua: &Lua, engine: &Rc<Engine>, root: InstanceId, id: InstanceId) -> Result<bool, QueryError> {
        if self.has {
            project::materialize_deep(engine, id);
        }
        Ok(Matcher { lua, engine, marks: None }.matches_list(id, &self.selectors, Some(root))?)
    }
}

/// Whether a selector of `list`, or one in its :not() lists, has a :has() filter.
fn has_filter(list: &[Selector]) -> bool {
    list.iter().any(|selector| {
        selector.steps.iter().any(|step| !step.compound.has.is_empty() || step.compound.not.iter().any(|inner| has_filter(inner)))
    })
}

/// Whether a selector of `list` compares a property or an attribute, in a :not() or :has() list too: a getter may run a script,
/// so the first walk's count no longer holds.
fn has_property_filter(list: &[Selector]) -> bool {
    list.iter().any(|selector| {
        selector.steps.iter().any(|step| {
            let compound = &step.compound;
            !compound.properties.is_empty() || compound.not.iter().chain(&compound.has).any(|inner| has_property_filter(inner))
        })
    })
}

/// Maximum `:has()` lists and total steps inside them eligible for sparse host marks per outer selector.
const HAS_MARK_MAX_LISTS: usize = 32;
const HAS_MARK_MAX_STEPS: usize = 32;

/// Whether `selector` has at least one `:has()`, no property/attribute filters, and stays within the sparse-mark
/// list and step bounds (including `:has()` inside `:not()`, nested `:has()`, multiple arms, and `:not()` steps
/// within `:has()`, counting each nested step once).
fn allows_has_marks(selector: &Selector) -> bool {
    fn walk(list: &[Selector], in_has: bool, lists: &mut usize, steps: &mut usize) -> bool {
        for selector in list {
            if in_has {
                *steps += selector.steps.len();
                if *steps > HAS_MARK_MAX_STEPS {
                    return false;
                }
            }
            for step in &selector.steps {
                if !step.compound.properties.is_empty() {
                    return false;
                }
                for inner in &step.compound.not {
                    if !walk(inner, in_has, lists, steps) {
                        return false;
                    }
                }
                for inner in &step.compound.has {
                    *lists += 1;
                    if *lists > HAS_MARK_MAX_LISTS || !walk(inner, true, lists, steps) {
                        return false;
                    }
                }
            }
        }
        true
    }
    let (mut lists, mut steps) = (0, 0);
    walk(std::slice::from_ref(selector), false, &mut lists, &mut steps) && lists > 0
}

/// Initial direct `:has()` walk credit per outer selector (+3 per outer node while active; 0 = promoted).
const HAS_WALK_CREDIT: usize = 128;
/// Bounded cold BFS probe on first credit exhaustion to estimate a lower bound on `root`'s descendant count.
const HAS_PROBE_NODES: usize = 512;
const HAS_PROBE_FANOUT: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Match { Yes, No, Dead }

/// What r-engine's own tests count and set in the walks (nothing, and nothing looks here, unless `testing::on()`).
#[doc(hidden)]
pub mod watched {
    use super::{Cell, FxHashMap, FxHashSet, HasMarks, InstanceId};

    // (visits, marks, lists, mode). Mode: 0 = adaptive credit, 1 = stock reference walk, 2 = forced sparse marks (credit = 0).
    thread_local! { pub static TEST_COUNTS: Cell<(u64, usize, usize, u8)> = const { Cell::new((0, 0, 0, 0)) }; }
    #[cold]
    pub(super) fn count_visit() { TEST_COUNTS.with(|c| { let (v, m, l, k) = c.get(); c.set((v + 1, m, l, k)); }); }
    #[cold]
    pub(super) fn configure_marks(marks: HasMarks) -> Option<HasMarks> {
        match TEST_COUNTS.with(|c| c.get().3) { 1 => None, 2 => { marks.credit.set(0); Some(marks) } _ => Some(marks) }
    }
    #[cold]
    pub(super) fn record_marks(ls: &FxHashMap<usize, FxHashSet<InstanceId>>) {
        TEST_COUNTS.with(|c| { let (v, m, l, k) = c.get(); c.set((v, m + ls.values().map(FxHashSet::len).sum::<usize>(), l + ls.len(), k)); });
    }
}

/// Accumulator for sparse `:has(list)` host marks (`direct` isolates `>` marks from `>>` climbs on mixed arms;
/// `watermarks[..slots]` tracks the highest DFS-prefix depth already exhausted per `>>` step across `list`).
struct MarkSink {
    marks: FxHashSet<InstanceId>,
    direct: Option<FxHashSet<InstanceId>>,
    watermarks: [u32; HAS_MARK_MAX_STEPS],
    base: usize,
}

/// Sparse per-query `:has(list)` host marks within `root` (including `root`; ancestors above it fall back to walking).
/// `credit` stores `remaining + 1` while direct walking (`1` = exhausted, `0` = promoted) so the hot path checks one cell.
struct HasMarks {
    root: InstanceId,
    credit: Cell<usize>,
    extended: Cell<bool>,
    lists: RefCell<FxHashMap<usize, FxHashSet<InstanceId>>>,
}

impl HasMarks {
    #[inline]
    fn spend(&self, engine: &Engine) -> bool {
        let left = self.credit.get();
        if left > 1 { self.credit.set(left - 1); return true; }
        self.extend(engine, left)
    }

    /// Cold one-time budget extension using a bounded BFS lower bound on `self.root`'s descendants (DOM child counts only).
    #[cold]
    fn extend(&self, engine: &Engine, left: usize) -> bool {
        if left == 0 || self.extended.replace(true) { self.credit.set(0); return false; }
        let state = engine.state.borrow();
        let dom = &state.dom;
        let (mut queue, mut head, mut count) = (Vec::with_capacity(HAS_PROBE_FANOUT), 0, 0usize);
        queue.push(self.root);
        while head < queue.len() {
            let children = dom.at(queue[head]).children.slice();
            head += 1;
            let len = children.len();
            count = count.saturating_add(len);
            let take = len.min(HAS_PROBE_FANOUT).min(HAS_PROBE_NODES.saturating_sub(queue.len()));
            match take {
                0 => {}
                t if t == len => queue.extend_from_slice(children),
                1 => queue.push(children[len - 1]),
                t => {
                    for i in 0..t { queue.push(children[(i as u64 * (len - 1) as u64 / (t - 1) as u64) as usize]); }
                }
            }
        }
        // Consume 1 for this step while keeping the +1 sentinel above 0 (promoted).
        self.credit.set(count);
        count > 0
    }
}

/// What `root:QueryDescendants` of `list` answers, `root`'s subtree made already: each selector of a list in turn, in tree
/// order, an instance two of them match listed twice, with the first selector's walk count (`None` when `list` is empty).
fn query_descendants(lua: &Lua, engine: &Rc<Engine>, root: InstanceId, list: &[Selector]) -> LuaResult<(Vec<InstanceId>, Option<usize>)> {
    let mut result = Vec::new();
    let mut visited = None;
    for selector in list {
        let slice = std::slice::from_ref(selector);
        let marks = allows_has_marks(selector)
            .then(|| HasMarks { root, credit: Cell::new(HAS_WALK_CREDIT + 1), extended: Cell::new(false), lists: RefCell::default() });
        let marks = if crate::testing::on() { marks.and_then(watched::configure_marks) } else { marks };
        let count = Matcher { lua, engine, marks: marks.as_ref() }.collect(root, slice, root, &mut result)?;
        visited.get_or_insert(count);
        if crate::testing::on() && let Some(marks) = &marks { watched::record_marks(&marks.lists.borrow()); }
    }
    Ok((result, visited))
}

#[derive(Clone, Copy)]
struct Matcher<'a> {
    lua: &'a Lua,
    engine: &'a Rc<Engine>,
    marks: Option<&'a HasMarks>,
}

/// Attribute and property comparisons for the engine and the Lune runner. Resolve userdata types
/// only when a value needs them. Each runtime has its own userdata.
#[doc(hidden)]
pub fn value_matches(actual: &LuaValue, name: &str, attribute: bool, expected: Option<&str>, kind: impl FnOnce() -> LuaResult<String>) -> LuaResult<bool> {
    let Some(expected) = expected else {
        // [$Attribute] tests presence, including a stored false.
        return Ok(!matches!(actual, LuaValue::Nil));
    };
    let number = || {
        // A numeric selector reads the whole value. Empty compares as zero, trailing space is an error.
        if expected.is_empty() {
            return Ok(0.0);
        }
        let source = if attribute { "attribute" } else { "property" };
        match crate::lua::convert::in_luacore::strtod(expected.as_bytes()) {
            Some((value, used)) if used == expected.len() => Ok(value),
            _ => Err(LuaError::runtime(format!("Cannot compare numerical {source} {name} to a value '{expected}'"))),
        }
    };
    match actual {
        LuaValue::Number(n) => Ok(*n == number()?),
        LuaValue::Integer(n) => Ok(*n as f64 == number()?),
        LuaValue::Boolean(b) => Ok(expected == if *b { "true" } else { "false" }),
        LuaValue::String(s) => Ok(s.as_bytes() == expected.as_bytes()),
        LuaValue::Nil if attribute => Ok(false),
        _ => {
            let kind = kind()?;
            let ty = match (kind.as_str(), attribute) {
                ("EnumItem", false) => {
                    let LuaValue::UserData(item) = actual else { return Ok(false) };
                    return Ok(item.get::<String>("Name")? == expected);
                }
                ("EnumItem", true) => "Enum",
                ("Instance", true) => "InstanceRef",
                ("Instance" | "nil", false) => "RefType",
                ("CFrame", _) => "CoordinateFrame",
                (other, _) => other,
            };
            let source = if attribute { "Attribute" } else { "Property" };
            Err(LuaError::runtime(format!("{source} {name} of type {ty} is not supported for comparison")))
        }
    }
}

impl Matcher<'_> {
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
            if !value_matches(&actual, name, *attribute, value.as_deref(), || Ok(typeof_value(self.engine, &actual)))? {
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

    #[cold]
    fn record_mark(&self, sink: &mut MarkSink, parent: Option<InstanceId>, child_only: bool, scope: Option<InstanceId>) -> Match {
        let Some(mut p) = parent else { return Match::No };
        if child_only {
            sink.direct.as_mut().unwrap_or(&mut sink.marks).insert(p);
            return Match::No;
        }
        while sink.marks.insert(p) && Some(p) != scope {
            if crate::testing::on() { watched::count_visit(); }
            let Some(next) = self.parent(p) else { break };
            p = next;
        }
        Match::Dead
    }

    /// Climbs `steps[..=index]` from `node` within `scope`. With `sink: Some`, records `:has()` hosts instead of
    /// matching. Returns `Match::Dead` once no higher ancestor of `node` can add a new match or mark.
    /// Only mark builds with ancestor combinators track depth. Other walks pass zero.
    fn match_from(&self, node: InstanceId, steps: &[Step], index: usize, scope: Option<InstanceId>, mut sink: Option<&mut MarkSink>, depth: u32) -> LuaResult<Match> {
        let step = &steps[index];
        if !self.compound_matches(node, &step.compound)? {
            return Ok(Match::No);
        }
        if index == 0 {
            if let Some(sink) = sink { return Ok(self.record_mark(sink, self.parent(node), step.child_only, scope)); }
            let Some(scope) = scope else { return Ok(Match::Yes) };
            if step.child_only {
                return Ok(if self.parent(node) == Some(scope) { Match::Yes } else { Match::No });
            }
            // With marks, every `Some(scope)` call comes from `walk(scope)`, so `node` is already a strict descendant of `scope`.
            if self.marks.is_some() {
                return Ok(Match::Yes);
            }
            let mut current = self.parent(node);
            while let Some(c) = current {
                if c == scope {
                    return Ok(Match::Yes);
                }
                current = self.parent(c);
            }
            return Ok(Match::No);
        }
        // Marks cover `root` and its descendants; drop them before climbing above `root` (e.g. `:not(A >> B)`).
        let mut next = if self.marks.is_some_and(|m| node == m.root) { Self { marks: None, ..*self } } else { *self };
        let mut parent_depth = depth.saturating_sub(1);
        if step.child_only {
            return match self.parent(node) {
                Some(p) if Some(p) != scope => next.match_from(p, steps, index - 1, scope, sink, parent_depth),
                _ => Ok(Match::No),
            };
        }
        // A climb exhausts the path up to the root, even when a recursive call finishes it early.
        // Recursive calls use lower step indices, so none can read this slot before we return.
        let mut covered = 0;
        if let Some(s) = sink.as_deref_mut() {
            let slot = &mut s.watermarks[s.base + index];
            if parent_depth <= *slot { return Ok(Match::Dead); }
            covered = *slot;
            *slot = parent_depth;
        }
        let mut current = self.parent(node);
        while let Some(c) = current {
            if crate::testing::on() { watched::count_visit(); }
            if Some(c) == scope {
                break;
            }
            if sink.is_none() && let Some(marks) = self.marks && scope.is_some_and(|s| s != marks.root) && marks.credit.get() > 1 {
                marks.credit.set(marks.credit.get() - 1);
            }
            match next.match_from(c, steps, index - 1, scope, sink.as_deref_mut(), parent_depth)? {
                Match::Yes => return Ok(Match::Yes),
                Match::Dead => break,
                Match::No => {}
            }
            if sink.is_some() {
                parent_depth -= 1;
                if parent_depth <= covered { break; }
            }
            if next.marks.is_some_and(|m| c == m.root) { next = Self { marks: None, ..next }; }
            current = self.parent(c);
        }
        // Without property filters (`marks.is_some()`), exhausting all ancestors of `node` exhausts every higher ancestor's too.
        Ok(if self.marks.is_some() { Match::Dead } else { Match::No })
    }

    fn matches_list(&self, id: InstanceId, list: &[Selector], scope: Option<InstanceId>) -> LuaResult<bool> {
        for selector in list {
            if !selector.steps.is_empty() && self.match_from(id, &selector.steps, selector.steps.len() - 1, scope, None, 0)? == Match::Yes {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether a descendant of `id` matches `list` within it (in tree order, the first match ending the walk)
    fn has_match(&self, id: InstanceId, list: &[Selector]) -> LuaResult<bool> {
        if let Some(marks) = self.marks && marks.credit.get() == 0 { return self.has_marked(marks, id, list); }
        let (mut found, mut aborted) = (false, false);
        self.walk(id, |child| {
            if let Some(marks) = self.marks && !marks.spend(self.engine) { aborted = true; return Ok(false); }
            found = self.matches_list(child, list, Some(id))?;
            Ok(!found)
        })?;
        if aborted && let Some(marks) = self.marks { return self.has_marked(marks, id, list); }
        Ok(found)
    }

    /// Looks up or builds sparse host marks for `:has(list)` across `marks.root` in one pass.
    #[cold]
    fn has_marked(&self, marks: &HasMarks, id: InstanceId, list: &[Selector]) -> LuaResult<bool> {
        if self.engine.state.borrow().dom.at(id).children.is_empty() { return Ok(false); }
        let key = list.as_ptr() as usize;
        if let Some(marked) = marks.lists.borrow().get(&key) { return Ok(marked.contains(&id)); }
        let mixed = list.iter().any(|s| s.steps.first().is_some_and(|st| st.child_only))
            && list.iter().any(|s| s.steps.first().is_some_and(|st| !st.child_only));
        let has_climb = list.iter().any(|s| s.steps.iter().skip(1).any(|st| !st.child_only));
        let slots = if has_climb { list.iter().map(|s| s.steps.len()).sum() } else { 0 };
        debug_assert!(slots <= HAS_MARK_MAX_STEPS);
        let mut sink = MarkSink {
            marks: FxHashSet::default(),
            direct: mixed.then(FxHashSet::default),
            watermarks: [0; HAS_MARK_MAX_STEPS],
            base: 0,
        };
        let (mut cursor, mut depth) = (marks.root, 0u32);
        self.walk(marks.root, |node| {
            if slots > 0 {
                // In preorder the next node's parent is the last common ancestor with the previous
                // node. Keep only the exhausted prefix they share. Each edge is climbed at most once.
                let state = self.engine.state.borrow();
                let dom = &state.dom;
                let p = dom.at(node).parent.expect("walk visits descendants");
                if cursor != p {
                    while cursor != p {
                        if crate::testing::on() { watched::count_visit(); }
                        cursor = dom.at(cursor).parent.expect("previous path contains parent");
                        depth -= 1;
                    }
                    for w in &mut sink.watermarks[..slots] {
                        *w = (*w).min(depth);
                    }
                }
                cursor = node;
                depth += 1;
            }
            let mut base = 0;
            for selector in list {
                if let Some(last) = selector.steps.len().checked_sub(1) {
                    sink.base = base;
                    self.match_from(node, &selector.steps, last, Some(marks.root), Some(&mut sink), depth)?;
                    base += selector.steps.len();
                }
            }
            Ok(true)
        })?;
        if let Some(direct) = sink.direct { sink.marks.extend(direct); }
        let matched = sink.marks.contains(&id);
        marks.lists.borrow_mut().insert(key, sink.marks);
        Ok(matched)
    }

    /// The descendants of `node` that match `list` within `scope`, in tree order, added to `result`, returning how many were visited.
    #[doc(hidden)]
    pub fn collect(&self, node: InstanceId, list: &[Selector], scope: InstanceId, result: &mut Vec<InstanceId>) -> LuaResult<usize> {
        let mut visited = 0;
        self.walk(node, |child| {
            visited += 1;
            if let Some(marks) = self.marks && marks.credit.get() > 0 {
                marks.credit.set(marks.credit.get().saturating_add(3));
            }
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
            if crate::testing::on() { watched::count_visit(); }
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
#[doc(hidden)]
pub fn parse_collection(text: &[u8]) -> Result<Vec<Selector>, String> {
    let mut parser = Parser { text, position: 0, nested: 0 };
    let list = parser.list()?;
    parser.skip_space();
    match parser.peek() {
        None => Ok(list),
        Some(byte) => Err(format!("Unexpected trailing character: '{}'", byte as char)),
    }
}

fn comparison_error(message: &str) -> bool {
    message.starts_with("Property ") || message.starts_with("Attribute ") || message.starts_with("Cannot compare numerical ")
}

/// Whether `id` has every tag the last step of one of `list`'s selectors asks for
pub(super) fn tags_match(state: &crate::State, id: InstanceId, list: &[Selector]) -> bool {
    let tags = &state.dom.at(id).cold().tags;
    list.iter().any(|selector| selector.steps.last().is_some_and(|step| step.compound.tags.iter().all(|tag| tags.iter().any(|held| held.as_bytes() == tag.as_bytes()))))
}

/// Whether `id` is one of the instances `scope:QueryDescendants` of `list` answers.
#[doc(hidden)]
pub fn matches(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, list: &[Selector], scope: InstanceId) -> LuaResult<bool> {
    Matcher { lua, engine, marks: None }.matches_list(id, list, Some(scope))
}

/// What `scope:QueryDescendants` of `list` answers, each instance once (in the order it first comes), raising as it raises.
pub(super) fn collect_once(lua: &Lua, engine: &Rc<Engine>, scope: InstanceId, list: &[Selector]) -> Result<Vec<InstanceId>, Flow> {
    project::materialize_deep(engine, scope);
    let mut result = match query_descendants(lua, engine, scope, list) {
        Ok((result, _)) => result,
        Err(LuaError::RuntimeError(message)) if comparison_error(&message) => return raise(message),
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
    let cache: RefCell<crate::value::TextMap<Vec<u8>, Rc<Query>>> = RefCell::default();
    let query = move |lua: &Lua, engine: &Rc<Engine>, id: InstanceId, text: &[u8]| -> Result<(Vec<InstanceId>, Option<usize>), Flow> {
        project::materialize_deep(engine, id);
        let cached = cache.borrow().get(text).cloned();
        let query = match cached {
            Some(query) => query,
            None => {
                let query = match Query::parse_bytes(text) {
                    Ok(query) => Rc::new(query),
                    Err(error) => return raise(error.message),
                };
                cache.borrow_mut().insert(text.to_vec(), query.clone());
                query
            }
        };
        match query_descendants(lua, engine, id, &query.selectors) {
            Ok((result, visited)) => Ok((result, visited.filter(|_| !query.has_properties))),
            // (a comparison Studio does not support raises its own text, with no position)
            Err(LuaError::RuntimeError(message)) if comparison_error(&message) => raise(message),
            Err(error) => Err(error.into()),
        }
    };
    if let Some(name) = reflection.name_id("QueryDescendants") {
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
