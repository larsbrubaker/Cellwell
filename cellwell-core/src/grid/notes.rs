//! Notes, comments and links: the mark in a cell's corner, and the box with what is said there or
//! where a link goes. A box shows while the pointer is on its cell; a note can also stay open.

use std::sync::Arc;

use agg_gui::grid::Area;
use agg_gui::text::measure_advance;
use agg_gui::{Color, Point};
use gridcraft_engine::core::CellRef;
use gridcraft_engine::links::cell_link;
use gridcraft_engine::model::{Comment, Sheet};

use super::Grid;
use super::paint::Painter;
use crate::geometry::{View, block, cell_ref, pos as cell_pos};

const NOTE: Color = Color::from_rgb8(0xd1, 0x34, 0x38);
const THREAD: Color = Color::from_rgb8(0x7a, 0x3f, 0xb8);
const RESOLVED: Color = Color::from_rgb8(0x9a, 0xa2, 0xae);
const PAPER: Color = Color::from_rgb8(0xff, 0xfb, 0xe0);
const SHEET: Color = Color::from_rgb8(0xff, 0xff, 0xff);
const EDGE: Color = Color::from_rgb8(0xa8, 0xae, 0xb8);
const INK: Color = Color::from_rgb8(0x20, 0x24, 0x2a);
const FAINT: Color = Color::from_rgb8(0x5c, 0x64, 0x70);

const TEXT_SIZE: f64 = 12.0;
const STEP: f64 = 16.0;
const PAD: f64 = 8.0;
/// The widest the text in a box gets, and the most lines it has.
const ROOM: f64 = 230.0;
const MOST_LINES: usize = 14;

fn color(comment: &Comment) -> Color {
    match comment.threaded {
        true if comment.resolved => RESOLVED,
        true => THREAD,
        false => NOTE,
    }
}

/// A line in a box: a name is strong.
struct Line {
    text: String,
    strong: bool,
}

/// Where a box goes, and whose words are on it.
enum Paper<'a> {
    Beside(Option<&'a Comment>),
    Under,
}

/// What a comment's box says: each person, then what they wrote.
fn said(comment: &Comment) -> Vec<(String, String)> {
    let first = (comment.author.clone(), comment.text.clone());
    let others = comment.other_threads.iter().flat_map(|t| {
        std::iter::once((t.author.clone(), t.text.clone())).chain(t.replies.iter().cloned())
    });
    std::iter::once(first)
        .chain(comment.replies.iter().cloned())
        .chain(others)
        .collect()
}

fn area_of(view: &View<'_>, sheet: &Sheet, cell: CellRef) -> Area {
    match sheet.merge_at(cell) {
        Some(whole) => view.range(block(whole)),
        None => view.cell(cell_pos(cell)),
    }
}

impl Grid {
    /// The cell under the pointer that has something to say, and whether that changed.
    pub(super) fn hover(&mut self, pos: Option<Point>) {
        let over = pos.and_then(|pos| {
            let hit = self.with_view(|v| v.hit(pos)).flatten()?;
            let agg_gui::grid::GridHit::Cell(cell) = hit else {
                return None;
            };
            let book = self.book.borrow();
            let sheet = book.sheet()?;
            let cell = cell_ref(cell);
            let cell = sheet.merge_at(cell).map_or(cell, |m| m.start);
            let link = || cell_link(book.workbook()?, book.key().sheet, cell);
            (sheet.comments.contains_key(&cell) || link().is_some()).then_some(cell)
        });
        if over != self.hovered {
            self.hovered = over;
            agg_gui::animation::request_draw();
        }
    }

    /// The link of the cell under a position, for a press with Cmd or Ctrl held.
    pub(super) fn link_at(&mut self, pos: Point) -> Option<CellRef> {
        self.hover(Some(pos));
        let cell = self.hovered?;
        let book = self.book.borrow();
        cell_link(book.workbook()?, book.key().sheet, cell).map(|_| cell)
    }

    /// The corner marks of the cells in view.
    pub(super) fn paint_marks(&self, p: &mut Painter<'_>, view: &View<'_>, sheet: &Sheet) {
        for pane in view.panes() {
            p.clipped(pane.clip, |p| {
                let rows = pane.rows.start as u32..pane.rows.end as u32;
                let from = CellRef::new(rows.start, 0);
                let to = CellRef::new(rows.end, 0);
                for (cell, comment) in sheet.comments.range(from..to) {
                    if !pane.cols.contains(&(cell.col as usize)) {
                        continue;
                    }
                    let a = area_of(view, sheet, *cell);
                    let side = (6.5 * view.zoom).clamp(4.0, 12.0).min(a.width());
                    let top = p.height - a.top;
                    let (corner, along) = if view.mirrored {
                        (a.left, a.left + side)
                    } else {
                        (a.right - 1.0, a.right - 1.0 - side)
                    };
                    p.ctx.set_fill_color(color(comment));
                    p.ctx.begin_path();
                    p.ctx.move_to(along, top);
                    p.ctx.line_to(corner, top);
                    p.ctx.line_to(corner, top - side);
                    p.ctx.close_path();
                    p.ctx.fill();
                }
            });
        }
    }

    /// The boxes that are open: notes left showing, and the one under the pointer over them.
    pub(super) fn paint_notes(&self, p: &mut Painter<'_>, view: &View<'_>, sheet: &Sheet) {
        let book = self.book.borrow();
        let all = book.session.show_all_notes;
        let seen = |cell: CellRef| {
            let shown = |p: &agg_gui::grid::Pane| {
                p.rows.contains(&(cell.row as usize)) && p.cols.contains(&(cell.col as usize))
            };
            view.panes().iter().any(shown)
        };
        let hovered = self.hovered.filter(|_| self.drag.is_none());
        for (cell, comment) in &sheet.comments {
            let open = !comment.threaded && (comment.visible || all);
            if open && hovered != Some(*cell) && seen(*cell) {
                self.paint_box(p, view, area_of(view, sheet, *cell), Some(comment), None);
            }
        }
        let Some(cell) = hovered.filter(|c| seen(*c)) else {
            return;
        };
        let wb = book.workbook();
        let link = wb.and_then(|wb| cell_link(wb, book.key().sheet, cell));
        let link = link.map(|l| {
            let key = match agg_gui::platform::use_mac_key_bindings() {
                true => "Cmd",
                false => "Ctrl",
            };
            // The tip is the author's; where it really goes is always shown too.
            let tip = l.tooltip.filter(|t| !t.is_empty());
            (tip, l.target, format!("{key}+click to open"))
        });
        let comment = sheet.comments.get(&cell);
        if comment.is_some() || link.is_some() {
            self.paint_box(p, view, area_of(view, sheet, cell), comment, link);
        }
    }

    /// What the rule of the active cell says of it, under the cell.
    pub(super) fn paint_prompt(
        &self,
        p: &mut Painter<'_>,
        view: &View<'_>,
        sheet: &Sheet,
        prompt: Option<(CellRef, String, String)>,
    ) {
        let Some((cell, title, text)) = prompt else {
            return;
        };
        let seen = |p: &agg_gui::grid::Pane| {
            p.rows.contains(&(cell.row as usize)) && p.cols.contains(&(cell.col as usize))
        };
        if !view.panes().iter().any(seen) {
            return;
        }
        let area = area_of(view, sheet, cell);
        let lines = [(title, true), (text, false)];
        let lines = lines.into_iter().filter(|(text, _)| !text.is_empty());
        self.lay_box(p, view, area, lines, Paper::Under);
    }

    fn paint_box(
        &self,
        p: &mut Painter<'_>,
        view: &View<'_>,
        cell: Area,
        comment: Option<&Comment>,
        link: Option<(Option<String>, String, String)>,
    ) {
        let mut lines: Vec<(String, bool)> = Vec::new();
        let mut add = |text: &str, strong: bool| lines.push((text.to_string(), strong));
        if let Some(comment) = comment {
            for (who, text) in said(comment) {
                if !who.is_empty() {
                    add(&who, true);
                }
                add(&text, false);
            }
            if comment.resolved {
                add("Resolved", true);
            }
        }
        if let Some((tip, target, how)) = link {
            if let Some(tip) = tip {
                add(&tip, false);
            }
            add(&target, true);
            add(&how, false);
        }
        self.lay_box(p, view, cell, lines.into_iter(), Paper::Beside(comment));
    }

    /// A box with these texts, some of them strong, beside or under a cell.
    fn lay_box(
        &self,
        p: &mut Painter<'_>,
        view: &View<'_>,
        cell: Area,
        texts: impl Iterator<Item = (String, bool)>,
        paper: Paper<'_>,
    ) {
        let (plain, bold) = (
            self.fonts.ui(),
            Arc::clone(self.fonts.face("", true, false)),
        );
        let measure = |t: &str| measure_advance(&plain, t, TEXT_SIZE);
        let mut lines: Vec<Line> = Vec::new();
        for (text, strong) in texts {
            for part in crate::look::wrap(&text, ROOM, measure) {
                lines.push(Line {
                    text: part.text,
                    strong,
                });
            }
        }
        if lines.len() > MOST_LINES {
            lines.truncate(MOST_LINES);
            lines.push(Line {
                text: "\u{2026}".into(),
                strong: false,
            });
        }
        let width_of = |l: &Line| {
            let font = if l.strong { &bold } else { &plain };
            measure_advance(font, &l.text, TEXT_SIZE)
        };
        let wide = lines.iter().map(width_of).fold(60.0, f64::max) + 2.0 * PAD;
        let tall = lines.len() as f64 * STEP + 2.0 * PAD - 4.0;
        // Beside the cell; on its left where the right has no room.
        let mut left = cell.right + 10.0;
        let mut from = cell.right;
        if left + wide > view.cells().right - 16.0 {
            left = (cell.left - 10.0 - wide).max(view.cells().left);
            from = cell.left;
        }
        let mut top = (cell.top - 4.0)
            .min(view.height - 16.0 - tall)
            .max(view.header_h);
        let under = matches!(paper, Paper::Under);
        if under {
            left = (cell.left + 12.0)
                .min(view.cells().right - 16.0 - wide)
                .max(view.cells().left);
            top = cell.bottom + 6.0;
            if top + tall > view.height - 16.0 {
                top = (cell.top - 6.0 - tall).max(view.header_h);
            }
        }
        let a = Area::new(
            left.round(),
            top.round(),
            (left + wide).round(),
            (top + tall).round(),
        );
        if !under {
            p.ctx.set_stroke_color(EDGE);
            p.ctx.set_line_width(1.0);
            p.ctx.begin_path();
            p.ctx.move_to(from, p.height - cell.top - 1.0);
            let near = if from <= left { a.left } else { a.right };
            p.ctx.line_to(near, p.height - a.top - 6.0);
            p.ctx.stroke();
        }
        let comment = match paper {
            Paper::Beside(comment) => comment,
            Paper::Under => None,
        };
        let shade = Color::from_rgba8(0, 0, 0, 40);
        p.fill(
            Area::new(a.left + 2.0, a.top + 2.0, a.right + 2.0, a.bottom + 2.0),
            shade,
        );
        let note = comment.is_some_and(|c| !c.threaded);
        p.fill(a, if note || under { PAPER } else { SHEET });
        p.frame(a, 1.0, EDGE);
        if let Some(comment) = comment {
            p.fill(
                Area::new(a.left, a.top, a.left + 3.0, a.bottom),
                color(comment),
            );
        }
        for (i, line) in lines.iter().enumerate() {
            p.ctx
                .set_font(Arc::clone(if line.strong { &bold } else { &plain }));
            p.ctx.set_font_size(TEXT_SIZE);
            p.ctx.set_fill_color(if line.strong { INK } else { FAINT });
            p.text(
                &line.text,
                a.left + PAD,
                a.top + PAD + 9.0 + i as f64 * STEP,
            );
        }
    }
}
