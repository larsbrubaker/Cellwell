//! Where a sheet is divided into pages: dashed lines in the normal view, and Page Break Preview,
//! which greys what is not printed and numbers the pages.

use std::sync::Arc;

use agg_gui::grid::{Area, CellRange};
use agg_gui::text::measure_advance;
use agg_gui::{Color, DrawCtx};
use gridcraft_engine::cmd::print::{
    PrintOptions, SheetLayout, layout_sheet, page_break_bands, print_range,
};
use gridcraft_engine::model::{Sheet, SheetViewMode, Workbook};

use super::paint::{Painter, WIDEST, skip_to_window};
use crate::book::SheetKey;
use crate::fonts::FontBook;
use crate::geometry::{View, block};

/// The most cells whose text is measured again after every edit.
const MEASURED: usize = 10_000;

/// How a sheet is divided into pages, for the grid, which asks again after every edit.
///
/// The engine measures the text of every cell, for what runs out over the last column. On a long
/// sheet that takes most of a second, so there it is left out: a page that only such text reaches
/// is not counted on screen. It is still printed, as printing does not come through here.
pub(super) fn layout_on_screen(wb: &Workbook, index: usize, sheet: &Sheet) -> Option<SheetLayout> {
    let long = sheet.cells.len() > MEASURED;
    let range = if long { print_range(sheet) } else { None };
    layout_sheet(wb, index, &PrintOptions::default(), range)
}

const AUTOMATIC: Color = Color::from_rgb8(0x8a, 0x93, 0xa3);
const LINE: Color = Color::from_rgb8(0x1a, 0x73, 0xe8);
const OUTSIDE: Color = Color::from_rgba8(0x60, 0x66, 0x70, 70);
const NUMBER: Color = Color::from_rgba8(0x60, 0x66, 0x70, 60);

/// The pages of the sheet shown, worked out again only when it changes.
#[derive(Default)]
pub(super) struct Pages {
    key: Option<SheetKey>,
    parts: Vec<Part>,
}

/// One printed area, and the first and last rows and columns of its pages.
struct Part {
    layout: SheetLayout,
    rows: Vec<(u32, u32)>,
    cols: Vec<(u32, u32)>,
}

impl Pages {
    fn sync(&mut self, key: SheetKey, wb: &Workbook, sheet: &Sheet) {
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        self.parts = layout_on_screen(wb, key.sheet, sheet)
            .into_iter()
            .map(|layout| {
                let (rows, cols) = page_break_bands(sheet, &layout);
                Part { layout, rows, cols }
            })
            .collect();
    }

    /// The lines between pages: whether each lies between rows, the row or column after it, and
    /// the printed cells it divides.
    pub fn breaks(&self) -> impl Iterator<Item = (bool, u32, CellRange)> + '_ {
        self.parts.iter().flat_map(|part| {
            let layout = &part.layout;
            let area = block(layout.area);
            let rows = layout.row_bands.iter().skip(1);
            let cols = layout.col_bands.iter().skip(1);
            rows.map(move |b| (true, b.0, area))
                .chain(cols.map(move |b| (false, b.0, area)))
        })
    }

    /// Whether a break before this row or column would divide printed cells.
    pub fn holds(&self, rows: bool, line: u32) -> bool {
        self.parts.iter().any(|part| {
            let a = part.layout.area;
            let (first, last) = if rows {
                (a.start.row, a.end.row)
            } else {
                (a.start.col, a.end.col)
            };
            first < line && line <= last
        })
    }

    pub fn paint(
        &mut self,
        p: &mut Painter<'_>,
        view: &View<'_>,
        (key, wb, sheet): (SheetKey, &Workbook, &Sheet),
        fonts: &FontBook,
    ) {
        let preview = sheet.view == SheetViewMode::PageBreakPreview;
        let paged = sheet.view == SheetViewMode::PageLayout;
        if paged || !preview && !sheet.show_page_breaks {
            return;
        }
        self.sync(key, wb, sheet);
        for pane in view.panes() {
            p.clipped(pane.clip, |p| {
                if preview {
                    self.preview(p, view, sheet, fonts);
                } else {
                    self.dashes(p, view, pane.clip);
                }
            });
        }
    }

    fn dashes(&self, p: &mut Painter<'_>, view: &View<'_>, clip: Area) {
        for part in &self.parts {
            for (_, last) in &part.rows {
                let y = view.row_span(*last as usize).1;
                dashed(p, (clip.left, y), (clip.right, y), AUTOMATIC);
            }
            for (_, last) in &part.cols {
                let x = view.col_span(*last as usize).1;
                dashed(p, (x, clip.top), (x, clip.bottom), AUTOMATIC);
            }
        }
    }

    fn preview(&self, p: &mut Painter<'_>, view: &View<'_>, sheet: &Sheet, fonts: &FontBook) {
        let cells = view.cells();
        let printed: Vec<Area> = self
            .parts
            .iter()
            .map(|part| view.range(block(part.layout.area)))
            .collect();
        // Everything but the first area is greyed; more than one is rare, and then only their
        // borders tell.
        if let [a] = printed.as_slice() {
            let (top, bottom) = (a.top.max(cells.top), a.bottom.max(cells.top));
            p.fill(Area::new(cells.left, cells.top, cells.right, top), OUTSIDE);
            p.fill(
                Area::new(cells.left, bottom, cells.right, cells.bottom),
                OUTSIDE,
            );
            p.fill(Area::new(cells.left, top, a.left, bottom), OUTSIDE);
            p.fill(Area::new(a.right, top, cells.right, bottom), OUTSIDE);
        }
        let mut number = 0;
        for (part, a) in self.parts.iter().zip(printed) {
            let layout = &part.layout;
            for (row, col) in &layout.pages {
                number += 1;
                let (Some(rows), Some(cols)) =
                    (layout.row_bands.get(*row), layout.col_bands.get(*col))
                else {
                    continue;
                };
                let page = Area::new(
                    view.col_span(cols.0 as usize).0,
                    view.row_span(rows.0 as usize).0,
                    view.col_span(cols.1 as usize).1,
                    view.row_span(rows.1 as usize).1,
                );
                let hidden = page.bottom < cells.top
                    || page.top > cells.bottom
                    || page.right < cells.left
                    || page.left > cells.right;
                if !hidden {
                    name(p, page, number, fonts);
                }
            }
            for (first, _) in layout.row_bands.iter().skip(1) {
                let y = view.row_span(*first as usize).0;
                let by_hand = sheet.print.row_breaks.contains(first);
                page_line(p, (a.left, y), (a.right, y), by_hand);
            }
            for (first, _) in layout.col_bands.iter().skip(1) {
                let x = view.col_span(*first as usize).0;
                let by_hand = sheet.print.col_breaks.contains(first);
                page_line(p, (x, a.top), (x, a.bottom), by_hand);
            }
            p.frame(a, 2.0, LINE);
        }
    }
}

/// `Page 3` across a page, no larger than fits it.
fn name(p: &mut Painter<'_>, page: Area, number: usize, fonts: &FontBook) {
    let text = format!("Page {number}");
    let font = fonts.face("", true, false);
    let size = (page.width() / 6.0)
        .min(page.height() / 2.0)
        .clamp(8.0, 64.0);
    let wide = measure_advance(font, &text, size);
    p.ctx.set_font(Arc::clone(font));
    p.ctx.set_font_size(size);
    p.ctx.set_fill_color(NUMBER);
    let x = (page.left + page.right - wide) / 2.0;
    p.text(&text, x, (page.top + page.bottom) / 2.0 + size * 0.36);
}

/// A whole number of either kind of dash.
const DASHES: f64 = 99.0;

/// A break made by hand is solid; one that only follows from the paper is dashed.
fn page_line(p: &mut Painter<'_>, from: (f64, f64), to: (f64, f64), by_hand: bool) {
    if by_hand {
        stroke(p, from, to, LINE, 2.0);
    } else {
        p.ctx.set_line_dash(&[7.0, 4.0], 0.0);
        stroke(p, from, to, LINE, 2.0);
        p.ctx.set_line_dash(&[], 0.0);
    }
}

fn dashed(p: &mut Painter<'_>, from: (f64, f64), to: (f64, f64), color: Color) {
    p.ctx.set_line_dash(&[5.0, 4.0], 0.0);
    stroke(p, from, to, color, 1.0);
    p.ctx.set_line_dash(&[], 0.0);
}

/// A line down or across. A sheet is millions of pixels tall, and a dashed line has to be cut to
/// the window before it is drawn: each of its dashes takes time also where nobody sees it.
fn stroke(p: &mut Painter<'_>, from: (f64, f64), to: (f64, f64), color: Color, width: f64) {
    let height = p.height;
    let from = (
        skip_to_window(from.0, DASHES),
        skip_to_window(from.1, DASHES),
    );
    let to = (to.0.min(WIDEST), to.1.min(height + 20.0));
    if from.0 > to.0 || from.1 > to.1 {
        return;
    }
    let ctx: &mut dyn DrawCtx = p.ctx;
    ctx.set_stroke_color(color);
    ctx.set_line_width(width);
    ctx.begin_path();
    ctx.move_to(from.0, height - from.1);
    ctx.line_to(to.0, height - to.1);
    ctx.stroke();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::Book;

    #[test]
    fn a_long_sheet_is_divided_as_the_engine_divides_it() {
        for rows in [100, 5_000] {
            let book = Book::large(rows);
            let wb = book.workbook().expect("a workbook");
            let sheet = &wb.sheets[0];
            let quick = layout_on_screen(wb, 0, sheet).expect("a layout");
            let full = layout_sheet(wb, 0, &PrintOptions::default(), None).expect("a layout");
            assert_eq!(quick.area, full.area);
            assert_eq!(quick.pages, full.pages);
            assert_eq!(quick.row_bands, full.row_bands);
            assert_eq!(quick.col_bands, full.col_bands);
            // Both ways through are tried.
            assert_eq!(sheet.cells.len() > MEASURED, rows == 5_000);
        }
    }
}
