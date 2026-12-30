//! Drawing the grid. Each pane is drawn clipped, back to front: gridlines, fills, text, borders;
//! then the selection. Positions come from [`View`] with Y down and are turned over by
//! [`Painter`] alone.

use std::f64::consts::PI;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::grid::{Area, LineSizes, Pane};
use agg_gui::text::measure_advance;
use agg_gui::{Color, DrawCtx};
use gridcraft_engine::core::{CellRef, MAX_COLS, RangeRef, Value};
use gridcraft_engine::model::{BorderStyle, HAlign, Sheet, Underline, VAlign};

use super::hand::HANDLE;
use super::headings::Headings;
use super::input::Drag;
use super::{ACCENT, Grid, HEADER_FONT_SIZE};
use crate::geometry::{View, block, col_name, pos};
use crate::look::{CellText, Look};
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
const REACH: u32 = 20;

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
        let mut p = from;
        while p < to {
            line(at, p, (p + on).min(to), w);
            p += on + off;
        }
    }
}

/// A cell to draw: where, and its look.
struct Shown {
    cell: CellRef,
    area: Area,
    look: Rc<Look>,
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
            };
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
                    for s in &shown {
                        if let Some(text) = &s.look.text {
                            paint_text(p, &view, sheet, &pane, s, text);
                        }
                    }
                    for s in &shown {
                        borders(p, s);
                    }
                    objects::sparklines(p.ctx, &scene, &mut drawn, &pane);
                    if book.object().is_none() {
                        paint_selection(p, &view, sheet, &book.selection());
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
            self.paint_references(&mut p);
            if !book.arrows.is_empty() {
                p.clipped(view.cells(), |p| crate::trace::paint(p.ctx, &view, &book));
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
            (Some(Drag::Size { rows, end, .. }), Some(label)) => Some((rows, end, label)),
            _ => None,
        };
        if let Some((rows, end, label)) = line {
            let (at, line) = if rows {
                let line = Area::new(0.0, end - 1.0, view.width, end);
                ((view.header_w + 6.0, end + 6.0), line)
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
        let (w, h) = (view.header_w, view.header_h);
        let named = self.lines.as_ref().is_some_and(|l| l.2.headings);
        p.ctx.set_font(Arc::clone(&font));
        p.ctx.set_font_size(HEADER_FONT_SIZE);

        p.fill(Area::new(0.0, 0.0, view.width, h), HEADER.now());
        p.fill(Area::new(0.0, h, w, view.height), HEADER.now());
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
            p.clipped(Area::new(0.0, top, w, bottom), |p| {
                for (row, top, bottom) in view.row_spans(rows) {
                    let row = row as u32;
                    let on = ranges
                        .iter()
                        .any(|r| r.start.row <= row && row <= r.end.row);
                    if on {
                        p.fill(Area::new(0.0, top, w, bottom), HEADER_ON.now());
                    }
                    p.fill(Area::new(0.0, bottom - 1.0, w, bottom), HEADER_RULE.now());
                    let name = (row + 1).to_string();
                    let wide = measure_advance(&font, &name, HEADER_FONT_SIZE);
                    p.ctx.set_fill_color(if on {
                        HEADER_LIT.now()
                    } else {
                        HEADER_TEXT.now()
                    });
                    if named {
                        p.text(&name, w - wide - 6.0, (top + bottom) / 2.0 + 4.0);
                    }
                }
            });
        }
        p.fill(Area::new(0.0, 0.0, w, h), HEADER.now());
        p.fill(Area::new(0.0, h - 1.0, view.width, h), HEADER_RULE.now());
        p.fill(Area::new(w - 1.0, 0.0, w, view.height), HEADER_RULE.now());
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

fn is_blank(sheet: &Sheet, cell: CellRef) -> bool {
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
        borders(p, s);
    }
}

fn backdrop(p: &mut Painter<'_>, s: &Shown, view: &View<'_>) {
    let a = s.area;
    if let Some(hatch) = &s.look.hatch {
        // The same place on the sheet wherever it is scrolled to.
        let origin = (-view.scroll.0, -view.scroll.1);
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
        let room = (a.width() - 5.0).max(0.0);
        p.fill(
            Area::new(
                a.left + 2.0,
                a.top + 2.0,
                a.left + 2.0 + room * part,
                a.bottom - 3.0,
            ),
            color,
        );
    }
    if let Some((index, count)) = s.look.icon {
        icon(p, a, index, count, 5.0 * view.zoom);
    }
}

/// Conditional-format icons: an arrow up, level or down, from red to green.
fn icon(p: &mut Painter<'_>, a: Area, index: usize, count: usize, r: f64) {
    let part = index as f64 / count.saturating_sub(1).max(1) as f64;
    let (red, amber, green) = (
        Color::from_rgb8(0xd1, 0x3b, 0x2f),
        Color::from_rgb8(0xe0, 0xa0, 0x20),
        Color::from_rgb8(0x2e, 0x9e, 0x4f),
    );
    let color = if part < 0.5 {
        red.lerp(amber, part as f32 * 2.0)
    } else {
        amber.lerp(green, part as f32 * 2.0 - 1.0)
    };
    let (x, y) = (a.left + 3.0 + r, p.height - (a.top + a.bottom) / 2.0);
    let turn = (part - 0.5) * PI;
    p.ctx.set_fill_color(color);
    p.ctx.begin_path();
    for (i, angle) in [0.0, 2.4, -2.4].into_iter().enumerate() {
        let (sin, cos) = (turn + angle).sin_cos();
        if i == 0 {
            p.ctx.move_to(x + r * cos, y + r * sin);
        } else {
            p.ctx.line_to(x + r * cos, y + r * sin);
        }
    }
    p.ctx.close_path();
    p.ctx.fill();
}

fn paint_text(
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
            home.right = view.col_span(col as usize).1;
        }
    }
    let left_of = |width: f64| match text.h {
        HAlign::Center | HAlign::CenterAcross | HAlign::Distributed => {
            (home.left + icon_room + home.right - width) / 2.0
        }
        HAlign::Right => home.right - text.pad - text.indent - width,
        _ => home.left + icon_room + text.pad + text.indent,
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
        let mut col = s.cell.col + 1;
        // Not onto the next page.
        let together = |col: u32| view.cols.space_before(col as usize) == 0.0;
        while clip.right < to
            && clip.right < pane.clip.right
            && col < end
            && free(col)
            && together(col)
        {
            clip.right = view.col_span(col as usize).1;
            col += 1;
        }
        let start = if s.cell.col < frozen { 0 } else { frozen };
        let mut col = s.cell.col;
        while clip.left > from
            && clip.left > pane.clip.left
            && col > start
            && free(col - 1)
            && together(col)
        {
            col -= 1;
            clip.left = view.col_span(col as usize).0;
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
            p.text(&line.text, x, y);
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
                rule(y - text.ascent * 0.3);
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
    p.ctx.fill_text(
        &line.text,
        -width / 2.0,
        -(text.ascent - text.descent) / 2.0,
    );
    p.ctx.restore();
}

fn borders(p: &mut Painter<'_>, s: &Shown) {
    let a = s.area;
    if a.is_empty() {
        return;
    }
    let [left, right, top, bottom] = s.look.borders;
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

fn freeze_lines(p: &mut Painter<'_>, view: &View<'_>) {
    let a = view.scrolled();
    let (fr, fc) = (view.frozen_rows, view.frozen_cols);
    if fr > 0 {
        p.fill(Area::new(0.0, a.top - 1.0, view.width, a.top), FREEZE_LINE);
    }
    if fc > 0 {
        p.fill(
            Area::new(a.left - 1.0, 0.0, a.left, view.height),
            FREEZE_LINE,
        );
    }
}
