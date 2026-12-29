//! The colours a colour button offers: the workbook's theme with its lighter and darker shades,
//! the standard ones, none, and any other.

use std::sync::Arc;

use agg_gui::widget::current_viewport;
use agg_gui::{Color, DrawCtx, Event, Font, Key, MouseButton, Point, Rect};
use gridcraft_engine::model::{Color as CellColor, Theme};
use serde_json::{Value as Json, json};

use crate::grid::ACCENT;
use crate::strips::{DIM, RULE, TEXT};

const CELL: f64 = 20.0;
const PAD: f64 = 10.0;
const ROW: f64 = 26.0;
const COLS: usize = 10;
/// How much each row of the theme's block is lightened or darkened, in thousandths.
const TINTS: [i16; 6] = [0, 800, 600, 400, -250, -500];
/// The order the theme's colours are shown in: background, text, then accents.
const ORDER: [u8; COLS] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
const STANDARD: [u32; COLS] = [
    0xC00000, 0xFF0000, 0xFFC000, 0xFFFF00, 0x92D050, 0x00B050, 0x00B0F0, 0x0070C0, 0x002060,
    0x7030A0,
];

/// What was picked.
pub(super) enum Picked {
    /// This value for the command's `color`.
    Color(Json),
    /// Ask for another one.
    More,
}

/// An open palette. It hangs below `anchor`, in its holder's coordinates.
pub(super) struct Palette {
    pub command: &'static str,
    none: (&'static str, &'static str),
    anchor: Point,
    theme: Theme,
    hover: Option<Point>,
}

fn width() -> f64 {
    COLS as f64 * CELL + 2.0 * PAD
}

fn height() -> f64 {
    2.0 * PAD + 3.0 * ROW + 7.0 * CELL + 8.0
}

fn rgb([r, g, b]: [u8; 3]) -> Color {
    Color::from_rgb8(r, g, b)
}

fn parts(v: u32) -> [u8; 3] {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

impl Palette {
    pub fn new(command: &'static str, anchor: Point, theme: &Theme) -> Self {
        let none = if command == "home.fontColor" {
            ("Automatic", "auto")
        } else {
            ("No Fill", "none")
        };
        Self {
            command,
            none,
            anchor,
            theme: theme.clone(),
            hover: None,
        }
    }

    /// Where it is, kept inside a window this wide.
    pub fn bounds(&self) -> Rect {
        let most = (current_viewport().width - width() - 4.0).max(0.0);
        Rect::new(
            self.anchor.x.min(most),
            self.anchor.y - height(),
            width(),
            height(),
        )
    }

    /// The swatches: where each is from the palette's top left, its colour and its value.
    fn swatches(&self) -> Vec<(f64, f64, Color, Json)> {
        let mut out = Vec::new();
        let top = PAD + ROW;
        for (row, tint) in TINTS.into_iter().enumerate() {
            for (col, index) in ORDER.into_iter().enumerate() {
                let color = CellColor::Theme(index, tint).resolve(&self.theme);
                let color = rgb(color.unwrap_or_default());
                let gap = if row == 0 { 0.0 } else { 4.0 };
                out.push((
                    PAD + col as f64 * CELL,
                    top + row as f64 * CELL + gap,
                    color,
                    json!({"theme": index, "tint": f64::from(tint) / 1000.0}),
                ));
            }
        }
        for (col, value) in STANDARD.into_iter().enumerate() {
            out.push((
                PAD + col as f64 * CELL,
                top + 6.0 * CELL + 8.0 + ROW,
                rgb(parts(value)),
                json!(format!("#{value:06X}")),
            ));
        }
        out
    }

    /// From the palette's top left.
    fn local(&self, pos: Point) -> Point {
        let b = self.bounds();
        Point::new(pos.x - b.x, b.y + b.height - pos.y)
    }

    fn at(&self, pos: Point) -> Option<Picked> {
        let p = self.local(pos);
        let inside = p.x >= PAD && p.x < width() - PAD;
        if inside && p.y >= PAD && p.y < PAD + ROW - 4.0 {
            return Some(Picked::Color(json!(self.none.1)));
        }
        if inside && p.y >= height() - PAD - ROW + 4.0 && p.y < height() - PAD {
            return Some(Picked::More);
        }
        self.swatches()
            .into_iter()
            .find(|(x, y, ..)| p.x >= *x && p.x < x + CELL && p.y >= *y && p.y < y + CELL)
            .map(|(.., value)| Picked::Color(value))
    }

    /// Handles everything while it is open: `Err(())` closes it, `Ok(Some(_))` closes it with
    /// that colour.
    pub fn event(&mut self, event: &Event) -> Result<Option<Picked>, ()> {
        match event {
            Event::MouseMove { pos } => {
                self.hover = Some(*pos);
                agg_gui::animation::request_draw();
            }
            Event::MouseDown { pos, button, .. } => {
                let b = self.bounds();
                let p = self.local(*pos);
                let inside = p.x >= 0.0 && p.x < b.width && p.y >= 0.0 && p.y < b.height;
                if !inside {
                    return Err(());
                }
                if *button == MouseButton::Left {
                    return Ok(self.at(*pos));
                }
            }
            Event::KeyDown {
                key: Key::Escape, ..
            } => return Err(()),
            _ => {}
        }
        Ok(None)
    }

    pub fn paint(&self, ctx: &mut dyn DrawCtx, font: &Arc<Font>) {
        let b = self.bounds();
        let top = b.y + b.height;
        let mut rect = |color: Color, x: f64, y: f64, w: f64, h: f64| {
            ctx.set_fill_color(color);
            ctx.begin_path();
            ctx.rect(b.x + x, top - y - h, w, h);
            ctx.fill();
        };
        rect(Color::black().with_alpha(0.14), 2.0, 3.0, b.width, b.height);
        rect(RULE, -1.0, -1.0, b.width + 2.0, b.height + 2.0);
        rect(Color::white(), 0.0, 0.0, b.width, b.height);
        let hover = self.hover.map(|p| self.local(p));
        let over = |x: f64, y: f64, w: f64, h: f64| {
            hover.is_some_and(|p| p.x >= x && p.x < x + w && p.y >= y && p.y < y + h)
        };
        let wide = b.width - 2.0 * PAD;
        let last = height() - PAD - ROW + 4.0;
        for y in [PAD, last] {
            if over(PAD, y, wide, ROW - 4.0) {
                rect(ACCENT.with_alpha(0.14), PAD - 4.0, y, wide + 8.0, ROW - 4.0);
            }
        }
        for (x, y, color, _) in self.swatches() {
            let on = over(x, y, CELL, CELL);
            let edge = if on { ACCENT } else { RULE };
            let grow = if on { 1.0 } else { 0.0 };
            let side = CELL - 4.0;
            rect(
                edge,
                x + 2.0 - 1.0 - grow,
                y + 2.0 - 1.0 - grow,
                side + 2.0 + 2.0 * grow,
                side + 2.0 + 2.0 * grow,
            );
            rect(color, x + 2.0, y + 2.0, side, side);
        }
        ctx.set_font(Arc::clone(font));
        ctx.set_font_size(12.5);
        let mut say = |text: &str, color: Color, y: f64| {
            ctx.set_fill_color(color);
            ctx.fill_text(text, b.x + PAD + 2.0, top - y);
        };
        say(self.none.0, TEXT, PAD + 15.0);
        say("Standard colors", DIM, PAD + ROW + 6.0 * CELL + 8.0 + 18.0);
        say("More colors...", TEXT, last + 15.0);
    }
}
