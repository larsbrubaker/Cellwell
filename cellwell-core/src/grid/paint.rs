//! Drawing the grid. Each pane is drawn clipped, back to front: gridlines, fills, text, borders;
//! then the selection. Positions come from [`View`] with Y down and are turned over by
//! [`Painter`] alone.

use std::rc::Rc;
use std::sync::Arc;

use agg_gui::grid::{Area, Pane};
use agg_gui::text::measure_advance;
use agg_gui::{Color, DrawCtx};
use gridcraft_engine::core::{CellRef, MAX_COLS, RangeRef, Value};
use gridcraft_engine::model::{BorderStyle, Sheet};

use super::hand::HANDLE;
use super::headings::Headings;
use super::input::Drag;
use super::words::paint_text;
use super::{ACCENT, Grid, HEADER_FONT_SIZE};
use crate::geometry::{View, block, col_name, pos, row_headers};
use crate::look::Look;
use crate::objects::paint as objects;
use crate::strips::Ink;

const GRIDLINE: Color = Color::from_rgb8(0xe1, 0xe4, 0xe8);
const HEADER: Ink = Ink::new(0xf3f4f6, 0x26272b);
const HEADER_ON: Ink = Ink::new(0xd6e4fb, 0x2b4468);
const HEADER_RULE: Ink = Ink::new(0xc9ced6, 0x43454c);
const HEADER_TEXT: Ink = Ink::new(0x4a525e, 0xb4b9c2);
/// The selected columns' and rows' names.
const HEADER_LIT: Ink = Ink::new(0x1a73e8, 0x9cc4ff);
/// The size shown while a column or row is dragged wider.
const NOTE: Ink = Ink::new(0x4a525e, 0x4a525e);
const FREEZE_LINE: Color = Color::from_rgb8(0x9a, 0xa2, 0xae);
/// How far outside a pane a text cell can be and still run on into it.
pub(super) const REACH: u32 = 20;

/// Draws in the geometry's Y-down space.
pub(super) struct Painter<'a> {
    pub(super) ctx: &'a mut dyn DrawCtx,
    pub(super) height: f64,
}

impl Painter<'_> {
    pub(super) fn fill(&mut self, a: Area, color: Color) {
        if a.is_empty() {
            return;
        }
        self.ctx.set_fill_color(color);
        self.ctx.begin_path();
        self.ctx
            .rect(a.left, self.height - a.bottom, a.width(), a.height());
        self.ctx.fill();
    }

    /// Draws clipped to `a`.
    pub(super) fn clipped(&mut self, a: Area, draw: impl FnOnce(&mut Painter<'_>)) {
        if a.is_empty() {
            return;
        }
        self.ctx.save();
        self.ctx
            .clip_rect(a.left, self.height - a.bottom, a.width(), a.height());
        draw(&mut Painter {
            ctx: &mut *self.ctx,
            height: self.height,
        });
        self.ctx.restore();
    }

    /// Text with its baseline at `y`, in the current font and colour.
    pub(super) fn text(&mut self, text: &str, x: f64, y: f64) {
        self.ctx.fill_text(text, x, self.height - y);
    }

    /// A frame of `t` pixels along the inside of `a`.
    pub(super) fn frame(&mut self, a: Area, t: f64, color: Color) {
        self.fill(Area::new(a.left, a.top, a.right, a.top + t), color);
        self.fill(Area::new(a.left, a.bottom - t, a.right, a.bottom), color);
        self.fill(
            Area::new(a.left, a.top + t, a.left + t, a.bottom - t),
            color,
        );
        self.fill(
            Area::new(a.right - t, a.top + t, a.right, a.bottom - t),
            color,
        );
    }

    /// One border edge, centred on the line between two cells.
    fn border(
        &mut self,
        vertical: bool,
        at: f64,
        from: f64,
        to: f64,
        style: BorderStyle,
        c: Color,
    ) {
        let most = if vertical { self.height } else { WIDEST };
        let mut line = |at: f64, from: f64, to: f64, w: f64| {
            let at = at - (w / 2.0).ceil();
            self.fill(
                if vertical {
                    Area::new(at, from, at + w, to)
                } else {
                    Area::new(from, at, to, at + w)
                },
                c,
            );
        };
        let w = f64::from(style.width()).max(1.0).round();
        let (on, off) = match style {
            BorderStyle::None => return,
            BorderStyle::Double => {
                line(at - 1.0, from, to, 1.0);
                line(at + 1.0, from, to, 1.0);
                return;
            }
            BorderStyle::Thin | BorderStyle::Medium | BorderStyle::Thick => {
                // Reaches over the corner, so that two edges meet.
                line(at, from - 1.0, to, w);
                return;
            }
            BorderStyle::Dotted | BorderStyle::Hair => (w, w),
            _ => (4.0, 2.0),
        };
        // A merged cell can be millions of pixels tall; only what can be in the window is drawn.
        let (mut p, to) = (skip_to_window(from, on + off), to.min(most + 20.0));
        while p < to {
            line(at, p, (p + on).min(to), w);
            p += on + off;
        }
    }
}

impl Painter<'_> {
    /// A line across a cell, from its left side at one height to its right side at another.
    fn diagonal(&mut self, a: Area, (from, to): (f64, f64), style: BorderStyle, color: Color) {
        let wide = f64::from(style.width()).max(1.0);
        let dash: &[f64] = match style {
            BorderStyle::Thin | BorderStyle::Medium | BorderStyle::Thick | BorderStyle::Double => {
                &[]
            }
            BorderStyle::Dotted | BorderStyle::Hair => &[wide, wide],
            _ => &[4.0, 2.0],
        };
        let shifts: &[f64] = match style {
            BorderStyle::Double => &[-1.5, 1.5],
            _ => &[0.0],
        };
        let height = self.height;
        self.clipped(a, |p| {
            p.ctx.set_stroke_color(color);
            p.ctx
                .set_line_width(if shifts.len() > 1 { 1.0 } else { wide });
            p.ctx.set_line_dash(dash, 0.0);
            for shift in shifts {
                p.ctx.begin_path();
                p.ctx.move_to(a.left - 0.5, height - from + shift);
                p.ctx.line_to(a.right - 0.5, height - to + shift);
                p.ctx.stroke();
            }
            p.ctx.set_line_dash(&[], 0.0);
        });
    }
}

/// No window is wider.
pub(super) const WIDEST: f64 = 20_000.0;

/// Where a dashed line from `from` comes near the window, a whole number of dashes later.
pub(super) fn skip_to_window(from: f64, dash: f64) -> f64 {
    from + ((-20.0 - from) / dash).ceil().max(0.0) * dash
}

/// A dash of the outline of copied cells, with the space after it.
const DASH: f64 = 8.0;

/// A cell to draw: where, and its look.
pub(super) struct Shown {
    pub(super) cell: CellRef,
    pub(super) area: Area,
    pub(super) look: Rc<Look>,
}

impl Grid {
    pub(super) fn paint_cells(&mut self, ctx: &mut dyn DrawCtx) {
        let book = Rc::clone(&self.book);
        let book = book.borrow();
        let mut looks = std::mem::take(&mut self.looks);
        let mut drawn = std::mem::take(&mut self.drawn);
        let mut pages = std::mem::take(&mut self.pages);
        if let (Some(view), Some(wb), Some(sheet)) = (self.view(), book.workbook(), book.sheet()) {
            let mut p = Painter {
                ctx,
                height: view.height,
            };
            let paper = self.lines.as_ref().and_then(|l| l.2.paper.as_ref());
            match paper {
                Some(paper) => paper.paint(&mut p, &view),
                None => p.fill(view.cells(), Color::white()),
            }
            let scene = objects::Scene {
                view: &view,
                wb,
                sheet,
                key: book.key(),
                fonts: &self.fonts,
                working: match self.drag {
                    Some(Drag::Work(working)) => Some(working),
                    _ => None,
                },
                slicers: &self.slicer_rows,
                picturing: &book.picturing,
            };
            crate::objects::picture::copy(&scene);
            let copied = book.copied();
            for pane in view.panes() {
                p.clipped(pane.clip, |p| {
                    objects::background(p.ctx, &scene, &mut drawn, &pane);
                    if sheet.show_gridlines {
                        match paper {
                            Some(paper) => {
                                for part in paper.parts(&view, &pane) {
                                    gridlines(p, &view, &part);
                                }
                            }
                            None => gridlines(p, &view, &pane),
                        }
                    }
                    let mut resolve = |cell, area: Area| {
                        let size = (area.width(), area.height());
                        looks.get(wb, sheet, &self.fonts, cell, size)
                    };
                    let shown = cells_in(&view, sheet, &pane, &mut resolve);
                    for s in &shown {
                        backdrop(p, s, &view);
                    }
                    if book.row_light && pane.rows.contains(&(book.selection().active.row as usize))
                    {
                        let (top, bottom) = view.row_span(book.selection().active.row as usize);
                        p.fill(
                            Area::new(pane.clip.left, top, pane.clip.right, bottom - 1.0),
                            ACCENT.with_alpha(0.10),
                        );
                    }
                    for s in &shown {
                        if let Some(text) = &s.look.text {
                            paint_text(p, &view, sheet, &pane, s, text);
                        }
                    }
                    for s in &shown {
                        if let Some(check) = s.look.check {
                            check.paint(p, s.area, view.zoom);
                        }
                        borders(p, s, view.mirrored);
                    }
                    objects::cell_pictures(p.ctx, &scene, &mut drawn, &pane);
                    objects::sparklines(p.ctx, &scene, &mut drawn, &pane);
                    if book.object().is_none() {
                        paint_selection(p, &view, sheet, &book.selection());
                    }
                    for range in &copied {
                        dashes(p, &view, *range);
                    }
                });
            }
            if self.edit.is_none()
                && book.object().is_none()
                && let [range] = book.selection().ranges.as_slice()
                && let Some(at) = super::hand::handle_at(&view, *range)
            {
                let square = |r: f64| Area::new(at.x - r, at.y - r, at.x + r, at.y + r);
                p.fill(square(HANDLE + 1.0), Color::white());
                p.fill(square(HANDLE), ACCENT);
            }
            pages.paint(&mut p, &view, (book.key(), wb, sheet), &self.fonts);
            if let Some(paper) = paper {
                let again: Vec<Shown> = paper
                    .repeated(&view, sheet)
                    .into_iter()
                    .map(|(cell, area)| {
                        let size = (area.width(), area.height());
                        let look = looks.get(wb, sheet, &self.fonts, cell, size);
                        Shown { cell, area, look }
                    })
                    .collect();
                p.clipped(view.cells(), |p| paint_again(p, &view, sheet, &again));
                paper.paint_margins(&mut p, &view, &self.fonts, self.margin);
            }
            self.paint_marks(&mut p, &view, sheet);
            self.paint_doubts(&mut p, &view, sheet);
            let stretched = match self.drag {
                Some(Drag::Source(held)) => Some(held),
                _ => None,
            };
            self.paint_source(&mut p, &view, stretched);
            self.paint_buttons(&mut p, &view, sheet);
            for pane in view.panes() {
                p.clipped(pane.clip, |p| {
                    objects::objects(p.ctx, &scene, &mut drawn, &pane)
                });
            }
            freeze_lines(&mut p, &view);
            let held = match self.drag {
                Some(Drag::Object(held)) => Some(held),
                _ => None,
            };
            self.paint_held(p.ctx, held);
            self.paint_ink(p.ctx);
            self.paint_break(p.ctx);
            self.paint_freeze(p.ctx);
            self.paint_references(&mut p);
            if !book.arrows.is_empty() {
                p.clipped(view.cells(), |p| crate::trace::paint(p.ctx, &view, &book));
            }
            if book.circled().is_some() {
                p.clipped(view.cells(), |p| {
                    crate::validity::paint(p.ctx, &view, &book)
                });
            }
            if self.drag.is_none() && book.object().is_none() {
                self.paint_prompt(&mut p, &view, sheet, book.prompt());
            }
            if self.edit.is_none() {
                self.paint_notes(&mut p, &view, sheet);
            }
            if let Some(edit) = &self.edit
                && book.key().sheet == edit.sheet
            {
                let a = edit.area;
                let a = Area::new(a.left - 1.0, a.top - 1.0, a.right, a.bottom);
                p.fill(a, Color::white());
                p.frame(a, 2.0, ACCENT);
            }
        }
        self.looks = looks;
        self.drawn = drawn;
        self.pages = pages;
    }

    /// Where a drag would leave things: the new edge of a line, or the outline of the cells.
    pub(super) fn paint_hand(&mut self, ctx: &mut dyn DrawCtx) {
        let range = self.drop_range();
        let label = self.size_label();
        let (font, drag) = (self.fonts.ui(), self.drag);
        let Some(view) = self.view() else { return };
        let mut p = Painter {
            ctx,
            height: view.height,
        };
        if let Some(range) = range {
            let a = view.range(block(range));
            let a = Area::new(a.left - 1.0, a.top - 1.0, a.right, a.bottom);
            p.clipped(view.cells(), |p| p.frame(a, 2.0, FREEZE_LINE));
        }
        let line = match (drag, label) {
            (Some(Drag::Edge(edge)), _) => {
                let (line, label) = edge.shown(&view);
                let across = line.width() > line.height();
                let along = if across { line.bottom } else { line.right };
                Some((across, along, label))
            }
            (Some(Drag::Size { rows, end, .. }), Some(label)) => {
                let end = if view.mirrored && !rows {
                    1.0 - end
                } else {
                    end
                };
                Some((rows, end, label))
            }
            _ => None,
        };
        if let Some((rows, end, label)) = line {
            let (at, line) = if rows {
                let line = Area::new(0.0, end - 1.0, view.width, end);
                ((view.cells().left + 6.0, end + 6.0), line)
            } else {
                let line = Area::new(end - 1.0, 0.0, end, view.height);
                ((end + 6.0, view.header_h + 6.0), line)
            };
            p.fill(line, ACCENT);
            let wide = measure_advance(&font, &label, HEADER_FONT_SIZE);
            let x = at.0.min(view.width - wide - 16.0);
            let y = at.1.min(view.height - 22.0);
            p.fill(Area::new(x, y, x + wide + 12.0, y + 20.0), NOTE.now());
            p.ctx.set_font(font);
            p.ctx.set_font_size(HEADER_FONT_SIZE);
            p.ctx.set_fill_color(Color::white());
            p.text(&label, x + 6.0, y + 14.0);
        }
    }

    pub(super) fn paint_headers(&mut self, ctx: &mut dyn DrawCtx) {
        let Some(view) = self.view() else { return };
        let ranges = self.book.borrow().selection().ranges;
        let table = Headings::of(&self.book.borrow(), &view);
        let font = self.fonts.ui();
        let mut p = Painter {
            ctx,
            height: view.height,
        };
        let h = view.header_h;
        // The strip that names the rows, and its side by the cells.
        let (from, to) = row_headers(&view);
        let rule = if view.mirrored { from } else { to - 1.0 };
        let named = self.lines.as_ref().is_some_and(|l| l.2.headings);
        p.ctx.set_font(Arc::clone(&font));
        p.ctx.set_font_size(HEADER_FONT_SIZE);

        p.fill(Area::new(0.0, 0.0, view.width, h), HEADER.now());
        p.fill(Area::new(from, h, to, view.height), HEADER.now());
        for (cols, left, right) in view.col_bands() {
            p.clipped(Area::new(left, 0.0, right, h), |p| {
                for (col, left, right) in view.col_spans(cols) {
                    let col = col as u32;
                    let on = ranges
                        .iter()
                        .any(|r| r.start.col <= col && col <= r.end.col);
                    if on {
                        p.fill(Area::new(left, 0.0, right, h), HEADER_ON.now());
                    }
                    p.fill(Area::new(right - 1.0, 0.0, right, h), HEADER_RULE.now());
                    let name = col_name(col);
                    let wide = measure_advance(&font, &name, HEADER_FONT_SIZE);
                    p.ctx.set_fill_color(if on {
                        HEADER_LIT.now()
                    } else {
                        HEADER_TEXT.now()
                    });
                    let headed = named
                        && table.as_ref().is_some_and(|t| {
                            t.paint(p, &font, HEADER_FONT_SIZE, col, (left, right, h))
                        });
                    if named && !headed {
                        p.text(&name, (left + right - wide) / 2.0, h - 7.0);
                    }
                }
            });
        }
        for (rows, top, bottom) in view.row_bands() {
            p.clipped(Area::new(from, top, to, bottom), |p| {
                for (row, top, bottom) in view.row_spans(rows) {
                    let row = row as u32;
                    let on = ranges
                        .iter()
                        .any(|r| r.start.row <= row && row <= r.end.row);
                    if on {
                        p.fill(Area::new(from, top, to, bottom), HEADER_ON.now());
                    }
                    p.fill(Area::new(from, bottom - 1.0, to, bottom), HEADER_RULE.now());
                    let name = (row + 1).to_string();
                    let wide = measure_advance(&font, &name, HEADER_FONT_SIZE);
                    p.ctx.set_fill_color(if on {
                        HEADER_LIT.now()
                    } else {
                        HEADER_TEXT.now()
                    });
                    if named {
                        let x = if view.mirrored {
                            from + 6.0
                        } else {
                            to - wide - 6.0
                        };
                        p.text(&name, x, (top + bottom) / 2.0 + 4.0);
                    }
                }
            });
        }
        p.fill(Area::new(from, 0.0, to, h), HEADER.now());
        p.fill(Area::new(0.0, h - 1.0, view.width, h), HEADER_RULE.now());
        p.fill(
            Area::new(rule, 0.0, rule + 1.0, view.height),
            HEADER_RULE.now(),
        );
    }
}

fn gridlines(p: &mut Painter<'_>, view: &View<'_>, pane: &Pane) {
    // All in one path: the lines are the same colour and there are a hundred or so.
    p.ctx.set_fill_color(GRIDLINE);
    p.ctx.begin_path();
    let clip = pane.clip;
    for (_, _, right) in view.col_spans(pane.cols.clone()) {
        p.ctx
            .rect(right - 1.0, p.height - clip.bottom, 1.0, clip.height());
    }
    p.ctx.fill();
    p.ctx.begin_path();
    for (_, _, bottom) in view.row_spans(pane.rows.clone()) {
        p.ctx.rect(clip.left, p.height - bottom, clip.width(), 1.0);
    }
    p.ctx.fill();
}

pub(super) fn is_blank(sheet: &Sheet, cell: CellRef) -> bool {
    sheet.value_ref(cell).is_none_or(Value::is_empty)
}

/// The pane's cells, a merged area once, and the cells beside the pane whose text reaches in.
fn cells_in(
    view: &View<'_>,
    sheet: &Sheet,
    pane: &Pane,
    resolve: &mut impl FnMut(CellRef, Area) -> Rc<Look>,
) -> Vec<Shown> {
    let (r0, r1) = (pane.rows.start as u32, pane.rows.end as u32);
    let (c0, c1) = (pane.cols.start as u32, pane.cols.end as u32);
    let seen = RangeRef::new(CellRef::new(r0, c0), CellRef::new(r1 - 1, c1 - 1));
    let merges: Vec<RangeRef> = sheet
        .merges
        .iter()
        .filter(|m| m.intersects(&seen))
        .copied()
        .collect();
    let cols: Vec<_> = view.col_spans(pane.cols.clone()).collect();
    let frozen = view.frozen_cols as u32;
    let mut shown = Vec::new();
    let mut add = |cell: CellRef, area: Area| {
        let look = resolve(cell, area);
        shown.push(Shown { cell, area, look });
    };
    for m in &merges {
        add(m.start, view.range(block(*m)));
    }
    for (row, top, bottom) in view.row_spans(pane.rows.clone()) {
        let row = row as u32;
        for &(col, left, right) in &cols {
            let cell = CellRef::new(row, col as u32);
            if !merges.iter().any(|m| m.contains(cell)) {
                add(cell, Area::new(left, top, right, bottom));
            }
        }
        // Frozen and scrolled columns move apart, so text does not run between them.
        let first = if c0 >= frozen { frozen } else { 0 };
        let last = if c0 >= frozen { MAX_COLS } else { frozen };
        let left = (c0.saturating_sub(REACH).max(first)..c0).rev();
        let right = c1..(c1 + REACH).min(last);
        for mut side in [left.collect::<Vec<_>>(), right.collect()] {
            side.retain(|&col| !is_blank(sheet, CellRef::new(row, col)));
            if let Some(&col) = side.first() {
                let cell = CellRef::new(row, col);
                if sheet.merge_at(cell).is_none() {
                    add(cell, view.cell(pos(cell)));
                }
            }
        }
    }
    shown
}

/// Cells printed a second time, on another page than their own.
fn paint_again(p: &mut Painter<'_>, view: &View<'_>, sheet: &Sheet, cells: &[Shown]) {
    for s in cells {
        backdrop(p, s, view);
    }
    let Some(mut pane) = view.panes().into_iter().next() else {
        return;
    };
    for s in cells {
        if let Some(text) = &s.look.text {
            // Its neighbours are elsewhere, so it stays in its own cell.
            pane.clip = s.area;
            p.clipped(s.area, |p| paint_text(p, view, sheet, &pane, s, text));
        }
    }
    for s in cells {
        borders(p, s, view.mirrored);
    }
}

fn backdrop(p: &mut Painter<'_>, s: &Shown, view: &View<'_>) {
    let a = s.area;
    if let Some(hatch) = &s.look.hatch {
        // The same place on the sheet wherever it is scrolled to.
        let across = if view.mirrored {
            view.scroll.0
        } else {
            -view.scroll.0
        };
        let origin = (across, -view.scroll.1);
        let a = Area::new(a.left - 1.0, a.top - 1.0, a.right, a.bottom);
        hatch.paint(p.ctx, a, view.height, origin);
    }
    if let Some(fill) = s.look.fill {
        // From the line before the cell to its own: a fill covers the gridlines around it.
        p.fill(
            Area::new(a.left - 1.0, a.top - 1.0, a.right, a.bottom),
            fill,
        );
    } else if a.is_empty() {
        return;
    }
    if let Some((part, color)) = s.look.bar {
        let room = (a.width() - 5.0).max(0.0) * part;
        let left = if view.mirrored {
            a.right - 3.0 - room
        } else {
            a.left + 2.0
        };
        p.fill(
            Area::new(left, a.top + 2.0, left + room, a.bottom - 3.0),
            color,
        );
    }
    if let Some((set, index, count)) = &s.look.icon {
        let r = 5.0 * view.zoom;
        let x = if view.mirrored {
            a.right - 3.0 - r
        } else {
            a.left + 3.0 + r
        };
        let at = (x, p.height - (a.top + a.bottom) / 2.0);
        super::icons::paint(p.ctx, (set, *index, *count), at, r);
    }
}

fn borders(p: &mut Painter<'_>, s: &Shown, mirrored: bool) {
    let a = s.area;
    if a.is_empty() {
        return;
    }
    // A mirrored sheet has its borders turned over with its cells, as the engine prints them.
    let mut corners = [(a.top, a.bottom), (a.bottom, a.top)];
    if mirrored {
        corners.swap(0, 1);
    }
    for (line, (from, to)) in s.look.diagonals.into_iter().zip(corners) {
        if let Some((style, color)) = line {
            p.diagonal(a, (from, to), style, color);
        }
    }
    let [mut left, mut right, top, bottom] = s.look.borders;
    if mirrored {
        std::mem::swap(&mut left, &mut right);
    }
    for (edge, vertical, at) in [
        (left, true, a.left),
        (right, true, a.right),
        (top, false, a.top),
        (bottom, false, a.bottom),
    ] {
        if let Some((style, color)) = edge {
            let (from, to) = if vertical {
                (a.top, a.bottom)
            } else {
                (a.left, a.right)
            };
            p.border(vertical, at, from, to, style, color);
        }
    }
}

fn paint_selection(
    p: &mut Painter<'_>,
    view: &View<'_>,
    sheet: &Sheet,
    selection: &gridcraft_engine::Selection,
) {
    let active = sheet
        .merge_at(selection.active)
        .unwrap_or(RangeRef::cell(selection.active));
    let hole = view.range(block(active));
    let tint = ACCENT.with_alpha(0.12);
    let window = Area::new(-10.0, -10.0, view.width + 10.0, view.height + 10.0);
    for range in &selection.ranges {
        // Whole columns are millions of pixels tall; only what is near the window is drawn.
        let mut a = view.range(block(*range));
        a = Area::new(a.left - 1.0, a.top - 1.0, a.right, a.bottom).intersect(&window);
        if a.is_empty() {
            continue;
        }
        if !range.is_single() && *range != active {
            // Around the active cell, which stays white.
            let h = hole.intersect(&a);
            if h.is_empty() {
                p.fill(a, tint);
            } else {
                p.fill(Area::new(a.left, a.top, a.right, h.top), tint);
                p.fill(Area::new(a.left, h.bottom, a.right, a.bottom), tint);
                p.fill(Area::new(a.left, h.top, h.left, h.bottom), tint);
                p.fill(Area::new(h.right, h.top, a.right, h.bottom), tint);
            }
        }
        let thick = if selection.ranges.len() == 1 {
            2.0
        } else {
            1.0
        };
        p.frame(a, thick, ACCENT);
    }
}

/// The dashed outline of copied cells.
fn dashes(p: &mut Painter<'_>, view: &View<'_>, range: RangeRef) {
    let a = view.range(block(range));
    let a = Area::new(a.left - 1.0, a.top - 1.0, a.right, a.bottom);
    // Only what is near the window, starting on a whole dash so that they scroll with the cells.
    let near = |from: f64, to: f64, end: f64| (skip_to_window(from, DASH), to.min(end + 20.0));
    let (x0, x1) = near(a.left, a.right, view.width);
    let (y0, y1) = near(a.top, a.bottom, view.height);
    for (ink, long) in [(Color::white(), DASH), (ACCENT, DASH * 0.6)] {
        p.ctx.set_fill_color(ink);
        p.ctx.begin_path();
        let mut x = x0;
        while x < x1 {
            let wide = long.min(x1 - x);
            for top in [a.top, a.bottom - 2.0] {
                p.ctx.rect(x, p.height - top - 2.0, wide, 2.0);
            }
            x += DASH;
        }
        let mut y = y0;
        while y < y1 {
            let tall = long.min(y1 - y);
            for left in [a.left, a.right - 2.0] {
                p.ctx.rect(left, p.height - y - tall, 2.0, tall);
            }
            y += DASH;
        }
        p.ctx.fill();
    }
}

fn freeze_lines(p: &mut Painter<'_>, view: &View<'_>) {
    let a = view.scrolled();
    let (fr, fc) = (view.frozen_rows, view.frozen_cols);
    if fr > 0 {
        p.fill(Area::new(0.0, a.top - 1.0, view.width, a.top), FREEZE_LINE);
    }
    if fc > 0 {
        let x = if view.mirrored { a.right } else { a.left };
        p.fill(Area::new(x - 1.0, 0.0, x, view.height), FREEZE_LINE);
    }
}
