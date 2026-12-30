//! Drawing the text of a cell.

use std::sync::Arc;

use agg_gui::Color;
use agg_gui::grid::{Area, LineSizes, Pane};
use gridcraft_engine::core::{CellRef, MAX_COLS};
use gridcraft_engine::model::{HAlign, Sheet, Underline, VAlign};

use super::buttons::inside;
use super::paint::{Painter, REACH, Shown, is_blank};
use crate::geometry::{View, col_ends};
use crate::look::CellText;

pub(super) fn paint_text(
    p: &mut Painter<'_>,
    view: &View<'_>,
    sheet: &Sheet,
    pane: &Pane,
    s: &Shown,
    text: &CellText,
) {
    let cell = s.area;
    if cell.is_empty() {
        return;
    }
    let widest = text.lines.iter().map(|l| l.width).fold(0.0, f64::max);
    let icon_room = if s.look.icon.is_some() {
        15.0 * view.zoom
    } else {
        0.0
    };
    let free = |col: u32| {
        let c = CellRef::new(s.cell.row, col);
        is_blank(sheet, c) && sheet.merge_at(c).is_none()
    };
    let merged = sheet.merge_at(s.cell).is_some();

    // The area text is centred in: with Center Across, its run of blank cells too.
    let mut home = cell;
    if text.h == HAlign::CenterAcross && !merged {
        let wb_run = (s.cell.col + 1..(s.cell.col + 1 + REACH).min(MAX_COLS))
            .take_while(|&col| {
                free(col) && sheet.style_id(CellRef::new(s.cell.row, col)) == sheet.style_id(s.cell)
            })
            .last();
        if let Some(col) = wb_run {
            let end = col_ends(view, col as usize).1;
            if view.mirrored {
                home.left = end;
            } else {
                home.right = end;
            }
        }
    }
    // The icon is on the side the columns start at.
    let (left, right) = if view.mirrored {
        (home.left, home.right - icon_room)
    } else {
        (home.left + icon_room, home.right)
    };
    let left_of = |width: f64| match text.h {
        HAlign::Center | HAlign::CenterAcross | HAlign::Distributed => (left + right - width) / 2.0,
        HAlign::Right => right - text.pad - text.indent - width,
        _ => left + text.pad + text.indent,
    };

    // Long text runs on over blank cells of its own pane, as far as it needs.
    let mut clip = home;
    if text.overflows && !merged {
        let frozen = view.frozen_cols as u32;
        let (from, to) = (left_of(widest), left_of(widest) + widest);
        let end = if s.cell.col < frozen {
            frozen
        } else {
            MAX_COLS
        };
        // Whether the clip has yet to reach a side of the text and of the pane.
        let lacks = |clip: &Area, right: bool| {
            if right {
                clip.right < to && clip.right < pane.clip.right
            } else {
                clip.left > from && clip.left > pane.clip.left
            }
        };
        let grow = |clip: &mut Area, right: bool, col: u32| {
            let (left, end) = view.col_span(col as usize);
            if right {
                clip.right = end;
            } else {
                clip.left = left;
            }
        };
        let onward = !view.mirrored;
        let mut col = s.cell.col + 1;
        // Not onto the next page.
        let together = |col: u32| view.cols.space_before(col as usize) == 0.0;
        while lacks(&clip, onward) && col < end && free(col) && together(col) {
            grow(&mut clip, onward, col);
            col += 1;
        }
        let start = if s.cell.col < frozen { 0 } else { frozen };
        let mut col = s.cell.col;
        while lacks(&clip, !onward) && col > start && free(col - 1) && together(col) {
            col -= 1;
            grow(&mut clip, !onward, col);
        }
        // The gridlines it crosses would strike through it.
        for (from, to) in [(clip.left, cell.left), (cell.right - 1.0, clip.right - 1.0)] {
            if s.look.fill.is_none() && to - from > 1.0 {
                p.fill(
                    Area::new(from, cell.top, to, cell.bottom - 1.0),
                    Color::white(),
                );
            }
        }
    }

    // Not past a filter button beside it: the end of a letter there reads as something else.
    let button = inside(cell, view.zoom, view.mirrored);
    if cell.height() < 2.0 * button.height() && sheet.has_filter_button(s.cell) {
        if view.mirrored {
            clip.left = clip.left.max(button.right);
        } else {
            clip.right = clip.right.min(button.left);
        }
    }

    p.ctx.set_font(Arc::clone(&text.font));
    p.ctx.set_font_size(text.size);
    if text.rotation != 0.0 {
        p.ctx.set_fill_color(text.color);
        p.clipped(clip, |p| paint_rotated(p, cell, text, widest));
        return;
    }

    let line_box = text.ascent + text.descent;
    let block = line_box + text.line_height * (text.lines.len() as f64 - 1.0);
    let top = match text.v {
        VAlign::Top => cell.top + 1.0,
        VAlign::Center | VAlign::Justify | VAlign::Distributed => {
            (cell.top + cell.bottom - block) / 2.0
        }
        VAlign::Bottom => cell.bottom - 1.0 - block,
    };
    let draw = |p: &mut Painter<'_>| {
        for (i, line) in text.lines.iter().enumerate() {
            let y = top + text.ascent + text.line_height * i as f64;
            if y - text.ascent > pane.clip.bottom || y + text.descent < pane.clip.top {
                continue;
            }
            let x = left_of(line.width);
            p.ctx.set_fill_color(text.color);
            line.draw(p.ctx, &text.font, x, p.height - (y - text.raise));
            let mut rule = |y: f64| {
                let y = y.round();
                p.fill(Area::new(x, y, x + line.width, y + 1.0), text.color);
            };
            match text.underline {
                Underline::None => {}
                Underline::Double | Underline::DoubleAccounting => {
                    rule(y + 1.0);
                    rule(y + 3.0);
                }
                _ => rule(y + 1.0),
            }
            if text.strike {
                rule(y - text.raise - text.ascent * 0.3);
            }
        }
    };
    // Clipping is the exception: most text fits its cell.
    let x = left_of(widest);
    let fits = x >= clip.left && x + widest <= clip.right && top >= clip.top - 1.0;
    if fits && top + block <= clip.bottom + 1.0 {
        draw(p);
    } else {
        p.clipped(clip, draw);
    }
}

/// Text turned about the middle of its cell, held to the cell's bottom unless centred or at the
/// top.
fn paint_rotated(p: &mut Painter<'_>, cell: Area, text: &CellText, width: f64) {
    let angle = text.rotation.to_radians();
    let height = text.ascent + text.descent;
    let (sin, cos) = (angle.sin().abs(), angle.cos().abs());
    let (w, h) = (width * cos + height * sin, width * sin + height * cos);
    let x = match text.h {
        HAlign::Center | HAlign::CenterAcross | HAlign::Distributed => {
            (cell.left + cell.right) / 2.0
        }
        HAlign::Right => cell.right - text.pad - w / 2.0,
        _ => cell.left + text.pad + w / 2.0,
    };
    let y = match text.v {
        VAlign::Top => cell.top + text.pad + h / 2.0,
        VAlign::Bottom => cell.bottom - text.pad - h / 2.0,
        _ => (cell.top + cell.bottom) / 2.0,
    };
    let Some(line) = text.lines.first() else {
        return;
    };
    p.ctx.save();
    p.ctx.translate(x, p.height - y);
    p.ctx.rotate(angle);
    line.draw(
        p.ctx,
        &text.font,
        -width / 2.0,
        text.raise - (text.ascent - text.descent) / 2.0,
    );
    let base = -(text.ascent - text.descent) / 2.0;
    let mut rule = |y: f64| {
        p.ctx.begin_path();
        p.ctx.rect(-width / 2.0, y, width, 1.0);
        p.ctx.fill();
    };
    match text.underline {
        Underline::None => {}
        Underline::Double | Underline::DoubleAccounting => {
            rule(base - 2.0);
            rule(base - 4.0);
        }
        _ => rule(base - 2.0),
    }
    if text.strike {
        rule(base + text.raise + text.ascent * 0.3);
    }
    p.ctx.restore();
}
