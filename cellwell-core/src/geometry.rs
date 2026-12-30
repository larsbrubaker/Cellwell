//! A sheet's rows and columns for [`agg_gui::grid`], which works out where they are on screen:
//! zoom, scrolling, frozen panes and hidden lines.
//!
//! Here is only what is the sheet's own: the sizes, read from GridCraft's index, how far the
//! scroll bars reach, and the way between the engine's cells and agg-gui's. Coordinates are
//! logical pixels from the grid's **top-left**, Y down; [`crate::grid`]'s painter turns them over
//! into agg-gui's Y-up space in one place.

use agg_gui::grid::{CellPos, CellRange, GridView, LineSizes};
use gridcraft_engine::core::{CellRef, MAX_COLS, MAX_ROWS, RangeRef};
use gridcraft_engine::model::{LineIndex, Sheet};

use crate::grid::outline::Outline;

/// The sizes of a sheet's rows, or of its columns.
pub struct SheetLines {
    index: LineIndex,
    count: u32,
}

impl SheetLines {
    /// `line` for the engine, which counts in `u32`; the end of the sheet for any past it.
    fn clamped(&self, line: usize) -> u32 {
        u32::try_from(line).map_or(self.count, |l| l.min(self.count))
    }
}

impl LineSizes for SheetLines {
    fn count(&self) -> usize {
        self.count as usize
    }

    fn start(&self, line: usize) -> f64 {
        self.index.start(self.clamped(line))
    }

    fn size(&self, line: usize) -> f64 {
        self.start(line.saturating_add(1)) - self.start(line)
    }

    fn at(&self, pos: f64) -> Option<usize> {
        if !(pos >= 0.0 && pos < self.total()) {
            return None;
        }
        // The engine gives the first line for 0, also when that is hidden.
        self.next_sized(self.index.at(pos) as usize)
    }

    fn next_sized(&self, line: usize) -> Option<usize> {
        let found = self.index.next_visible(self.clamped(line))?;
        Some(found as usize)
    }
}

/// The sizes of a sheet's rows and columns, indexed for fast lookup. Rebuilt when the sheet
/// changes, since building walks every row that has its own height.
pub struct Lines {
    pub rows: SheetLines,
    pub cols: SheetLines,
    pub used: Option<RangeRef>,
    /// Frozen rows and columns.
    pub freeze: (u32, u32),
    pub zoom: f64,
    /// Whether the rows and columns are named along the edges.
    pub headings: bool,
    pub outline: Outline,
}

impl Lines {
    pub fn of(sheet: &Sheet) -> Self {
        Self {
            rows: SheetLines {
                index: LineIndex::new(&sheet.rows, sheet.default_row_height, MAX_ROWS),
                count: MAX_ROWS,
            },
            cols: SheetLines {
                index: LineIndex::new(&sheet.cols, sheet.default_col_width, MAX_COLS),
                count: MAX_COLS,
            },
            used: sheet.used_range(),
            freeze: sheet.freeze.unwrap_or((0, 0)),
            zoom: (f64::from(sheet.zoom) / 100.0).clamp(0.1, 4.0),
            headings: sheet.show_headings,
            outline: Outline::of(sheet),
        }
    }

    /// How far to scroll for `cell` to be the first one past the frozen ones.
    pub fn scroll_to(&self, cell: CellRef) -> (f64, f64) {
        let past = |lines: &SheetLines, line: u32, frozen: u32| {
            let far = lines.start(line as usize) - lines.start(frozen as usize);
            far.max(0.0) * self.zoom
        };
        (
            past(&self.cols, cell.col, self.freeze.1),
            past(&self.rows, cell.row, self.freeze.0),
        )
    }

    /// The first cell past the frozen ones when scrolled this far.
    pub fn scrolled_to(&self, (x, y): (f64, f64)) -> CellRef {
        let first = |lines: &SheetLines, far: f64, frozen: u32| {
            let at = far / self.zoom + lines.start(frozen as usize);
            lines.at(at).map_or(frozen, |line| line as u32)
        };
        CellRef::new(
            first(&self.rows, y, self.freeze.0),
            first(&self.cols, x, self.freeze.1),
        )
    }
}

/// One frame's view of the sheet.
pub type View<'a> = GridView<'a, SheetLines, SheetLines>;

/// The engine's cell as agg-gui's.
pub fn pos(cell: CellRef) -> CellPos {
    CellPos::new(cell.row as usize, cell.col as usize)
}

/// The engine's range as agg-gui's.
pub fn block(range: RangeRef) -> CellRange {
    CellRange::new(pos(range.start), pos(range.end))
}

/// agg-gui's cell as the engine's. It comes from a view of the sheet, so it is on the sheet.
pub fn cell_ref(pos: CellPos) -> CellRef {
    CellRef::new(pos.row as u32, pos.col as u32)
}

/// The width and height the scroll bars stand for: the used cells and one more screen, or
/// further when already scrolled past that. The whole sheet would leave them no room to move.
pub fn bar_extents(view: &View<'_>, used: Option<RangeRef>) -> (f64, f64) {
    let area = view.scrolled();
    let end = used.map_or(CellPos::default(), |u| {
        CellPos::new(u.end.row as usize + 1, u.end.col as usize + 1)
    });
    let extent = |room: f64, used: f64, frozen: f64, scroll: f64, max: f64| {
        let room = room.max(0.0);
        (used - frozen + room).max(scroll + room).min(max + room)
    };
    let (max_x, max_y) = view.max_scroll();
    (
        extent(
            area.width(),
            view.cols.start(end.col) * view.zoom,
            view.frozen_w(),
            view.scroll.0,
            max_x,
        ),
        extent(
            area.height(),
            view.rows.start(end.row) * view.zoom,
            view.frozen_h(),
            view.scroll.1,
            max_y,
        ),
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every line and position, checked against sizes added up one by one: hidden lines at the
    /// start, in a run and at the end, a line of its own size, and a default size that does not
    /// divide evenly.
    #[test]
    fn sheet_lines_agree_with_the_sizes_added_up() {
        for default in [14.4_f32, 20.0, 0.0] {
            let mut sheet = Sheet::new("S");
            for hidden in [0, 1, 7, 8, 9, 39] {
                sheet.rows.entry(hidden).or_default().hidden = true;
            }
            sheet.rows.entry(12).or_default().size = Some(33.3);
            sheet.rows.entry(13).or_default().size = Some(0.0);
            let count = 40;
            let lines = SheetLines {
                index: LineIndex::new(&sheet.rows, default, count),
                count,
            };
            let mut sized = Vec::new();
            let mut pos = 0.0;
            for line in 0..count as usize {
                let size = lines.size(line);
                assert!((lines.start(line) - pos).abs() < 1e-9, "start of {line}");
                if size > 0.0 {
                    sized.push(line);
                    assert_eq!(lines.at(lines.start(line)), Some(line), "its own start");
                    assert_eq!(lines.at(lines.start(line) + size / 2.0), Some(line));
                }
                pos += size;
            }
            let expected = if default > 0.0 { 33 } else { 1 };
            assert_eq!(sized.len(), expected, "default {default}");
            for line in 0..count as usize {
                let next = sized.iter().find(|l| **l >= line).copied();
                let prev = sized.iter().rfind(|l| **l <= line).copied();
                assert_eq!(lines.next_sized(line), next, "after {line}");
                assert_eq!(lines.prev_sized(line), prev, "before {line}");
            }
            assert_eq!(lines.at(-1.0), None);
            assert_eq!(lines.at(lines.total()), None);
            assert_eq!(lines.next_sized(usize::MAX), None);
        }
    }

    #[test]
    fn column_names_carry() {
        let names = [0, 25, 26, 701, 702, MAX_COLS - 1].map(col_name);
        assert_eq!(names, ["A", "Z", "AA", "ZZ", "AAA", "XFD"]);
    }
}
