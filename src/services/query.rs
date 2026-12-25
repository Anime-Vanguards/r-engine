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
use rustc_hash::FxHashMap;
use std::cell::RefCell;

use super::{Behaviors, method, values};
use crate::{
    Engine, InstanceId,
    dom::{Dom, Instance},
    lua::{Flow, instance::get, instance_value, raise_plain, typeof_value},
    project,
    reflection::{ClassId, Reflection},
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
    /// Whether this selector (or any nested `:not`) contains a `:has(...)` filter.
    has: bool,
    /// Whether this selector uses only pure, non-throwing class/name/tag/combinator/`:not`/`:has`
    /// filters (no property/attribute reads, and no `:has(...)` on ancestor steps of a multi-step `:not(...)`).
    pure: bool,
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
                let has = selector_has_filter(&steps);
                let pure = selector_is_pure(&steps, true);
                return Ok(Selector { steps, has, pure });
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
        let has = selectors.iter().any(|selector| selector.has);
        Ok(Query { selectors, has })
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

fn compound_has_filter(compound: &Compound) -> bool {
    !compound.has.is_empty() || compound.not.iter().any(|inner| inner.iter().any(|selector| selector.has))
}

fn selector_has_filter(steps: &[Step]) -> bool {
    steps.iter().any(|step| compound_has_filter(&step.compound))
}

fn compound_is_pure(compound: &Compound, allow_has: bool) -> bool {
    compound.properties.is_empty()
        && (allow_has || compound.has.is_empty())
        && compound.has.iter().all(|list| list.iter().all(|selector| selector.pure))
        && compound.not.iter().all(|list| list.iter().all(|selector| not_selector_is_pure(selector, allow_has)))
}

fn not_selector_is_pure(selector: &Selector, allow_has_on_last: bool) -> bool {
    let Some((last, prefix)) = selector.steps.split_last() else { return false };
    prefix.iter().all(|step| compound_is_pure(&step.compound, false)) && compound_is_pure(&last.compound, allow_has_on_last)
}

fn selector_is_pure(steps: &[Step], allow_has: bool) -> bool {
    !steps.is_empty() && steps.iter().all(|step| compound_is_pure(&step.compound, allow_has))
}

fn is_local_pure_compound(compound: &Compound) -> bool {
    compound.properties.is_empty()
        && compound.has.is_empty()
        && compound.not.iter().all(|list| list.iter().all(|selector| selector.steps.len() == 1 && is_local_pure_compound(&selector.steps[0].compound)))
}

#[cfg(test)]
thread_local! {
    static TEST_NODE_VISITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static FORCE_REFERENCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
#[inline]
fn count_visits(n: u64) {
    TEST_NODE_VISITS.with(|visits| visits.set(visits.get() + n));
}

#[cfg(test)]
#[inline]
fn force_reference() -> bool {
    FORCE_REFERENCE.with(|flag| flag.get())
}

const ROOT: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct FlatNode {
    id: InstanceId,
    /// Preorder index of this node's parent inside `FlatTree::nodes`, or `ROOT` for direct children of the query root.
    parent: u32,
}

/// Pre-resolved atomic check (class ids, exact name, tags) for one pure compound.
struct Atomic<'a> {
    impossible: bool,
    classes: Vec<ClassId>,
    name: Option<&'a [u8]>,
    tags: &'a [String],
}

impl<'a> Atomic<'a> {
    fn compile(reflection: &Reflection, compound: &'a Compound) -> Self {
        let mut classes = Vec::with_capacity(compound.classes.len());
        for class in &compound.classes {
            match reflection.class_id(class) {
                Some(id) => classes.push(id),
                None => return Self { impossible: true, classes: Vec::new(), name: None, tags: &[] },
            }
        }
        let mut name: Option<&[u8]> = None;
        for expected in &compound.names {
            let bytes = expected.as_bytes();
            if let Some(prev) = name && prev != bytes {
                return Self { impossible: true, classes: Vec::new(), name: None, tags: &[] };
            }
            name = Some(bytes);
        }
        Self { impossible: false, classes, name, tags: &compound.tags }
    }

    #[inline]
    fn is_trivial(&self) -> bool {
        !self.impossible && self.classes.is_empty() && self.name.is_none() && self.tags.is_empty()
    }

    #[inline]
    fn matches(&self, reflection: &Reflection, instance: &Instance) -> bool {
        if self.impossible {
            return false;
        }
        if let Some(name) = self.name && instance.name.as_bytes() != name {
            return false;
        }
        for &cid in &self.classes {
            if !reflection.class(instance.class).is_a(cid) {
                return false;
            }
        }
        if !self.tags.is_empty() {
            let held = &instance.cold().tags;
            if held.is_empty() || !self.tags.iter().all(|tag| held.iter().any(|x| x.as_bytes() == tag.as_bytes())) {
                return false;
            }
        }
        true
    }
}

/// Pre-resolved local compound (no `:has`, no properties, only single-step local `:not`) for single-node `has_match`.
struct LocalCompound<'a> {
    atomic: Atomic<'a>,
    not: Vec<Vec<LocalCompound<'a>>>,
}

impl<'a> LocalCompound<'a> {
    fn compile(reflection: &Reflection, compound: &'a Compound) -> Self {
        let atomic = Atomic::compile(reflection, compound);
        let not = compound
            .not
            .iter()
            .map(|list| list.iter().filter_map(|selector| selector.steps.first().map(|step| Self::compile(reflection, &step.compound))).collect())
            .collect();
        Self { atomic, not }
    }

    fn matches(&self, reflection: &Reflection, instance: &Instance) -> bool {
        if !self.atomic.matches(reflection, instance) {
            return false;
        }
        for list in &self.not {
            if list.iter().any(|compound| compound.matches(reflection, instance)) {
                return false;
            }
        }
        true
    }
}

/// Per-query preorder snapshot of a root's strict descendants for iterative bottom-up `:has(...)` and top-down combinator
/// evaluation. Every parent sits strictly before its children (`parent < index`), so forward scans are top-down (and in
/// `QueryDescendants` output order) and reverse scans are bottom-up without recursion or cross-call state.
struct FlatTree {
    root: InstanceId,
    nodes: Vec<FlatNode>,
    /// Ancestors of `root` top-down ending with `root`; built lazily only for multi-step `:not(...)` (`scope = None`).
    root_ancestors: Vec<InstanceId>,
    spare: Vec<Vec<bool>>,
}

impl FlatTree {
    fn build(dom: &Dom, root: InstanceId) -> Self {
        let children = &dom.at(root).children;
        if children.is_empty() {
            return Self { root, nodes: Vec::new(), root_ancestors: Vec::new(), spare: Vec::new() };
        }
        let mut nodes = Vec::with_capacity(children.len());
        let mut stack: Vec<(InstanceId, u32)> = children.iter().rev().map(|&child| (child, ROOT)).collect();
        while let Some((id, parent)) = stack.pop() {
            #[cfg(test)]
            count_visits(1);
            let index = nodes.len() as u32;
            nodes.push(FlatNode { id, parent });
            let sub = &dom.at(id).children;
            if !sub.is_empty() {
                stack.extend(sub.iter().rev().map(|&child| (child, index)));
            }
        }
        Self { root, nodes, root_ancestors: Vec::new(), spare: Vec::new() }
    }

    fn take_buf(&mut self) -> Vec<bool> {
        match self.spare.pop() {
            Some(mut buf) => {
                buf.fill(false);
                buf
            }
            None => vec![false; self.nodes.len()],
        }
    }

    fn put_buf(&mut self, buf: Vec<bool>) {
        self.spare.push(buf);
    }

    fn ensure_root_ancestors(&mut self, dom: &Dom) {
        if !self.root_ancestors.is_empty() {
            return;
        }
        let mut current = Some(self.root);
        while let Some(id) = current {
            self.root_ancestors.push(id);
            current = dom.at(id).parent;
        }
        self.root_ancestors.reverse();
    }

    /// Evaluates a pure compound with no `:has(...)` anywhere inside it along an ancestor chain `[a_0, ..., a_{m-1}]`.
    fn eval_compound_on_chain(dom: &Dom, reflection: &Reflection, chain: &[InstanceId], compound: &Compound) -> Vec<bool> {
        debug_assert!(compound.has.is_empty());
        let m = chain.len();
        let atomic = Atomic::compile(reflection, compound);
        let mut out = vec![false; m];
        if atomic.impossible {
            return out;
        }
        let mut any = false;
        if atomic.is_trivial() {
            out.fill(true);
            any = m > 0;
        } else {
            for (r, &id) in chain.iter().enumerate() {
                if atomic.matches(reflection, dom.at(id)) {
                    out[r] = true;
                    any = true;
                }
            }
        }
        #[cfg(test)]
        count_visits(m as u64);
        if !any {
            return out;
        }
        for list in &compound.not {
            for selector in list {
                let Some((first, rest)) = selector.steps.split_first() else { continue };
                let mut reach = Self::eval_compound_on_chain(dom, reflection, chain, &first.compound);
                for step in rest {
                    let c = Self::eval_compound_on_chain(dom, reflection, chain, &step.compound);
                    reach = Self::step_chain(step.child_only, &reach, &c).0;
                }
                for r in 0..m {
                    if reach[r] {
                        out[r] = false;
                    }
                }
            }
        }
        out
    }

    fn step_chain(child_only: bool, prev: &[bool], curr: &[bool]) -> (Vec<bool>, bool) {
        let m = curr.len();
        let mut next = vec![false; m];
        let mut any = false;
        if child_only {
            for r in 1..m {
                let v = curr[r] && prev[r - 1];
                next[r] = v;
                any |= v;
            }
        } else {
            let mut seen = false;
            for r in 0..m {
                let v = curr[r] && seen;
                next[r] = v;
                any |= v;
                seen |= prev[r];
            }
        }
        (next, any)
    }

    /// Forward combinator step (`>` or `>>`) over `self.nodes` in preorder.
    /// Pass `(false, false)` for `scope = Some(self.root)` and `(root_prev, any_anc_prev)` for `scope = None`.
    fn step_forward(&mut self, child_only: bool, root_prev: bool, any_anc_prev: bool, prev: &[bool], curr: &[bool]) -> (Vec<bool>, bool) {
        let n = self.nodes.len();
        let mut next = self.take_buf();
        let mut any = false;
        if child_only {
            for i in 0..n {
                let p = self.nodes[i].parent;
                let ok = curr[i] && if p == ROOT { root_prev } else { prev[p as usize] };
                next[i] = ok;
                any |= ok;
            }
        } else {
            let mut anc_has = self.take_buf();
            for i in 0..n {
                let p = self.nodes[i].parent;
                let has = if p == ROOT { any_anc_prev } else { prev[p as usize] || anc_has[p as usize] };
                anc_has[i] = has;
                let ok = curr[i] && has;
                next[i] = ok;
                any |= ok;
            }
            self.put_buf(anc_has);
        }
        #[cfg(test)]
        count_visits(n as u64);
        (next, any)
    }

    /// Bottom-up propagation from matched nodes `from` up to direct parents (`child_only`) or all strict ancestors
    /// (`!child_only`), ORed into `into`. Uses an isolated buffer for `!child_only` so earlier `child_only` selectors in a
    /// `:has(s1, s2)` list cannot leak upward. Returns `(any_node_set, root_set)`.
    fn propagate_up(&mut self, child_only: bool, from: &[bool], into: &mut [bool], need_root: bool) -> (bool, bool) {
        let n = self.nodes.len();
        let (mut any, mut root_ok) = (false, false);
        if child_only {
            for i in 0..n {
                if from[i] {
                    let p = self.nodes[i].parent;
                    if p != ROOT {
                        into[p as usize] = true;
                        any = true;
                    } else if need_root {
                        root_ok = true;
                    }
                }
            }
        } else {
            let mut below = self.take_buf();
            for i in (0..n).rev() {
                if from[i] || below[i] {
                    let p = self.nodes[i].parent;
                    if p != ROOT {
                        below[p as usize] = true;
                        into[p as usize] = true;
                        any = true;
                    } else if need_root {
                        root_ok = true;
                    }
                }
            }
            self.put_buf(below);
        }
        #[cfg(test)]
        count_visits(n as u64);
        (any, root_ok)
    }

    fn eval_compound(&mut self, dom: &Dom, reflection: &Reflection, compound: &Compound) -> (Vec<bool>, bool) {
        let n = self.nodes.len();
        let mut out = self.take_buf();
        if n == 0 {
            return (out, false);
        }
        let atomic = Atomic::compile(reflection, compound);
        if atomic.impossible {
            return (out, false);
        }
        let need_children = !compound.has.is_empty();
        let mut any = false;
        let mut any_with_children = false;
        if atomic.is_trivial() {
            out.fill(true);
            any = true;
            if need_children {
                any_with_children = self.nodes.iter().any(|node| !dom.at(node.id).children.is_empty());
            }
        } else {
            for (i, node) in self.nodes.iter().enumerate() {
                let instance = dom.at(node.id);
                if atomic.matches(reflection, instance) {
                    out[i] = true;
                    any = true;
                    if need_children && !instance.children.is_empty() {
                        any_with_children = true;
                    }
                }
            }
        }
        #[cfg(test)]
        count_visits(n as u64);

        if !any || (need_children && !any_with_children) {
            if any {
                out.fill(false);
            }
            return (out, false);
        }

        for list in &compound.not {
            let (matched, any_not) = self.eval_not_list(dom, reflection, list);
            if any_not {
                any = false;
                for i in 0..n {
                    let keep = out[i] && !matched[i];
                    out[i] = keep;
                    any |= keep;
                }
                #[cfg(test)]
                count_visits(n as u64);
            }
            self.put_buf(matched);
            if !any {
                return (out, false);
            }
        }

        for list in &compound.has {
            let (has_ok, _, any_has) = self.eval_has_list(dom, reflection, list, false);
            if !any_has {
                out.fill(false);
                self.put_buf(has_ok);
                return (out, false);
            }
            any = false;
            for i in 0..n {
                let keep = out[i] && has_ok[i];
                out[i] = keep;
                any |= keep;
            }
            #[cfg(test)]
            count_visits(n as u64);
            self.put_buf(has_ok);
            if !any {
                return (out, false);
            }
        }

        (out, any)
    }

    /// Evaluates `:not(list)` (`scope = None`) for all nodes in `0..n`.
    fn eval_not_list(&mut self, dom: &Dom, reflection: &Reflection, list: &[Selector]) -> (Vec<bool>, bool) {
        let n = self.nodes.len();
        let mut out = self.take_buf();
        let mut any_out = false;
        for selector in list {
            let Some((first, rest)) = selector.steps.split_first() else { continue };
            if rest.is_empty() {
                // `scope = None` ignores `steps[0].child_only`.
                let (c0, any_c) = self.eval_compound(dom, reflection, &first.compound);
                if any_c {
                    for i in 0..n {
                        out[i] |= c0[i];
                    }
                    #[cfg(test)]
                    count_visits(n as u64);
                    any_out = true;
                }
                self.put_buf(c0);
                continue;
            }
            self.ensure_root_ancestors(dom);
            let mut anc_reach = Self::eval_compound_on_chain(dom, reflection, &self.root_ancestors, &first.compound);
            let mut any_anc = anc_reach.iter().any(|&v| v);
            let (mut reach, mut any_reach) = self.eval_compound(dom, reflection, &first.compound);
            for (offset, step) in rest.iter().enumerate() {
                if !any_reach && !any_anc {
                    break;
                }
                let root_prev = *anc_reach.last().unwrap_or(&false);
                let any_anc_prev = any_anc;
                if offset + 1 < rest.len() {
                    let anc_c = Self::eval_compound_on_chain(dom, reflection, &self.root_ancestors, &step.compound);
                    (anc_reach, any_anc) = Self::step_chain(step.child_only, &anc_reach, &anc_c);
                }
                let (c, any_c) = self.eval_compound(dom, reflection, &step.compound);
                let (next_reach, next_any) = if any_c {
                    self.step_forward(step.child_only, root_prev, any_anc_prev, &reach, &c)
                } else {
                    (self.take_buf(), false)
                };
                self.put_buf(c);
                self.put_buf(reach);
                reach = next_reach;
                any_reach = next_any;
            }
            if any_reach {
                for i in 0..n {
                    out[i] |= reach[i];
                }
                #[cfg(test)]
                count_visits(n as u64);
                any_out = true;
            }
            self.put_buf(reach);
        }
        (out, any_out)
    }

    /// Computes for every node in `0..n` (and `self.root` when `need_root` is true) whether `has_match(node, list)` holds.
    /// Steps are resolved right-to-left via reverse-preorder bottom-up propagation so each step costs O(n).
    fn eval_has_list(&mut self, dom: &Dom, reflection: &Reflection, list: &[Selector], need_root: bool) -> (Vec<bool>, bool, bool) {
        let n = self.nodes.len();
        let mut has_ok = self.take_buf();
        let (mut root_ok, mut any_ok) = (false, false);
        for selector in list {
            let Some((last, prefix)) = selector.steps.split_last() else { continue };
            let (mut dp, mut any_dp) = self.eval_compound(dom, reflection, &last.compound);
            if !any_dp {
                self.put_buf(dp);
                continue;
            }
            let mut next_child_only = last.child_only;
            for step in prefix.iter().rev() {
                let mut has_next = self.take_buf();
                let (any_next, _) = self.propagate_up(next_child_only, &dp, &mut has_next, false);
                self.put_buf(dp);
                if !any_next {
                    self.put_buf(has_next);
                    dp = self.take_buf();
                    any_dp = false;
                    break;
                }
                let (c, any_c) = self.eval_compound(dom, reflection, &step.compound);
                if !any_c {
                    self.put_buf(has_next);
                    self.put_buf(c);
                    dp = self.take_buf();
                    any_dp = false;
                    break;
                }
                any_dp = false;
                for i in 0..n {
                    let keep = c[i] && has_next[i];
                    has_next[i] = keep;
                    any_dp |= keep;
                }
                #[cfg(test)]
                count_visits(n as u64);
                self.put_buf(c);
                dp = has_next;
                next_child_only = step.child_only;
                if !any_dp {
                    break;
                }
            }
            if any_dp {
                let (any_s, root_s) = self.propagate_up(next_child_only, &dp, &mut has_ok, need_root);
                any_ok |= any_s;
                root_ok |= root_s;
            }
            self.put_buf(dp);
        }
        (has_ok, root_ok, any_ok)
    }

    /// Evaluates one top-level selector (`scope = Some(self.root)`) and appends matches in exact preorder.
    fn eval_top_selector(&mut self, dom: &Dom, reflection: &Reflection, selector: &Selector, result: &mut Vec<InstanceId>) {
        let n = self.nodes.len();
        let Some((first, rest)) = selector.steps.split_first() else { return };
        if n == 0 {
            return;
        }
        let (mut reach, mut any) = self.eval_compound(dom, reflection, &first.compound);
        if any && first.child_only {
            any = false;
            for i in 0..n {
                if reach[i] {
                    if self.nodes[i].parent == ROOT {
                        any = true;
                    } else {
                        reach[i] = false;
                    }
                }
            }
            #[cfg(test)]
            count_visits(n as u64);
        }
        for step in rest {
            if !any {
                break;
            }
            let (c, any_c) = self.eval_compound(dom, reflection, &step.compound);
            if !any_c {
                self.put_buf(c);
                any = false;
                break;
            }
            let (next, next_any) = self.step_forward(step.child_only, false, false, &reach, &c);
            self.put_buf(c);
            self.put_buf(reach);
            reach = next;
            any = next_any;
        }
        if any {
            for i in 0..n {
                if reach[i] {
                    result.push(self.nodes[i].id);
                }
            }
        }
        self.put_buf(reach);
    }
}

/// What `root:QueryDescendants` of `list` answers, `root`'s subtree made already: each selector of a list in turn, in tree
/// order, an instance two of them match listed twice. Also returns `Some(descendant_count)` when a pure per-query pass
/// already enumerated `root`'s strict descendants and no impure selector ran afterward.
fn query_descendants(matcher: &Matcher, root: InstanceId, list: &[Selector]) -> LuaResult<(Vec<InstanceId>, Option<usize>)> {
    let mut result = Vec::new();
    let mut tree: Option<FlatTree> = None;
    let mut descendants: Option<usize> = None;
    #[cfg(test)]
    let reference = force_reference();
    #[cfg(not(test))]
    let reference = false;
    for selector in list {
        if !reference && selector.pure && (selector.has || tree.is_some()) {
            let state = matcher.engine.state.borrow();
            let flat = tree.get_or_insert_with(|| FlatTree::build(&state.dom, root));
            descendants = Some(flat.nodes.len());
            flat.eval_top_selector(&state.dom, &matcher.engine.reflection, selector, &mut result);
        } else {
            if !selector.pure {
                tree = None;
                descendants = None;
            }
            matcher.collect(root, std::slice::from_ref(selector), root, &mut result)?;
        }
    }
    Ok((result, descendants))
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
                #[cfg(test)]
                count_visits(1);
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
            #[cfg(test)]
            count_visits(1);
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
        #[cfg(test)]
        if force_reference() {
            return self.has_match_walk(id, list);
        }
        if list.iter().all(|selector| selector.pure) {
            let state = self.engine.state.borrow();
            let dom = &state.dom;
            let children = &dom.at(id).children;
            if children.is_empty() {
                return Ok(false);
            }
            let reflection = &self.engine.reflection;
            if list.iter().all(|selector| selector.steps.len() == 1 && is_local_pure_compound(&selector.steps[0].compound)) {
                let compiled: Vec<(bool, LocalCompound<'_>)> = list
                    .iter()
                    .map(|selector| (selector.steps[0].child_only, LocalCompound::compile(reflection, &selector.steps[0].compound)))
                    .collect();
                if compiled.iter().all(|(child_only, _)| *child_only) {
                    for &child in children.iter() {
                        #[cfg(test)]
                        count_visits(1);
                        let instance = dom.at(child);
                        if compiled.iter().any(|(_, compound)| compound.matches(reflection, instance)) {
                            return Ok(true);
                        }
                    }
                    return Ok(false);
                }
                let mut stack: Vec<(InstanceId, bool)> = children.iter().rev().map(|&child| (child, true)).collect();
                while let Some((node, direct)) = stack.pop() {
                    #[cfg(test)]
                    count_visits(1);
                    let instance = dom.at(node);
                    if compiled.iter().any(|(child_only, compound)| (!*child_only || direct) && compound.matches(reflection, instance)) {
                        return Ok(true);
                    }
                    if !instance.children.is_empty() {
                        stack.extend(instance.children.iter().rev().map(|&child| (child, false)));
                    }
                }
                return Ok(false);
            }
            let mut tree = FlatTree::build(dom, id);
            let (has_ok, root_ok, _) = tree.eval_has_list(dom, reflection, list, true);
            tree.put_buf(has_ok);
            return Ok(root_ok);
        }
        self.has_match_walk(id, list)
    }

    fn has_match_walk(&self, id: InstanceId, list: &[Selector]) -> LuaResult<bool> {
        let mut found = false;
        self.walk(id, |child| {
            found = self.matches_list(child, list, Some(id))?;
            Ok(!found)
        })?;
        Ok(found)
    }

    /// The descendants of `node` that match `list` within `scope`, in tree order, added to `result`
    fn collect(&self, node: InstanceId, list: &[Selector], scope: InstanceId, result: &mut Vec<InstanceId>) -> LuaResult<()> {
        self.walk(node, |child| {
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
            count_visits(1);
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
            let (found, descendants) = query(lua, engine, id, &text)?;
            // (Studio: about 10 ns a descendant looked at and 15 a match, cost.rs; the frame's first query runs its code cold, and a
            // node the frame had not touched is read cold: Path::Query, QUERY_COLD_NODE)
            {
                let state = engine.state.borrow();
                let descendant_count = descendants.unwrap_or_else(|| state.dom.descendants(id).len());
                let mut seconds = descendant_count as f64 * crate::cost::QUERIED + found.len() as f64 * crate::cost::QUERY_FOUND;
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

    fn start_test_engine() -> (Lua, Rc<Engine>) {
        let engine = Engine::new(crate::Options { mode: "play".into(), ..crate::Options::default() }).expect("engine");
        let lua = Lua::new();
        crate::lua::start(&lua, &engine).expect("start");
        (lua, engine)
    }

    fn run_luau(lua: &Lua, engine: &Rc<Engine>, source: &str) -> LuaTable {
        let script = {
            let mut state = engine.state.borrow_mut();
            let class = engine.reflection.class_id("ModuleScript").unwrap();
            crate::instance::create_named(&mut state, &engine.reflection, class, "QueryTest")
        };
        let env = crate::lua::modules::environment(lua, engine, script).expect("env");
        let g: LuaTable = env.get("_G").expect("_G");
        let chunk = lua.load(source).set_name("=query_test").set_environment(env).into_function().expect("compile");
        let call = crate::lua::globals::call(lua, engine, chunk, LuaMultiValue::new()).expect("call");
        if let Err(message) = call.finish(lua, engine) {
            panic!("test script failed: {message}");
        }
        g
    }

    fn with_visits<T>(reference: bool, f: impl FnOnce() -> T) -> (T, u64) {
        TEST_NODE_VISITS.with(|v| v.set(0));
        let prev = FORCE_REFERENCE.with(|flag| flag.replace(reference));
        let out = f();
        FORCE_REFERENCE.with(|flag| flag.set(prev));
        let visits = TEST_NODE_VISITS.with(|v| v.get());
        (out, visits)
    }

    fn make_child(engine: &Engine, class: &str, name: &str, parent: InstanceId) -> InstanceId {
        let mut state = engine.state.borrow_mut();
        let cid = engine.reflection.class_id(class).unwrap_or_else(|| panic!("unknown class {class}"));
        let id = crate::instance::create(&mut state, &engine.reflection, cid);
        state.dom.at_mut(id).name = crate::value::Str::from(name);
        state.dom.attach(id, parent);
        id
    }

    /// Deterministic work-count regression: without the iterative bottom-up `:has()` pass, deep and nested `:has()`
    /// queries re-walk subtrees quadratically/cubically/quartically and `:has(> Child)` walks entire subtrees.
    #[test]
    fn has_queries_do_not_rewalk_subtrees_deterministically() {
        let (lua, engine) = start_test_engine();
        let ws = engine.world().workspace;

        // 1. Deep 2,000-node chain (miss and hit at bottom)
        let root_miss = make_child(&engine, "Folder", "DeepMiss", ws);
        let mut cur = root_miss;
        for i in 0..2000 {
            cur = make_child(&engine, "Folder", &format!("F{i}"), cur);
        }
        let q_single = Query::parse("Folder:has(Part)").unwrap();
        let (fast_miss, fast_miss_visits) = with_visits(false, || q_single.descendants(&lua, &engine, root_miss).unwrap());
        assert!(fast_miss.is_empty());
        assert!(fast_miss_visits <= 12_000, "deep single miss visited {fast_miss_visits} nodes (expected O(N))");

        let q_not_has = Query::parse("Folder:not(:has(Part))").unwrap();
        let (fast_not, fast_not_visits) = with_visits(false, || q_not_has.descendants(&lua, &engine, root_miss).unwrap());
        assert_eq!(fast_not.len(), 2000);
        assert!(fast_not_visits <= 16_000, "deep :not(:has) visited {fast_not_visits} nodes (expected O(N))");

        // Attach one Part at the bottom -> all 2,000 Folders match in O(N)
        let leaf = make_child(&engine, "Part", "Bottom", cur);
        let (fast_hit, fast_hit_visits) = with_visits(false, || q_single.descendants(&lua, &engine, root_miss).unwrap());
        assert_eq!(fast_hit.len(), 2000);
        assert!(fast_hit_visits <= 16_000, "deep single hit visited {fast_hit_visits} nodes (expected O(N))");
        engine.state.borrow_mut().dom.detach(leaf);

        // 2. Nested-2 :has() on a 250-node chain (naive is O(N^3) > 2.5M visits)
        let root_n2 = make_child(&engine, "Folder", "Nested2", ws);
        let mut cur2 = root_n2;
        let mut first_n2 = root_n2;
        for i in 0..250 {
            cur2 = make_child(&engine, "Folder", &format!("N{i}"), cur2);
            if i == 0 {
                first_n2 = cur2;
            }
        }
        let q_n2 = Query::parse("Folder:has(Folder:has(Part))").unwrap();
        let (fast_n2, fast_n2_visits) = with_visits(false, || q_n2.descendants(&lua, &engine, root_n2).unwrap());
        assert!(fast_n2.is_empty());
        assert!(fast_n2_visits <= 3_000, "nested-2 miss visited {fast_n2_visits} nodes (expected O(N))");

        // Single-node Query::matches on nested-2 :has() must also stay O(N)
        let (m_miss, m_miss_visits) = with_visits(false, || q_n2.matches(&lua, &engine, root_n2, first_n2).unwrap());
        assert!(!m_miss);
        assert!(m_miss_visits <= 3_000, "Query::matches nested-2 miss visited {m_miss_visits} nodes");
        let leaf2 = make_child(&engine, "Part", "Leaf2", cur2);
        let (m_hit, m_hit_visits) = with_visits(false, || q_n2.matches(&lua, &engine, root_n2, first_n2).unwrap());
        assert!(m_hit);
        assert!(m_hit_visits <= 4_000, "Query::matches nested-2 hit visited {m_hit_visits} nodes");
        engine.state.borrow_mut().dom.detach(leaf2);

        // 3. Nested-3 :has() on an 80-node chain (naive is O(N^4) > 1.6M visits)
        let root_n3 = make_child(&engine, "Folder", "Nested3", ws);
        let mut cur3 = root_n3;
        for i in 0..80 {
            cur3 = make_child(&engine, "Folder", &format!("T{i}"), cur3);
        }
        let q_n3 = Query::parse("Folder:has(Folder:has(Folder:has(Part)))").unwrap();
        let (fast_n3, fast_n3_visits) = with_visits(false, || q_n3.descendants(&lua, &engine, root_n3).unwrap());
        let (ref_n3, ref_n3_visits) = with_visits(true, || q_n3.descendants(&lua, &engine, root_n3).unwrap());
        assert_eq!(fast_n3, ref_n3);
        assert!(fast_n3_visits <= 1_500, "nested-3 fast visited {fast_n3_visits} nodes");
        assert!(ref_n3_visits > 100_000, "expected naive nested-3 to blow up, got {ref_n3_visits}");

        // 4. Direct-child :has(> Part) in Query::matches must only inspect direct children, never grandchildren
        let direct_root = make_child(&engine, "Folder", "DirectRoot", ws);
        let model = make_child(&engine, "Model", "HostModel", direct_root);
        let sub = make_child(&engine, "Folder", "DeepSub", model);
        for i in 0..500 {
            make_child(&engine, "Part", &format!("Grandchild{i}"), sub);
        }
        let q_direct = Query::parse("Model:has(> Part)").unwrap();
        let (direct_match, direct_visits) = with_visits(false, || q_direct.matches(&lua, &engine, direct_root, model).unwrap());
        assert!(!direct_match);
        assert!(direct_visits <= 2, "Model:has(> Part) Query::matches should only check direct children, visited {direct_visits}");
    }

    /// Differential check: fast bottom-up pass matches the exact reference traversal (order, selector-list duplicates,
    /// direct-child vs descendant scope, root exclusion, multi-step :not straddling root, errors, work clock, and
    /// mutations between repeated calls) across Query::descendants, Query::matches, and Luau Instance:QueryDescendants.
    #[test]
    fn has_queries_match_reference_traversal_differentially() {
        let (lua, engine) = start_test_engine();
        run_luau(
            &lua,
            &engine,
            r##"
            local CS = game:GetService("CollectionService")
            local function Make(Class, Name, Parent, Tags)
                local Inst = Instance.new(Class)
                Inst.Name = Name
                Inst.Parent = Parent
                if Tags then
                    for _, Tag in Tags do CS:AddTag(Inst, Tag) end
                end
                return Inst
            end
            -- Ancestors above Root test multi-step :not(...) with scope = None
            local Outer = Make("Model", "OuterModel", workspace, { "Outer" })
            local Mid = Make("Folder", "MidFolder", Outer, { "Mid" })
            local Root = Make("Model", "Root", Mid, { "T1" })
            -- Sibling outside Root under OuterModel (tests ambiguous :not(Model:has(Part) >> Frame) fallback)
            Make("Part", "OutsidePart", Outer)

            -- Branch 1: deep nested folders/models
            local F1 = Make("Folder", "F1", Root, { "T1" })
            local M1 = Make("Model", "M1", F1, { "T1", "T2" })
            local F2 = Make("Folder", "F2", M1)
            local P1 = Make("Part", "Target", F2, { "T1" })
            P1.Anchored = true
            P1:SetAttribute("Flag", 2)
            local SkipP = Make("Part", "Skip", M1, { "T2" })
            SkipP:SetAttribute("Flag", true)
            Make("Frame", "Card", M1)

            -- Branch 2: wide direct children and MeshPart inheritance
            local M2 = Make("Model", "M2", Root)
            Make("MeshPart", "Mesh", M2, { "T1" })
            local F3 = Make("Folder", "F3", M2, { "T3" })
            Make("WedgePart", "Wedge", F3)
            Make("Frame", "DirectFrame", Root)

            -- Branch 3: empty & leaf-only containers
            local M3 = Make("Model", "EmptyModel", Root, { "T1" })
            Make("Folder", "EmptyFolder", M3)
            local F4 = Make("Folder", "ChainA", Root)
            local F5 = Make("Folder", "ChainB", F4)
            local F6 = Make("Folder", "ChainC", F5)
            Make("TextLabel", "Label", F6, { "T2" })
            Make("Part", "RootDirectPart", Root)

            _G.DiffRoot = Root
            _G.DiffM3 = M3
            _G.DiffF2 = F2
            _G.DiffM2 = M2
            _G.DiffP1 = P1
            "##,
        );

        let root = {
            let state = engine.state.borrow();
            let outer = state.dom.find_child(engine.world().workspace, b"OuterModel").unwrap();
            let mid = state.dom.find_child(outer, b"MidFolder").unwrap();
            state.dom.find_child(mid, b"Root").unwrap()
        };

        let selectors = [
            "Folder:has(Part)",
            "Model:has(Part)",
            "Model:has(> Part)",
            "Model:has(>> Part)",
            "Model:has(BasePart)",
            "Model:has(> BasePart)",
            "Model:has(#Target)",
            "Model:has(.T1)",
            "Model:has(Part#Target.T1)",
            ":has(Part)",
            ":has(> Part)",
            ":not(:has(Part))",
            "Model:has(Folder > Part)",
            "Model:has(> Folder > Part)",
            "Model:has(Folder >> Part)",
            "Model:has(> Folder >> BasePart)",
            "Folder:has(Model > Folder > Part)",
            "Folder:has(Folder:has(Part))",
            "Folder:has(Model:has(> Part))",
            "Folder:has(Model:has(> BasePart))",
            "Folder:has(Folder:has(Folder:has(TextLabel)))",
            "Folder:has(Folder:has(Folder:has(Part)))",
            "Model:not(:has(Part))",
            "Model:not(:has(> Part))",
            "Folder:has(Model:not(:has(Part)))",
            "Folder:not(:has(Model:not(:has(Part))))",
            "Model:has(Part:not(#Skip))",
            "Model:has(Part:not(> Part))",
            "Model:has(Part:not(Model > Part))",
            "Model:has(Part:not(Workspace >> Part))",
            "Folder:has(Part:not(Folder > Model > Part))",
            "Model:has(Folder:not(OuterModel >> Folder))",
            "Model:has(Folder:not(MidFolder > Model > Folder))",
            "Frame:not(Model > Frame:has(Part))",
            "Frame:not(Model:has(Part) >> Frame)",
            "Model:has(Part):has(.T1):not(#EmptyModel):not(:has(.T3))",
            "Model:has(BasePart):has(.T1):not(:has(.T2))",
            "Model:has(Part), Folder:has(Part), Model:has(Part)",
            "Part, Model:has(Part), Part",
            "Model:has(Part), Part",
            "Model:has(> Part, Folder > WedgePart, .T2)",
            "Model:has(> MeshPart, > Folder > WedgePart)",
            "Model:not(:has(> Part), .T2)",
            "> Model:has(Part)",
            ">> Model:has(Part)",
            "> Model:has(> Part)",
            "> Folder:has(Model > Folder > Part)",
            "Folder > Model:has(Part)",
            "Folder >> Model:has(> Part)",
            "Folder:has(Part) > Model:has(Part)",
            "Folder:has(Part) >> Part",
            "NoSuchClass:has(Part)",
            "Model:has(NoSuchClass)",
            "Model:not(:has(NoSuchClass))",
            "#A#B:has(Part)",
            "Model:has(#A#B)",
            "Model[Archivable = true]:has(Part)",
            "Model[Archivable = false]:has(Part)",
            "Part[Size = 1]:has(Attachment)",
            "Model:has(Part[Size = 1])",
            "Model:has(Part[Anchored = true])",
            "Model:has(Part[$Flag])",
            "Model:has(Part[$Flag = 2])",
            "Model:has(Part[$Flag = true])",
            "Model:has(Part), Part[Size = 1]",
            "Part[Size = 1], Model:has(Part)",
            "Folder[NoSuchProp = 1]:has(Part)",
        ];

        let parsed: Vec<(&str, Query)> = selectors.iter().map(|&s| (s, Query::parse(s).unwrap())).collect();

        let check_all = |phase: &str| {
            let descendants = engine.state.borrow().dom.descendants(root);
            for (text, query) in &parsed {
                let (fast, _) = with_visits(false, || query.descendants(&lua, &engine, root));
                let (reference, _) = with_visits(true, || query.descendants(&lua, &engine, root));
                assert_eq!(fast, reference, "{phase}: Query::descendants mismatch for {text:?}");
                if let Ok(found) = &fast {
                    assert!(!found.contains(&root), "{phase}: root included for {text:?}");
                    for &id in &descendants {
                        let (m_fast, _) = with_visits(false, || query.matches(&lua, &engine, root, id));
                        let (m_ref, _) = with_visits(true, || query.matches(&lua, &engine, root, id));
                        assert_eq!(m_fast, m_ref, "{phase}: Query::matches mismatch for {text:?}");
                        assert_eq!(m_fast.unwrap(), found.contains(&id), "{phase}: matches vs descendants for {text:?}");
                    }
                    assert!(!query.matches(&lua, &engine, root, root).unwrap(), "{phase}: matches(root, root) must be false for {text:?}");
                }
            }
            // Verify Luau Instance:QueryDescendants exact output and work-clock parity on pure + fallback selectors
            let luau_check = |selector: &str| -> (String, f64) {
                let code = format!(
                    r#"local t0 = os.clock()
                    local ok, res = pcall(function() return _G.DiffRoot:QueryDescendants([==[{selector}]==]) end)
                    local dt = os.clock() - t0
                    if not ok then _G.Out = "ERR:" .. tostring(res) else
                        local names = {{}}
                        for i = 1, #res do names[i] = res[i].Name end
                        _G.Out = table.concat(names, ",")
                    end
                    _G.Dt = dt"#
                );
                let g = run_luau(&lua, &engine, &code);
                let out: String = g.get("Out").unwrap();
                let dt: f64 = g.get("Dt").unwrap();
                (out, dt)
            };
            // Warm up Path::Query + cold-node touch once so paired fast vs reference calls see identical frame state.
            let _ = luau_check("Part");
            for selector in ["Model:has(Part), Folder:has(Part), Model:has(Part)", "Folder:has(Model:has(> Folder > Part))", "Folder[NoSuchProp = 1]:has(Part)", "Part[Size = 1]:has(Attachment)"] {
                let (fast_luau, _) = with_visits(false, || luau_check(selector));
                let (ref_luau, _) = with_visits(true, || luau_check(selector));
                assert_eq!(fast_luau.0, ref_luau.0, "{phase}: Luau result mismatch for {selector:?}");
                assert_eq!(fast_luau.1.to_bits(), ref_luau.1.to_bits(), "{phase}: Luau work clock mismatch for {selector:?}");
            }
        };

        check_all("initial");

        // Mutate between queries on the same cached Query objects and Luau selector cache (no stale cross-call state)
        run_luau(&lua, &engine, r#"local p = Instance.new("Part"); p.Name = "Added"; p.Parent = _G.DiffM3"#);
        check_all("after_add");
        run_luau(&lua, &engine, r#"game:GetService("CollectionService"):AddTag(_G.DiffM3, "T2")"#);
        check_all("after_add_tag");
        run_luau(&lua, &engine, r#"game:GetService("CollectionService"):RemoveTag(_G.DiffP1, "T1"); _G.DiffP1.Name = "Renamed""#);
        check_all("after_rename_untag");
        run_luau(&lua, &engine, r#"_G.DiffF2.Parent = _G.DiffM2"#);
        check_all("after_reparent");
        run_luau(&lua, &engine, r#"_G.DiffP1:Destroy()"#);
        check_all("after_destroy");

        // Unparented root, empty root, and outside-root Query::matches edge cases
        let empty_root = make_child(&engine, "Model", "EmptyUnparented", engine.world().workspace);
        engine.state.borrow_mut().dom.detach(empty_root);
        let q_unp = Query::parse("Part:not(Model > Part), Model:has(Part)").unwrap();
        assert!(q_unp.descendants(&lua, &engine, empty_root).unwrap().is_empty());
        let child_part = make_child(&engine, "Part", "OnlyChild", empty_root);
        let (fast_unp, _) = with_visits(false, || q_unp.descendants(&lua, &engine, empty_root).unwrap());
        let (ref_unp, _) = with_visits(true, || q_unp.descendants(&lua, &engine, empty_root).unwrap());
        assert_eq!(fast_unp, ref_unp);
        assert!(fast_unp.is_empty()); // excluded because parent is Model (unparented root)
        let q_has_part = Query::parse("Model:has(Part)").unwrap();
        assert!(!q_has_part.matches(&lua, &engine, root, empty_root).unwrap());
        assert!(!q_has_part.matches(&lua, &engine, root, child_part).unwrap());
        let outer = engine.state.borrow().dom.find_child(engine.world().workspace, b"OuterModel").unwrap();
        assert!(!q_has_part.matches(&lua, &engine, root, outer).unwrap());
    }

    /// Seeded differential fuzzing over random tree shapes, classes, names, and tags.
    #[test]
    fn has_queries_match_reference_on_random_trees() {
        let (lua, engine) = start_test_engine();
        let ws = engine.world().workspace;
        let classes = ["Folder", "Model", "Part", "MeshPart", "Frame", "TextLabel"];
        let names = ["Alpha", "Beta", "Gamma", "Target", "Skip"];
        let tags = ["T1", "T2", "T3"];
        let selectors: Vec<(&str, Query)> = [
            "Folder:has(Part)",
            "Model:has(> BasePart)",
            "Folder:has(Model > BasePart)",
            "Folder:has(> Model > Part)",
            "Folder:has(Model >> TextLabel)",
            "Folder:has(Folder:has(Part))",
            "Folder:has(Model:has(> Frame))",
            "Model:not(:has(Part))",
            "Model:has(Part:not(#Skip))",
            "Folder:has(Model:not(:has(.T2)))",
            "Model:has(> Part, Folder > MeshPart, .T3)",
            "Model:has(Part):has(.T1):not(:has(.T2))",
            "Model:has(Part), Folder:has(.T1), Model:has(Part)",
            "> Folder:has(Part)",
            "Folder > Model:has(> Part)",
            "Folder >> Model:has(Part)",
            "Model:has(Part:not(Model > Part))",
            "Folder:has(Part:not(Workspace >> Part))",
            "Frame:has(TextLabel:not(#Alpha))",
            ":has(> .T1)",
        ]
        .into_iter()
        .map(|s| (s, Query::parse(s).unwrap()))
        .collect();

        let mut seed: u64 = 0x5EED_CAFE_1234_5678;
        let mut next_u64 = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            seed
        };

        for trial in 0..16 {
            let root = make_child(&engine, classes[(next_u64() as usize) % classes.len()], &format!("RandRoot{trial}"), ws);
            let mut nodes = vec![root];
            let count = 20 + ((next_u64() as usize) % 50);
            for i in 0..count {
                // Mix deep chains and wide fanouts across trials
                let parent = if trial % 3 == 0 && nodes.len() > 1 && (next_u64() % 4 != 0) {
                    *nodes.last().unwrap()
                } else {
                    nodes[(next_u64() as usize) % nodes.len()]
                };
                let class = classes[(next_u64() as usize) % classes.len()];
                let name = names[(next_u64() as usize) % names.len()];
                let id = make_child(&engine, class, name, parent);
                if next_u64() % 3 == 0 {
                    let tag = tags[(next_u64() as usize) % tags.len()];
                    let mut state = engine.state.borrow_mut();
                    state.dom.at_mut(id).cold_mut().tags.push(crate::value::Str::from(tag));
                }
                if i % 5 == 0 && next_u64() % 2 == 0 {
                    let tag = tags[(next_u64() as usize) % tags.len()];
                    let mut state = engine.state.borrow_mut();
                    let held = &mut state.dom.at_mut(id).cold_mut().tags;
                    if !held.iter().any(|t| t.as_bytes() == tag.as_bytes()) {
                        held.push(crate::value::Str::from(tag));
                    }
                }
                nodes.push(id);
            }

            for (text, query) in &selectors {
                let (fast, _) = with_visits(false, || query.descendants(&lua, &engine, root).unwrap());
                let (reference, _) = with_visits(true, || query.descendants(&lua, &engine, root).unwrap());
                assert_eq!(fast, reference, "trial {trial} descendants mismatch for {text:?}");
                for &id in &nodes[1..] {
                    let (m_fast, _) = with_visits(false, || query.matches(&lua, &engine, root, id).unwrap());
                    let (m_ref, _) = with_visits(true, || query.matches(&lua, &engine, root, id).unwrap());
                    assert_eq!(m_fast, m_ref, "trial {trial} matches mismatch for {text:?}");
                }
            }
            engine.state.borrow_mut().dom.detach(root);
        }
    }

    /// Deep trees must never overflow the call stack during bottom-up :has(), multi-step :not(), or Query::matches.
    #[test]
    fn has_queries_are_stack_safe_on_deep_chains() {
        let (lua, engine) = start_test_engine();
        let ws = engine.world().workspace;
        let root = make_child(&engine, "Folder", "StackSafeRoot", ws);
        let mut cur = root;
        let mut first = root;
        for i in 0..6000 {
            cur = make_child(&engine, "Folder", &format!("D{i}"), cur);
            if i == 0 {
                first = cur;
            }
        }
        make_child(&engine, "Part", "BottomPart", cur);

        let q3 = Query::parse("Folder:has(Folder:has(Folder:has(Part)))").unwrap();
        let found3 = q3.descendants(&lua, &engine, root).unwrap();
        assert_eq!(found3.len(), 5998);
        assert!(q3.matches(&lua, &engine, root, first).unwrap());

        let q_not_has = Query::parse("Folder:not(:has(Part))").unwrap();
        assert!(q_not_has.descendants(&lua, &engine, root).unwrap().is_empty());

        let q_not_ws = Query::parse("Folder:has(Part:not(Workspace >> Part))").unwrap();
        assert!(q_not_ws.descendants(&lua, &engine, root).unwrap().is_empty());
    }

    /// CollectionService:CreateCollection uses query::collect_once and query::matches with :has() selectors.
    #[test]
    fn collection_service_works_with_has_selectors() {
        let (lua, engine) = start_test_engine();
        run_luau(
            &lua,
            &engine,
            r#"
            local CS = game:GetService("CollectionService")
            local Root = Instance.new("Folder")
            Root.Parent = workspace
            local M1 = Instance.new("Model"); M1.Name = "M1"; M1.Parent = Root
            local M2 = Instance.new("Model"); M2.Name = "M2"; M2.Parent = Root
            local Sub = Instance.new("Folder"); Sub.Parent = M2
            Instance.new("Part").Parent = M1
            Instance.new("Part").Parent = Sub

            local Col = CS:CreateCollection("Model:has(> Part)", Root)
            assert(Col:GetCount() == 1, "expected 1 direct-child match, got " .. tostring(Col:GetCount()))
            local M3 = Instance.new("Model"); M3.Name = "M3"
            Instance.new("Part").Parent = M3
            M3.Parent = Root
            _G.Col = Col
            _G.Root = Root
            "#,
        );
        crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step");
        run_luau(
            &lua,
            &engine,
            r#"
            assert(_G.Col:GetCount() == 2, "expected 2 after M3 attached, got " .. tostring(_G.Col:GetCount()))
            assert(#_G.Root:QueryDescendants("Model:has(> Part)") == 2)
            "#,
        );
    }
}
