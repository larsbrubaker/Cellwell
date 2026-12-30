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
use crate::grid::paper::Paper;

/// The sizes of a sheet's rows, or of its columns.
pub struct SheetLines {
    index: LineIndex,
    count: u32,
    /// In the page layout view: which lines there are, and the space between pages.
    paged: Option<Paged>,
}

/// Lines that lie together on a page, and the space around them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// The first and last line.
    pub lines: (u32, u32),
    /// From the edge of the page before to the first line.
    pub before: f64,
    /// The room there is for lines. What they leave of it is space after them.
    pub room: f64,
    /// From the end of that room to the end of the page.
    pub after: f64,
}

/// Lines set apart in pages. Those before the first page and after the last take no room.
struct Paged {
    lines: std::ops::Range<u32>,
    pages: Vec<Start>,
    /// The space after the last page's lines.
    tail: f64,
}

/// Where a page's lines start.
struct Start {
    /// The first that is not hidden.
    line: u32,
    /// The end of the page before's lines.
    from: f64,
    space: f64,
    /// All the space up to here, with this page's.
    sum: f64,
}

impl SheetLines {
    fn new(index: LineIndex, count: u32) -> Self {
        Self {
            index,
            count,
            paged: None,
        }
    }

    /// `line` for the engine, which counts in `u32`; the end of the sheet for any past it.
    fn clamped(&self, line: usize) -> u32 {
        u32::try_from(line).map_or(self.count, |l| l.min(self.count))
    }

    /// Sets the lines apart in pages, which follow each other without leaving a line out.
    pub fn paginate(&mut self, bands: &[Band]) {
        let (Some(first), Some(last)) = (bands.first(), bands.last()) else {
            return;
        };
        let base = self.index.start(first.lines.0);
        let (mut pages, mut sum, mut left) = (Vec::with_capacity(bands.len()), 0.0, 0.0);
        for band in bands {
            let (from, to) = band.lines;
            // A page whose lines are all hidden is not shown.
            let Some(line) = self.index.next_visible(from).filter(|l| *l <= to) else {
                continue;
            };
            let start = self.index.start(from) - base;
            let space = left + band.before;
            pages.push(Start {
                line,
                from: start + sum,
                space,
                sum: sum + space,
            });
            sum += space;
            let size = self.index.start(to + 1) - self.index.start(from);
            left = (band.room - size).max(0.0) + band.after;
        }
        self.paged = Some(Paged {
            lines: first.lines.0..last.lines.1 + 1,
            pages,
            tail: left,
        });
    }
}

impl LineSizes for SheetLines {
    fn count(&self) -> usize {
        self.count as usize
    }

    fn start(&self, line: usize) -> f64 {
        let clamped = self.clamped(line);
        let Some(paged) = &self.paged else {
            return self.index.start(clamped);
        };
        let at = clamped.clamp(paged.lines.start, paged.lines.end);
        let lines = self.index.start(at) - self.index.start(paged.lines.start);
        let before = paged.pages.partition_point(|p| p.line <= clamped);
        let space = before.checked_sub(1).map_or(0.0, |i| paged.pages[i].sum);
        let tail = if clamped == self.count {
            paged.tail
        } else {
            0.0
        };
        lines + space + tail
    }

    fn size(&self, line: usize) -> f64 {
        let clamped = self.clamped(line);
        let there = self
            .paged
            .as_ref()
            .is_none_or(|p| p.lines.contains(&clamped));
        if clamped == self.count || !there {
            return 0.0;
        }
        self.index.start(clamped + 1) - self.index.start(clamped)
    }

    fn space_before(&self, line: usize) -> f64 {
        let Some(paged) = &self.paged else {
            return 0.0;
        };
        let line = self.clamped(line);
        if line == self.count {
            return paged.tail;
        }
        let page = paged.pages.binary_search_by_key(&line, |p| p.line);
        page.map_or(0.0, |i| paged.pages[i].space)
    }

    fn at(&self, pos: f64) -> Option<usize> {
        if !(pos >= 0.0 && pos < self.total()) {
            return None;
        }
        let Some(paged) = &self.paged else {
            // The engine gives the first line for 0, also when that is hidden.
            return self.next_sized(self.index.at(pos) as usize);
        };
        let page = paged.pages.partition_point(|p| p.from <= pos);
        let page = &paged.pages[page.checked_sub(1)?];
        if pos < page.from + page.space {
            return Some(page.line as usize);
        }
        let pos = pos - page.sum + self.index.start(paged.lines.start);
        self.next_sized(self.index.at(pos).max(page.line) as usize)
    }

    fn next_sized(&self, line: usize) -> Option<usize> {
        let line = self.clamped(line);
        let Some(paged) = &self.paged else {
            return Some(self.index.next_visible(line)? as usize);
        };
        let found = self.index.next_visible(line.max(paged.lines.start))?;
        (found < paged.lines.end).then_some(found as usize)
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
    /// The pages, in the page layout view.
    pub paper: Option<Paper>,
    /// Whether there are rulers along them.
    pub ruler: bool,
    /// Whether the columns run from right to left.
    pub mirrored: bool,
}

impl Lines {
    /// Sets the cells out on their pages.
    pub fn on_paper(&mut self, paper: Paper) {
        self.rows.paginate(&paper.rows);
        self.cols.paginate(&paper.cols);
        // Rows held in place would hang over the pages.
        self.freeze = (0, 0);
        // Nor do pages run from right to left here yet.
        self.mirrored = false;
        self.paper = Some(paper);
    }

    pub fn of(sheet: &Sheet) -> Self {
        Self {
            rows: SheetLines::new(
                LineIndex::new(&sheet.rows, sheet.default_row_height, MAX_ROWS),
                MAX_ROWS,
            ),
            cols: SheetLines::new(
                LineIndex::new(&sheet.cols, sheet.default_col_width, MAX_COLS),
                MAX_COLS,
            ),
            paper: None,
            ruler: false,
            used: sheet.used_range(),
            freeze: sheet.freeze.unwrap_or((0, 0)),
            zoom: (f64::from(sheet.zoom) / 100.0).clamp(0.1, 4.0),
            headings: sheet.show_headings,
            outline: Outline::of(sheet),
            mirrored: sheet.right_to_left,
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

/// Where a column starts and ends on screen: its left and its right side, or its right and its
/// left on a sheet that runs from right to left.
pub fn col_ends(view: &View<'_>, col: usize) -> (f64, f64) {
    let (left, right) = view.col_span(col);
    if view.mirrored {
        (right, left)
    } else {
        (left, right)
    }
}

/// The left and right of the strip beside the rows that names them.
pub fn row_headers(view: &View<'_>) -> (f64, f64) {
    let cells = view.cells();
    if view.mirrored {
        (cells.right, view.width)
    } else {
        (0.0, cells.left)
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
            let lines = SheetLines::new(LineIndex::new(&sheet.rows, default, count), count);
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

    /// The same for lines on pages: one that starts with hidden lines, one with none to show, one
    /// too tall for its room, and lines before and after the pages.
    #[test]
    fn lines_on_pages_agree_with_sizes_and_spaces_added_up() {
        let mut sheet = Sheet::new("S");
        for hidden in [2, 8, 9, 13, 14, 15, 27] {
            sheet.rows.entry(hidden).or_default().hidden = true;
        }
        sheet.rows.entry(17).or_default().size = Some(150.0);
        let count = 40;
        let mut lines = SheetLines::new(LineIndex::new(&sheet.rows, 20.0, count), count);
        let band = |from, to| Band {
            lines: (from, to),
            before: 30.0,
            room: 130.0,
            after: 11.0,
        };
        let bands = [
            band(2, 7),
            band(8, 12),
            band(13, 15),
            band(16, 20),
            band(21, 27),
        ];
        lines.paginate(&bands);
        let (mut pos, mut left) = (0.0, 0.0);
        let mut sized = Vec::new();
        for line in 0..count {
            let i = line as usize;
            let hidden = sheet.rows.get(&line).is_some_and(|r| r.hidden);
            let shown = (2..=27).contains(&line) && !hidden;
            let mut space = 0.0;
            if let Some(b) = bands
                .iter()
                .find(|b| (b.lines.0..=b.lines.1).contains(&line))
            {
                let first = (b.lines.0..=line)
                    .all(|l| l == line || sheet.rows.get(&l).is_some_and(|r| r.hidden));
                if shown && first {
                    space = left + b.before;
                    let size = |l| sheet.row_height(l);
                    let all: f32 = (b.lines.0..=b.lines.1).map(size).sum();
                    left = (b.room - f64::from(all)).max(0.0) + b.after;
                }
            }
            assert_eq!(lines.space_before(i), space, "before {line}");
            if space > 0.0 {
                assert_eq!(lines.at(pos), Some(i));
                assert_eq!(lines.at(pos + space / 2.0), Some(i));
            }
            pos += space;
            assert_eq!(lines.start(i), pos, "start of {line}");
            let size = if shown {
                f64::from(sheet.row_height(line))
            } else {
                0.0
            };
            assert_eq!(lines.size(i), size, "size of {line}");
            if shown {
                sized.push(i);
                assert_eq!(lines.at(pos), Some(i));
                assert_eq!(lines.at((pos + size).next_down()), Some(i));
            }
            pos += size;
        }
        assert_eq!(lines.space_before(count as usize), left);
        assert_eq!(lines.at(pos), None, "after the last page's lines");
        assert_eq!(lines.total(), pos + left);
        for line in 0..count as usize {
            let next = sized.iter().find(|l| **l >= line).copied();
            let prev = sized.iter().rfind(|l| **l <= line).copied();
            assert_eq!(lines.next_sized(line), next, "after {line}");
            assert_eq!(lines.prev_sized(line), prev, "before {line}");
        }
    }

    #[test]
    fn column_names_carry() {
        let names = [0, 25, 26, 701, 702, MAX_COLS - 1].map(col_name);
        assert_eq!(names, ["A", "Z", "AA", "ZZ", "AAA", "XFD"]);
    }
}
