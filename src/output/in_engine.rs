//! What the crate `engine` has of `output`, which itself is in `base`

use super::*;
use rustc_hash::FxHashMap;

#[derive(Default, Debug)]
pub struct Output {
    pub entries: Vec<Entry>,
    /// Only labelled missing lines have an entry here. Keep the public Entry struct unchanged.
    labels: FxHashMap<usize, String>,
    pub verbose: bool,
    /// `Class.Member` of unemulated members scripts used, with use counts (first-use order)
    pub missing: Vec<(String, u64)>,
    /// Beside each of `missing`: where a script first used it (`<chunk>:<line>`, the chunk the script's path in the
    /// DataModel; none when no script's Luau was running) and the virtual time it did
    pub missing_first: Vec<(Option<String>, f64)>,
    missing_index: FxHashMap<String, usize>,
    /// Where lines go instead of `entries` while one is set ([`Output::spool`])
    spool: Option<Box<Spool>>,
    /// A script printed a line that is exactly [`DONE`]: `r-engine run` / `r-engine record` stop at the end of the frame
    pub done: bool,
    /// A loopback run's side: its lines carry it ([`Entry::side`])
    pub side: Option<&'static str>,
    /// A loopback session's client of several: its lines carry its player's user id ([`Entry::user_id`])
    pub user_id: Option<i64>,
    /// A loopback session's server of several clients: its verbose lines say `[server]`, as each client's say `[client <userId>]`
    pub several: bool,
    /// A loopback run's server: its lines go to the client's list, which holds both sides' in the order written
    pub forward: Option<std::rc::Weak<crate::Engine>>,
    /// Optional per-run byte cap on collected output (used by `--batch` jobs so a runaway printing probe cannot
    /// exhaust memory or exceed the batch stdout buffer; matches one-shot `maxBuffer = 256 MiB`).
    byte_cap: Option<usize>,
    /// Approximate serialized bytes accumulated in `entries` so far.
    bytes_used: usize,
    /// True once `bytes_used` exceeded `byte_cap`.
    pub cap_exceeded: bool,
    /// A loopback client whose server steps on a thread of its own: the lines it writes during a frame, kept until the server's
    /// lines of that frame went in before them ([`Output::hold`], [`Output::release`])
    held: Option<Vec<(Entry, Option<String>)>>,
    /// A loopback server on a thread of its own: how many of its lines are its own, written before it was linked, which stay here as an
    /// unlinked server's do ([`Output::take_lines`])
    own_lines: usize,
}

impl Output {
    pub fn add(&mut self, kind: &'static str, message: String, trace: Option<String>, time: f64) {
        if kind == "print" && message == DONE {
            self.done = true;
        }
        if self.verbose {
            let prefix = if kind == "print" { String::new() } else { format!("[{kind}] ") };
            // (a session of several clients: whose line it is)
            let who = match (self.user_id, self.several) {
                (Some(id), _) => format!("[client {id}] "),
                (None, true) => "[server] ".into(),
                (None, false) => String::new(),
            };
            diagnostic(&format!("{who}{prefix}{message}"));
            if let (Some(trace), "error") = (&trace, kind) {
                diagnostic(trace);
            }
        }
        self.deliver(Entry { kind, message, time, trace, side: self.side, user_id: self.user_id }, None);
    }

    /// Keeps a line: in a loopback server's (and a session's other client's), in the first client's list
    fn deliver(&mut self, entry: Entry, label: Option<String>) {
        if let Some(client) = self.forward.as_ref().and_then(std::rc::Weak::upgrade) {
            // (the client's own list is never borrowed while the server runs: the pair steps one side at a time)
            if let Ok(mut state) = client.state.try_borrow_mut() {
                state.output.push(entry, label);
                // (the cap is that list's: the writer stops at it too, whose own VM the caller of `add` or `missing` ends)
                self.cap_exceeded |= state.output.cap_exceeded;
                return;
            }
        }
        self.push(entry, label);
    }

    /// Caps approximate output bytes kept in memory; once exceeded, further lines are dropped and [`Self::cap_exceeded`] is set.
    pub fn set_byte_cap(&mut self, cap: usize) {
        self.byte_cap = Some(cap);
    }

    /// A loopback client's frame begins beside its server's on another thread: its lines are kept back until [`Output::release`]
    #[doc(hidden)]
    pub fn hold(&mut self) {
        self.held.get_or_insert_with(Vec::new);
    }

    /// The frame ended: `first` (its server's lines of the frame, written before the client's as when the server steps first) go
    /// into the list, then the lines kept back
    #[doc(hidden)]
    pub fn release(&mut self, first: Vec<Entry>) {
        self.release_with_labels(first, Vec::new());
    }

    pub(crate) fn release_with_labels(&mut self, first: Vec<Entry>, labels: Vec<Option<String>>) {
        let held = self.held.take().unwrap_or_default();
        let mut labels = labels.into_iter();
        for entry in first {
            let label = if entry.kind == MISSING { labels.next().flatten() } else { None };
            self.push(entry, label);
        }
        for (entry, label) in held {
            self.push(entry, label);
        }
    }

    /// A loopback server on a thread of its own: the lines it kept since the last take, for its client's list (not those it wrote
    /// before it was linked: [`Output::keep_own_lines`])
    pub(crate) fn take_lines(&mut self) -> (Vec<Entry>, Vec<Option<String>>) {
        let from = self.own_lines.min(self.entries.len());
        let lines = self.entries.split_off(from);
        let labels = lines.iter().enumerate().filter(|(_, entry)| entry.kind == MISSING).map(|(i, _)| self.labels.remove(&(from + i))).collect();
        (lines, labels)
    }

    /// A loopback server on a thread of its own is linked: the lines it wrote so far stay here, as a server on its client's thread
    /// keeps the lines it wrote before its link (its later ones go to the client's list)
    #[doc(hidden)]
    pub fn keep_own_lines(&mut self) {
        self.own_lines = self.entries.len();
    }

    /// Keeps a line written (a loopback server's, forwarded: its `done` counts here too)
    fn push(&mut self, entry: Entry, label: Option<String>) {
        if let Some(held) = &mut self.held {
            held.push((entry, label));
            return;
        }
        if entry.kind == "print" && entry.message == DONE {
            self.done = true;
        }
        if let Some(cap) = self.byte_cap {
            let approx = entry.message.len().saturating_add(entry.trace.as_ref().map_or(0, String::len)).saturating_add(64);
            let approx = approx.saturating_add(label.as_ref().map_or(0, |s| s.len().saturating_add(11)));
            self.bytes_used = self.bytes_used.saturating_add(approx);
            if self.bytes_used > cap {
                self.cap_exceeded = true;
                return;
            }
        }
        match &mut self.spool {
            Some(spool) => spool.write_with_label(&entry, label.as_deref()),
            None => {
                if let Some(label) = label {
                    self.labels.insert(self.entries.len(), label);
                }
                self.entries.push(entry);
            }
        }
    }

    /// The lines kept in memory with their optional harness labels.
    pub fn lines(&self) -> impl Iterator<Item = (&Entry, Option<&str>)> {
        self.entries.iter().enumerate().map(|(i, entry)| (entry, self.labels.get(&i).map(String::as_str)))
    }

    /// From now on, lines (and those kept so far) are written to a temporary file as `r-engine run` prints
    /// them ([`Entry::json`]) instead of kept in `entries`, and [`Output::take_spool`] returns them.
    /// False (and lines kept as before) when no temporary file can be made.
    pub fn spool(&mut self) -> bool {
        self.start_spool(SpoolFormat::Labelled(run_line_with_label), b",")
    }

    /// [`Output::spool`] with each line written by `format`, `separator` between two (`r-engine record`'s
    /// events.json holds them otherwise).
    pub fn spool_as(&mut self, format: LineFormat, separator: &'static [u8]) -> bool {
        self.start_spool(SpoolFormat::Custom(format), separator)
    }

    #[doc(hidden)]
    pub fn start_spool(&mut self, format: SpoolFormat, separator: &'static [u8]) -> bool {
        if self.spool.is_none() {
            self.spool = Spool::with_format(format, separator).map(Box::new);
            if let Some(spool) = &mut self.spool {
                for (i, entry) in self.entries.drain(..).enumerate() {
                    spool.write_with_label(&entry, self.labels.get(&i).map(String::as_str));
                }
                self.labels.clear();
            }
        }
        self.spool.is_some()
    }

    /// The lines written since [`Output::spool`]; lines are kept in `entries` again from now on.
    pub fn take_spool(&mut self) -> Option<Box<Spool>> {
        self.spool.take()
    }

    /// Output.Missing: an unemulated member was used, at virtual time `time`. Its first use writes a line of kind `missing`
    /// (`<Class.Member> is not emulated`, its trace where the script used it: `at`, asked only for a line); every use counts.
    /// With `each` (`--unemulated error`) every use writes its own line, in order with the rest of the output, so a reader
    /// can tell which part of a run made a use whose error a script caught. These lines have no bound of their own: a reader
    /// needs every one. Like printed lines they count towards a run's byte cap, if it has one ([`Output::set_byte_cap`]), and
    /// a run that passes it fails, so no run that succeeds is short of a line.
    /// Hosts call [`crate::Engine::missing`], which finds the script's position. The line is not one a script logged:
    /// LogService (MessageOut, GetLogHistory) never gets it.
    pub fn missing(&mut self, class: &str, member: &str, time: f64, raises: bool, each: bool, at: impl FnOnce() -> Option<String>) {
        self.missing_with_label(class, member, time, raises, each, || (at(), None));
    }

    pub(crate) fn missing_with_label(&mut self, class: &str, member: &str, time: f64, raises: bool, each: bool, origin: impl FnOnce() -> (Option<String>, Option<String>)) {
        let key = format!("{class}.{member}");
        let known = self.missing_index.get(&key).copied();
        if let Some(index) = known {
            self.missing[index].1 += 1;
            if !each {
                return;
            }
        }
        if self.verbose {
            diagnostic(&format!("[stub] {key} is not emulated; {}", if raises { "raised" } else { "returned nil" }));
        }
        let (at, label) = origin();
        let message = format!("{key} is not emulated");
        if known.is_none() {
            self.missing_index.insert(key.clone(), self.missing.len());
            self.missing_first.push((at.clone(), time));
            self.missing.push((key, 1));
        }
        // (the verbose line above stands for it: hosts' recorded verbose output keeps that one)
        self.deliver(Entry { kind: MISSING, message, time, trace: at, side: self.side, user_id: self.user_id }, label);
    }

    /// The unemulated members used, as `r-engine run` and `r-engine record` summaries list them ([`unemulated`]).
    pub fn unemulated(&self) -> Vec<Unemulated> {
        self.missing.iter().zip(&self.missing_first).map(|((member, count), (at, time))| Unemulated { member: member.clone(), count: *count, first: at.clone(), time: *time }).collect()
    }
}
