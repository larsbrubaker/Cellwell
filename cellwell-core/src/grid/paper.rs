//! The page layout view: the cells on the pages they are printed on, with the margins as space
//! between the pages' rows and columns, and the headers and footers in them.
//!
//! The engine divides the sheet. This says where each page is, for [`crate::geometry`] to set the
//! rows and columns apart, and draws the paper under the cells. Cells that are not printed lie
//! beside the paper; one empty page follows the last, to go on writing on.

use std::sync::Arc;

use agg_gui::grid::{Area, LineSizes, Pane};
use agg_gui::text::measure_advance;
use agg_gui::{Color, Point};
use gridcraft_engine::cmd::print::{
    HfContext, HfSection, SheetLayout, expand_header_footer, hf_date_time, page_break_bands,
};
use gridcraft_engine::core::{CellRef, MAX_COLS, MAX_ROWS, RangeRef};
use gridcraft_engine::model::{Sheet, Workbook};

use super::Grid;
use super::pages::layout_on_screen;
use super::paint::Painter;
use super::ruler::Along;
use crate::fonts::FontBook;
use crate::geometry::{Band, View};

/// Between two pages, at 100% zoom.
const GAP: f64 = 16.0;
/// Points in a sheet pixel.
const POINTS: f64 = 0.75;
const DESK: Color = Color::from_rgb8(0xd5, 0xd9, 0xe0);
const EDGE: Color = Color::from_rgb8(0xb4, 0xba, 0xc4);
/// Cells that are not printed.
const LOOSE: Color = Color::from_rgb8(0xe9, 0xeb, 0xef);
const HINT: Color = Color::from_rgb8(0x8a, 0x93, 0xa3);
const HINT_BACK: Color = Color::from_rgb8(0xee, 0xf3, 0xfc);

/// A header or footer: the row and column of its page, and which it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Margin {
    row: usize,
    col: usize,
    footer: bool,
}

/// The pages of a sheet.
pub struct Paper {
    layout: SheetLayout,
    pub rows: Vec<Band>,
    pub cols: Vec<Band>,
    /// Which of those are on paper. The last of them can be the empty page.
    on: (std::ops::Range<usize>, std::ops::Range<usize>),
    /// Sheet pixels in a point of paper.
    unit: f64,
    context: HfContext,
}

impl Paper {
    pub fn of(wb: &Workbook, index: usize, sheet: &Sheet) -> Option<Self> {
        let layout = layout_on_screen(wb, index, sheet)?;
        let unit = 1.0 / (POINTS * f64::from(layout.scale));
        let [left, right, top, bottom, ..] = layout.margins.map(|m| f64::from(m) * unit);
        let (wide, tall) = (
            f64::from(layout.page_w) * unit - left - right,
            f64::from(layout.page_h) * unit - top - bottom,
        );
        let (rows, cols) = bands(sheet, &layout);
        // A page's own room for repeated rows and columns, and for the names of all.
        let rows_above = |first: u32| {
            let sizes =
                |(a, b): (u32, u32)| (a..=b).filter(|r| *r < first).map(|r| sheet.row_height(r));
            let titles: f32 = layout.title_rows.into_iter().flat_map(sizes).sum();
            f64::from(titles + layout.heading_h)
        };
        let cols_before = |first: u32| {
            let sizes =
                |(a, b): (u32, u32)| (a..=b).filter(|c| *c < first).map(|c| sheet.col_width(c));
            let titles: f32 = layout.title_cols.into_iter().flat_map(sizes).sum();
            f64::from(titles + layout.heading_w)
        };
        let used = sheet.used_range();
        let area = layout.area;
        let (rows, on_rows) = set_out(
            rows,
            (area.start.row, used.map(|u| u.end.row)),
            (top, tall, bottom),
            &rows_above,
        );
        let (cols, on_cols) = set_out(
            cols,
            (area.start.col, used.map(|u| u.end.col)),
            (left, wide, right),
            &cols_before,
        );
        let (date, time) = hf_date_time(wb);
        let context = HfContext {
            pages: layout.pages.len(),
            sheet: sheet.name.clone(),
            date,
            time,
            ..HfContext::default()
        };
        Some(Self {
            layout,
            rows,
            cols,
            on: (on_rows, on_cols),
            unit,
            context,
        })
    }

    /// Names the file, for headers that say it.
    pub fn named(mut self, file: String, path: String) -> Self {
        (self.context.file, self.context.path) = (file, path);
        self
    }

    /// The bands of an axis in view, and where their lines are.
    fn shown(
        bands: &[Band],
        lines: &impl LineSizes,
        view: (std::ops::Range<usize>, impl Fn(usize) -> (f64, f64)),
    ) -> Vec<(usize, f64, f64)> {
        let (range, span) = view;
        let from = bands.partition_point(|b| (b.lines.1 as usize) < range.start);
        let mut out = Vec::new();
        // One more on each side: its margins can be in view without its cells.
        let from = from.saturating_sub(1);
        for (i, band) in bands.iter().enumerate().skip(from) {
            let first = lines.next_sized(band.lines.0 as usize);
            let last = lines.prev_sized(band.lines.1 as usize);
            if let (Some(first), Some(last)) = (first, last)
                && first <= last
                && last >= band.lines.0 as usize
                && first <= band.lines.1 as usize
            {
                out.push((i, span(first).0, span(last).1));
                if first > range.end {
                    break;
                }
            }
        }
        out
    }

    fn shown_rows(&self, view: &View<'_>) -> Vec<(usize, f64, f64)> {
        let seen = in_view(view.rows, view.scroll.1, view.height, view.zoom);
        Self::shown(&self.rows, view.rows, (seen, |r| view.row_span(r)))
    }

    fn shown_cols(&self, view: &View<'_>) -> Vec<(usize, f64, f64)> {
        let seen = in_view(view.cols, view.scroll.0, view.width, view.zoom);
        Self::shown(&self.cols, view.cols, (seen, |c| view.col_span(c)))
    }

    /// The paper of a page whose cells start at `x`, `y`.
    fn sheet_of_paper(&self, view: &View<'_>, row: usize, col: usize, (x, y): (f64, f64)) -> Area {
        let zoom = view.zoom;
        let left = x - (self.cols[col].before - GAP) * zoom;
        let top = y - (self.rows[row].before - GAP) * zoom;
        let size = |points: f32| f64::from(points) * self.unit * zoom;
        Area::new(
            left.round(),
            top.round(),
            (left + size(self.layout.page_w)).round(),
            (top + size(self.layout.page_h)).round(),
        )
    }

    /// An inch of paper on screen.
    pub(super) fn inch(&self, view: &View<'_>) -> f64 {
        72.0 * self.unit * view.zoom
    }

    /// The pages in view along one axis, for its ruler.
    pub(super) fn along(&self, view: &View<'_>, rows: bool) -> Vec<Along> {
        let [left, right, top, bottom, ..] = self.layout.margins;
        let (shown, bands, on) = if rows {
            (self.shown_rows(view), &self.rows, &self.on.0)
        } else {
            (self.shown_cols(view), &self.cols, &self.on.1)
        };
        let (before, after, size) = if rows {
            (top, bottom, self.layout.page_h)
        } else {
            (left, right, self.layout.page_w)
        };
        let points = |v: f32| f64::from(v) * self.unit * view.zoom;
        let pages = shown.into_iter().filter(|(i, ..)| on.contains(i));
        let place = |(i, start, _): (usize, f64, f64)| {
            let from = (start - (bands[i].before - GAP) * view.zoom).round();
            let to = from + points(size);
            Along {
                paper: (from, to),
                inner: (from + points(before), to - points(after)),
            }
        };
        pages.map(place).collect()
    }

    /// The number of a page; `None` for the empty one after the last.
    fn number(&self, row: usize, col: usize) -> Option<usize> {
        let at = (
            row.checked_sub(self.on.0.start)?,
            col.checked_sub(self.on.1.start)?,
        );
        self.layout.pages.iter().position(|p| *p == at)
    }

    /// The desk, the paper on it, and what of each pane's cells lies together, for the gridlines.
    pub(super) fn paint(&self, p: &mut Painter<'_>, view: &View<'_>) {
        let cells = view.cells();
        p.fill(cells, DESK);
        let (rows, cols) = (self.shown_rows(view), self.shown_cols(view));
        p.clipped(cells, |p| {
            for &(row, top, bottom) in &rows {
                for &(col, left, right) in &cols {
                    if self.on.0.contains(&row) && self.on.1.contains(&col) {
                        let a = self.sheet_of_paper(view, row, col, (left, top));
                        p.fill(
                            Area::new(a.left - 1.0, a.top - 1.0, a.right + 1.0, a.bottom + 1.0),
                            EDGE,
                        );
                        p.fill(a, Color::white());
                    } else {
                        p.fill(Area::new(left, top, right, bottom), LOOSE);
                    }
                }
            }
        });
    }

    /// The parts of a pane that lie together, for lines that must not cross the space between.
    pub(super) fn parts(&self, view: &View<'_>, pane: &Pane) -> Vec<Pane> {
        let mut parts = Vec::new();
        let cols = self.shown_cols(view);
        for (row, top, bottom) in self.shown_rows(view) {
            for &(col, left, right) in &cols {
                let mut part = pane.clone();
                part.clip = pane.clip.intersect(&Area::new(left, top, right, bottom));
                let within = |range: &std::ops::Range<usize>, band: &Band| {
                    let (first, last) = (band.lines.0 as usize, band.lines.1 as usize);
                    range.start.max(first)..range.end.min(last + 1)
                };
                part.rows = within(&pane.rows, &self.rows[row]);
                part.cols = within(&pane.cols, &self.cols[col]);
                if !part.clip.is_empty() && !part.rows.is_empty() && !part.cols.is_empty() {
                    parts.push(part);
                }
            }
        }
        parts
    }

    /// The rows and columns printed again on the pages in view, and where their cells are.
    pub(super) fn repeated(&self, view: &View<'_>, sheet: &Sheet) -> Vec<(CellRef, Area)> {
        let (rows, cols) = (self.layout.title_rows, self.layout.title_cols);
        if rows.is_none() && cols.is_none() {
            return Vec::new();
        }
        // Those that come before a page, laid out to end where its own cells start.
        let before =
            |titles: Option<(u32, u32)>, first: u32, start: f64, size: &dyn Fn(u32) -> f32| {
                let mut spans = Vec::new();
                let mut end = start;
                for line in titles.into_iter().flat_map(|(a, b)| (a..=b).rev()) {
                    let size = f64::from(size(line)) * view.zoom;
                    if line < first && size > 0.0 {
                        spans.push((line, end - size, end));
                        end -= size;
                    }
                }
                spans
            };
        let own = |spans: &mut dyn Iterator<Item = (usize, f64, f64)>| -> Vec<(u32, f64, f64)> {
            spans.map(|(line, a, b)| (line as u32, a, b)).collect()
        };
        let mut found = Vec::new();
        let shown_cols = self.shown_cols(view);
        for (row, top, _) in self.shown_rows(view) {
            for &(col, left, _) in &shown_cols {
                if self.number(row, col).is_none() {
                    continue;
                }
                let ((r0, r1), (c0, c1)) = (self.rows[row].lines, self.cols[col].lines);
                let title_rows = before(rows, r0, top, &|r| sheet.row_height(r));
                let title_cols = before(cols, c0, left, &|c| sheet.col_width(c));
                let rows = own(&mut view.row_spans(r0 as usize..r1 as usize + 1));
                let cols = own(&mut view.col_spans(c0 as usize..c1 as usize + 1));
                let mut cross = |rows: &[(u32, f64, f64)], cols: &[(u32, f64, f64)]| {
                    for &(row, top, bottom) in rows {
                        for &(col, left, right) in cols {
                            let area = Area::new(left, top, right, bottom);
                            found.push((CellRef::new(row, col), area));
                        }
                    }
                };
                cross(&title_rows, &cols);
                cross(&rows, &title_cols);
                cross(&title_rows, &title_cols);
            }
        }
        let cells = view.cells();
        found.retain(|(_, a)| !a.intersect(&cells).is_empty());
        found
    }

    /// The headers and footers of the pages in view, and where there is room for them.
    fn margins(&self, view: &View<'_>) -> Vec<(Margin, Area)> {
        let mut found = Vec::new();
        let cols = self.shown_cols(view);
        let [_, _, top, bottom, ..] = self
            .layout
            .margins
            .map(|m| f64::from(m) * self.unit * view.zoom);
        for (row, y, _) in self.shown_rows(view) {
            for &(col, x, _) in &cols {
                if self.number(row, col).is_none() {
                    continue;
                }
                let a = self.sheet_of_paper(view, row, col, (x, y));
                for footer in [false, true] {
                    let area = if footer {
                        Area::new(a.left, a.bottom - bottom, a.right, a.bottom)
                    } else {
                        Area::new(a.left, a.top, a.right, a.top + top)
                    };
                    found.push((Margin { row, col, footer }, area));
                }
            }
        }
        found
    }

    /// The headers and footers, and a hint in the one the pointer is on.
    pub(super) fn paint_margins(
        &self,
        p: &mut Painter<'_>,
        view: &View<'_>,
        fonts: &FontBook,
        pointed: Option<Margin>,
    ) {
        let settings = &self.layout.settings;
        for (margin, area) in self.margins(view) {
            let Some(index) = self.number(margin.row, margin.col) else {
                continue;
            };
            let context = HfContext {
                page: index + 1,
                ..self.context.clone()
            };
            let which = settings.hf_page(index == 0, index + 1);
            let sections = expand_header_footer(settings.hf(which, margin.footer), &context);
            let clip = area.intersect(&view.cells());
            p.clipped(clip, |p| {
                if pointed == Some(margin) {
                    let inset = Area::new(
                        area.left + 6.0,
                        area.top + 4.0,
                        area.right - 6.0,
                        area.bottom - 4.0,
                    );
                    p.fill(inset, HINT_BACK);
                }
                if sections.iter().all(|s| s.text.trim().is_empty()) {
                    if pointed == Some(margin) {
                        let text = if margin.footer {
                            "Add a footer"
                        } else {
                            "Add a header"
                        };
                        hint(p, area, text, fonts);
                    }
                    return;
                }
                for (i, section) in sections.iter().enumerate() {
                    self.section(p, area, (i, section), margin.footer, view.zoom, fonts);
                }
            });
        }
    }

    fn section(
        &self,
        p: &mut Painter<'_>,
        area: Area,
        (place, section): (usize, &HfSection),
        footer: bool,
        zoom: f64,
        fonts: &FontBook,
    ) {
        let settings = &self.layout.settings;
        // Points of paper on screen.
        let unit = self.unit * zoom;
        let scale = if settings.hf_scale_with_doc {
            f64::from(self.layout.scale)
        } else {
            1.0
        };
        let size = f64::from(section.size.unwrap_or(10.0).clamp(1.0, 72.0)) * scale * unit;
        let [left, right, _, _, header_edge, footer_edge] =
            self.layout.margins.map(|m| f64::from(m) * unit);
        let (left, right) = if settings.hf_align_with_margins {
            (left, right)
        } else {
            let side = 0.7 * 72.0 * unit;
            let side = side.min(area.width() / 4.0);
            (side, side)
        };
        let font = fonts.face("", section.bold, section.italic);
        let lines: Vec<&str> = section.text.split('\n').take(20).collect();
        for (i, line) in lines.iter().enumerate() {
            let wide = measure_advance(font, line, size);
            let x = match place {
                0 => area.left + left,
                1 => (area.left + area.right - wide) / 2.0,
                _ => area.right - right - wide,
            };
            let step = size * 1.2;
            let y = if footer {
                area.bottom - footer_edge - size * 0.22 - (lines.len() - 1 - i) as f64 * step
            } else {
                area.top + header_edge + size * 0.8 + i as f64 * step
            };
            p.ctx.set_font(Arc::clone(font));
            p.ctx.set_font_size(size);
            p.ctx.set_fill_color(Color::black());
            p.text(line, x, y);
        }
    }

    pub(super) fn margin_at(&self, view: &View<'_>, pos: Point) -> Option<Margin> {
        if !view.cells().contains(pos) {
            return None;
        }
        let found = self
            .margins(view)
            .into_iter()
            .find(|(_, a)| a.contains(pos));
        found.map(|(margin, _)| margin)
    }
}

/// The lines some of which can be on a screen `extent` long, and those next to them.
fn in_view(lines: &impl LineSizes, scroll: f64, extent: f64, zoom: f64) -> std::ops::Range<usize> {
    let from = lines.at(scroll.max(0.0) / zoom);
    let to = lines.at((scroll + extent) / zoom);
    from.unwrap_or(lines.count())..to.unwrap_or(lines.count())
}

fn hint(p: &mut Painter<'_>, area: Area, text: &str, fonts: &FontBook) {
    let font = fonts.face("", false, false);
    let size = 13.0;
    let wide = measure_advance(font, text, size);
    p.ctx.set_font(Arc::clone(font));
    p.ctx.set_font_size(size);
    p.ctx.set_fill_color(HINT);
    let x = (area.left + area.right - wide) / 2.0;
    p.text(text, x, (area.top + area.bottom) / 2.0 + size * 0.36);
}

type Spans = Vec<(u32, u32)>;

/// The first and last rows and columns of the pages. Without a print area the last page is
/// filled up, and an empty one follows it.
fn bands(sheet: &Sheet, layout: &SheetLayout) -> (Spans, Spans) {
    if sheet.print.print_area.is_some() {
        return (layout.row_bands.clone(), layout.col_bands.clone());
    }
    let (mut rows, mut cols) = page_break_bands(sheet, layout);
    let next = |spans: &Spans, max: u32| spans.last().map(|l| l.1 + 1).filter(|l| *l < max);
    if let (Some(row), Some(col)) = (next(&rows, MAX_ROWS), next(&cols, MAX_COLS)) {
        let mut empty = layout.clone();
        empty.area = RangeRef::cell(CellRef::new(row, col));
        (empty.row_bands, empty.col_bands) = (vec![(row, row)], vec![(col, col)]);
        let (more_rows, more_cols) = page_break_bands(sheet, &empty);
        rows.extend(more_rows);
        cols.extend(more_cols);
    }
    (rows, cols)
}

/// Puts the pages of one axis one after another, with the lines that are not printed beside them,
/// and says which are pages.
fn set_out(
    spans: Spans,
    (first, used): (u32, Option<u32>),
    (before, room, after): (f64, f64, f64),
    taken: &impl Fn(u32) -> f64,
) -> (Vec<Band>, std::ops::Range<usize>) {
    let loose = |lines| Band {
        lines,
        before: GAP,
        room: 0.0,
        after: 0.0,
    };
    let last = spans.last().map_or(first, |l| l.1);
    let mut out = Vec::with_capacity(spans.len() + 2);
    if first > 0 {
        out.push(loose((0, first - 1)));
    }
    let start = out.len();
    for lines in spans {
        let taken = taken(lines.0);
        out.push(Band {
            lines,
            before: GAP + before + taken,
            room: room - taken,
            after,
        });
    }
    let on = start..out.len();
    if let Some(used) = used.filter(|used| *used > last) {
        out.push(loose((last + 1, used)));
    }
    if let Some(end) = out.last_mut() {
        end.after += GAP;
    }
    (out, on)
}

impl Grid {
    /// The header or footer under the pointer, in the page layout view.
    pub(super) fn margin_at(&self, pos: Point) -> Option<Margin> {
        let paper = self.lines.as_ref()?.2.paper.as_ref()?;
        paper.margin_at(&self.view()?, pos)
    }

    /// Keeps up with the pointer, to show where a header can be written.
    pub(super) fn point_at_margin(&mut self, pos: Point) -> bool {
        let found = self.margin_at(pos);
        if found != self.margin {
            self.margin = found;
            agg_gui::animation::request_draw();
        }
        found.is_some()
    }
}
