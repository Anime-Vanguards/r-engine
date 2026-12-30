//! Captured script output (print / warn / error / engine diagnostics), mirrored to stderr when
//! verbose.

use std::cell::RefCell;



thread_local! {
    static CAPTURED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Writes an engine diagnostic line (verbose script output, mount timings) to stderr, or to this
/// thread's capture while one is open ([`capture`]: `r-engine serve` returns a job's lines to its client).
pub fn diagnostic(line: &str) {
    let captured = CAPTURED.with(|captured| match captured.borrow_mut().as_mut() {
        Some(text) => {
            text.push_str(line);
            text.push('\n');
            true
        }
        None => false,
    });
    if !captured {
        eprintln!("{line}");
    }
}

/// Writes `text`'s lines as [`diagnostic`] writes each (lines captured earlier, replayed).
pub fn replay(text: &str) {
    for line in text.lines() {
        diagnostic(line);
    }
}

/// Captures this thread's diagnostics until [`take_captured`].
pub fn capture() {
    CAPTURED.with(|captured| *captured.borrow_mut() = Some(String::new()));
}

/// The diagnostics captured since [`capture`]; ends the capture.
pub fn take_captured() -> String {
    CAPTURED.with(|captured| captured.borrow_mut().take()).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub kind: &'static str,
    pub message: String,
    /// Virtual time (Scheduler.Now) when it was written
    pub time: f64,
    pub trace: Option<String>,
    /// A loopback run's side that wrote it ("server", "client"); none in every other run
    pub side: Option<&'static str>,
    /// A loopback session of several clients: the user id of the client's player that wrote it (none on the server's lines and
    /// in a run of one client)
    pub user_id: Option<i64>,
}

impl Entry {
    /// The line as `r-engine run` prints it in its `output` array.
    pub fn json(&self) -> serde_json::Value {
        self.json_with_label(None)
    }

    #[doc(hidden)]
    pub fn json_with_label(&self, label: Option<&str>) -> serde_json::Value {
        let mut line = serde_json::json!({ "kind": self.kind, "message": self.message, "time": self.time });
        if let Some(label) = label {
            line["label"] = serde_json::json!(label);
        }
        if let Some(trace) = &self.trace {
            line["trace"] = serde_json::json!(trace);
        }
        if let Some(side) = self.side {
            line["side"] = serde_json::json!(side);
        }
        if let Some(user_id) = self.user_id {
            line["userId"] = serde_json::json!(user_id);
        }
        line
    }
}

/// The line a harness prints to end its run early (record/run.rs).
pub const DONE: &str = "@done";

/// The kind of an [`Output::missing`] line
pub const MISSING: &str = "missing";

/// An unemulated member a run used: how many times, and where and when a script first did ([`Output::missing`])
#[derive(Clone, Debug, PartialEq)]
pub struct Unemulated {
    pub member: String,
    pub count: u64,
    pub first: Option<String>,
    pub time: f64,
}

/// A summary's `unemulated` list from the members each side used (one list; a loopback run's two sides' merged: counts summed,
/// the earlier first use kept): `{member, count, first}` objects (`first`: `<script path>:<line>`, or null when no script's Luau
/// was running), most used first, then by member. None when nothing was used: the key is left out.
pub fn unemulated(sides: &[Vec<Unemulated>]) -> Option<serde_json::Value> {
    let mut merged: Vec<Unemulated> = Vec::new();
    for side in sides {
        for entry in side {
            match merged.iter_mut().find(|known| known.member == entry.member) {
                Some(known) => {
                    known.count += entry.count;
                    if entry.time < known.time {
                        (known.first, known.time) = (entry.first.clone(), entry.time);
                    }
                }
                None => merged.push(entry.clone()),
            }
        }
    }
    if merged.is_empty() {
        return None;
    }
    crate::sort::by(&mut merged, |a, b| b.count.cmp(&a.count).then_with(|| a.member.cmp(&b.member)));
    Some(serde_json::Value::Array(merged.into_iter().map(|entry| serde_json::json!({ "member": entry.member, "count": entry.count, "first": entry.first })).collect()))
}

/// Output lines written to a temporary file as they come, each as [`Entry::json`] with commas between:
/// the inside of `r-engine run`'s `output` array. A run printing a write trace (~600k lines) kept ~0.25-0.6
/// GB of lines and built a JSON of them several times that size at its end; a file's pages are the
/// system's cache, not the process's memory. The file is deleted when it is closed (Windows), or as
/// soon as it is open (elsewhere).
pub struct Spool {
    file: std::io::BufWriter<std::fs::File>,
    format: SpoolFormat,
    separator: &'static [u8],
    /// A line's bytes, reused
    line: Vec<u8>,
    lines: usize,
    errors: usize,
    warnings: usize,
    failed: Option<String>,
}

/// How a spooled line is written ([`Output::spool_as`]).
pub type LineFormat = fn(&Entry, &mut Vec<u8>);

#[doc(hidden)]
pub enum SpoolFormat {
    Custom(LineFormat),
    Labelled(fn(&Entry, Option<&str>, &mut Vec<u8>)),
}

/// A line as `r-engine run` prints it in its `output` array.
#[doc(hidden)]
pub fn run_line(entry: &Entry, out: &mut Vec<u8>) {
    run_line_with_label(entry, None, out);
}

#[doc(hidden)]
pub fn run_line_with_label(entry: &Entry, label: Option<&str>, out: &mut Vec<u8>) {
    let _ = serde_json::to_writer(out, &entry.json_with_label(label));
}

impl std::fmt::Debug for Spool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Spool").field("lines", &self.lines).field("errors", &self.errors).finish()
    }
}

impl Spool {
    #[doc(hidden)]
    pub fn new(format: LineFormat, separator: &'static [u8]) -> Option<Spool> {
        Self::with_format(SpoolFormat::Custom(format), separator)
    }

    #[doc(hidden)]
    pub fn with_format(format: SpoolFormat, separator: &'static [u8]) -> Option<Spool> {
        let file = temporary_file().ok()?;
        Some(Spool { file: std::io::BufWriter::with_capacity(1 << 16, file), format, separator, line: Vec::new(), lines: 0, errors: 0, warnings: 0, failed: None })
    }

    #[doc(hidden)]
    pub fn write(&mut self, entry: &Entry) {
        self.write_with_label(entry, None);
    }

    #[doc(hidden)]
    pub fn write_with_label(&mut self, entry: &Entry, label: Option<&str>) {
        use std::io::Write;
        if self.failed.is_none() {
            self.line.clear();
            match self.format {
                SpoolFormat::Custom(format) => format(entry, &mut self.line),
                SpoolFormat::Labelled(format) => format(entry, label, &mut self.line),
            }
            let written = if self.lines > 0 { self.file.write_all(self.separator) } else { Ok(()) }.and_then(|()| self.file.write_all(&self.line));
            if let Err(error) = written {
                self.failed = Some(error.to_string());
            }
        }
        self.lines += 1;
        self.errors += (entry.kind == "error") as usize;
        self.warnings += (entry.kind == "warn") as usize;
    }

    /// The lines of kind `warn` written.
    pub fn warnings(&self) -> usize {
        self.warnings
    }

    /// The lines written.
    pub fn lines(&self) -> usize {
        self.lines
    }

    /// The lines of kind `error` written.
    pub fn errors(&self) -> usize {
        self.errors
    }

    /// The file, to read the lines' JSON from its start.
    pub fn finish(self) -> Result<std::fs::File, String> {
        use std::io::Seek;
        if let Some(error) = self.failed {
            return Err(format!("output lines: {error}"));
        }
        let mut file = self.file.into_inner().map_err(|error| format!("output lines: {}", error.error()))?;
        file.seek(std::io::SeekFrom::Start(0)).map_err(|error| format!("output lines: {error}"))?;
        Ok(file)
    }
}

/// The folder the spool's files go in: `output` in state for a standalone run, which writes only where state is, else the
/// temporary directory.
fn spool_directory() -> std::io::Result<std::path::PathBuf> {
    if !crate::is_standalone_binary() {
        return Ok(std::env::temp_dir());
    }
    let state = crate::try_state_dir(&crate::default_repo()).map_err(std::io::Error::other)?;
    let directory = state.join("output");
    std::fs::create_dir_all(&directory)?;
    Ok(directory)
}

/// A new file in the spool's folder, read and written, that is gone once closed.
fn temporary_file() -> std::io::Result<std::fs::File> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let directory = spool_directory()?;
    loop {
        let count = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = directory.join(format!("r-engine-output-{}-{count}.json", std::process::id()));
        let mut options = std::fs::OpenOptions::new();
        options.read(true).write(true).create_new(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // FILE_ATTRIBUTE_TEMPORARY (kept in the cache while memory allows), FILE_FLAG_DELETE_ON_CLOSE
            options.attributes(0x100).custom_flags(0x0400_0000);
        }
        match options.open(&path) {
            Ok(file) => {
                #[cfg(not(windows))]
                let _ = std::fs::remove_file(&path);
                return Ok(file);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && count < 1 << 20 => continue,
            Err(error) => return Err(error),
        }
    }
}
