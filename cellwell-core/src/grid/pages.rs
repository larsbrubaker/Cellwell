//! Where a sheet is divided into pages: dashed lines in the normal view, and Page Break Preview,
//! which greys what is not printed and numbers the pages.

use std::sync::Arc;

use agg_gui::grid::{Area, CellRange};
use agg_gui::text::measure_advance;
use agg_gui::{Color, DrawCtx};
use gridcraft_engine::cmd::print::{PrintOptions, SheetLayout, layouts, page_break_bands};
use gridcraft_engine::model::{Sheet, SheetViewMode, Workbook};

use super::paint::Painter;
use crate::book::SheetKey;
use crate::fonts::FontBook;
use crate::geometry::{View, block};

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
        self.parts = layouts(wb, &PrintOptions::default())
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

fn stroke(p: &mut Painter<'_>, from: (f64, f64), to: (f64, f64), color: Color, width: f64) {
    let height = p.height;
    let ctx: &mut dyn DrawCtx = p.ctx;
    ctx.set_stroke_color(color);
    ctx.set_line_width(width);
    ctx.begin_path();
    ctx.move_to(from.0, height - from.1);
    ctx.line_to(to.0, height - to.1);
    ctx.stroke();
}
