//! A Rojo project's `globIgnorePaths`: what a mount of the project leaves out, as `rojo build` 7.6.1 leaves it out (measured
//! against its builds of 100 projects over one tree, 12 of which Rojo refuses beside a project of each kind inside a mounted
//! folder; tests.rs `rojo_glob_ignore_paths_leave_out_what_rojo_leaves_out`):
//!
//! - A glob is matched with the path of each entry a directory lists, a file or a folder, from the project file's folder on
//!   (`src/a.luau`): an entry that matches makes nothing, nor does anything below it. `src/dir` leaves the folder out;
//!   `src/dir/**` and `**/dir/**` leave out what is in it and keep the folder, empty.
//! - Only listed entries are asked about. What Rojo opens by path is still read: a `$path`'s own target (a file or a folder), a
//!   directory's init files, `init.meta.json` and `default.project.json`, and the meta file beside a file.
//! - A project inside the project (a directory's `default.project.json`, a `*.project.json` beside other files or named by a
//!   `$path`) is matched by the outer project's globs and by its own, its own from its own folder on; its globs end with it.
//! - The path is the one Rojo walks, as the `$path`s spell it: `../shared/a.luau` below `"$path": "../shared"`, `src/./a.luau`
//!   below `"src/."`; a `./` in front is dropped. A path that does not start with the project's folder (an absolute `$path`
//!   outside it) is matched by none of its globs.

use std::{path::Path, rc::Rc, sync::Arc};

/// The globs of a project file's `globIgnorePaths` (`list`: its strings, None when it is not a list of strings), or why Rojo
/// refuses the project
pub(crate) fn globs(list: Option<Vec<&str>>) -> Result<Vec<Arc<Glob>>, String> {
    let list = list.ok_or("globIgnorePaths: not a list of strings")?;
    list.into_iter().map(|pattern| Glob::new(pattern).map(Arc::new).map_err(|reason| format!("globIgnorePaths: error parsing glob '{pattern}': {reason}"))).collect()
}

/// [`globs`] of a project file read as JSON; none when it names none
pub(crate) fn project_globs(project: &serde_json::Value) -> Result<Vec<Arc<Glob>>, String> {
    let mut rules = match project.get("globIgnorePaths") {
        Some(list) => globs(list.as_array().and_then(|list| list.iter().map(serde_json::Value::as_str).collect())),
        None => Ok(Vec::new()),
    }?;
    if let Some(list) = project.get("syncRules") {
        for item in list.as_array().ok_or(NO_RULES)? {
            rules.push(sync_rule(|key| item.get(key).filter(|value| !value.is_null()).map(serde_json::Value::as_str))?);
        }
    }
    Ok(rules)
}

/// Why Rojo refuses a project whose `syncRules` is no array
pub(crate) const NO_RULES: &str = "syncRules: not a list of rules";

/// What a rule's `use` can name (Rojo's `Middleware`, src/snapshot_middleware/mod.rs, 7.6.1 and 7.7.0)
const USES: [&str; 18] = [
    "csv", "jsonModel", "json", "serverScript", "clientScript", "moduleScript", "pluginScript", "legacyClientScript", "legacyServerScript", "runContextServerScript", "runContextClientScript", "project", "rbxm", "rbxmx", "toml",
    "text", "yaml", "ignore",
];

/// A custom rule follows the same project-relative paths as an ignore glob. Only dispatch
/// JSONC files through it, leaving the mount of older projects unchanged.
#[derive(Clone, Debug, PartialEq)]
#[doc(hidden)]
pub struct SyncRule {
    #[doc(hidden)]
    pub kind: String,
    #[doc(hidden)]
    pub suffix: Option<String>,
    exclude: Option<Glob>,
}

/// One entry of a project's `syncRules`, or why Rojo refuses the project: `pattern` and `use` are needed, both globs have to parse and
/// `use` has to name a middleware. `get`: a key's value, None when it is absent or null, Some(None) when it is no string.
pub(crate) fn sync_rule<'a>(get: impl Fn(&str) -> Option<Option<&'a str>>) -> Result<Arc<Glob>, String> {
    let text = |key: &str| match get(key) {
        Some(None) => Err(format!("syncRules: {key} is not a string")),
        Some(text) => Ok(text),
        None => Ok(None),
    };
    let needed = |key: &str| text(key)?.ok_or_else(|| format!("syncRules: a rule without {key}"));
    let glob = |pattern: &str| Glob::new(pattern).map_err(|reason| format!("syncRules: error parsing glob '{pattern}': {reason}"));
    let mut rule = glob(needed("pattern")?)?;
    let kind = needed("use")?;
    if !USES.contains(&kind) {
        return Err(format!("syncRules: unknown use '{kind}', expected one of {}", USES.join(", ")));
    }
    rule.sync = Some(Box::new(SyncRule { kind: kind.to_owned(), suffix: text("suffix")?.map(str::to_owned), exclude: text("exclude")?.map(glob).transpose()? }));
    Ok(Arc::new(rule))
}

/// A glob as a mount meets it below one folder
#[derive(Clone, Debug, PartialEq)]
#[doc(hidden)]
pub struct IgnoreRule {
    #[doc(hidden)]
    pub glob: Arc<Glob>,
    /// The folder's path on disk, `/`-separated
    #[doc(hidden)]
    pub root: String,
    /// The folder's path from the project file's folder on, up to the separator before a name: "", "src/", "../shared/"
    #[doc(hidden)]
    pub prefix: String,
}

impl IgnoreRule {
    #[doc(hidden)]
    pub fn is_sync(&self) -> bool {
        self.glob.sync.is_some()
    }

    #[doc(hidden)]
    pub fn sync(&self, path: &str) -> Option<&SyncRule> {
        let rule = self.glob.sync.as_deref()?;
        let relative = format!("{}{}", self.prefix, path.strip_prefix(&self.root)?.trim_start_matches('/'));
        (self.glob.matches(relative.as_bytes()) && !rule.exclude.as_ref().is_some_and(|exclude| exclude.matches(relative.as_bytes()))).then_some(rule)
    }

    /// The rule of `glob` in the folder of its project file
    #[doc(hidden)]
    pub fn of_project(glob: Arc<Glob>, folder: &str) -> IgnoreRule {
        IgnoreRule { glob, root: folder.to_string(), prefix: String::new() }
    }

    /// The rule of `glob`, whose project file's folder is `base`, below the folder Rojo reaches as `folder` (the project files'
    /// own spelling); None below a folder whose path does not start with `base`
    #[doc(hidden)]
    pub fn spelled(glob: Arc<Glob>, base: &Path, folder: &Path) -> Option<IgnoreRule> {
        let entry = folder.join("x");
        let prefix = up_to_name(entry.strip_prefix(base).ok()?);
        Some(IgnoreRule { glob, root: String::new(), prefix })
    }

    /// The rule as it is where its folder is at `root`
    #[doc(hidden)]
    pub fn at(mut self, root: &str) -> IgnoreRule {
        self.root = root.to_string();
        self
    }

    /// Whether `directory` sits at or below this rule's `root`
    #[inline]
    fn matches_directory(&self, directory: &str) -> bool {
        match directory.strip_prefix(self.root.as_str()) {
            Some("") => true,
            Some(rest) => rest.starts_with('/'),
            None => false,
        }
    }

    /// The path of `directory` from the project file's folder on, as [`IgnoreRule::prefix`] spells it
    #[doc(hidden)]
    pub fn prefix_of(&self, directory: &str) -> Option<String> {
        match directory.strip_prefix(self.root.as_str())? {
            "" => Some(self.prefix.clone()),
            rest => rest.strip_prefix('/').map(|rest| format!("{}{rest}/", self.prefix)),
        }
    }
}

/// `rules` as they are below folder `target`, which a project file in `folder` reaches by the relative `$path` `path`
#[doc(hidden)]
pub fn along(rules: &[IgnoreRule], folder: &str, path: &Path, target: &str) -> Rc<[IgnoreRule]> {
    rules
        .iter()
        .filter_map(|rule| {
            let before = rule.prefix_of(folder)?;
            let mut prefix = up_to_name(&Path::new(&before).join(path).join("x"));
            // (what is in front of a path that starts at the base is not part of it: Path::strip_prefix)
            while before.is_empty() && prefix.starts_with("./") {
                prefix.drain(..2);
            }
            Some(IgnoreRule { glob: rule.glob.clone(), root: target.to_string(), prefix })
        })
        .collect()
}

/// The text of `entry`, a path whose last name is one character, up to that name, as globset matches a path
fn up_to_name(entry: &Path) -> String {
    let mut text = entry.to_string_lossy().into_owned();
    text.pop();
    if cfg!(windows) { text.replace('\\', "/") } else { text }
}

/// One rule specialized for entries of a single directory (avoiding prefix string allocation and
/// concatenation whenever the glob only inspects the entry name or can be pruned against the prefix)
enum DirRule<'a> {
    /// Entry name ends with `bytes` (`*.luau`, `**/*.spec.luau` with no `/` in suffix)
    EntrySuffix(&'a [u8]),
    /// Entry name equals `bytes` (`**/README.md` with no `/`, or exact path matching directory prefix)
    EntryExact(&'a [u8]),
    /// General path check: appends entry onto `path[..length]` and runs `glob.matches_with`
    Full(&'a Glob, String, usize),
}

/// Reusable scratch buffers for Tier-3 general NFA matching (zero per-call heap allocations)
#[derive(Default)]
#[doc(hidden)]
pub struct MatchScratch {
    now: Vec<usize>,
    next: Vec<usize>,
    seen: Vec<usize>,
    waiting: Vec<usize>,
}

/// Which entries of one directory its rules leave out
#[doc(hidden)]
pub struct LeftOut<'a> {
    /// True when at least one rule already matches every entry in this directory (`**`, `src/dir/**`, `**/dir/**`)
    always: bool,
    /// Specialized rules that can still match entries of this directory
    rules: Vec<DirRule<'a>>,
    /// Reusable scratch for large general NFA patterns (`steps.len() >= 64`)
    scratch: MatchScratch,
}

impl<'a> LeftOut<'a> {
    #[doc(hidden)]
    pub fn new(rules: &'a [IgnoreRule], directory: &str) -> LeftOut<'a> {
        let mut dir_rules = Vec::with_capacity(rules.len());
        for rule in rules.iter().filter(|rule| !rule.is_sync()) {
            match &rule.glob.compiled {
                Compiled::Any => {
                    if rule.matches_directory(directory) {
                        return LeftOut { always: true, rules: Vec::new(), scratch: MatchScratch::default() };
                    }
                }
                Compiled::Suffix { bytes, entry_only: true } => {
                    if rule.matches_directory(directory) {
                        dir_rules.push(DirRule::EntrySuffix(bytes));
                    }
                }
                Compiled::FolderExact { bytes, entry_only: true } => {
                    if rule.matches_directory(directory) {
                        dir_rules.push(DirRule::EntryExact(bytes));
                    }
                }
                _ => {
                    let Some(prefix) = rule.prefix_of(directory) else { continue };
                    let prefix_bytes = prefix.as_bytes();
                    match &rule.glob.compiled {
                        Compiled::Prefix(p) => {
                            if prefix_bytes.starts_with(p) {
                                return LeftOut { always: true, rules: Vec::new(), scratch: MatchScratch::default() };
                            }
                            if prefix_bytes.len() >= p.len() {
                                continue;
                            }
                            let length = prefix.len();
                            dir_rules.push(DirRule::Full(&rule.glob, prefix, length));
                        }
                        Compiled::FolderPrefix(p) => {
                            if matches_folder_prefix(p, prefix_bytes) {
                                return LeftOut { always: true, rules: Vec::new(), scratch: MatchScratch::default() };
                            }
                            let length = prefix.len();
                            dir_rules.push(DirRule::Full(&rule.glob, prefix, length));
                        }
                        Compiled::Exact(lit) => {
                            let Some(rest) = lit.strip_prefix(prefix_bytes) else { continue };
                            if !rest.contains(&b'/') {
                                dir_rules.push(DirRule::EntryExact(rest));
                            }
                        }
                        Compiled::PrefixSuffix { prefix: p, .. } => {
                            let common = prefix_bytes.len().min(p.len());
                            if prefix_bytes[..common] != p[..common] {
                                continue;
                            }
                            let length = prefix.len();
                            dir_rules.push(DirRule::Full(&rule.glob, prefix, length));
                        }
                        _ => {
                            let length = prefix.len();
                            dir_rules.push(DirRule::Full(&rule.glob, prefix, length));
                        }
                    }
                }
            }
        }
        LeftOut { always: false, rules: dir_rules, scratch: MatchScratch::default() }
    }

    #[inline]
    #[doc(hidden)]
    pub fn has(&mut self, entry: &str) -> bool {
        if self.always {
            return true;
        }
        let entry_bytes = entry.as_bytes();
        let scratch = &mut self.scratch;
        for rule in &mut self.rules {
            let matched = match rule {
                DirRule::EntrySuffix(suffix) => entry_bytes.ends_with(suffix),
                DirRule::EntryExact(exact) => entry_bytes == *exact,
                DirRule::Full(glob, path, length) => {
                    path.truncate(*length);
                    path.push_str(entry);
                    glob.matches_with(path.as_bytes(), scratch)
                }
            };
            if matched {
                return true;
            }
        }
        false
    }
}

/// A glob as Rojo 7.6.1 reads one: globset 0.4.14's `Glob::new`, matched with a whole path, byte by byte. `?` is any byte, `*`
/// any bytes (`/` too), `**` between separators (`a/**/b`, `**/b`) any folders, `/**` at the end what is below, `[a-c]` and
/// `[!a-c]` (`[^a-c]`) one byte, `{a,b}` either. On Windows `\` is `/`; elsewhere it escapes the character after it.
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Glob {
    pattern: String,
    #[doc(hidden)]
    pub compiled: Compiled,
    pub(crate) sync: Option<Box<SyncRule>>,
}

/// Compiled matcher for a [`Glob`], semantically identical to its Thompson NFA (`emit`).
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum Compiled {
    /// Matches every path (`**`, `*`)
    Any,
    /// Exact byte sequence (`src/dir`)
    Exact(Box<[u8]>),
    /// Ends with `bytes` (`*.luau`, `**/*.spec.luau`); `entry_only` when `bytes` contains no `/`
    Suffix { bytes: Box<[u8]>, entry_only: bool },
    /// Starts with `bytes` (`src/*`, `src/dir/**`)
    Prefix(Box<[u8]>),
    /// Starts with `prefix` and ends with `suffix` (`src/*.luau`, `a**b`)
    PrefixSuffix { prefix: Box<[u8]>, suffix: Box<[u8]> },
    /// `(?:|.*/)<bytes>` (`**/README.md`); `entry_only` when `bytes` contains no `/`
    FolderExact { bytes: Box<[u8]>, entry_only: bool },
    /// `(?:|.*/)<bytes>.*` (`**/dir/**`)
    FolderPrefix(Box<[u8]>),
    /// Zero-allocation bitset NFA for general patterns with fewer than 64 steps
    Bits { steps: Box<[Step]>, eps: Box<[u64]>, start: u64, end_bit: u64 },
    /// General Thompson NFA for patterns with 64 or more steps
    Nfa(Box<[Step]>),
}

impl PartialEq for Glob {
    fn eq(&self, other: &Glob) -> bool {
        self.pattern == other.pattern && self.sync == other.sync
    }
}

/// One step of a glob's matcher: what it takes, or where it goes on
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum Step {
    Byte(u8),
    Any,
    Set(Box<[bool; 256]>),
    Jump(usize),
    /// Both ways
    Split(usize, usize),
}

/// A glob's parts (globset's tokens)
#[doc(hidden)]
pub enum Part {
    Literal(char),
    /// `?`
    Any,
    /// `*`
    Star,
    /// `**/` in front
    Folders,
    /// `/**` at the end
    Below,
    /// `/**/`
    Between,
    Class { negated: bool, ranges: Vec<(char, char)> },
    Either(Vec<Vec<Part>>),
}

/// Whether `path` matches `(?:|.*/)<prefix>.*`
#[inline]
fn matches_folder_prefix(prefix: &[u8], path: &[u8]) -> bool {
    if path.len() < prefix.len() {
        return false;
    }
    if path.starts_with(prefix) {
        return true;
    }
    let limit = path.len() - prefix.len();
    let mut at = 0;
    while at < limit {
        if path[at] == b'/' && path[at + 1..].starts_with(prefix) {
            return true;
        }
        at += 1;
    }
    false
}

/// Simplifies literal/star/folders/below patterns into a fast slice matcher when algebraically exact
fn compile_fast(parts: &[Part]) -> Option<Compiled> {
    enum Simple {
        Lit(Vec<u8>),
        Star,
        Folders,
    }
    let mut simple: Vec<Simple> = Vec::new();
    let push_bytes = |simple: &mut Vec<Simple>, bytes: &[u8]| match simple.last_mut() {
        Some(Simple::Lit(lit)) => lit.extend_from_slice(bytes),
        _ => simple.push(Simple::Lit(bytes.to_vec())),
    };
    let push_star = |simple: &mut Vec<Simple>| match simple.last_mut() {
        Some(Simple::Star) => {}
        Some(last @ Simple::Folders) => *last = Simple::Star,
        _ => simple.push(Simple::Star),
    };
    for part in parts {
        match part {
            Part::Literal(c) => {
                let mut buf = [0u8; 4];
                push_bytes(&mut simple, c.encode_utf8(&mut buf).as_bytes());
            }
            Part::Star => push_star(&mut simple),
            Part::Folders => match simple.last() {
                Some(Simple::Star | Simple::Folders) => {}
                _ => simple.push(Simple::Folders),
            },
            Part::Below => {
                push_bytes(&mut simple, b"/");
                push_star(&mut simple);
            }
            Part::Any | Part::Between | Part::Class { .. } | Part::Either(_) => return None,
        }
    }
    match simple.as_mut_slice() {
        [] => Some(Compiled::Exact(Box::new([]))),
        [Simple::Star] | [Simple::Folders] => Some(Compiled::Any),
        [Simple::Lit(b)] => Some(Compiled::Exact(std::mem::take(b).into_boxed_slice())),
        [Simple::Star, Simple::Lit(b)] => {
            let bytes = std::mem::take(b).into_boxed_slice();
            let entry_only = !bytes.contains(&b'/');
            Some(Compiled::Suffix { bytes, entry_only })
        }
        [Simple::Lit(b), Simple::Star] => Some(Compiled::Prefix(std::mem::take(b).into_boxed_slice())),
        [Simple::Lit(p), Simple::Star, Simple::Lit(s)] => Some(Compiled::PrefixSuffix {
            prefix: std::mem::take(p).into_boxed_slice(),
            suffix: std::mem::take(s).into_boxed_slice(),
        }),
        [Simple::Folders, Simple::Lit(b)] => {
            let bytes = std::mem::take(b).into_boxed_slice();
            let entry_only = !bytes.contains(&b'/');
            Some(Compiled::FolderExact { bytes, entry_only })
        }
        [Simple::Folders, Simple::Lit(b), Simple::Star] => Some(Compiled::FolderPrefix(std::mem::take(b).into_boxed_slice())),
        _ => None,
    }
}

/// Compiles `steps` into a bitset NFA (`Compiled::Bits`) when `steps.len() < 64`, else `Compiled::Nfa`
fn compile_nfa(steps: Vec<Step>) -> Compiled {
    let end = steps.len();
    if end >= 64 {
        return Compiled::Nfa(steps.into_boxed_slice());
    }
    let mut eps = vec![0u64; end + 1];
    let mut stack = Vec::new();
    for (start, reached) in eps.iter_mut().enumerate() {
        let mut mask = 0u64;
        let mut visited = 0u64;
        stack.clear();
        let mut cur = Some(start);
        while let Some(step) = cur.or_else(|| stack.pop()) {
            cur = None;
            let bit = 1u64 << step;
            if visited & bit != 0 {
                continue;
            }
            visited |= bit;
            match steps.get(step) {
                Some(Step::Jump(to)) => cur = Some(*to),
                Some(Step::Split(a, b)) => {
                    cur = Some(*a);
                    stack.push(*b);
                }
                _ => mask |= bit,
            }
        }
        *reached = mask;
    }
    let start = eps[0];
    let end_bit = 1u64 << end;
    Compiled::Bits { steps: steps.into_boxed_slice(), eps: eps.into_boxed_slice(), start, end_bit }
}

impl Glob {
    /// Why globset refuses the pattern, in its words
    #[doc(hidden)]
    pub fn new(pattern: &str) -> Result<Glob, String> {
        let mut parser = Parser { open: vec![Vec::new()], chars: pattern.chars().peekable(), last: None, before: None };
        parser.parse()?;
        let parts = match parser.open.len() {
            1 => parser.open.pop().unwrap_or_default(),
            _ => return Err("unclosed alternate group; missing '}' (maybe escape '{' with '[{]'?)".to_string()),
        };
        let compiled = if let Some(fast) = compile_fast(&parts) {
            fast
        } else {
            let mut steps = Vec::new();
            match parts.as_slice() {
                // (the whole glob `**`: everything)
                [Part::Folders] => star(&mut steps),
                parts => emit(parts, &mut steps),
            }
            compile_nfa(steps)
        };
        Ok(Glob { pattern: pattern.to_string(), compiled, sync: None })
    }

    /// Whether the glob matches the whole `path` (every step it can be at is followed at once: no backtracking)
    #[inline]
    #[doc(hidden)]
    pub fn matches(&self, path: &[u8]) -> bool {
        let mut scratch = MatchScratch::default();
        self.matches_with(path, &mut scratch)
    }

    #[inline]
    fn matches_with(&self, path: &[u8], scratch: &mut MatchScratch) -> bool {
        match &self.compiled {
            Compiled::Any => true,
            Compiled::Exact(lit) => path == &**lit,
            Compiled::Suffix { bytes, .. } => path.ends_with(bytes),
            Compiled::Prefix(prefix) => path.starts_with(prefix),
            Compiled::PrefixSuffix { prefix, suffix } => path.len() >= prefix.len() + suffix.len() && path.starts_with(prefix) && path.ends_with(suffix),
            Compiled::FolderExact { bytes, .. } => path == &**bytes || (path.len() > bytes.len() && path.ends_with(bytes) && path[path.len() - bytes.len() - 1] == b'/'),
            Compiled::FolderPrefix(prefix) => matches_folder_prefix(prefix, path),
            Compiled::Bits { steps, eps, start, end_bit } => {
                let mut active = *start;
                for &byte in path {
                    let mut next = 0u64;
                    let mut m = active & !*end_bit;
                    while m != 0 {
                        let s = m.trailing_zeros() as usize;
                        m &= m - 1;
                        let taken = match &steps[s] {
                            Step::Byte(wanted) => *wanted == byte,
                            Step::Any => true,
                            Step::Set(set) => set[byte as usize],
                            _ => false,
                        };
                        if taken {
                            next |= eps[s + 1];
                        }
                    }
                    active = next;
                    if active == 0 {
                        return false;
                    }
                }
                active & *end_bit != 0
            }
            Compiled::Nfa(steps) => matches_nfa(steps, path, scratch),
        }
    }
}

/// Thompson NFA evaluation using reusable scratch buffers (no backtracking, zero per-call allocs after warmup)
#[doc(hidden)]
pub fn matches_nfa(steps: &[Step], path: &[u8], scratch: &mut MatchScratch) -> bool {
    let end = steps.len();
    let need = end + 1;
    scratch.now.clear();
    scratch.next.clear();
    if scratch.seen.len() < need {
        scratch.seen.resize(need, usize::MAX);
    }
    scratch.seen[..need].fill(usize::MAX);
    follow(steps, 0, 0, &mut scratch.now, &mut scratch.seen, &mut scratch.waiting);
    for (index, &byte) in path.iter().enumerate() {
        scratch.next.clear();
        for &step in &scratch.now {
            let taken = match steps.get(step) {
                Some(Step::Byte(wanted)) => *wanted == byte,
                Some(Step::Any) => true,
                Some(Step::Set(set)) => set[byte as usize],
                _ => false,
            };
            if taken {
                follow(steps, step + 1, index + 1, &mut scratch.next, &mut scratch.seen, &mut scratch.waiting);
            }
        }
        std::mem::swap(&mut scratch.now, &mut scratch.next);
        if scratch.now.is_empty() {
            return false;
        }
    }
    scratch.now.contains(&end)
}

/// Adds the steps that take a byte (or the end) `step` is or leads to, each once for the path's `index` (without
/// recursion: a pattern can be longer than any stack)
fn follow(steps: &[Step], step: usize, index: usize, at: &mut Vec<usize>, seen: &mut [usize], waiting: &mut Vec<usize>) {
    waiting.clear();
    let mut next = Some(step);
    while let Some(step) = next.or_else(|| waiting.pop()) {
        next = None;
        if std::mem::replace(&mut seen[step], index) == index {
            continue;
        }
        match steps.get(step) {
            Some(Step::Jump(to)) => next = Some(*to),
            Some(Step::Split(a, b)) => {
                next = Some(*a);
                waiting.push(*b);
            }
            _ => at.push(step),
        }
    }
}

/// `.*`
#[doc(hidden)]
pub fn star(steps: &mut Vec<Step>) {
    let start = steps.len();
    steps.extend([Step::Split(start + 1, start + 3), Step::Any, Step::Jump(start)]);
}

/// `(?:|.*/)`
fn folders(steps: &mut Vec<Step>) {
    let start = steps.len();
    steps.push(Step::Split(0, 0));
    star(steps);
    steps.push(Step::Byte(b'/'));
    steps[start] = Step::Split(start + 1, steps.len());
}

#[doc(hidden)]
pub fn emit(parts: &[Part], steps: &mut Vec<Step>) {
    for part in parts {
        match part {
            Part::Literal(c) => steps.extend(c.encode_utf8(&mut [0; 4]).bytes().map(Step::Byte)),
            Part::Any => steps.push(Step::Any),
            Part::Star => star(steps),
            Part::Folders => folders(steps),
            Part::Below => {
                steps.push(Step::Byte(b'/'));
                star(steps);
            }
            Part::Between => {
                steps.push(Step::Byte(b'/'));
                folders(steps);
            }
            Part::Class { negated, ranges } => {
                let mut set = Box::new([*negated; 256]);
                // (globset writes a class's characters out as their bytes: `[é]` is either byte of é, and a range runs from its
                // first character's last byte to its last character's first)
                for &(first, last) in ranges {
                    let (mut low, mut high) = ([0; 4], [0; 4]);
                    let low = first.encode_utf8(&mut low).as_bytes();
                    let high = last.encode_utf8(&mut high).as_bytes();
                    if first == last {
                        low.iter().for_each(|&byte| set[byte as usize] = !negated);
                        continue;
                    }
                    let (&from, &to) = (&low[low.len() - 1], &high[0]);
                    low[..low.len() - 1].iter().chain(&high[1..]).chain([from..=to].into_iter().flatten().collect::<Vec<u8>>().iter()).for_each(|&byte| set[byte as usize] = !negated);
                }
                steps.push(Step::Set(set));
            }
            Part::Either(groups) => {
                // (an empty one is none: `{,a}` is `a`)
                let groups: Vec<&Vec<Part>> = groups.iter().filter(|group| !group.is_empty()).collect();
                let mut ends = Vec::new();
                for (index, group) in groups.iter().enumerate() {
                    let start = steps.len();
                    if index + 1 < groups.len() {
                        steps.push(Step::Split(0, 0));
                    }
                    emit(group, steps);
                    if index + 1 < groups.len() {
                        ends.push(steps.len());
                        steps.push(Step::Jump(0));
                        steps[start] = Step::Split(start + 1, steps.len());
                    }
                }
                let end = steps.len();
                ends.into_iter().for_each(|jump| steps[jump] = Step::Jump(end));
            }
        }
    }
}

/// globset 0.4.14's reading of a pattern
#[doc(hidden)]
pub struct Parser<'a> {
    /// The parts read so far, then those of each alternative of the group being read
    #[doc(hidden)]
    pub open: Vec<Vec<Part>>,
    #[doc(hidden)]
    pub chars: std::iter::Peekable<std::str::Chars<'a>>,
    /// The character read last, and the one before it
    #[doc(hidden)]
    pub last: Option<char>,
    #[doc(hidden)]
    pub before: Option<char>,
}

impl Parser<'_> {
    fn next(&mut self) -> Option<char> {
        self.before = self.last;
        self.last = self.chars.next();
        self.last
    }

    fn push(&mut self, part: Part) {
        if let Some(parts) = self.open.last_mut() {
            parts.push(part);
        }
    }

    #[doc(hidden)]
    pub fn parse(&mut self) -> Result<(), String> {
        while let Some(c) = self.next() {
            match c {
                '?' => self.push(Part::Any),
                '*' => self.stars(),
                '[' => self.class()?,
                '{' if self.open.len() > 1 => return Err("nested alternate groups are not allowed".to_string()),
                '{' => self.open.push(Vec::new()),
                // (a `}` without a `{` is nothing)
                '}' => {
                    let groups = self.open.split_off(1);
                    self.push(Part::Either(groups));
                }
                ',' if self.open.len() > 1 => self.open.push(Vec::new()),
                '\\' if std::path::is_separator('\\') => self.push(Part::Literal('/')),
                '\\' => match self.next() {
                    Some(c) => self.push(Part::Literal(c)),
                    None => return Err("dangling '\\'".to_string()),
                },
                c => self.push(Part::Literal(c)),
            }
        }
        Ok(())
    }

    fn stars(&mut self) {
        let before = self.before;
        if self.chars.peek() != Some(&'*') {
            return self.push(Part::Star);
        }
        self.next();
        let following = self.chars.peek().copied();
        let first = self.open.last().is_none_or(Vec::is_empty);
        if first && following.is_none_or(std::path::is_separator) {
            self.push(Part::Folders);
            self.next();
            return;
        }
        let in_group = self.open.len() > 1;
        // (`**` not between separators is two `*`)
        if !first && (before.is_some_and(std::path::is_separator) || in_group && matches!(before, Some(',' | '{'))) {
            let end = following.is_none() || in_group && matches!(following, Some(',' | '}'));
            if end || following.is_some_and(std::path::is_separator) {
                // (what is before it is the separator, or a `**/` before that one, which this one adds nothing to)
                if let Some(parts) = self.open.last_mut() {
                    match parts.pop() {
                        Some(part @ (Part::Folders | Part::Below)) => parts.push(part),
                        _ => parts.push(if end { Part::Below } else { Part::Between }),
                    }
                }
                if !in_group || !end {
                    self.next();
                }
                return;
            }
        }
        self.push(Part::Star);
        self.push(Part::Star);
    }

    fn class(&mut self) -> Result<(), String> {
        let negated = matches!(self.chars.peek(), Some('!' | '^'));
        if negated {
            self.next();
        }
        let mut ranges: Vec<(char, char)> = Vec::new();
        let (mut first, mut in_range) = (true, false);
        loop {
            match self.next().ok_or("unclosed character class; missing ']'")? {
                ']' if !first => break,
                '-' if !first && !in_range => in_range = true,
                c if in_range => {
                    in_range = false;
                    if let Some(range) = ranges.last_mut() {
                        range.1 = c;
                        if range.1 < range.0 {
                            return Err(format!("invalid range; '{}' > '{}'", range.0, range.1));
                        }
                    }
                }
                c => ranges.push((c, c)),
            }
            first = false;
        }
        if in_range {
            ranges.push(('-', '-'));
        }
        self.push(Part::Class { negated, ranges });
        Ok(())
    }
}
