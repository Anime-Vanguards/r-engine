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

use std::rc::Rc;

use mlua::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::{Cell, RefCell};

use super::{Behaviors, method, values};
use crate::{
    Engine, InstanceId,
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
        Ok(Query { selectors, has })
    }

    /// What `root:QueryDescendants(text)` answers: each selector of the list in turn, its matches in tree order, an instance
    /// two selectors match listed twice. `lua` is the engine's Luau VM (`Emulator::lua`): property filters read through the
    /// same getters scripts do. Unlike the Luau call, this charges nothing to the work clock.
    pub fn descendants(&self, lua: &Lua, engine: &Rc<Engine>, root: InstanceId) -> Result<Vec<InstanceId>, QueryError> {
        project::materialize_deep(engine, root);
        Ok(query_descendants(lua, engine, root, &self.selectors)?)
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
/// order, an instance two of them match listed twice.
fn query_descendants(lua: &Lua, engine: &Rc<Engine>, root: InstanceId, list: &[Selector]) -> LuaResult<Vec<InstanceId>> {
    let mut result = Vec::new();
    for selector in list {
        let slice = std::slice::from_ref(selector);
        let marks = allows_has_marks(selector)
            .then(|| HasMarks { root, credit: Cell::new(HAS_WALK_CREDIT + 1), extended: Cell::new(false), lists: RefCell::default() });
        #[cfg(test)]
        let marks = marks.and_then(tests::configure_marks);
        Matcher { lua, engine, marks: marks.as_ref() }.collect(root, slice, root, &mut result)?;
        #[cfg(test)]
        if let Some(marks) = &marks { tests::record_marks(&marks.lists.borrow()); }
    }
    Ok(result)
}

#[derive(Clone, Copy)]
struct Matcher<'a> {
    lua: &'a Lua,
    engine: &'a Rc<Engine>,
    marks: Option<&'a HasMarks>,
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
            let class_ok = compound.classes.iter().all(|c| self.engine.reflection.is_a(instance.class, c));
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

    #[cold]
    fn record_mark(&self, sink: &mut MarkSink, parent: Option<InstanceId>, child_only: bool, scope: Option<InstanceId>) -> Match {
        let Some(mut p) = parent else { return Match::No };
        if child_only {
            sink.direct.as_mut().unwrap_or(&mut sink.marks).insert(p);
            return Match::No;
        }
        while sink.marks.insert(p) && Some(p) != scope {
            #[cfg(test)]
            tests::count_visit();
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
            #[cfg(test)]
            tests::count_visit();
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
                        #[cfg(test)]
                        tests::count_visit();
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

    /// The descendants of `node` that match `list` within `scope`, in tree order, added to `result`
    fn collect(&self, node: InstanceId, list: &[Selector], scope: InstanceId, result: &mut Vec<InstanceId>) -> LuaResult<()> {
        self.walk(node, |child| {
            if let Some(marks) = self.marks && marks.credit.get() > 0 {
                marks.credit.set(marks.credit.get().saturating_add(3));
            }
            if self.matches_list(child, list, Some(scope))? {
                result.push(child);
            }
            Ok(true)
        })
    }

    /// Calls `visit` on each descendant of `node` in tree order (GetDescendants'), until it returns false or fails. A stack in
    /// place of recursion: a script can build a chain deeper than any thread's stack holds frames for.
    fn walk(&self, node: InstanceId, mut visit: impl FnMut(InstanceId) -> LuaResult<bool>) -> LuaResult<()> {
        let mut stack: Vec<InstanceId> = self.engine.state.borrow().dom.at(node).children.iter().rev().copied().collect();
        while let Some(child) = stack.pop() {
            #[cfg(test)]
            tests::count_visit();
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
    Matcher { lua, engine, marks: None }.matches_list(id, list, Some(scope))
}

/// What `scope:QueryDescendants` of `list` answers, each instance once (in the order it first comes), raising as it raises.
pub(super) fn collect_once(lua: &Lua, engine: &Rc<Engine>, scope: InstanceId, list: &[Selector]) -> Result<Vec<InstanceId>, Flow> {
    project::materialize_deep(engine, scope);
    let mut result = match query_descendants(lua, engine, scope, list) {
        Ok(result) => result,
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
        move |lua: &Lua, engine: &Rc<Engine>, id: InstanceId, text: &[u8]| -> Result<Vec<InstanceId>, Flow> {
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
            match query_descendants(lua, engine, id, &query.selectors) {
                Ok(result) => Ok(result),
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
            let found = query(lua, engine, id, &text)?;
            // (Studio: about 10 ns a descendant looked at and 15 a match, cost.rs; the frame's first query runs its code cold, and a
            // node the frame had not touched is read cold: Path::Query, QUERY_COLD_NODE)
            {
                let state = engine.state.borrow();
                let mut seconds = state.dom.descendants(id).len() as f64 * crate::cost::QUERIED + found.len() as f64 * crate::cost::QUERY_FOUND;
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

    // Mode: 0 = adaptive credit, 1 = stock reference walk, 2 = forced sparse marks (credit = 0).
    thread_local! { static TEST_COUNTS: Cell<(u64, usize, usize, u8)> = const { Cell::new((0, 0, 0, 0)) }; }
    pub(super) fn count_visit() { TEST_COUNTS.with(|c| { let (v, m, l, k) = c.get(); c.set((v + 1, m, l, k)); }); }
    pub(super) fn configure_marks(marks: HasMarks) -> Option<HasMarks> {
        match TEST_COUNTS.with(|c| c.get().3) { 1 => None, 2 => { marks.credit.set(0); Some(marks) } _ => Some(marks) }
    }
    pub(super) fn record_marks(ls: &FxHashMap<usize, FxHashSet<InstanceId>>) {
        TEST_COUNTS.with(|c| { let (v, m, l, k) = c.get(); c.set((v, m + ls.values().map(FxHashSet::len).sum::<usize>(), l + ls.len(), k)); });
    }
    fn emulator() -> crate::Emulator { crate::Emulator::start(Engine::new(crate::Options { mode: "play".into(), ..Default::default() }).unwrap(), &crate::mount::ProjectSpec::default()).unwrap() }
    fn counts<T>(mode: u8, f: impl FnOnce() -> T) -> (T, u64, usize, usize) {
        let prev = TEST_COUNTS.with(|c| c.replace((0, 0, 0, mode)));
        let (out, (v, m, l, _)) = (f(), TEST_COUNTS.with(|c| c.replace(prev)));
        (out, v, m, l)
    }
    fn child(e: &Engine, class: &str, name: &str, parent: InstanceId) -> InstanceId {
        let mut s = e.state.borrow_mut();
        let id = crate::instance::create_named(&mut s, &e.reflection, e.reflection.class_id(class).unwrap(), name);
        s.dom.attach(id, parent);
        id
    }
    fn chain(e: &Engine, parent: InstanceId, depth: usize) -> InstanceId { (0..depth).fold(parent, |p, i| child(e, "Folder", &format!("F{i}"), p)) }
    fn check_diff(emu: &crate::Emulator, root: InstanceId, nodes: &[InstanceId], text: &str, label: &str) {
        let q = Query::parse(text).unwrap_or_else(|e| panic!("bad {text:?}: {e}"));
        let run = |mode| counts(mode, || q.descendants(&emu.lua, &emu.engine, root)).0;
        let (adaptive, reference) = (run(0), run(1));
        assert!(adaptive == reference && run(2) == reference, "{label}: adaptive/forced mismatch");
        if let Ok(found) = &adaptive {
            assert!(!found.contains(&root) && !q.matches(&emu.lua, &emu.engine, root, root).unwrap(), "{label}: root");
            for &id in nodes { assert_eq!(q.matches(&emu.lua, &emu.engine, root, id).unwrap(), found.contains(&id), "{label}: matches"); }
        }
    }

    /// Deep/nested `:has()` promotes organically to O(N) sparse marks; ordinary wide, mixed, and early-exit walks stay direct.
    #[test]
    fn has_credit_promotes_deep_nested_and_keeps_ordinary_direct() {
        let emu = emulator();
        let (lua, eng, ws) = (&*emu.lua, &emu.engine, emu.engine.world().workspace);
        let run = |s: &str, root, mode| counts(mode, || Query::parse(s).unwrap().descendants(lua, eng, root).unwrap());
        // Deep 2,000-node chain: organic promotion on miss/hit, direct-child climb, and 5-step `>>` backtrack.
        let deep = child(eng, "Folder", "Deep", ws);
        let tip = chain(eng, deep, 2000);
        let (miss, mv, mm, ml) = run("Folder:has(Part)", deep, 0);
        child(eng, "Part", "Bottom", tip);
        let (hit, hv, hm, hl) = run("Folder:has(Part)", deep, 0);
        let (dh, dv, _, dl) = run("Folder:has(> Folder >> Part)", deep, 0);
        let (bt, bt_v, bt_m, bt_l) = run("Folder:has(TextLabel >> Folder >> Folder >> Folder >> Folder >> Part)", deep, 0);
        assert!(miss.is_empty() && ml == 1 && mm == 0 && mv <= 6_000 && hit.len() == 2000 && hl == 1 && hm == 2001 && hv <= 10_000);
        assert!(dh.len() == 1999 && dl == 1 && dv <= 10_000 && bt.is_empty() && bt_m == 0 && bt_l == 1 && bt_v <= 8_000);
        // Nested-3 organic promotion + sparse mark count (40x25 Folders + 5-deep branch + 1 Part -> 6 + 5 + 4 = 15 marks).
        let sparse = child(eng, "Folder", "Sparse", ws);
        for _ in 0..40 { chain(eng, sparse, 25); }
        let b1 = child(eng, "Folder", "B1", sparse);
        let b2 = child(eng, "Folder", "B2", b1);
        let b3 = child(eng, "Folder", "B3", b2);
        let q3 = "Folder:has(Folder:has(Folder:has(Part)))";
        let (em, ev, em_m, em_l) = run(q3, sparse, 0);
        child(eng, "Part", "Leaf", chain(eng, b3, 2));
        let ((sp, sp_v, sp_m, sp_l), (sp_r, sp_rv, _, _)) = (run(q3, sparse, 0), run(q3, sparse, 1));
        assert!(em.is_empty() && em_l == 3 && em_m == 0 && ev <= 6_000 && sp == [b1, b2, b3] && sp == sp_r && sp_l == 3 && sp_m == 15 && sp_v <= 6_000 && sp_rv > 100_000);
        // Ordinary wide early-hit stays direct with zero marks and exact stock visit count.
        let wide = child(eng, "Folder", "Wide", ws);
        for i in 0..40 {
            let m = child(eng, "Model", &format!("M{i}"), wide);
            child(eng, "Part", "First", m);
            for j in 0..30 { child(eng, "Frame", &format!("F{j}"), m); }
        }
        let ((wf, wv, wm, wl), (wr, wrv, _, _)) = (run("Model:has(Part)", wide, 0), run("Model:has(Part)", wide, 1));
        assert!(wf.len() == 40 && wf == wr && wm == 0 && wl == 0 && wv == wrv);
        // Mixed `>`/`>>` arm isolation (direct walk + forced marks): `> Part` never cuts off `Folder > TextLabel`.
        let arm = child(eng, "Folder", "Arm", ws);
        let (g1, g2) = (child(eng, "Folder", "G1", arm), child(eng, "Folder", "G2", arm));
        let (m1, m2) = (child(eng, "Folder", "M1", g1), child(eng, "Folder", "M2", g2));
        for (p, n) in [(m1, "P1"), (m2, "P2")] { child(eng, "Part", n, p); }
        child(eng, "TextLabel", "L1", child(eng, "Folder", "Sub", m1));
        for text in ["Folder:has(> Part, Folder > TextLabel)", "Folder:has(Folder > TextLabel, > Part)"] {
            for mode in [0, 1, 2] { assert_eq!(run(text, arm, mode).0, [g1, m1, m2], "{text} mode={mode}"); }
        }
        // Pure and property early exits + single-node `Query::matches` keep the short-circuit walk.
        let prop = child(eng, "Folder", "PropEarly", ws);
        let first = child(eng, "Folder", "PF0", prop);
        child(eng, "Part", "PP0", first);
        (1..2500).fold(first, |p, i| { let f = child(eng, "Folder", &format!("PF{i}"), p); child(eng, "Part", &format!("PP{i}"), f); f });
        let ((pf, pv, pm, pl), (pr, prv, _, _)) = (run("Folder[Archivable = true]:has(Folder > Part)", prop, 0), run("Folder[Archivable = true]:has(Folder > Part)", prop, 1));
        let (pure, pure_v, pure_m, pure_l) = run("Folder:has(Folder > Part)", prop, 0);
        let m = |s| counts(0, || Query::parse(s).unwrap().matches(lua, eng, prop, first).unwrap());
        let ((m_ok, m_v, m_m, _), (d_ok, d_v, _, _)) = (m("Folder:has(Folder > Part)"), m("Folder:has(> Part)"));
        assert!(pf.len() == 2499 && pf == pr && pm == 0 && pl == 0 && pv == prv && pv <= 15_000 && pure == pr && pure_m == 0 && pure_l == 0 && pure_v == prv && m_ok && m_m == 0 && m_v <= 5 && d_ok && d_v <= 2);
    }

    /// Differential parity for above-root `:not` (including organic promotion), properties/errors, mutations, and collections.
    #[test]
    fn has_queries_match_reference_on_edge_cases_and_collections() {
        let emu = emulator();
        emu.run("Setup", r##"
            local CS = game:GetService("CollectionService")
            local function M(C, N, P, T) local I = Instance.new(C); I.Name, I.Parent = N, P; if T then for _, x in T do CS:AddTag(I, x) end end; return I end
            local Outer = M("Model", "Outer", workspace, { "Outer" }); local Root = M("Model", "Root", M("Folder", "Mid", Outer, { "Mid" }), { "T1" })
            M("Part", "OutsidePart", Outer); M("Attachment", "OutsideAtt", M("Folder", "OutsideFolder", Outer))
            local M1 = M("Model", "M1", M("Folder", "F1", Root, { "T1" }), { "T1", "T2" }); local F2 = M("Folder", "F2", M1)
            local P1 = M("Part", "Target", F2, { "T1" }); P1.Anchored = true; P1:SetAttribute("Flag", 2); M("Part", "Skip", M1, { "T2" }):SetAttribute("Flag", true); M("Frame", "Card", M1)
            local M2 = M("Model", "M2", Root); M("MeshPart", "Mesh", M2, { "T1" }); M("WedgePart", "Wedge", M("Folder", "F3", M2, { "T3" })); M("Part", "RootPart", Root)
            _G.Root, _G.M2, _G.F2, _G.P1, _G.Col = Root, M2, F2, P1, CS:CreateCollection("Model:has(> Part)", Root); assert(_G.Col:GetCount() == 1)
        "##).unwrap().finish(&emu.lua, &emu.engine).unwrap();
        let root = { let s = emu.engine.state.borrow(); let o = s.dom.find_child(emu.engine.world().workspace, b"Outer").unwrap(); s.dom.find_child(s.dom.find_child(o, b"Mid").unwrap(), b"Root").unwrap() };
        let queries = ["Model:has(> BasePart)", "Folder:has(Model:has(> Frame) > Folder > Part)", "Folder:has(Model:has(Part) >> Folder > Part)",
            "Model:not(:not(:has(Part)))", "Part:not(:not(Model:has(Frame) >> Part))", "Part:not(Model:has(Part) > Part)", "Part:not(Model:has(> Part) > Part)",
            "Part:not(Model:has(Folder:has(Attachment)) >> Part)", "Part:not(Model:not(#Outer:has(#OutsidePart) > #Mid > Model) >> Part)",
            "Part:not(Folder:not(Model > Folder) > Model > Part)", "Folder:not(Folder:not(Model >> Folder) >> Folder):has(Part)", "Folder:has(Folder:not(Folder:not(Model >> Folder) >> Folder))",
            "Model:has(> Part, Folder > WedgePart, .T2)", "Model:has(Part), Folder:has(Part), Model:has(Part)",
            "Model:has(Part[Anchored = true])", "Model:has(Part[$Flag = 2])", "Model:has(Part[Size = 1])", "Model:has(Part), Part[Size = 1]"];
        for (phase, script) in [("init", ""), ("mutate", r#"local M4 = Instance.new("Model"); M4.Name = "M4"; Instance.new("Part").Parent = M4; M4.Parent = _G.Root; _G.F2.Parent = _G.M2; _G.P1:Destroy()"#)] {
            if !script.is_empty() { emu.run(phase, script).unwrap().finish(&emu.lua, &emu.engine).unwrap(); emu.step(1.0 / 60.0).unwrap(); }
            let desc = emu.engine.state.borrow().dom.descendants(root);
            for text in queries { check_diff(&emu, root, &desc, text, &format!("{phase} {text:?}")); }
        }
        emu.run("ColCheck", r#"assert(_G.Col:GetCount() == 2 and #_G.Root:QueryDescendants("Model:has(> Part)") == 2)"#).unwrap().finish(&emu.lua, &emu.engine).unwrap();
        // Organic promotion inside `root` still falls back to walking ancestors above `root`.
        child(&emu.engine, "Part", "Leaf", chain(&emu.engine, root, 200));
        let (res, _, _, lists) = counts(0, || Query::parse("Folder:not(#Outer:has(#OutsidePart) >> Folder) >> Folder:has(Part)").unwrap().descendants(&emu.lua, &emu.engine, root).unwrap());
        assert!(res.is_empty() && lists == 1);
        let unp = child(&emu.engine, "Model", "Unp", emu.engine.world().workspace);
        emu.engine.state.borrow_mut().dom.detach(unp);
        check_diff(&emu, unp, &[child(&emu.engine, "Part", "Only", unp)], "Part:not(Model:has(Part) > Part)", "unparented");
    }

    /// Generated selectors and random trees using high LCG bits (`seed >> 33`) across adaptive and forced-mark modes.
    #[test]
    fn has_queries_match_reference_on_generated_selectors_and_trees() {
        const CLASSES: [&str; 7] = ["Folder", "Model", "Part", "MeshPart", "Frame", "TextLabel", "BasePart"];
        const NAMES: [&str; 5] = ["Alpha", "Beta", "Gamma", "Target", "Skip"];
        const TAGS: [&str; 3] = ["T1", "T2", "T3"];
        struct Gen { seed: u64, saw: [bool; 4] }
        impl Gen {
            fn next(&mut self) -> usize { self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.seed >> 33) as usize }
            fn compound(&mut self, d: usize, force_has: bool, has_earlier: bool, not_earlier: bool) -> String {
                let mut out = String::new();
                if !self.next().is_multiple_of(4) { out.push_str(CLASSES[self.next() % 7]); }
                if self.next().is_multiple_of(5) { out.push_str(&format!("#{}", NAMES[self.next() % 5])); }
                if self.next().is_multiple_of(4) { out.push_str(&format!(".{}", TAGS[self.next() % 3])); }
                if d > 0 && self.next().is_multiple_of(3) {
                    if d >= 2 && self.next().is_multiple_of(4) {
                        self.saw[0] = true;
                        out.push_str(&format!(":not(:not({}))", self.list(d - 2, false, false, true, false).0));
                    } else {
                        let fm = not_earlier && self.next().is_multiple_of(2);
                        let (s, multi) = self.list(d - 1, false, false, true, fm);
                        self.saw[2] |= not_earlier && multi;
                        out.push_str(&format!(":not({s})"));
                    }
                }
                if d > 0 && (force_has || self.next().is_multiple_of(3)) {
                    self.saw[1] |= has_earlier;
                    out.push_str(&format!(":has({})", self.list(d - 1, false, true, false, false).0));
                }
                if out.is_empty() { CLASSES[self.next() % 7].into() } else { out }
            }
            fn list(&mut self, d: usize, force_has: bool, in_has: bool, in_not: bool, force_multi: bool) -> (String, bool) {
                let arms = if self.next().is_multiple_of(3) { 2 } else { 1 };
                let (mut parts, mut child_arm, mut desc_arm, mut any_multi) = (Vec::with_capacity(arms), false, false, false);
                for arm in 0..arms {
                    let steps = if force_multi { 2 + (self.next() % 2) } else { 1 + (self.next() % 3) };
                    any_multi |= steps >= 2;
                    let mut s = match self.next() % 3 { 1 => { child_arm = true; "> " } 2 => { desc_arm = true; ">> " } _ => { desc_arm = true; "" } }.to_string();
                    for i in 0..steps {
                        if i > 0 { s.push_str(if self.next().is_multiple_of(2) { " > " } else { " >> " }); }
                        let earlier = i + 1 < steps;
                        s.push_str(&self.compound(d, force_has && arm == 0 && !earlier, in_has && earlier, in_not && earlier));
                    }
                    parts.push(s);
                }
                self.saw[3] |= in_has && child_arm && desc_arm;
                (parts.join(", "), any_multi)
            }
        }
        let emu = emulator();
        let mut rng = Gen { seed: 0x5EED_CAFE_1234_5678, saw: [false; 4] };
        let spawn = |g: &mut Gen, parent: InstanceId| {
            let id = child(&emu.engine, CLASSES[g.next() % 6], NAMES[g.next() % 5], parent);
            if g.next().is_multiple_of(3) { crate::instance::add_tag(&mut emu.engine.state.borrow_mut(), id, crate::value::Str::from(TAGS[g.next() % 3])); }
            id
        };
        for trial in 0usize..10 {
            let outer = spawn(&mut rng, emu.engine.world().workspace);
            let mid = spawn(&mut rng, outer);
            let mut sibs = vec![spawn(&mut rng, outer)];
            for _ in 0..6 { let p = sibs[rng.next() % sibs.len()]; sibs.push(spawn(&mut rng, p)); }
            let root = spawn(&mut rng, mid);
            let mut nodes = vec![root];
            for _ in 0..(16 + (rng.next() % 24)) {
                let p = if trial.is_multiple_of(3) && nodes.len() > 1 && !rng.next().is_multiple_of(4) { *nodes.last().unwrap() } else { nodes[rng.next() % nodes.len()] };
                nodes.push(spawn(&mut rng, p));
            }
            for _ in 0..25 { let text = rng.list(2, true, false, false, false).0; check_diff(&emu, root, &nodes[1..], &text, &format!("t{trial} {text:?}")); }
            emu.engine.state.borrow_mut().dom.detach(outer);
        }
        assert_eq!(rng.saw, [true; 4], "missing generated shapes");
    }

    /// Multi-tail `>>` climbs (including failing ancestors), isolated early hosts in an unrelated sea, and single-arm
    /// branching `:has(> .A > .B >> Part)` stay linear and exact across adaptive, reference, and forced-mark modes.
    #[test]
    fn has_climb_stop_and_isolated_host_bound_visits_and_match_reference() {
        let emu = emulator();
        let (lua, eng, ws) = (&*emu.lua, &emu.engine, emu.engine.world().workspace);
        let run = |s: &str, root, mode| counts(mode, || Query::parse(s).unwrap().descendants(lua, eng, root).unwrap());

        // 1. Multi-tail `>` + `>>` climbs and pure failing ancestors promote organically and stay O(D) (not O(D^2)).
        let multi = child(eng, "Folder", "MultiTail", ws);
        chain(eng, multi, 1000);
        for (text, want_len) in [
            ("Folder:has(> Folder >> Folder >> Folder >> Folder >> Folder)", 995),
            ("Folder:has(> Folder > Folder > Folder > Folder >> Folder)", 995),
            ("Folder:has(Model >> Folder)", 0),
        ] {
            let ((a, av, _, al), (f, fv, _, fl)) = (run(text, multi, 0), run(text, multi, 2));
            assert!(a.len() == want_len && a == f && al == 1 && fl == 1 && av <= 15_000 && fv <= 15_000, "{text}: av={av} fv={fv} al={al}");
        }
        // Failing spine ancestors alongside early `Model > Folder` side branches stay O(D) under forced marks too.
        let spine = child(eng, "Folder", "FailingSpine", ws);
        let mut cur = spine;
        for i in 0..1000 {
            let f = child(eng, "Folder", &format!("S{i}"), cur);
            let m = child(eng, "Model", &format!("M{i}"), f);
            child(eng, "Folder", &format!("L{i}"), m);
            cur = f;
        }
        let ((sa, sav, _, _), (sf, sfv, _, sfl)) = (run("Folder:has(Model >> Folder)", spine, 0), run("Folder:has(Model >> Folder)", spine, 2));
        assert!(sa.len() == 1000 && sa == sf && sfl == 1 && sav <= 20_000 && sfv <= 20_000, "spine: sav={sav} sfv={sfv}");

        // 2. Isolated first Model (200 Frames) before an unrelated 1,000-Folder sea stays direct (0 marks, stock visits).
        let sea_root = child(eng, "Folder", "SeaRoot", ws);
        let host = child(eng, "Model", "Host1", sea_root);
        for i in 0..200 { child(eng, "Frame", &format!("HF{i}"), host); }
        chain(eng, child(eng, "Folder", "Sea", sea_root), 1000);
        for text in ["Model:has(Part)", "Model:has(Folder:has(Part))", "Model:has(> Folder >> Folder)"] {
            let ((out, v, m, l), (r_out, r_v, _, _)) = (run(text, sea_root, 0), run(text, sea_root, 1));
            assert!(out.is_empty() && out == r_out && m == 0 && l == 0 && v == r_v && v <= 1_500, "{text}: v={v} r_v={r_v} l={l}");
        }
        // Nested `:has` and `>>` climbs inside an isolated Model still consume credit and promote in O(D).
        let deep_m = child(eng, "Folder", "DeepModelRoot", ws);
        chain(eng, child(eng, "Model", "DeepModel", deep_m), 500);
        for text in ["Model:has(Folder:has(Part))", "Model:has(TextLabel >> Folder >> Folder)"] {
            let (out, v, m, l) = run(text, deep_m, 0);
            assert!(out.is_empty() && m == 0 && l >= 1 && v <= 6_000, "{text}: v={v} l={l}");
        }

        // 3. Single-arm branching `:has(> .A > .B >> Part)` across two sibling branches: P1 marks `mid`,
        // P2 hits `mid` again at `b2` and must keep climbing to `a2` (which also has `.B`) to mark `outer`.
        let br = child(eng, "Folder", "BranchRoot", ws);
        let outer = child(eng, "Folder", "Outer", br);
        let mid = child(eng, "Folder", "Mid", outer);
        child(eng, "Frame", "EarlyDirect", mid);
        let a1 = child(eng, "Folder", "A1", mid);
        let b1 = child(eng, "Folder", "B1", a1);
        child(eng, "Part", "P1", b1);
        let a2 = child(eng, "Folder", "A2", mid);
        let b2 = child(eng, "Folder", "B2", a2);
        child(eng, "Part", "P2", b2);
        for (id, tag) in [(mid, "A"), (a1, "A"), (b1, "B"), (a2, "A"), (a2, "B"), (b2, "B")] {
            crate::instance::add_tag(&mut eng.state.borrow_mut(), id, crate::value::Str::from(tag));
        }
        for text in ["Folder:has(> .A > .B >> Part)", "Folder:has(> Frame, > .A > .B >> Part)", "Folder:has(> .A > .B >> Part, > Frame)"] {
            for mode in [0, 1, 2] {
                assert_eq!(run(text, br, mode).0, [outer, mid], "{text} mode={mode}");
            }
        }
    }

    /// Early nested host groups (4 nested Models with variable Frame leaf counts) before an unrelated sea stay direct
    /// via the deferred tree-size lower bound, while dominant host nesting with no unrelated sea promotes in O(N).
    #[test]
    fn has_deferred_budget_keeps_early_nested_hosts_direct_and_promotes_dominant_nesting() {
        let emu = emulator();
        let (lua, eng, ws) = (&*emu.lua, &emu.engine, emu.engine.world().workspace);
        let run = |s: &str, root, mode| counts(mode, || Query::parse(s).unwrap().descendants(lua, eng, root).unwrap());
        let q = "Model:has(Folder:has(Part))";

        // 4 nested early Models with variable Frame counts before a 2k unrelated sea (500 Folders x 3 Parts): stays direct.
        let root = child(eng, "Folder", "Nested4Sea", ws);
        let host_leaf = (0..4).fold(root, |p, i| child(eng, "Model", &format!("Host{i}"), p));
        let sea = child(eng, "Folder", "UnrelatedSea", root);
        for g in 0..500 {
            let sub = child(eng, "Folder", &format!("Sub{g}"), sea);
            for p in ["A", "B", "C"] { child(eng, "Part", p, sub); }
        }
        let mut frames = 0usize;
        for (target, max_v) in [(50, 2_500), (100, 2_800), (200, 3_300)] {
            while frames < target { child(eng, "Frame", &format!("HF{frames}"), host_leaf); frames += 1; }
            let ((out, v, m, l), (r_out, r_v, _, _)) = (run(q, root, 0), run(q, root, 1));
            assert!(out.is_empty() && out == r_out && m == 0 && l == 0 && v == r_v && v <= max_v, "frames={target}: v={v} r_v={r_v} l={l}");
        }
        assert!(run(q, root, 2).0.is_empty());

        // Scaling past any fixed small constant threshold: 500 Frames (2,006 direct visits) before a larger sea stays direct.
        for g in 0..2000 { child(eng, "Folder", &format!("Extra{g}"), sea); }
        while frames < 500 { child(eng, "Frame", &format!("HF{frames}"), host_leaf); frames += 1; }
        let ((out, v, m, l), (r_out, r_v, _, _)) = (run(q, root, 0), run(q, root, 1));
        assert!(out.is_empty() && out == r_out && m == 0 && l == 0 && v == r_v && v <= 7_000, "frames=500: v={v} r_v={r_v} l={l}");

        // Dominant nesting without an unrelated sea (60 nested Models + 50 Frames) still promotes cleanly in O(N).
        let dom_root = child(eng, "Folder", "DominantModels", ws);
        let deep_host = (0..60).fold(dom_root, |p, i| child(eng, "Model", &format!("DM{i}"), p));
        for i in 0..50 { child(eng, "Frame", &format!("DF{i}"), deep_host); }
        let ((out, v, m, l), (r_out, r_v, _, _)) = (run(q, dom_root, 0), run(q, dom_root, 1));
        assert!(out.is_empty() && out == r_out && m == 0 && l >= 1 && v <= 1_000 && r_v > 4_000, "dominant: v={v} r_v={r_v} l={l}");
    }

    #[test]
    fn has_marks_are_bounded_per_outer_selector() {
        let emu = emulator();
        let (lua, eng, ws) = (&*emu.lua, &emu.engine, emu.engine.world().workspace);
        let root = child(eng, "Folder", "Bound", ws);
        child(eng, "Part", "Tip", chain(eng, root, 150));
        let check = |s: &str, expected_lists: usize| {
            let query = Query::parse(s).unwrap();
            let run = |mode| counts(mode, || query.descendants(lua, eng, root).unwrap());
            let (actual, visits, marks, lists) = run(0);
            let (direct, direct_visits, _, _) = run(1);
            assert_eq!(actual, direct, "{s}");
            assert_eq!(lists, expected_lists, "{s}");
            if expected_lists == 0 {
                assert_eq!((visits, marks), (direct_visits, 0), "{s}");
            }
        };
        let at_limit = format!("Folder{}", ":has(#Tip)".repeat(32));
        let over = format!("{at_limit}:has(#Tip)");
        check(&at_limit, 32);
        check(&over, 0);
        check(&format!("{over}, Folder:has(#Tip)"), 1);
        check(&format!("{at_limit}:not(:has(#Miss))"), 0);
        for (n, lists) in [(32, 1), (33, 0)] {
            check(&format!("Folder:has({})", vec!["Folder"; n].join(" > ")), lists);
            check(&format!("Folder:has({}#Tip)", "#Nope, ".repeat(n - 1)), lists);
            check(&format!("Folder:has(#Tip:not({}))", vec!["TextLabel"; n - 1].join(" > ")), lists);
            check(&format!("Folder:has(Folder:has({}#Tip))", "#Nope, ".repeat(n - 2)), lists * 2);
        }
    }

    /// DFS prefix watermarks avoid re-probing exhausted ancestors across deep chains and multi-arm sibling brooms,
    /// preserve exact results on multi-tail/sibling-diverging branches, keep 32-step/32-list bounds, and keep Luau
    /// work accounting unchanged.
    #[test]
    fn has_climb_watermark_avoids_reprobes_and_preserves_branching_bounds_and_work() {
        let emu = emulator();
        let (lua, eng, ws) = (&*emu.lua, &emu.engine, emu.engine.world().workspace);
        let run = |s: &str, root, mode| counts(mode, || Query::parse(s).unwrap().descendants(lua, eng, root).unwrap());

        // 1. Deep 2,000-node chain: fast exit at depth 1 and pre-parent stop avoid re-probing the prior ancestor
        // (2,000 collect + 2,000 mark walk + 1,999 climbs = 5,999; visited-set re-probes hit 7,999).
        let deep = child(eng, "Folder", "WmDeep", ws);
        chain(eng, deep, 2000);
        let (out, v, m, l) = run("Folder:has(Model >> Folder)", deep, 2);
        assert!(out.is_empty() && m == 0 && l == 1 && v <= 6_000, "deep chain: v={v} m={m} l={l}");

        // 2. 1,000-deep spine + 1,000 sibling Part leaves with 10 `>>` arms (20 steps <= 32): shared boundary step +
        // 0-visit fast exit across all 10 arms (14,999 visits; visited-set re-probes every arm for 24,000 visits).
        let broom = child(eng, "Folder", "WmBroom", ws);
        let tip = chain(eng, broom, 1000);
        for j in 0..1000 { child(eng, "Part", &format!("P{j}"), tip); }
        let arms10 = format!("Folder:has({})", (0..10).map(|i| format!("TextLabel#T{i} >> Part")).collect::<Vec<_>>().join(", "));
        let (b_out, bv, bm, bl) = run(&arms10, broom, 2);
        assert!(b_out.is_empty() && bm == 0 && bl == 1 && bv <= 16_000, "10-arm broom: bv={bv} bm={bm} bl={bl}");

        // 3. Multi-tail + sibling divergence after early `Match::Dead` inside `>` (`> .A >> .B > .C >> .D`,
        // `.A > .B >> .C > .D >> .E`, and mixed `>`/`>>` multi-tail arms) across every divergence depth 0..=4.
        let tag = |id, t: &str| crate::instance::add_tag(&mut eng.state.borrow_mut(), id, crate::value::Str::from(t));
        for div in 0usize..=4 {
            let br = child(eng, "Folder", &format!("WmDiv{div}"), ws);
            let mut spine = vec![br];
            for d in 1usize..=5 {
                let n = child(eng, "Folder", &format!("S{d}"), *spine.last().unwrap());
                if d == 1 || d == 3 { tag(n, "A"); }
                if d.is_multiple_of(2) || d == 3 { tag(n, "B"); }
                if d >= 2 { tag(n, "C"); }
                if d >= 4 { tag(n, "D"); }
                spine.push(n);
            }
            let l1 = child(eng, "Folder", "L1", *spine.last().unwrap());
            for t in ["D", "E"] { tag(l1, t); }
            let sb1 = child(eng, "Folder", "SB1", spine[div]);
            for t in ["A", "B", "C"] { tag(sb1, t); }
            let sb2 = child(eng, "Folder", "SB2", sb1);
            for t in ["B", "C", "D"] { tag(sb2, t); }
            let l2 = child(eng, "Folder", "L2", sb2);
            for t in ["D", "E"] { tag(l2, t); }
            let nodes = eng.state.borrow().dom.descendants(br);
            for q in [
                "Folder:has(> .A >> .B > .C >> .D)",
                "Folder:has(.A > .B >> .C > .D >> .E)",
                "Folder:has(> .A >> .B >> .C, .A >> .B >> .C)",
                "Folder:has(.A >> .B > .C, > .A > .B >> .C)",
            ] {
                check_diff(&emu, br, &nodes, q, &format!("div={div} {q}"));
            }
        }

        // 4. Exact 32-step / 33-step `>>` bound preserved (31 climbs allowed, 32 climbs falls back to direct walk).
        let b32 = child(eng, "Folder", "WmBound32", ws);
        chain(eng, b32, 40);
        let q32_all = format!("Folder:has({})", vec!["Folder"; 32].join(" >> "));
        let (a32, _, _, l32) = run(&q32_all, b32, 2);
        assert_eq!((a32.len(), l32), (8, 1), "32-step all-Folder >>");
        let q32_named = format!("Folder:has({})", (1..=32).map(|i| format!("#F{i}")).collect::<Vec<_>>().join(" >> "));
        let q33_named = format!("Folder:has({})", (1..=33).map(|i| format!("#F{i}")).collect::<Vec<_>>().join(" >> "));
        let ((o32, _, _, ls32), (r32, _, _, _)) = (run(&q32_named, b32, 2), run(&q32_named, b32, 1));
        let ((o33, v33, m33, ls33), (r33, rv33, _, _)) = (run(&q33_named, b32, 0), run(&q33_named, b32, 1));
        assert!(o32 == r32 && o32.len() == 1 && ls32 == 1);
        assert!(o33 == r33 && o33.len() == 1 && ls33 == 0 && m33 == 0 && v33 == rv33);

        // 5. Luau `QueryDescendants` work accounting is identical across adaptive, direct, and forced-watermark modes.
        let luau_work = |mode: u8, expected_lists: usize| {
            let e = emulator();
            let r = child(&e.engine, "Folder", "WRoot", e.engine.world().workspace);
            chain(&e.engine, r, 400);
            let before = e.engine.state.borrow().sched.work_total();
            let (_, _, _, lists) = counts(mode, || e.run("W", r#"assert(#workspace.WRoot:QueryDescendants("Folder:has(Model >> Folder)") == 0)"#).unwrap().finish(&e.lua, &e.engine).unwrap());
            assert_eq!(lists, expected_lists, "mode={mode}");
            e.engine.state.borrow().sched.work_total() - before
        };
        let direct_work = luau_work(1, 0);
        assert_eq!(luau_work(0, 1), direct_work);
        assert_eq!(luau_work(2, 1), direct_work);
    }
}
