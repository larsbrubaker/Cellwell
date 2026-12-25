//! Where rows and columns are on screen.
//!
//! Coordinates here are logical pixels from the grid's **top-left**, Y down, because rows count
//! down; [`crate::grid`]'s painter turns them over into agg-gui's Y-up space in one place. The
//! grid has up to four panes: frozen or scrolled rows, by frozen or scrolled columns.

use agg_gui::Point;
use gridcraft_engine::core::{CellRef, MAX_COLS, MAX_ROWS, RangeRef};
use gridcraft_engine::model::{LineIndex, Sheet};

/// A rectangle with Y down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Area {
    pub fn new(left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
    pub fn width(&self) -> f64 {
        self.right - self.left
    }
    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }
    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.left && p.x < self.right && p.y >= self.top && p.y < self.bottom
    }
    pub fn intersect(&self, o: &Area) -> Area {
        Area::new(
            self.left.max(o.left),
            self.top.max(o.top),
            self.right.min(o.right),
            self.bottom.min(o.bottom),
        )
    }
}

/// The sizes of a sheet's rows and columns, indexed for fast lookup. Rebuilt when the sheet
/// changes, since building walks every row that has its own height.
pub struct Lines {
    pub rows: LineIndex,
    pub cols: LineIndex,
    pub used: Option<RangeRef>,
    pub freeze: (u32, u32),
    pub zoom: f64,
}

impl Lines {
    pub fn of(sheet: &Sheet) -> Self {
        Self {
            rows: LineIndex::new(&sheet.rows, sheet.default_row_height, MAX_ROWS),
            cols: LineIndex::new(&sheet.cols, sheet.default_col_width, MAX_COLS),
            used: sheet.used_range(),
            freeze: sheet.freeze.unwrap_or((0, 0)),
            zoom: (f64::from(sheet.zoom) / 100.0).clamp(0.1, 4.0),
        }
    }
}

/// Part of the grid that scrolls as one: its rows, its columns, and where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub rows: (u32, u32),
    pub cols: (u32, u32),
    pub clip: Area,
}

/// One frame's view of the sheet.
pub struct View<'a> {
    pub lines: &'a Lines,
    pub width: f64,
    pub height: f64,
    /// Scrolled distance in screen pixels, already on whole device pixels.
    pub scroll: (f64, f64),
    pub header_w: f64,
    pub header_h: f64,
    /// Device pixels per logical pixel, which edges are rounded to.
    pub scale: f64,
}

impl View<'_> {
    fn snap(&self, v: f64) -> f64 {
        (v * self.scale).round() / self.scale
    }
    fn col_start(&self, col: u32) -> f64 {
        self.lines.cols.start(col) * self.lines.zoom
    }
    fn row_start(&self, row: u32) -> f64 {
        self.lines.rows.start(row) * self.lines.zoom
    }
    pub fn frozen_w(&self) -> f64 {
        self.snap(self.col_start(self.lines.freeze.1))
    }
    pub fn frozen_h(&self) -> f64 {
        self.snap(self.row_start(self.lines.freeze.0))
    }
    /// The area that holds cells (all but the headers).
    pub fn cells(&self) -> Area {
        Area::new(self.header_w, self.header_h, self.width, self.height)
    }
    /// The part of [`cells`](Self::cells) that scrolls.
    pub fn scrolled(&self) -> Area {
        Area::new(
            self.header_w + self.frozen_w(),
            self.header_h + self.frozen_h(),
            self.width,
            self.height,
        )
    }

    /// The left edge of `col` when it is laid out with `beside` (in the same pane): the far edge
    /// of the last frozen column is not where the next, scrolled, column starts.
    fn col_edge(&self, col: u32, beside: u32) -> f64 {
        let at = self.col_start(col);
        self.header_w
            + if beside < self.lines.freeze.1 {
                self.snap(at)
            } else {
                self.snap(at) - self.scroll.0
            }
    }
    fn row_edge(&self, row: u32, beside: u32) -> f64 {
        let at = self.row_start(row);
        self.header_h
            + if beside < self.lines.freeze.0 {
                self.snap(at)
            } else {
                self.snap(at) - self.scroll.1
            }
    }
    pub fn col_span(&self, col: u32) -> (f64, f64) {
        (self.col_edge(col, col), self.col_edge(col + 1, col))
    }
    pub fn row_span(&self, row: u32) -> (f64, f64) {
        (self.row_edge(row, row), self.row_edge(row + 1, row))
    }
    pub fn cell(&self, c: CellRef) -> Area {
        self.range(RangeRef::cell(c))
    }
    pub fn range(&self, r: RangeRef) -> Area {
        let (left, _) = self.col_span(r.start.col);
        let (_, right) = self.col_span(r.end.col);
        let (top, _) = self.row_span(r.start.row);
        let (_, bottom) = self.row_span(r.end.row);
        Area::new(left, top, right, bottom)
    }

    pub fn col_at(&self, x: f64) -> u32 {
        let x = (x - self.header_w).max(0.0);
        let x = if x < self.frozen_w() {
            x
        } else {
            x + self.scroll.0
        };
        self.lines.cols.at(x / self.lines.zoom).min(MAX_COLS - 1)
    }
    pub fn row_at(&self, y: f64) -> u32 {
        let y = (y - self.header_h).max(0.0);
        let y = if y < self.frozen_h() {
            y
        } else {
            y + self.scroll.1
        };
        self.lines.rows.at(y / self.lines.zoom).min(MAX_ROWS - 1)
    }
    pub fn cell_at(&self, p: Point) -> CellRef {
        CellRef::new(self.row_at(p.y), self.col_at(p.x))
    }

    /// The panes with anything to draw, scrolled part first.
    pub fn panes(&self) -> Vec<Pane> {
        let cells = self.cells();
        let scrolled = self.scrolled();
        let (fr, fc) = self.lines.freeze;
        let mut rows = Vec::new();
        let mut cols = Vec::new();
        if !(Area {
            left: 0.0,
            right: 1.0,
            ..scrolled
        })
        .is_empty()
        {
            let first = self.row_at(scrolled.top).max(fr);
            rows.push(((first, self.row_at(self.height)), scrolled.top, self.height));
        }
        if fr > 0 {
            rows.push(((0, fr - 1), cells.top, scrolled.top.min(self.height)));
        }
        if scrolled.width() > 0.0 {
            let first = self.col_at(scrolled.left).max(fc);
            cols.push(((first, self.col_at(self.width)), scrolled.left, self.width));
        }
        if fc > 0 {
            cols.push(((0, fc - 1), cells.left, scrolled.left.min(self.width)));
        }
        let mut panes = Vec::new();
        for &(r, top, bottom) in &rows {
            for &(c, left, right) in &cols {
                panes.push(Pane {
                    rows: r,
                    cols: c,
                    clip: Area::new(left, top, right, bottom),
                });
            }
        }
        panes
    }

    /// The scroll position that shows all of `r` (its start, when it does not fit), moving as
    /// little as possible. Frozen rows and columns are always in view.
    pub fn scroll_to(&self, r: RangeRef) -> (f64, f64) {
        let area = self.range(r);
        let view = self.scrolled();
        let shift = |start: f64, end: f64, lo: f64, hi: f64| {
            if start < lo {
                start - lo
            } else if end > hi {
                (end - hi).min(start - lo)
            } else {
                0.0
            }
        };
        let dx = if r.start.col < self.lines.freeze.1 {
            0.0
        } else {
            shift(area.left, area.right, view.left, view.right)
        };
        let dy = if r.start.row < self.lines.freeze.0 {
            0.0
        } else {
            shift(area.top, area.bottom, view.top, view.bottom)
        };
        ((self.scroll.0 + dx).max(0.0), (self.scroll.1 + dy).max(0.0))
    }

    /// The furthest the sheet scrolls, and the extent its scroll bars stand for: the used cells
    /// and one more screen, or further when already scrolled past that.
    pub fn extents(&self) -> ((f64, f64), (f64, f64)) {
        let view = self.scrolled();
        let (vw, vh) = (view.width().max(0.0), view.height().max(0.0));
        let full = (
            self.col_start(MAX_COLS) - self.frozen_w(),
            self.row_start(MAX_ROWS) - self.frozen_h(),
        );
        let max = ((full.0 - vw).max(0.0), (full.1 - vh).max(0.0));
        let (used_w, used_h) = self.lines.used.map_or((0.0, 0.0), |u| {
            (
                self.col_start(u.end.col + 1) - self.frozen_w(),
                self.row_start(u.end.row + 1) - self.frozen_h(),
            )
        });
        let bars = (
            (used_w + vw).max(self.scroll.0 + vw).min(full.0.max(vw)),
            (used_h + vh).max(self.scroll.1 + vh).min(full.1.max(vh)),
        );
        (max, bars)
    }
}

/// A column's letters: A, Z, AA…
pub fn col_name(col: u32) -> String {
    let mut n = col + 1;
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        out.push(b'A' + (n % 26) as u8);
        n /= 26;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}
