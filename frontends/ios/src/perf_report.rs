//! The measurement report of the `perf` build: where each second of the game went.
//!
//! Every [`WINDOW`] of play the report closes a line: how much of the wall time the thread spent
//! in the ARM interpreter, in the BREW services, in the software fill, converting the frame for
//! UIKit, and outside the core — which on iOS is UIKit drawing plus the wait for the next display
//! link. The line goes to `Documents/zeebx-perf.csv`, which the Files app shows, and a short
//! version is written over the game, in the debug line.
//!
//! The windows where the game is still — menu, pause, rewind — are not reported: they would
//! measure the menu.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use zeebx::perf::{self, Category, Totals};
use zeebx::session::Session;

/// How long a line covers.
const WINDOW: Duration = Duration::from_secs(2);

pub(crate) const FILE_NAME: &str = "zeebx-perf.csv";

const HEADER: &str = "seconds,game,wall_ms,arm_ms,api_ms,raster_ms,frontend_ms,core_other_ms,\
outside_ms,arm_pct,api_pct,raster_pct,frontend_pct,outside_pct,speed_pct,fps,mips,\
api_calls_per_s,instrument_pct";

pub(crate) struct PerfReport {
    path: PathBuf,
    file: Option<File>,
    clock_cost_ns: u64,
    opened: Instant,
    game: String,
    /// The start of the open window. `None` when there is no window open.
    window: Option<Window>,
    /// Time spent inside `zeebx_ios_step` in the open window.
    inside_ns: u64,
    /// The short line for the screen.
    pub(crate) screen: String,
}

struct Window {
    started: Instant,
    totals: Totals,
    clock_ms: u32,
    api_calls: u64,
}

impl PerfReport {
    pub(crate) fn new(documents: &Path) -> Self {
        Self {
            path: documents.join(FILE_NAME),
            file: None,
            clock_cost_ns: perf::clock_cost_ns(),
            opened: Instant::now(),
            game: String::new(),
            window: None,
            inside_ns: 0,
            screen: String::new(),
        }
    }

    /// A game opened: a header block in the file, and the counters from zero.
    pub(crate) fn opened(&mut self, session: &Session) {
        self.game = session.title().replace([',', '\n', '"'], " ");
        self.opened = Instant::now();
        self.window = None;
        self.screen.clear();
        if self.file.is_none() {
            let new = !self.path.exists();
            self.file = OpenOptions::new().create(true).append(true).open(&self.path).ok();
            if new {
                self.write(HEADER);
            }
        }
        let header = format!(
            "# game={} device={} os={} build={} clock_read_ns={} window_s={}",
            self.game,
            device_model(),
            os_version(),
            option_env!("ZEEBX_PERF_BUILD").unwrap_or("local"),
            self.clock_cost_ns,
            WINDOW.as_secs(),
        );
        self.write(&header);
    }

    /// The game is still this turn: the open window is dropped, not reported.
    pub(crate) fn still(&mut self) {
        self.window = None;
    }

    /// One turn ran, taking `inside` inside the step. Closes the window when it is long enough.
    pub(crate) fn turn(&mut self, session: &Session, inside: Duration) {
        let now = Instant::now();
        let Some(window) = &self.window else {
            self.window = Some(self.mark(session, now));
            self.inside_ns = 0;
            return;
        };
        self.inside_ns += inside.as_nanos() as u64;
        if now.duration_since(window.started) < WINDOW {
            return;
        }
        let totals = perf::totals();
        let delta = totals.since(&window.totals);
        let wall_ns = now.duration_since(window.started).as_nanos().max(1) as u64;
        let ns = |category: Category| delta.ns[category as usize];
        // Everything the categories did not take is `Other`, which mixes two things: the core's
        // loop between scopes (inside the step) and UIKit's time between steps (outside).
        let categorized: u64 = [Category::Arm, Category::Api, Category::Raster, Category::Frontend]
            .into_iter()
            .map(ns)
            .sum();
        let core_other = self.inside_ns.saturating_sub(categorized);
        let outside = wall_ns.saturating_sub(self.inside_ns);
        let pct = |value: u64| value as f64 * 100.0 / wall_ns as f64;
        let ms = |value: u64| value as f64 / 1e6;
        let clock_delta = session.clock_ms().wrapping_sub(window.clock_ms);
        let speed = f64::from(clock_delta) * 1e6 * 100.0 / wall_ns as f64;
        let sample = session.sample();
        let mips = sample.ips as f64 / 1e6;
        let calls = session.api_calls().saturating_sub(window.api_calls) as f64 * 1e9
            / wall_ns as f64;
        // Each scope reads the clock twice.
        let instrument = pct(delta.scopes * 2 * self.clock_cost_ns);

        let line = format!(
            "{:.1},{},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.0},{},{:.1},{:.0},{:.2}",
            now.duration_since(self.opened).as_secs_f64(),
            self.game,
            ms(wall_ns),
            ms(ns(Category::Arm)),
            ms(ns(Category::Api)),
            ms(ns(Category::Raster)),
            ms(ns(Category::Frontend)),
            ms(core_other),
            ms(outside),
            pct(ns(Category::Arm)),
            pct(ns(Category::Api)),
            pct(ns(Category::Raster)),
            pct(ns(Category::Frontend)),
            pct(outside),
            speed,
            sample.fps,
            mips,
            calls,
            instrument,
        );
        self.write(&line);
        self.screen = format!(
            "ARM {:.0}% · BREW {:.0}% · FILL {:.0}% · BGRA {:.0}% · UI {:.0}% | {:.0}% {}fps {:.1}M/s",
            pct(ns(Category::Arm)),
            pct(ns(Category::Api)),
            pct(ns(Category::Raster)),
            pct(ns(Category::Frontend)),
            pct(outside),
            speed,
            sample.fps,
            mips,
        );
        self.window = Some(self.mark(session, now));
        self.inside_ns = 0;
    }

    fn mark(&self, session: &Session, now: Instant) -> Window {
        Window {
            started: now,
            totals: perf::totals(),
            clock_ms: session.clock_ms(),
            api_calls: session.api_calls(),
        }
    }

    fn write(&mut self, line: &str) {
        if let Some(file) = self.file.as_mut() {
            let _ = writeln!(file, "{line}");
            let _ = file.flush();
        }
    }
}

/// `hw.machine` (`iPhone15,2`), or the host's name off iOS.
fn device_model() -> String {
    sysctl_text("hw.machine").unwrap_or_else(|| std::env::consts::ARCH.to_string())
}

fn os_version() -> String {
    sysctl_text("kern.osproductversion")
        .or_else(|| sysctl_text("kern.osrelease"))
        .unwrap_or_else(|| std::env::consts::OS.to_string())
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
fn sysctl_text(name: &str) -> Option<String> {
    use std::ffi::{CString, c_char, c_int, c_void};
    unsafe extern "C" {
        fn sysctlbyname(
            name: *const c_char,
            oldp: *mut c_void,
            oldlenp: *mut usize,
            newp: *mut c_void,
            newlen: usize,
        ) -> c_int;
    }
    let name = CString::new(name).ok()?;
    let mut buffer = [0u8; 128];
    let mut len = buffer.len();
    // SAFETY: the buffer and its length are ours and match; no new value is written.
    let status = unsafe {
        sysctlbyname(
            name.as_ptr(),
            buffer.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if status != 0 || len == 0 {
        return None;
    }
    let text = &buffer[..len.min(buffer.len())];
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    String::from_utf8(text[..end].to_vec()).ok()
}

#[cfg(not(any(target_os = "ios", target_os = "macos")))]
fn sysctl_text(_: &str) -> Option<String> {
    None
}
