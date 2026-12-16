//! Optional frame profiler (`--perf`): CPU time per section of the frame,
//! averaged over a window and printed as one line. Works on the desktop and in
//! the browser (wall-clock time only through `miniquad::date`), so the same
//! numbers can be compared between the two. Off by default: every call then
//! costs one branch.
//!
//! The times are CPU time spent *issuing* the work; the GPU runs on its own.
//! `present` is the time spent inside `next_frame` (swap, vsync, driver stalls).

use macroquad::miniquad::date::now;

const WINDOW: u32 = 120;

#[derive(Default)]
pub struct Perf {
    on: bool,
    last: f64,
    frame_start: f64,
    frames: u32,
    /// Section name and summed seconds, in first-seen order.
    sections: Vec<(&'static str, f64)>,
    /// Counter name and summed value (sprites drawn, ticks stepped, ...).
    counters: Vec<(&'static str, f64)>,
    worst: f64,
}

impl Perf {
    pub fn new(on: bool) -> Self {
        Self {
            on,
            ..Default::default()
        }
    }

    pub fn begin_frame(&mut self) {
        if self.on {
            self.last = now();
            self.frame_start = self.last;
        }
    }

    /// Charges the time since the previous mark (or frame start) to `name`.
    pub fn mark(&mut self, name: &'static str) {
        if !self.on {
            return;
        }
        let t = now();
        let dt = t - self.last;
        self.last = t;
        match self.sections.iter_mut().find(|s| s.0 == name) {
            Some(s) => s.1 += dt,
            None => self.sections.push((name, dt)),
        }
    }

    pub fn count(&mut self, name: &'static str, n: usize) {
        if !self.on {
            return;
        }
        match self.counters.iter_mut().find(|c| c.0 == name) {
            Some(c) => c.1 += n as f64,
            None => self.counters.push((name, n as f64)),
        }
    }

    /// Call after `next_frame().await`; prints a line every [`WINDOW`] frames.
    pub fn end_frame(&mut self) {
        if !self.on {
            return;
        }
        self.mark("present");
        let frame = now() - self.frame_start;
        self.worst = self.worst.max(frame);
        self.frames += 1;
        if self.frames < WINDOW {
            return;
        }
        let n = self.frames as f64;
        let total: f64 = self.sections.iter().map(|s| s.1).sum();
        let mut line = format!(
            "perf: {:.1} fps, frame {:.2} ms (worst {:.1}) |",
            n / total,
            total / n * 1e3,
            self.worst * 1e3
        );
        for (name, t) in &self.sections {
            line.push_str(&format!(" {name} {:.2}", t / n * 1e3));
        }
        line.push_str(" ms |");
        for (name, c) in &self.counters {
            line.push_str(&format!(" {name} {:.0}", c / n));
        }
        macroquad::prelude::info!("{}", line);
        self.frames = 0;
        self.worst = 0.0;
        self.sections.iter_mut().for_each(|s| s.1 = 0.0);
        self.counters.iter_mut().for_each(|c| c.1 = 0.0);
    }
}
