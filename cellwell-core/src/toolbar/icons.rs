//! The toolbar's icons, drawn as lines and letters in a box of 20 by 20 with its origin at the
//! bottom left. They are drawn, not taken from an icon font, so that they are sharp at any scale.

use std::sync::Arc;

use agg_gui::text::measure_advance;
use agg_gui::{Color, DrawCtx, Font, LineCap, LineJoin};

use crate::strips::Ink;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Icon {
    Undo,
    Redo,
    Paste,
    Cut,
    Copy,
    Painter,
    Bold,
    Italic,
    Underline,
    Strike,
    Bigger,
    Smaller,
    TextColor,
    FillColor,
    Borders,
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
    Wrap,
    Merge,
    Currency,
    Percent,
    MoreDecimals,
    FewerDecimals,
    Sum,
    Sort,
    Rules,
    Find,
}

/// What an icon is drawn with.
pub(super) struct Pen<'a> {
    pub ctx: &'a mut dyn DrawCtx,
    pub regular: &'a Arc<Font>,
    pub bold: &'a Arc<Font>,
    pub italic: &'a Arc<Font>,
    pub color: Color,
}

const BLUE: Ink = Ink::new(0x1a73e8, 0x7db0ff);
const RED: Ink = Ink::new(0xc62828, 0xff8a7e);

impl Pen<'_> {
    fn line(&mut self, points: &[(f64, f64)]) {
        self.line_in(self.color, points);
    }

    fn line_in(&mut self, color: Color, points: &[(f64, f64)]) {
        self.path(points);
        self.ctx.set_stroke_color(color);
        self.ctx.stroke();
    }

    fn path(&mut self, points: &[(f64, f64)]) {
        self.ctx.set_line_width(1.4);
        self.ctx.begin_path();
        for (i, (x, y)) in points.iter().enumerate() {
            if i == 0 {
                self.ctx.move_to(*x, *y);
            } else {
                self.ctx.line_to(*x, *y);
            }
        }
    }

    fn shape(&mut self, color: Color, points: &[(f64, f64)]) {
        self.path(points);
        self.ctx.close_path();
        self.ctx.set_fill_color(color);
        self.ctx.fill();
    }

    fn boxed(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.ctx.set_line_width(1.4);
        self.ctx.set_stroke_color(self.color);
        self.ctx.begin_path();
        self.ctx.rounded_rect(x, y, w, h, 1.5);
        self.ctx.stroke();
    }

    fn bar(&mut self, color: Color, x: f64, y: f64, w: f64, h: f64) {
        self.ctx.set_fill_color(color);
        self.ctx.begin_path();
        self.ctx.rect(x, y, w, h);
        self.ctx.fill();
    }

    /// Letters centred on `x`.
    fn letters(&mut self, font: &Arc<Font>, text: &str, size: f64, x: f64, y: f64) {
        let wide = measure_advance(font, text, size);
        self.ctx.set_font(Arc::clone(font));
        self.ctx.set_font_size(size);
        self.ctx.set_fill_color(self.color);
        self.ctx.fill_text(text, x - wide / 2.0, y);
    }

    /// Lines of text, each from one x to another.
    fn text_lines(&mut self, lines: [(f64, f64); 4]) {
        for (i, (from, to)) in lines.into_iter().enumerate() {
            let y = 15.5 - 3.7 * i as f64;
            self.line(&[(from, y), (to, y)]);
        }
    }

    /// A triangle pointing down, or up.
    fn arrow(&mut self, color: Color, x: f64, y: f64, up: bool) {
        let tip = if up { 3.5 } else { -3.5 };
        self.shape(color, &[(x - 3.5, y), (x + 3.5, y), (x, y + tip)]);
    }

    /// An arrow that turns back to the left, or its mirror image.
    fn turn(&mut self, back: bool) {
        let x = |v: f64| if back { v } else { 20.0 - v };
        self.ctx.set_line_width(1.6);
        self.ctx.set_stroke_color(self.color);
        self.ctx.begin_path();
        self.ctx.move_to(x(4.0), 12.0);
        self.ctx.line_to(x(11.5), 12.0);
        self.ctx.cubic_to(x(18.0), 12.0, x(18.0), 4.0, x(11.5), 4.0);
        self.ctx.line_to(x(7.0), 4.0);
        self.ctx.stroke();
        self.line(&[(x(7.5), 15.5), (x(4.0), 12.0), (x(7.5), 8.5)]);
    }

    /// `swatch` is the colour under the two colour buttons.
    pub fn draw(&mut self, icon: Icon, swatch: Option<Color>) {
        self.ctx.set_line_cap(LineCap::Round);
        self.ctx.set_line_join(LineJoin::Round);
        let (regular, bold, italic) = (
            Arc::clone(self.regular),
            Arc::clone(self.bold),
            Arc::clone(self.italic),
        );
        match icon {
            Icon::Undo => self.turn(true),
            Icon::Redo => self.turn(false),
            Icon::Paste => {
                self.boxed(4.0, 2.5, 12.0, 14.0);
                self.bar(self.color, 7.0, 14.5, 6.0, 3.5);
                self.line(&[(7.0, 10.5), (13.0, 10.5)]);
                self.line(&[(7.0, 7.0), (13.0, 7.0)]);
            }
            Icon::Cut => {
                self.line(&[(6.8, 6.6), (13.5, 17.0)]);
                self.line(&[(13.2, 6.6), (6.5, 17.0)]);
                self.ctx.set_stroke_color(self.color);
                for x in [5.8, 14.2] {
                    self.ctx.begin_path();
                    self.ctx.circle(x, 4.9, 2.2);
                    self.ctx.stroke();
                }
            }
            Icon::Copy => {
                self.boxed(7.0, 2.5, 9.0, 11.0);
                self.line(&[(4.0, 6.5), (4.0, 17.0), (13.0, 17.0)]);
            }
            Icon::Painter => {
                self.boxed(4.0, 12.5, 11.0, 4.5);
                self.line(&[
                    (15.0, 15.0),
                    (17.0, 15.0),
                    (17.0, 10.5),
                    (9.5, 10.5),
                    (9.5, 8.5),
                ]);
                self.bar(self.color, 8.2, 2.0, 2.7, 6.0);
            }
            Icon::Bold => self.letters(&bold, "B", 15.0, 10.0, 4.8),
            Icon::Italic => self.letters(&italic, "I", 15.0, 10.0, 4.8),
            Icon::Underline => {
                self.letters(&regular, "U", 14.0, 10.0, 6.2);
                self.line(&[(4.8, 3.0), (15.2, 3.0)]);
            }
            Icon::Strike => {
                self.letters(&regular, "S", 15.0, 10.0, 4.8);
                self.line(&[(4.0, 10.0), (16.0, 10.0)]);
            }
            Icon::Bigger | Icon::Smaller => {
                let up = icon == Icon::Bigger;
                self.letters(&regular, "A", if up { 16.0 } else { 13.0 }, 8.0, 4.8);
                self.arrow(BLUE.now(), 16.0, if up { 13.0 } else { 16.5 }, up);
            }
            Icon::TextColor => {
                self.letters(&regular, "A", 14.0, 10.0, 7.0);
                let color = swatch.unwrap_or(self.color);
                self.bar(color, 3.5, 2.0, 13.0, 3.2);
            }
            Icon::FillColor => {
                self.line(&[
                    (4.5, 11.5),
                    (10.0, 17.0),
                    (15.0, 12.0),
                    (9.5, 6.8),
                    (4.5, 11.5),
                    (15.0, 11.7),
                ]);
                match swatch {
                    Some(color) => self.bar(color, 3.5, 2.0, 13.0, 3.2),
                    None => self.line(&[(4.0, 3.2), (16.0, 3.2)]),
                }
            }
            Icon::Borders => {
                self.boxed(4.0, 3.5, 12.0, 12.0);
                self.line(&[(10.0, 3.5), (10.0, 15.5)]);
                self.line(&[(4.0, 9.5), (16.0, 9.5)]);
            }
            Icon::Left => {
                self.text_lines([(3.5, 16.5), (3.5, 11.0), (3.5, 16.5), (3.5, 11.0)]);
            }
            Icon::Center => {
                self.text_lines([(3.5, 16.5), (6.3, 13.7), (3.5, 16.5), (6.3, 13.7)]);
            }
            Icon::Right => {
                self.text_lines([(3.5, 16.5), (9.0, 16.5), (3.5, 16.5), (9.0, 16.5)]);
            }
            Icon::Top => {
                self.line(&[(3.5, 16.5), (16.5, 16.5)]);
                self.line(&[(10.0, 3.5), (10.0, 13.0)]);
                self.line(&[(7.0, 10.0), (10.0, 13.0), (13.0, 10.0)]);
            }
            Icon::Middle => {
                self.line(&[(3.5, 10.0), (16.5, 10.0)]);
                self.line(&[(10.0, 17.5), (10.0, 13.0)]);
                self.line(&[(7.8, 15.0), (10.0, 12.8), (12.2, 15.0)]);
                self.line(&[(10.0, 2.5), (10.0, 7.0)]);
                self.line(&[(7.8, 5.0), (10.0, 7.2), (12.2, 5.0)]);
            }
            Icon::Bottom => {
                self.line(&[(3.5, 3.5), (16.5, 3.5)]);
                self.line(&[(10.0, 16.5), (10.0, 7.0)]);
                self.line(&[(7.0, 10.0), (10.0, 7.0), (13.0, 10.0)]);
            }
            Icon::Wrap => {
                self.line(&[(3.5, 15.5), (16.5, 15.5)]);
                self.ctx.set_stroke_color(self.color);
                self.ctx.begin_path();
                self.ctx.move_to(3.5, 10.0);
                self.ctx.line_to(13.5, 10.0);
                self.ctx.cubic_to(17.5, 10.0, 17.5, 4.5, 13.5, 4.5);
                self.ctx.line_to(9.0, 4.5);
                self.ctx.stroke();
                self.line(&[(11.0, 6.7), (8.8, 4.5), (11.0, 2.3)]);
                self.line(&[(3.5, 4.5), (5.5, 4.5)]);
            }
            Icon::Merge => {
                self.boxed(3.0, 4.0, 14.0, 12.0);
                self.line(&[(5.5, 10.0), (14.5, 10.0)]);
                self.line(&[(7.7, 12.2), (5.5, 10.0), (7.7, 7.8)]);
                self.line(&[(12.3, 12.2), (14.5, 10.0), (12.3, 7.8)]);
            }
            Icon::Currency => self.letters(&regular, "$", 15.0, 10.0, 4.8),
            Icon::Percent => self.letters(&regular, "%", 14.0, 10.0, 5.0),
            Icon::MoreDecimals | Icon::FewerDecimals => {
                let more = icon == Icon::MoreDecimals;
                self.letters(&regular, if more { ".00" } else { ".0" }, 11.0, 10.0, 10.0);
                let (from, to) = if more { (4.5, 15.5) } else { (15.5, 4.5) };
                let back = if more { -2.5 } else { 2.5 };
                self.line_in(BLUE.now(), &[(from, 5.0), (to, 5.0)]);
                self.line_in(BLUE.now(), &[(to + back, 7.2), (to, 5.0), (to + back, 2.8)]);
            }
            Icon::Sum => {
                self.line(&[
                    (15.0, 14.0),
                    (15.0, 16.5),
                    (5.0, 16.5),
                    (10.5, 10.0),
                    (5.0, 3.5),
                    (15.0, 3.5),
                    (15.0, 6.0),
                ]);
            }
            Icon::Sort => {
                self.letters(&regular, "A", 9.5, 6.0, 10.8);
                self.letters(&regular, "Z", 9.5, 6.0, 2.2);
                self.line_in(BLUE.now(), &[(14.0, 16.5), (14.0, 3.5)]);
                self.line_in(BLUE.now(), &[(11.3, 6.2), (14.0, 3.5), (16.7, 6.2)]);
            }
            Icon::Rules => {
                self.boxed(3.5, 3.5, 13.0, 13.0);
                self.bar(RED.now().with_alpha(0.75), 5.0, 11.8, 9.0, 3.0);
                self.bar(BLUE.now().with_alpha(0.75), 5.0, 8.4, 5.5, 3.0);
                self.bar(RED.now().with_alpha(0.4), 5.0, 5.0, 7.5, 3.0);
            }
            Icon::Find => {
                self.ctx.set_line_width(1.6);
                self.ctx.set_stroke_color(self.color);
                self.ctx.begin_path();
                self.ctx.circle(8.8, 11.2, 5.0);
                self.ctx.stroke();
                self.line(&[(12.5, 7.5), (16.8, 3.2)]);
            }
        }
    }
}
