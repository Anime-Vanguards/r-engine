//! The frame schedule and arguments shared by the recorder and the session that drives it.

use std::path::PathBuf;

use serde_json::Value as Json;

use r_engine_project::project;

pub mod launch {
    pub use r_engine_project::launch::in_project::Args;
}

#[derive(Debug, Clone)]
pub struct RecordArgs {
    pub engine: launch::Args,
    pub harness: String,
    /// The harness's text when it came with the run instead of in the file [`Self::harness`] names (a `--batch` job's
    /// `harness`): the path then only names it, as the file would, and no file is read
    pub harness_text: Option<std::sync::Arc<[u8]>>,
    /// The output directory (`record`; `run` writes nothing)
    pub out: Option<PathBuf>,
    pub seconds: f64,
    pub fps: f64,
    pub context: Option<Json>,
    pub model_assets: project::ModelAssetsOverride,
    /// Directories of pre-fetched animations (`--animations`; animation/source.rs)
    pub animations: Vec<PathBuf>,
    /// `--frame-times <file.json>`: the moments of the frames after frame 0 (a JSON array of
    /// seconds, increasing), e.g. a Studio take's, stepped as they are; past its last, `--fps`
    pub frame_times: Option<Vec<f64>>,
    /// `--script-timeout <seconds>`: Roblox's script execution timeout, in seconds of the work clock a resumption may run
    /// without yielding (None: `R_ENGINE_SCRIPT_TIMEOUT`, else Studio's 10; 0 turns it off; watchdog.rs)
    pub script_timeout: Option<f64>,
    /// `--max-script-timeouts <n>`: script timeouts after which the run exits with 126 (None: `R_ENGINE_MAX_SCRIPT_TIMEOUTS`, else
    /// 3; 0 never)
    pub script_timeouts: Option<u32>,
    /// `--max-wall-seconds <seconds>`: per-run wall-clock cap (used by `--batch` so a hung job fails alone with exit 124)
    pub max_wall_seconds: Option<f64>,
    /// `--max-output-bytes <bytes>`: per-run output byte cap (used by `--batch` to bound per-job memory/stdout to 256 MiB)
    pub max_output_bytes: Option<usize>,
    /// `--timing-check` (or `R_ENGINE_TIMING_CHECK=1`): record again with the in-frame clock moved and say whether the recording
    /// changed (run/in_top.rs)
    pub timing_check: bool,
    /// This run is one of its probes: the in-frame clock's multiple of the modelled work (Options::clock_probe)
    pub clock_probe: Option<f64>,
    /// `--latency <frames>` (`--run-context loopback`): frames each way between the server and its client (loopback.rs;
    /// 1, the measured minimum, by default)
    pub latency: Option<u32>,
    /// `--record-side server` (`record --run-context loopback`): record the server's world instead of the client's
    pub record_server: bool,
    /// `--record-side client:<userId>` (`record --run-context loopback`): record the world of the client whose player is that
    /// user (a roster's: `--client-profile`)
    pub record_client: Option<f64>,
    /// `--receive-buffer` (`--run-context loopback`): each side shows a body the other side owns some frames late, as Studio's
    /// interpolation buffer does (world/ownership.rs)
    pub receive_buffer: bool,
    /// `--host-clock` (`run`): the harness's Context has HostElapsedSeconds, the machine's own clock
    pub host_clock: bool,
    /// `--mouse`: the harness's Context has Pointer and Button, the player's mouse over the 3D world (world/interact.rs), and Key, Stick,
    /// Wheel and GuiButton, what InputActions hear (services/input_actions.rs)
    pub mouse: bool,
}

impl RecordArgs {
    /// The frames after frame 0 up to `--seconds`: `--frame-times`' and then one every 1 / `--fps`,
    /// else one every 1 / `--fps` from the start.
    pub fn frame_schedule(&self) -> FrameSchedule {
        let given = self.frame_times.as_deref().unwrap_or(&[]);
        let limit = self.seconds + 1e-9;
        let listed: Vec<f64> = given.iter().copied().take_while(|&t| t <= limit).collect();
        let after = listed.last().copied().unwrap_or(0.0);
        let len = if given.is_empty() {
            (self.seconds * self.fps).round().max(1.0) as u32 as usize
        } else {
            // (the frames every 1 / fps after the listed ones that are within --seconds: the closed form's count, moved to
            // where the rounded moments cross the limit)
            let within = |step: usize| after + step as f64 / self.fps <= limit;
            let mut steps = (((limit - after) * self.fps).floor().max(0.0) as usize).min(usize::MAX - listed.len());
            while steps > 0 && !within(steps) {
                steps -= 1;
            }
            while steps < usize::MAX - listed.len() && within(steps + 1) {
                steps += 1;
            }
            listed.len() + steps
        };
        FrameSchedule { listed, after, fps: self.fps, len }
    }
}

/// The moments of a run's frames after frame 0 ([`RecordArgs::frame_schedule`]), each worked out when asked for: a run
/// of 30 days at 60 fps has 155,520,000 frames.
#[derive(Debug)]
pub struct FrameSchedule {
    /// `--frame-times`' moments up to `--seconds`
    listed: Vec<f64>,
    /// The moment the frames every 1 / fps count from: the last listed one, else 0
    after: f64,
    fps: f64,
    len: usize,
}

impl FrameSchedule {
    /// How many frames the run steps after frame 0
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the run steps no frame after frame 0
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The moment of frame `index + 1`, in seconds from frame 0
    #[inline]
    pub fn at(&self, index: usize) -> f64 {
        match self.listed.get(index) {
            Some(&at) => at,
            None => self.after + (index - self.listed.len() + 1) as f64 / self.fps,
        }
    }

    /// The moments of the frames from frame `index + 1` to the last
    #[inline]
    pub fn moments_from(&self, index: usize) -> impl Iterator<Item = f64> + '_ {
        (index..self.len).map(|index| self.at(index))
    }
}
