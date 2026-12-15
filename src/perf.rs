//! Where the time goes: the ARM core, the BREW services, the pixel fill, the frontend.
//!
//! **Step 0 of the iOS work: measure before changing anything.** `ARCHITECTURE.md` lists what
//! nobody has measured yet — how much of a frame is ARM, how much is rasterization and how much is
//! presentation. On iOS the core is the interpreter and the fill is always the software one, so the
//! two candidates for the slowness are exactly the two numbers that are missing.
//!
//! The accounting is **exclusive**: at any moment the thread is in one category, and a scope
//! opened inside another charges its time to itself, not to its parent. That is what makes the
//! nesting honest — a BREW call (`Api`) that runs a guest callback charges the callback's ARM time
//! to `Arm`, and an `eglSwapBuffers` (`Api`) that paints the queue charges the fill to `Raster`.
//! The sum of the categories is the wall time of the thread since [`reset`].
//!
//! Without the `perf` feature every function here is empty and inlined away: the release builds
//! pay nothing.

/// What the thread is doing. `Other` is everything not inside a scope: the session's own loop,
/// the frontend's input, and — on iOS — the time between turns, when UIKit draws and waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Category {
    Other = 0,
    /// The guest's instructions, inside `CpuBackend::run`.
    Arm = 1,
    /// Serving BREW: the HLE methods, the GL vertex stage, the 2D blits. Minus what is charged to
    /// the categories below while it runs.
    Api = 2,
    /// The software fill: the triangle queue becoming pixels, the clear, and the conversion of the
    /// frame to RGB565.
    Raster = 3,
    /// The frontend's own work on the frame, after the core: on iOS, RGB565 to BGRA.
    Frontend = 4,
}

pub const CATEGORIES: usize = 5;

pub const NAMES: [&str; CATEGORIES] = ["other", "arm", "api", "raster", "frontend"];

/// Accumulated nanoseconds per category, and how many scopes were opened (each one reads the clock
/// twice: with [`clock_cost_ns`] it gives the instrument's own cost).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub ns: [u64; CATEGORIES],
    pub scopes: u64,
}

impl Totals {
    pub fn wall_ns(&self) -> u64 {
        self.ns.iter().sum()
    }

    /// `self - earlier`, category by category.
    pub fn since(&self, earlier: &Totals) -> Totals {
        let mut ns = [0; CATEGORIES];
        for (i, slot) in ns.iter_mut().enumerate() {
            *slot = self.ns[i].saturating_sub(earlier.ns[i]);
        }
        Totals {
            ns,
            scopes: self.scopes.saturating_sub(earlier.scopes),
        }
    }
}

/// Whether this build measures.
pub const ENABLED: bool = cfg!(feature = "perf");

#[cfg(feature = "perf")]
mod imp {
    use super::{CATEGORIES, Category, Totals};
    use std::cell::Cell;
    use std::sync::OnceLock;
    use std::time::Instant;

    fn base() -> Instant {
        static BASE: OnceLock<Instant> = OnceLock::new();
        *BASE.get_or_init(Instant::now)
    }

    fn now_ns() -> u64 {
        base().elapsed().as_nanos() as u64
    }

    thread_local! {
        static CURRENT: Cell<usize> = const { Cell::new(0) };
        static SINCE: Cell<u64> = const { Cell::new(u64::MAX) };
        static NS: Cell<[u64; CATEGORIES]> = const { Cell::new([0; CATEGORIES]) };
        static SCOPES: Cell<u64> = const { Cell::new(0) };
    }

    /// Charges the time since the last switch to the current category and makes `next` current.
    /// Returns the category that was current.
    #[inline]
    fn switch(next: usize) -> usize {
        let now = now_ns();
        let since = SINCE.with(|cell| cell.replace(now));
        let previous = CURRENT.with(|cell| cell.replace(next));
        if since != u64::MAX {
            NS.with(|cell| {
                let mut ns = cell.get();
                ns[previous] += now.saturating_sub(since);
                cell.set(ns);
            });
        }
        previous
    }

    pub struct Scope {
        previous: usize,
    }

    #[inline]
    pub fn scope(category: Category) -> Scope {
        SCOPES.with(|cell| cell.set(cell.get() + 1));
        Scope {
            previous: switch(category as usize),
        }
    }

    impl Drop for Scope {
        #[inline]
        fn drop(&mut self) {
            switch(self.previous);
        }
    }

    pub fn totals() -> Totals {
        // Closes the running stretch without changing category.
        let current = CURRENT.with(Cell::get);
        switch(current);
        Totals {
            ns: NS.with(Cell::get),
            scopes: SCOPES.with(Cell::get),
        }
    }

    pub fn reset() {
        NS.with(|cell| cell.set([0; CATEGORIES]));
        SCOPES.with(|cell| cell.set(0));
        SINCE.with(|cell| cell.set(now_ns()));
    }

    pub fn clock_cost_ns() -> u64 {
        const N: u64 = 4096;
        let begin = Instant::now();
        let mut sink = 0u64;
        for _ in 0..N {
            sink = sink.wrapping_add(now_ns());
        }
        std::hint::black_box(sink);
        begin.elapsed().as_nanos() as u64 / N
    }
}

#[cfg(not(feature = "perf"))]
mod imp {
    use super::{Category, Totals};

    pub struct Scope;

    #[inline(always)]
    pub fn scope(_: Category) -> Scope {
        Scope
    }

    pub fn totals() -> Totals {
        Totals::default()
    }

    pub fn reset() {}

    pub fn clock_cost_ns() -> u64 {
        0
    }
}

/// Opens a stretch charged to `category` until the returned guard drops.
#[inline(always)]
#[must_use = "the scope ends when the guard drops"]
pub fn scope(category: Category) -> imp::Scope {
    imp::scope(category)
}

/// What this thread accumulated since [`reset`].
pub fn totals() -> Totals {
    imp::totals()
}

/// Starts counting from zero on this thread, in `Other`.
pub fn reset() {
    imp::reset()
}

/// How many nanoseconds one clock read costs here. Every scope reads it twice.
pub fn clock_cost_ns() -> u64 {
    imp::clock_cost_ns()
}

#[cfg(all(test, feature = "perf"))]
mod tests {
    use super::*;
    use std::time::Duration;

    fn spin(duration: Duration) {
        let start = std::time::Instant::now();
        while start.elapsed() < duration {
            std::hint::spin_loop();
        }
    }

    #[test]
    fn nested_scopes_charge_exclusively_and_add_up_to_the_wall() {
        reset();
        let wall = std::time::Instant::now();
        {
            let _api = scope(Category::Api);
            spin(Duration::from_millis(5));
            {
                let _arm = scope(Category::Arm);
                spin(Duration::from_millis(10));
            }
            spin(Duration::from_millis(5));
        }
        let totals = totals();
        let wall = wall.elapsed().as_nanos() as u64;
        let ms = |category: Category| totals.ns[category as usize] / 1_000_000;
        assert!((9..=14).contains(&ms(Category::Arm)), "arm {}", ms(Category::Arm));
        assert!((9..=14).contains(&ms(Category::Api)), "api {}", ms(Category::Api));
        assert_eq!(totals.scopes, 2);
        // Everything since the reset is in some category.
        assert!(totals.wall_ns() >= wall);
    }
}
