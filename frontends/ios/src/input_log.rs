//! The controller log of the `perf` build: what the iPhone read, what it became, what the game
//! asked.
//!
//! A tester reported two controller problems on iOS (Ridge Racer stops answering after loading;
//! Quake's sticks look up and down at random and never turn). The Rust half of the path is the
//! same as desktop's, so the log has to say where the two part ways:
//!
//! - `raw`: the `GCController` reading Swift handed over — the buttons by name and the four axes
//!   from -1 to 1, as `GameController` reports them.
//! - `pad`: the Zeebo controller that reading became — its buttons by name and the four console
//!   axes, centered on 128 — and the BREW keys sent on that turn.
//! - `IHID`: every controller call the game made, from the core's own trace, with its arguments,
//!   its return and — for `GetPositionState` — nothing more: the axes it received are in the
//!   `pad` line just before.
//!
//! A line is written when something changes, at most [`MAX_PER_SECOND`] a second, so a stick held
//! still does not fill the file. Everything goes to `Documents/zeebx-input.txt`.

use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use zeebx::input::{self, Pad};
use zeebx::session::Session;

use crate::controller;

pub(crate) const FILE_NAME: &str = "zeebx-input.txt";

/// Which calls the core's trace keeps: the controller ones (`IHID` and `IHIDDevice`).
const TRACE_FILTER: &str = "IHID";

/// A stick moving writes at most this many `raw` lines a second.
const MAX_PER_SECOND: u32 = 20;

/// Below this change an axis has not moved, for the log.
const AXIS_STEP: f32 = 0.05;

pub(crate) struct InputLog {
    path: PathBuf,
    file: Option<BufWriter<File>>,
    opened: Instant,
    /// The last reading written, and when.
    last_raw: Option<(u32, [f32; 4])>,
    last_pad: Option<Pad>,
    window: Instant,
    written_in_window: u32,
    /// The last game call written, and how many times it came again since.
    last_call: Option<String>,
    repeats: u32,
}

impl InputLog {
    pub(crate) fn new(documents: &Path) -> Self {
        Self {
            path: documents.join(FILE_NAME),
            file: None,
            opened: Instant::now(),
            last_raw: None,
            last_pad: None,
            window: Instant::now(),
            written_in_window: 0,
            last_call: None,
            repeats: 0,
        }
    }

    /// A game opened: turns on the core's controller trace and writes a header.
    pub(crate) fn opened(&mut self, session: &mut Session) {
        // The core traced every call while the game started (it is in the serial capture);
        // from here on only the controller's.
        let _ = session.take_trace();
        session.set_trace_filter(Some(TRACE_FILTER.to_string()));
        session.set_tracing(true);
        self.opened = Instant::now();
        self.last_raw = None;
        self.last_pad = None;
        self.last_call = None;
        self.repeats = 0;
        if self.file.is_none() {
            self.file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
                .ok()
                .map(BufWriter::new);
        }
        let title = session.title().to_string();
        self.write(&format!(
            "\n# game={title} build={}",
            option_env!("ZEEBX_PERF_BUILD").unwrap_or("local")
        ));
    }

    /// What Swift read from the controller on this call.
    pub(crate) fn raw(&mut self, connected: bool, buttons: u32, axes: [f32; 4]) {
        if self.file.is_none() {
            return;
        }
        let changed = match self.last_raw {
            None => true,
            Some((old_buttons, old_axes)) => {
                old_buttons != buttons
                    || old_axes.iter().zip(axes).any(|(a, b)| (a - b).abs() >= AXIS_STEP)
            }
        };
        if !changed {
            return;
        }
        // Buttons always get through; a stick that keeps moving is held to the rate.
        let buttons_changed = self.last_raw.is_none_or(|(old, _)| old != buttons);
        if !buttons_changed && !self.allow() {
            return;
        }
        self.last_raw = Some((buttons, axes));
        let names: Vec<&str> = controller::NAMES
            .iter()
            .enumerate()
            .filter(|(bit, _)| buttons & (1 << bit) != 0)
            .map(|(_, name)| *name)
            .collect();
        let line = format!(
            "{:>8} raw  connected={} buttons=[{}] lx={:+.2} ly={:+.2} rx={:+.2} ry={:+.2}",
            self.ms(),
            u8::from(connected),
            names.join(" "),
            axes[0],
            axes[1],
            axes[2],
            axes[3],
        );
        self.write(&line);
    }

    /// What the turn delivered to the game: the Zeebo pad and the BREW keys.
    pub(crate) fn delivered(&mut self, pad: &Pad, keys: &[(u32, bool)]) {
        if self.file.is_none() {
            return;
        }
        if self.last_pad.as_ref() == Some(pad) && keys.is_empty() {
            return;
        }
        self.last_pad = Some(*pad);
        let names: Vec<&str> = input::BUTTON_NAMES
            .iter()
            .enumerate()
            .filter(|(index, _)| pad.is_down(*index))
            .map(|(_, name)| *name)
            .collect();
        let axes = [0, 1, 2, 3].map(|i| pad.console_axis(i));
        let keys: Vec<String> = keys
            .iter()
            .map(|(key, down)| format!("{key:#06x}{}", if *down { "↓" } else { "↑" }))
            .collect();
        let line = format!(
            "{:>8} pad  buttons=[{}] axes(x,y,z,rz)={:?} keys=[{}]",
            self.ms(),
            names.join(" "),
            axes,
            keys.join(" "),
        );
        self.write(&line);
    }

    /// Copies the controller calls the game made since the last turn. A call repeated with the
    /// same arguments and result — a game polling the stick at rest — is written once, with a
    /// count.
    pub(crate) fn game_calls(&mut self, session: &mut Session) {
        let calls = session.take_trace();
        if self.file.is_none() {
            return;
        }
        let now = self.ms();
        for call in calls {
            if self.last_call.as_deref() == Some(call.as_str()) {
                self.repeats += 1;
                continue;
            }
            self.flush_repeats();
            self.write(&format!("{now:>8} game {call}"));
            self.last_call = Some(call);
        }
        if let Some(file) = self.file.as_mut() {
            let _ = file.flush();
        }
    }

    fn flush_repeats(&mut self) {
        if self.repeats > 0 {
            let line = format!("{:>8} game   (same call {} more times)", self.ms(), self.repeats);
            self.repeats = 0;
            self.write(&line);
        }
    }

    fn allow(&mut self) -> bool {
        if self.window.elapsed() >= Duration::from_secs(1) {
            self.window = Instant::now();
            self.written_in_window = 0;
        }
        self.written_in_window += 1;
        self.written_in_window <= MAX_PER_SECOND
    }

    fn ms(&self) -> u128 {
        self.opened.elapsed().as_millis()
    }

    fn write(&mut self, line: &str) {
        if let Some(file) = self.file.as_mut() {
            let _ = writeln!(file, "{line}");
        }
    }

    /// The game closed: the last repeat count and whatever is buffered go to the file.
    pub(crate) fn closed(&mut self) {
        self.flush_repeats();
        if let Some(file) = self.file.as_mut() {
            let _ = file.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_changes_and_skips_a_stick_at_rest() {
        let dir = std::env::temp_dir().join(format!("zeebx-input-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut log = InputLog::new(&dir);
        log.file = Some(BufWriter::new(File::create(&log.path).unwrap()));

        log.raw(true, 1, [0.0, 0.5, 0.0, 0.0]);
        log.raw(true, 1, [0.0, 0.51, 0.0, 0.0]); // below the step: not written
        log.raw(true, 0, [0.0, 0.0, 0.0, 0.0]);
        let mut pad = Pad::default();
        pad.axes = [0, -64, 0, 0];
        log.delivered(&pad, &[(0xe031, true)]);
        log.delivered(&pad, &[]); // same pad, no key: not written
        log.closed();

        let text = std::fs::read_to_string(&log.path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(lines[0].contains("buttons=[South]") && lines[0].contains("ly=+0.50"), "{text}");
        assert!(lines[1].contains("buttons=[]"), "{text}");
        assert!(lines[2].contains("axes(x,y,z,rz)=[128, 64, 128, 128]"), "{text}");
        assert!(lines[2].contains("0xe031↓"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
