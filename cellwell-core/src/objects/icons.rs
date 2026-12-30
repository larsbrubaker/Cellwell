//! The pictures Insert > Icons puts on a sheet: drawn as filled outlines, so that they are sharp
//! at any size. The engine keeps an icon as its name.

use agg_gui::{Color, DrawCtx};

/// The icons there are.
pub(crate) const NAMES: &[&str] = &[
    "check", "chart", "table", "sum", "filter", "lock", "comment", "picture", "book", "folder",
    "search", "calc",
];

/// Draws an icon in a square of `size` whose bottom left is at `at`; `false` for a name it does
/// not know.
pub(super) fn paint(
    ctx: &mut dyn DrawCtx,
    name: &str,
    at: (f64, f64),
    size: f64,
    color: Color,
) -> bool {
    if !NAMES.contains(&name) {
        return false;
    }
    ctx.save();
    ctx.translate(at.0, at.1);
    ctx.set_fill_color(color);
    ctx.set_stroke_color(color);
    let mut pen = Pen {
        ctx,
        unit: size / 24.0,
    };
    pen.width(2.0);
    pen.draw(name);
    ctx.restore();
    true
}

/// Draws in a box of 24 by 24, with y up. It scales what it draws itself: the released agg-gui
/// settles how many sides a circle has before the context's scale, so a small one drawn large
/// has corners.
struct Pen<'a> {
    ctx: &'a mut dyn DrawCtx,
    unit: f64,
}

impl Pen<'_> {
    fn width(&mut self, width: f64) {
        self.ctx.set_line_width(width * self.unit);
    }

    fn move_to(&mut self, x: f64, y: f64) {
        self.ctx.move_to(x * self.unit, y * self.unit);
    }

    fn line_to(&mut self, x: f64, y: f64) {
        self.ctx.line_to(x * self.unit, y * self.unit);
    }

    /// A curve through two handles to an end, all in one list.
    fn curve(&mut self, [a, b, c, d, x, y]: [f64; 6]) {
        let u = self.unit;
        self.ctx.cubic_to(a * u, b * u, c * u, d * u, x * u, y * u);
    }

    fn circle(&mut self, x: f64, y: f64, r: f64) {
        self.ctx.begin_path();
        self.ctx.circle(x * self.unit, y * self.unit, r * self.unit);
    }

    fn line(&mut self, points: &[(f64, f64)]) {
        self.ctx.begin_path();
        for (i, (x, y)) in points.iter().enumerate() {
            if i == 0 {
                self.move_to(*x, *y);
            } else {
                self.line_to(*x, *y);
            }
        }
    }

    fn stroke(&mut self, points: &[(f64, f64)]) {
        self.line(points);
        self.ctx.stroke();
    }

    fn fill(&mut self, points: &[(f64, f64)]) {
        self.line(points);
        self.ctx.close_path();
        self.ctx.fill();
    }

    fn outline(&mut self, x: f64, y: f64, w: f64, h: f64, round: f64) {
        self.ctx.begin_path();
        let u = self.unit;
        self.ctx.rounded_rect(x * u, y * u, w * u, h * u, round * u);
        self.ctx.stroke();
    }

    fn block(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.ctx.begin_path();
        let u = self.unit;
        self.ctx.rect(x * u, y * u, w * u, h * u);
        self.ctx.fill();
    }

    fn dot(&mut self, x: f64, y: f64, r: f64) {
        self.circle(x, y, r);
        self.ctx.fill();
    }

    fn draw(&mut self, name: &str) {
        match name {
            "check" => {
                self.width(3.0);
                self.stroke(&[(3.5, 12.0), (9.5, 6.0), (20.5, 18.0)]);
            }
            "chart" => {
                self.stroke(&[(3.0, 21.0), (3.0, 3.0), (21.5, 3.0)]);
                self.block(6.5, 5.5, 3.5, 7.0);
                self.block(11.5, 5.5, 3.5, 13.0);
                self.block(16.5, 5.5, 3.5, 9.5);
            }
            "table" => {
                self.outline(3.0, 4.0, 18.0, 16.0, 1.5);
                self.block(3.0, 15.0, 18.0, 5.0);
                self.stroke(&[(3.0, 9.5), (21.0, 9.5)]);
                self.stroke(&[(9.0, 4.0), (9.0, 15.0)]);
                self.stroke(&[(15.0, 4.0), (15.0, 15.0)]);
            }
            "sum" => {
                self.width(2.4);
                self.stroke(&[
                    (18.0, 17.0),
                    (18.0, 20.0),
                    (5.5, 20.0),
                    (12.5, 12.0),
                    (5.5, 4.0),
                    (18.0, 4.0),
                    (18.0, 7.0),
                ]);
            }
            "filter" => self.fill(&[
                (3.0, 20.0),
                (21.0, 20.0),
                (14.0, 11.5),
                (14.0, 3.5),
                (10.0, 6.0),
                (10.0, 11.5),
            ]),
            "lock" => {
                self.block(5.0, 3.0, 14.0, 10.0);
                self.ctx.begin_path();
                self.move_to(8.0, 13.0);
                self.line_to(8.0, 16.5);
                self.curve([8.0, 22.0, 16.0, 22.0, 16.0, 16.5]);
                self.line_to(16.0, 13.0);
                self.ctx.stroke();
            }
            "comment" => {
                self.outline(3.0, 8.0, 18.0, 12.0, 2.5);
                self.fill(&[(6.5, 8.5), (12.5, 8.5), (6.5, 3.0)]);
                self.stroke(&[(7.0, 16.0), (17.0, 16.0)]);
                self.stroke(&[(7.0, 12.0), (14.0, 12.0)]);
            }
            "picture" => {
                self.outline(3.0, 4.0, 18.0, 16.0, 1.5);
                self.dot(8.5, 15.0, 1.9);
                self.fill(&[
                    (4.0, 5.0),
                    (9.5, 11.5),
                    (12.5, 8.5),
                    (16.0, 13.5),
                    (20.0, 5.0),
                ]);
            }
            "book" => {
                self.stroke(&[(12.0, 4.5), (12.0, 18.5)]);
                for side in [-1.0, 1.0] {
                    let x = |v: f64| 12.0 + side * v;
                    self.ctx.begin_path();
                    self.move_to(12.0, 4.5);
                    self.curve([x(3.0), 6.5, x(6.5), 6.5, x(9.5), 5.5]);
                    self.line_to(x(9.5), 19.5);
                    self.curve([x(6.5), 20.5, x(3.0), 20.5, 12.0, 18.5]);
                    self.ctx.stroke();
                }
            }
            "folder" => self.fill(&[
                (3.0, 4.0),
                (21.0, 4.0),
                (21.0, 17.0),
                (12.0, 17.0),
                (10.0, 19.5),
                (3.0, 19.5),
            ]),
            "search" => {
                self.circle(10.0, 14.0, 6.0);
                self.ctx.stroke();
                self.width(3.0);
                self.stroke(&[(14.5, 9.5), (20.5, 3.5)]);
            }
            _ => {
                self.outline(5.0, 3.0, 14.0, 18.0, 1.5);
                self.block(8.0, 15.0, 8.0, 3.0);
                for y in [6.5, 11.0] {
                    for x in [9.0, 12.0, 15.0] {
                        self.dot(x, y, 1.1);
                    }
                }
            }
        }
    }
}
