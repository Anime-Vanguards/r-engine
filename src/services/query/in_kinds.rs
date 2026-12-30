//! What the crate `kinds` has of `services::query`, which itself is in `services`

use crate::ClassId;
use std::sync::OnceLock;

#[derive(Debug)]
#[doc(hidden)]
pub struct ClassFilter {
    #[doc(hidden)]
    pub name: String,
    /// First resolved `(reflection.unique(), class_id)`, misses included; other reflections fall back to `class_id`.
    #[doc(hidden)]
    pub resolved: OnceLock<(u64, Option<ClassId>)>,
}

#[derive(Debug, Default)]
#[doc(hidden)]
pub struct Compound {
    /// Every class filter must hold (a space between filters does not start a new step: "Part Part" is one)
    #[doc(hidden)]
    pub classes: Vec<ClassFilter>,
    #[doc(hidden)]
    pub names: Vec<String>,
    #[doc(hidden)]
    pub tags: Vec<String>,
    #[doc(hidden)]
    pub properties: Vec<(String, bool, Option<String>)>,
    #[doc(hidden)]
    pub not: Vec<Vec<Selector>>,
    #[doc(hidden)]
    pub has: Vec<Vec<Selector>>,
}

#[derive(Debug)]
#[doc(hidden)]
pub struct Step {
    #[doc(hidden)]
    pub child_only: bool,
    #[doc(hidden)]
    pub compound: Compound,
}

#[derive(Debug)]
#[doc(hidden)]
pub struct Selector {
    #[doc(hidden)]
    pub steps: Vec<Step>,
    /// The most steps a match of it is in at once: it goes from the last step to the first, and from a step into the lists nested
    /// there. For one with no nested list, its steps.
    #[doc(hidden)]
    pub reach: usize,
}

/// The most steps a match of a selector may be in at once ([`Selector::reach`]; r-engine's own limit, a style selector's segments'
/// too: styles/selector.rs)
#[doc(hidden)]
pub const MAX_STEPS: usize = 256;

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
