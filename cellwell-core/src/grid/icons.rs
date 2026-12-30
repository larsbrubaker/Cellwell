//! The icons of conditional formats, by the names their sets have in files.

use std::f64::consts::{FRAC_PI_2, TAU};

use agg_gui::{Color, DrawCtx};

const RED: Color = Color::from_rgb8(0xd1, 0x3b, 0x2f);
const AMBER: Color = Color::from_rgb8(0xe0, 0xa0, 0x20);
const GREEN: Color = Color::from_rgb8(0x2e, 0x9e, 0x4f);
const GRAY: Color = Color::from_rgb8(0x7a, 0x82, 0x8e);
const PALE: Color = Color::from_rgb8(0xd4, 0xd8, 0xde);
const DARK: Color = Color::from_rgb8(0x3a, 0x3f, 0x47);
const PINK: Color = Color::from_rgb8(0xf0, 0xa8, 0xa0);
const BLUE: Color = Color::from_rgb8(0x3b, 0x78, 0xc8);

/// One icon: its middle, half its size, and how far up its set it is.
struct Icon<'a> {
    ctx: &'a mut dyn DrawCtx,
    x: f64,
    y: f64,
    r: f64,
    index: usize,
    count: usize,
}

/// Draws icon `index`, counted from the lowest, around a point (Y up).
pub(super) fn paint(
    ctx: &mut dyn DrawCtx,
    (set, index, count): (&str, usize, usize),
    (x, y): (f64, f64),
    r: f64,
) {
    let mut icon = Icon {
        ctx,
        x,
        y,
        r,
        index: index.min(count.saturating_sub(1)),
        count,
    };
    let part = icon.index as f64 / count.saturating_sub(1).max(1) as f64;
    let color = icon.color(part);
    let kind = set.trim_start_matches(|c: char| c.is_ascii_digit());
    match kind {
        "Arrows" => icon.arrow(part, color),
        "ArrowsGray" => icon.arrow(part, GRAY),
        "Flags" => icon.flag(color),
        "Signs" => match icon.index {
            0 => icon.shape(&[(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)], color),
            1 => icon.shape(&[(0.0, 0.9), (1.0, -0.8), (-1.0, -0.8)], color),
            _ => icon.disc(1.0, color),
        },
        "Symbols" => {
            icon.disc(1.0, color);
            icon.symbol(Color::white(), 0.55);
        }
        "Symbols2" => icon.symbol(color, 0.9),
        "Stars" => icon.star(part),
        "Triangles" => match icon.index {
            0 => icon.shape(&[(-1.0, 0.6), (1.0, 0.6), (0.0, -0.7)], color),
            1 => icon.shape(
                &[(-1.0, 0.25), (1.0, 0.25), (1.0, -0.25), (-1.0, -0.25)],
                color,
            ),
            _ => icon.shape(&[(-1.0, -0.6), (1.0, -0.6), (0.0, 0.7)], color),
        },
        "TrafficLights2" => {
            let square = [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)];
            icon.shape(&square, DARK);
            icon.disc(0.7, color);
        }
        "TrafficLights" => {
            let of = [DARK, RED, AMBER, GREEN][icon.index.min(3)];
            icon.disc(1.0, of);
        }
        "RedToBlack" => {
            let of = [DARK, GRAY, PINK, RED][icon.index.min(3)];
            icon.disc(1.0, of);
        }
        "Rating" => icon.bars(),
        "Quarters" => icon.quarters(),
        "Boxes" => icon.boxes(),
        _ => icon.disc(1.0, color),
    }
}

impl Icon<'_> {
    /// From red over amber to green.
    fn color(&self, part: f64) -> Color {
        if part < 0.5 {
            RED.lerp(AMBER, part as f32 * 2.0)
        } else {
            AMBER.lerp(GREEN, part as f32 * 2.0 - 1.0)
        }
    }

    fn trace(&mut self, points: &[(f64, f64)]) {
        self.ctx.begin_path();
        for (i, (dx, dy)) in points.iter().enumerate() {
            let (x, y) = (self.x + dx * self.r, self.y + dy * self.r);
            if i == 0 {
                self.ctx.move_to(x, y);
            } else {
                self.ctx.line_to(x, y);
            }
        }
    }

    fn shape(&mut self, points: &[(f64, f64)], color: Color) {
        self.trace(points);
        self.ctx.close_path();
        self.ctx.set_fill_color(color);
        self.ctx.fill();
    }

    fn line(&mut self, points: &[(f64, f64)], color: Color, width: f64) {
        self.trace(points);
        self.ctx.set_stroke_color(color);
        self.ctx.set_line_width((self.r * width).max(1.0));
        self.ctx.stroke();
    }

    fn disc(&mut self, size: f64, color: Color) {
        self.ctx.begin_path();
        self.ctx.circle(self.x, self.y, self.r * size);
        self.ctx.set_fill_color(color);
        self.ctx.fill();
    }

    /// Down for the lowest, up for the highest.
    fn arrow(&mut self, part: f64, color: Color) {
        let (sin, cos) = ((part - 0.5) * std::f64::consts::PI).sin_cos();
        let points = [
            (1.0, 0.0),
            (0.05, 0.85),
            (0.05, 0.32),
            (-0.95, 0.32),
            (-0.95, -0.32),
            (0.05, -0.32),
            (0.05, -0.85),
        ];
        self.shape(
            &points.map(|(x, y)| (x * cos - y * sin, x * sin + y * cos)),
            color,
        );
    }

    fn flag(&mut self, color: Color) {
        self.line(&[(-0.65, 1.0), (-0.65, -1.0)], DARK, 0.25);
        self.shape(&[(-0.55, 1.0), (0.95, 0.45), (-0.55, -0.1)], color);
    }

    /// A cross, an exclamation mark or a tick.
    fn symbol(&mut self, color: Color, size: f64) {
        let of = |points: &[(f64, f64)]| -> Vec<(f64, f64)> {
            points.iter().map(|(x, y)| (x * size, y * size)).collect()
        };
        match self.index {
            0 => {
                self.line(&of(&[(-0.8, 0.8), (0.8, -0.8)]), color, 0.35);
                self.line(&of(&[(-0.8, -0.8), (0.8, 0.8)]), color, 0.35);
            }
            1 => {
                self.line(&of(&[(0.0, 1.0), (0.0, -0.25)]), color, 0.35);
                self.line(&of(&[(0.0, -0.65), (0.0, -1.0)]), color, 0.35);
            }
            _ => {
                let tick = of(&[(-0.9, 0.0), (-0.25, -0.7), (0.95, 0.75)]);
                self.line(&tick, color, 0.35);
            }
        }
    }

    /// Empty, half filled or filled.
    fn star(&mut self, part: f64) {
        let points: Vec<(f64, f64)> = (0..10)
            .map(|i| {
                let long = if i % 2 == 0 { 1.0 } else { 0.42 };
                let (sin, cos) = (FRAC_PI_2 + f64::from(i) * TAU / 10.0).sin_cos();
                (cos * long, sin * long)
            })
            .collect();
        self.shape(&points, if part > 0.75 { AMBER } else { PALE });
        if part > 0.25 && part < 0.75 {
            // Its left half: the points from the top round to the foot between its legs.
            self.shape(&points[..6], AMBER);
        }
        let outline: Vec<_> = points.iter().chain(&points[..1]).copied().collect();
        self.line(&outline, AMBER, 0.15);
    }

    /// Bars of a signal, one more for each step.
    fn bars(&mut self) {
        let filled = if self.count >= 5 {
            self.index
        } else {
            self.index + 1
        };
        for i in 0..4 {
            let left = -1.0 + 0.52 * i as f64;
            let top = -0.5 + 0.5 * i as f64;
            let color = if i < filled { BLUE } else { PALE };
            self.shape(
                &[
                    (left, -1.0),
                    (left + 0.4, -1.0),
                    (left + 0.4, top),
                    (left, top),
                ],
                color,
            );
        }
    }

    /// A disc with more of it dark for each step.
    fn quarters(&mut self) {
        self.disc(1.0, DARK);
        self.disc(0.82, Color::white());
        let part = self.index as f64 / 4.0;
        if part >= 1.0 {
            return self.disc(1.0, DARK);
        }
        if part > 0.0 {
            // Clockwise from the top.
            let steps = (part * 32.0) as usize;
            let mut points = vec![(0.0, 0.0)];
            points.extend((0..=steps).map(|i| {
                let (sin, cos) = (FRAC_PI_2 - i as f64 * TAU / 32.0).sin_cos();
                (cos * 0.9, sin * 0.9)
            }));
            self.shape(&points, DARK);
        }
    }

    /// Four squares, one more of them dark for each step.
    fn boxes(&mut self) {
        for (i, (x, y)) in [(-1.0, -1.0), (0.08, -1.0), (-1.0, 0.08), (0.08, 0.08)]
            .into_iter()
            .enumerate()
        {
            let color = if i < self.index { BLUE } else { PALE };
            let (r, t) = (x + 0.92, y + 0.92);
            self.shape(&[(x, y), (r, y), (r, t), (x, t)], color);
        }
    }
}
