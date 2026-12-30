//! Draws equations, which the engine has laid out: letters, bars and outlines with Y down, in
//! ems from the top left corner.

use std::sync::Arc;

use agg_gui::grid::Area;
use agg_gui::{Color, DrawCtx, Font};
use gridcraft_engine::cmd::equation::{fit_scale, source_excerpt};
use gridcraft_engine::model::Shape;
use gridcraft_math::{Face, Glyph, Item, MAX_ITEMS, MathList, PathCmd};

use super::paint::Scene;
use crate::look::color;

fn face<'a>(scene: &Scene<'a>, face: Face) -> &'a Arc<Font> {
    let name = match face {
        Face::Sans | Face::SansBold | Face::SansItalic => "arial",
        Face::Mono => "courier new",
        _ => "times new roman",
    };
    scene.fonts.face(name, face.is_bold(), face.is_italic())
}

pub(super) fn paint(ctx: &mut dyn DrawCtx, scene: &Scene<'_>, shape: &Shape, a: Area) {
    let ink = color(shape.line, scene.wb).unwrap_or(Color::black());
    let zoom = scene.view.zoom;
    let Some(Ok(list)) = shape.math.get(&shape.text) else {
        // One that could not be laid out shows what was written.
        let font = scene.fonts.ui();
        let size = 12.0 * zoom;
        ctx.set_font(Arc::clone(&font));
        ctx.set_font_size(size);
        ctx.set_fill_color(ink);
        let text = source_excerpt(&shape.text);
        let text = agg_gui::widgets::table_clip_text_to_width(&*ctx, text, a.width());
        ctx.fill_text(&text, a.left, scene.view.height - a.top - size);
        return;
    };
    let em = f64::from(fit_scale(list, shape.anchor.width, shape.anchor.height)) * zoom;
    if em > 0.5 {
        draw(ctx, scene, list, a, em, ink);
    }
}

fn draw(ctx: &mut dyn DrawCtx, scene: &Scene<'_>, list: &MathList, a: Area, em: f64, ink: Color) {
    let len = |v: f32| f64::from(v) * em;
    let x0 = a.left + (a.width() - len(list.width)) / 2.0;
    let y0 = scene.view.height - a.top - (a.height() - len(list.total_height())) / 2.0;
    let own = |c: Option<[u8; 3]>| c.map_or(ink, |[r, g, b]| Color::from_rgb8(r, g, b));
    for item in list.items.iter().take(MAX_ITEMS) {
        match item {
            Item::Glyph(g) => {
                ctx.set_fill_color(own(g.color));
                glyph(ctx, scene, g, (x0 + len(g.x), y0 - len(g.y)), em);
            }
            Item::Rule(r) => {
                ctx.set_fill_color(own(r.color));
                ctx.begin_path();
                // Thin bars stay visible.
                let tall = len(r.height).max(0.8);
                ctx.rect(x0 + len(r.x), y0 - len(r.y) - tall, len(r.width), tall);
                ctx.fill();
            }
            Item::Path(p) => {
                let at = |x: f32, y: f32| (x0 + len(p.x + x), y0 - len(p.y + y));
                ctx.begin_path();
                for command in &p.commands {
                    match *command {
                        PathCmd::MoveTo(x, y) => {
                            let (x, y) = at(x, y);
                            ctx.move_to(x, y);
                        }
                        PathCmd::LineTo(x, y) => {
                            let (x, y) = at(x, y);
                            ctx.line_to(x, y);
                        }
                        PathCmd::QuadTo(cx, cy, x, y) => {
                            let ((cx, cy), (x, y)) = (at(cx, cy), at(x, y));
                            ctx.quad_to(cx, cy, x, y);
                        }
                        PathCmd::CubicTo(ax, ay, bx, by, x, y) => {
                            let ((ax, ay), (bx, by), (x, y)) = (at(ax, ay), at(bx, by), at(x, y));
                            ctx.cubic_to(ax, ay, bx, by, x, y);
                        }
                        PathCmd::Close => ctx.close_path(),
                    }
                }
                if p.fill {
                    ctx.set_fill_color(own(p.color));
                    ctx.fill();
                } else {
                    ctx.set_stroke_color(own(p.color));
                    ctx.set_line_width((0.04 * em).max(0.8));
                    ctx.stroke();
                }
            }
        }
    }
}

/// One character, with its baseline at `x`, `y`.
fn glyph(ctx: &mut dyn DrawCtx, scene: &Scene<'_>, g: &Glyph, (x, y): (f64, f64), em: f64) {
    let font = face(scene, g.face);
    let (wide, high, deep) = (
        f64::from(g.width) * em,
        f64::from(g.height) * em,
        f64::from(g.depth) * em,
    );
    let shown = [Some(g.ch), g.alt]
        .into_iter()
        .flatten()
        .find_map(|c| Some((c, scene.fonts.with_sign(font, c)?)));
    let Some((ch, font)) = shown else {
        // A space needs no letter; anything else shows where it would be.
        if g.ch.is_whitespace() {
            return;
        }
        ctx.set_line_width(1.0);
        ctx.begin_path();
        ctx.rect(x, y - deep, wide.max(3.0), high + deep);
        ctx.stroke();
        return;
    };
    let text = ch.to_string();
    let size = f64::from(g.size) * em;
    ctx.set_font(Arc::clone(font));
    // Tall brackets, sums and roots are stretched to the height the layout gives them.
    let stretched = matches!(g.face, Face::Large(_)) || ch == '\u{221a}';
    if stretched
        && let Some((left, bottom, right, top)) = font.glyph_visual_rect(ch, size)
        && right > left
        && top > bottom
    {
        let by = (high + deep) / (top - bottom);
        let across = by.min(wide.max(1.0) / (right - left));
        // The root sign meets the bar drawn from its right end.
        let start = if ch == '\u{221a}' {
            x + wide - (right - left) * across
        } else {
            x + (wide - (right - left) * across) / 2.0
        };
        ctx.save();
        ctx.translate(start - left * across, y - deep - bottom * by);
        ctx.scale(across, by);
        ctx.set_font_size(size);
        ctx.fill_text(&text, 0.0, 0.0);
        ctx.restore();
        return;
    }
    ctx.set_font_size(size);
    ctx.fill_text(&text, x, y);
}
