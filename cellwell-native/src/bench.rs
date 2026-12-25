//! The scroll benchmark: the wheel turned a fixed amount every frame, so every frame shows rows
//! not drawn before. It goes through the app's own wheel input, as a person's scrolling does.

use std::time::{Duration, Instant};

use agg_gui::App;
use agg_gui_shell::Frame;

/// Frames left out while the window and its caches warm up.
const WARM_UP: usize = 10;
/// 120 pixels a frame: brisk scrolling, six new rows each time.
const NOTCHES: f64 = -3.0;

/// A hidden window gets no frames; the run then ends with those it had.
const TIME_LIMIT: Duration = Duration::from_secs(30);

pub struct Bench {
    frames: usize,
    seen: usize,
    paint: Vec<Duration>,
    whole: Vec<Duration>,
    size: (u32, u32),
    started: Instant,
}

impl Bench {
    pub fn new(frames: usize) -> Self {
        Self {
            frames,
            seen: 0,
            paint: Vec::new(),
            whole: Vec::new(),
            size: (0, 0),
            started: Instant::now(),
        }
    }

    pub fn frame(&mut self, app: &mut App, frame: &Frame) {
        self.seen += 1;
        self.size = (frame.width, frame.height);
        // The duration is the frame before this one's.
        if self.seen > WARM_UP + 1 {
            self.whole.push(frame.duration);
        }
        let (x, y) = (f64::from(frame.width) / 2.0, f64::from(frame.height) / 2.0);
        app.on_mouse_wheel(x, y, NOTCHES);
        agg_gui::animation::request_draw();
    }

    pub fn painted(&mut self, took: Duration) {
        if self.seen > WARM_UP {
            self.paint.push(took);
        }
    }

    pub fn finished(&self) -> bool {
        self.seen >= self.frames + WARM_UP || self.started.elapsed() > TIME_LIMIT
    }

    pub fn report(&self) -> String {
        let line = |name: &str, times: &[Duration]| {
            let mut ms: Vec<f64> = times.iter().map(|t| t.as_secs_f64() * 1e3).collect();
            ms.sort_by(f64::total_cmp);
            let at = |q: f64| ms.get(((ms.len().max(1) - 1) as f64 * q) as usize).copied();
            format!(
                "{name}: median {:.2} ms, 95th {:.2} ms, worst {:.2} ms",
                at(0.5).unwrap_or(0.0),
                at(0.95).unwrap_or(0.0),
                at(1.0).unwrap_or(0.0)
            )
        };
        format!(
            "{} frames at {}x{}\n{}\n{}",
            self.paint.len(),
            self.size.0,
            self.size.1,
            line("layout and paint", &self.paint),
            line("whole frame     ", &self.whole)
        )
    }
}
