//! Draws the engine's chart shapes: rectangles, lines, wedges and text with Y down, from the
//! chart's own corner.

use std::f64::consts::{PI, TAU};

use agg_gui::text::measure_advance;
use agg_gui::{Color, DrawCtx};
use gridcraft_chart::{HAlign, Measure, Prim, Rgba, VAlign};

use crate::fonts::FontBook;
use crate::runs::Line;

/// Text widths for the engine's layout, in the font the chart is drawn with.
pub struct ChartText<'a> {
    pub fonts: &'a FontBook,
    /// Device pixels in one of the chart's units.
    pub pixels: f64,
}

impl Measure for ChartText<'_> {
    fn text_width(&self, text: &str, size: f32, bold: bool) -> f32 {
        measure_advance(self.fonts.face("", bold, false), text, f64::from(size)) as f32
    }

    fn pixels_per_unit(&self) -> f32 {
        self.pixels as f32
    }
}

fn rgba([r, g, b, a]: Rgba) -> Color {
    Color::from_rgba8(r, g, b, a)
}

/// Draws shapes with their corner at `x`, `y`, which is measured up from the bottom, `zoom`
/// times their size.
pub fn paint(
    ctx: &mut dyn DrawCtx,
    fonts: &FontBook,
    prims: &[Prim],
    (x, y): (f64, f64),
    zoom: f64,
) {
    let px = |v: f32| x + f64::from(v) * zoom;
    let py = |v: f32| y - f64::from(v) * zoom;
    let len = |v: f32| f64::from(v) * zoom;
    // The path is there already: fills it, strokes it, or both.
    let finish = |ctx: &mut dyn DrawCtx, fill: Option<Rgba>, stroke: Option<(Rgba, f32)>| {
        if let Some(fill) = fill {
            ctx.set_fill_color(rgba(fill));
            ctx.fill();
        }
        if let Some((color, width)) = stroke {
            ctx.set_stroke_color(rgba(color));
            ctx.set_line_width(len(width).max(0.5));
            ctx.stroke();
        }
    };
    for prim in prims {
        match prim {
            Prim::Rect {
                x,
                y,
                w,
                h,
                fill,
                stroke,
                radius,
            } => {
                ctx.begin_path();
                let (left, bottom) = (px(*x), py(y + h));
                if *radius > 0.0 {
                    ctx.rounded_rect(left, bottom, len(*w), len(*h), len(*radius));
                } else {
                    ctx.rect(left, bottom, len(*w), len(*h));
                }
                finish(ctx, *fill, *stroke);
            }
            Prim::Line {
                pts,
                color,
                width,
                dash,
            } => {
                let Some(([x0, y0], rest)) = pts.split_first() else {
                    continue;
                };
                ctx.begin_path();
                ctx.move_to(px(*x0), py(*y0));
                for [x, y] in rest {
                    ctx.line_to(px(*x), py(*y));
                }
                if *dash {
                    ctx.set_line_dash(&[4.0 * zoom, 3.0 * zoom], 0.0);
                }
                finish(ctx, None, Some((*color, *width)));
                if *dash {
                    ctx.set_line_dash(&[], 0.0);
                }
            }
            Prim::Polygon { pts, fill, stroke } => {
                let Some(([x0, y0], rest)) = pts.split_first() else {
                    continue;
                };
                ctx.begin_path();
                ctx.move_to(px(*x0), py(*y0));
                for [x, y] in rest {
                    ctx.line_to(px(*x), py(*y));
                }
                ctx.close_path();
                finish(ctx, Some(*fill), *stroke);
            }
            Prim::Wedge {
                cx,
                cy,
                r_outer,
                r_inner,
                a0,
                a1,
                fill,
                stroke,
            } => {
                let (cx, cy) = (px(*cx), py(*cy));
                let (outer, inner) = (len(*r_outer), len(*r_inner));
                let (a0, a1) = (f64::from(*a0), f64::from(*a1));
                let whole = (a1 - a0).abs() >= TAU - 1e-4;
                // Steps short enough that the edge looks round.
                let steps =
                    (((a1 - a0).abs() * outer.max(1.0) / 3.0).ceil() as usize).clamp(2, 720);
                let at = |r: f64, i: usize| {
                    let a = a0 + (a1 - a0) * i as f64 / steps as f64;
                    (cx + r * a.sin(), cy + r * a.cos())
                };
                ctx.begin_path();
                let (x, y) = at(outer, 0);
                ctx.move_to(x, y);
                for i in 1..=steps {
                    let (x, y) = at(outer, i);
                    ctx.line_to(x, y);
                }
                if whole {
                    ctx.close_path();
                }
                if inner > 0.0 {
                    let (x, y) = at(inner, steps);
                    if whole {
                        ctx.move_to(x, y);
                    } else {
                        ctx.line_to(x, y);
                    }
                    for i in (0..steps).rev() {
                        let (x, y) = at(inner, i);
                        ctx.line_to(x, y);
                    }
                    ctx.close_path();
                } else if !whole {
                    ctx.line_to(cx, cy);
                    ctx.close_path();
                }
                finish(ctx, Some(*fill), *stroke);
            }
            Prim::Circle {
                cx,
                cy,
                r,
                fill,
                stroke,
            } => {
                ctx.begin_path();
                ctx.circle(px(*cx), py(*cy), len(*r));
                finish(ctx, *fill, *stroke);
            }
            Prim::Text {
                x,
                y,
                text,
                size,
                color,
                bold,
                align,
                valign,
                rotation,
            } => {
                let font = fonts.face("", *bold, false);
                let size = len(*size);
                ctx.set_font(std::sync::Arc::clone(font));
                ctx.set_font_size(size);
                ctx.set_fill_color(rgba(*color));
                let mut line = Line::new(text.clone(), measure_advance(font, text, size));
                line.take_apart(fonts, font, (*bold, false), size, None);
                let wide = line.width;
                let dx = match align {
                    HAlign::Left => 0.0,
                    HAlign::Center => -wide / 2.0,
                    HAlign::Right => -wide,
                };
                // From the anchor down to the baseline, for letters about 0.72 of the size high.
                let down = match valign {
                    VAlign::Top => size * 0.95,
                    VAlign::Middle => size * 0.36,
                    VAlign::Bottom => -size * 0.22,
                };
                if *rotation == 0.0 {
                    line.draw(ctx, font, px(*x) + dx, py(*y) - down);
                } else {
                    ctx.save();
                    ctx.translate(px(*x), py(*y));
                    // Clockwise in the chart, whose Y is down.
                    ctx.rotate(-f64::from(*rotation) % (2.0 * PI));
                    line.draw(ctx, font, dx, -down);
                    ctx.restore();
                }
            }
        }
    }
}
