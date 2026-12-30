//! Changing the sheet with the pointer: dragging a header's edge to resize, the fill handle to
//! continue a series, and the selection's border to move cells. The command runs when the button
//! is let go; until then only a preview is drawn. Escape gives up.

use agg_gui::grid::{Area, GridHit, LineSizes};
use agg_gui::widgets::menu::{MenuEntry, MenuItem};
use agg_gui::{CursorIcon, Modifiers, Point};
use gridcraft_engine::core::{CellRef, MAX_COLS, MAX_ROWS, RangeRef};
use serde_json::{Value as Json, json};

use super::Grid;
use super::input::Drag;
use crate::commands::Invoke;
use crate::geometry::{View, block, cell_ref, col_name};

/// How near a header's edge counts as on it.
const EDGE: f64 = 4.0;
/// Half the fill handle's size, and how near it counts as on it.
pub(super) const HANDLE: f64 = 3.5;
const HANDLE_REACH: f64 = 6.0;
/// How near the selection's border counts as on it.
const BORDER: f64 = 3.0;

/// What the pointer can take hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Grip {
    /// The far edge of a row or a column.
    Edge { rows: bool, line: u32 },
    /// The selection's fill handle.
    Fill,
    /// The selection's border.
    Border,
}

impl Grip {
    pub fn cursor(self) -> CursorIcon {
        match self {
            Grip::Edge { rows: true, .. } => CursorIcon::ResizeRow,
            Grip::Edge { rows: false, .. } => CursorIcon::ResizeColumn,
            Grip::Fill => CursorIcon::Crosshair,
            Grip::Border => CursorIcon::Move,
        }
    }
}

/// The one selected range, whose handle and border can be dragged.
fn single(selection: &gridcraft_engine::Selection) -> Option<RangeRef> {
    match selection.ranges.as_slice() {
        [range] => Some(*range),
        _ => None,
    }
}

/// Where the fill handle is drawn, when the selection's last cell is in view.
pub(super) fn handle_at(view: &View<'_>, range: RangeRef) -> Option<Point> {
    let a = view.range(block(range));
    let corner = Point::new(a.right - 1.0, a.bottom - 1.0);
    let shown = view.hit(Point::new(corner.x - 0.5, corner.y - 0.5));
    let is_end = |cell| range.contains(cell_ref(cell));
    matches!(shown, Some(GridHit::Cell(cell)) if is_end(cell)).then_some(corner)
}

/// The far edge of a line under a header position: its own, or that of the line before it.
fn edge_line<L: LineSizes + ?Sized>(
    lines: &L,
    line: usize,
    span: (f64, f64),
    at: f64,
) -> Option<u32> {
    if span.1 - at <= EDGE {
        Some(line as u32)
    } else if at - span.0 <= EDGE {
        lines.prev_sized(line.checked_sub(1)?).map(|l| l as u32)
    } else {
        None
    }
}

/// What a fill dragged from `source` to `to` covers: the source, grown the way the pointer went
/// furthest.
fn fill_target(source: RangeRef, to: CellRef) -> RangeRef {
    let past = |at: u32, start: u32, end: u32| {
        i64::from(at.saturating_sub(end)) - i64::from(start.saturating_sub(at))
    };
    let down = past(to.row, source.start.row, source.end.row);
    let right = past(to.col, source.start.col, source.end.col);
    let (mut start, mut end) = (source.start, source.end);
    if down.abs() >= right.abs() {
        start.row = start.row.min(to.row);
        end.row = end.row.max(to.row);
    } else {
        start.col = start.col.min(to.col);
        end.col = end.col.max(to.col);
    }
    RangeRef::new(start, end)
}

/// Where `source` lands when the cell held in it is taken to `to`, kept on the sheet.
fn move_target(source: RangeRef, held: CellRef, to: CellRef) -> RangeRef {
    let moved = |start: u32, held: u32, to: u32, size: u32, max: u32| {
        let at = i64::from(start) + i64::from(to) - i64::from(held);
        at.clamp(0, i64::from(max - size)) as u32
    };
    let (height, width) = (source.height(), source.width());
    let row = moved(source.start.row, held.row, to.row, height, MAX_ROWS);
    let col = moved(source.start.col, held.col, to.col, width, MAX_COLS);
    RangeRef::new(
        CellRef::new(row, col),
        CellRef::new(row + height - 1, col + width - 1),
    )
}

/// `B:D` or `2:5`.
fn lines_a1(rows: bool, from: u32, to: u32) -> String {
    if rows {
        format!("{}:{}", from + 1, to + 1)
    } else {
        format!("{}:{}", col_name(from), col_name(to))
    }
}

impl Grid {
    /// What is under the pointer to take hold of. `pos` is Y down.
    pub(super) fn grip(&mut self, pos: Point) -> Option<Grip> {
        let range = single(&self.book.borrow().selection());
        let editing = self.edit.is_some();
        self.with_view(|v| match v.hit(pos)? {
            GridHit::ColHeader(col) => edge_line(v.cols, col, v.col_span(col), pos.x)
                .map(|line| Grip::Edge { rows: false, line }),
            GridHit::RowHeader(row) => edge_line(v.rows, row, v.row_span(row), pos.y)
                .map(|line| Grip::Edge { rows: true, line }),
            GridHit::Cell(_) => {
                let range = range.filter(|_| !editing)?;
                let near = |d: f64, reach: f64| d.abs() <= reach;
                if let Some(h) = handle_at(v, range)
                    && near(pos.x - h.x, HANDLE_REACH)
                    && near(pos.y - h.y, HANDLE_REACH)
                {
                    return Some(Grip::Fill);
                }
                let a = v.range(block(range));
                let around = Area::new(
                    a.left - BORDER,
                    a.top - BORDER,
                    a.right + BORDER,
                    a.bottom + BORDER,
                );
                let edge = near(pos.x - a.left, BORDER)
                    || near(pos.x - a.right, BORDER)
                    || near(pos.y - a.top, BORDER)
                    || near(pos.y - a.bottom, BORDER);
                (edge && around.contains(pos)).then_some(Grip::Border)
            }
            _ => None,
        })?
    }

    /// Takes hold of what was pressed. A double click acts at once.
    pub(super) fn take(&mut self, grip: Grip, pos: Point) {
        let double = agg_gui::event::current_click_count() == 2;
        let source = self.book.borrow().selection().current();
        self.drag = match grip {
            Grip::Edge { rows, line } if double => {
                self.fit(rows, line);
                None
            }
            Grip::Edge { rows, line } => {
                let span = self.with_view(|v| {
                    if rows {
                        v.row_span(line as usize)
                    } else {
                        v.col_span(line as usize)
                    }
                });
                span.map(|(start, end)| {
                    let at = if rows { pos.y } else { pos.x };
                    Drag::Size {
                        rows,
                        line,
                        start,
                        // The edge stays as far from the pointer as it was taken.
                        grab: end - at,
                        end,
                        moved: false,
                    }
                })
            }
            Grip::Fill if double => {
                self.fill_down_beside(source);
                None
            }
            Grip::Fill => Some(Drag::Fill {
                pos,
                from: pos,
                source,
            }),
            Grip::Border => self.nearest(pos).map(|at| {
                // Just outside the border is still the selection's own edge.
                let held = CellRef::new(
                    at.row.clamp(source.start.row, source.end.row),
                    at.col.clamp(source.start.col, source.end.col),
                );
                Drag::Move {
                    pos,
                    from: pos,
                    source,
                    held,
                }
            }),
        };
        agg_gui::animation::request_draw();
    }

    /// Takes hold with the right button.
    pub(super) fn take_to_ask(&mut self, grip: Grip, pos: Point) {
        self.take(grip, pos);
        self.asks = self.drag.is_some();
    }

    /// Asks what to do where a drag with the right button ended. Says whether it was one.
    pub(super) fn ask_where_dropped(&mut self, pos: Point) -> bool {
        let target = self.drop_range();
        let drag = self.drag.take();
        agg_gui::animation::request_draw();
        let rows = match (drag, target) {
            (Some(Drag::Fill { source, .. }), Some(target)) if target != source => {
                self.ways_to_fill(source, target)
            }
            (Some(Drag::Move { source, .. }), Some(target)) if target != source => {
                let to = target.start.a1();
                let row = |label: &str, more: Json| {
                    let mut params = json!({"range": source.a1(), "to": to});
                    if let (Some(params), Some(more)) = (params.as_object_mut(), more.as_object()) {
                        params.extend(more.clone());
                    }
                    MenuItem::action(label, Invoke::new("range.move", params).to_action()).into()
                };
                vec![
                    row("Move Here", json!({})),
                    row("Copy Here", json!({"copy": true})),
                    row(
                        "Copy Here as Values Only",
                        json!({"copy": true, "what": "values"}),
                    ),
                    row(
                        "Copy Here as Formats Only",
                        json!({"copy": true, "what": "formats"}),
                    ),
                    row("Link Here", json!({"copy": true, "link": true})),
                ]
            }
            _ => return false,
        };
        self.asks = false;
        self.menu.open_with(rows, pos);
        true
    }

    /// The ways to fill cells, those for dates only when there is one to go on from.
    fn ways_to_fill(&self, source: RangeRef, target: RangeRef) -> Vec<MenuEntry> {
        let row = |label: &str, mode: &str| {
            let params = json!({"source": source.a1(), "target": target.a1(), "mode": mode});
            MenuItem::action(label, Invoke::new("edit.autoFill", params).to_action()).into()
        };
        let mut rows = vec![
            row("Copy Cells", "copy"),
            row("Fill Series", "extend"),
            row("Fill Formatting Only", "formats"),
            row("Fill Without Formatting", "values"),
        ];
        let book = self.book.borrow();
        let number = |cell| book.sheet().is_some_and(|s| s.value(cell).is_number());
        let dates = number(source.start)
            && book.workbook().zip(book.sheet()).is_some_and(|(wb, s)| {
                let style = wb.styles.get(s.style_id(source.start));
                gridcraft_engine::display::number_format(style.num_fmt.as_str()).is_date()
            });
        if dates {
            rows.push(MenuEntry::Separator);
            rows.push(row("Fill Days", "days"));
            rows.push(row("Fill Weekdays", "weekdays"));
            rows.push(row("Fill Months", "months"));
            rows.push(row("Fill Years", "years"));
        }
        if !source.is_single() && number(source.start) && number(source.end) {
            rows.push(MenuEntry::Separator);
            rows.push(row("Linear Trend", "linearTrend"));
            rows.push(row("Growth Trend", "growthTrend"));
        }
        rows
    }

    /// The cell at a position, or the nearest in view.
    pub(super) fn nearest(&mut self, pos: Point) -> Option<CellRef> {
        self.with_view(|v| {
            let area = v.cells();
            let x = pos.x.clamp(area.left, (area.right - 1.0).max(area.left));
            let y = pos.y.clamp(area.top, (area.bottom - 1.0).max(area.top));
            v.nearest_cell(Point::new(x, y)).map(cell_ref)
        })?
    }

    /// Where the drag would put things if it ended now.
    pub(super) fn drop_range(&mut self) -> Option<RangeRef> {
        match self.drag? {
            Drag::Fill { pos, from, .. } | Drag::Move { pos, from, .. }
                if near_enough(pos, from) =>
            {
                None
            }
            Drag::Fill { pos, source, .. } => {
                let to = self.nearest(pos)?;
                Some(fill_target(source, to))
            }
            Drag::Move {
                pos, source, held, ..
            } => {
                let to = self.nearest(pos)?;
                Some(move_target(source, held, to))
            }
            _ => None,
        }
    }

    /// Carries out the drag, now that the button is up.
    pub(super) fn let_go(&mut self, mods: Modifiers) {
        let target = self.drop_range();
        let Some(drag) = self.drag.take() else { return };
        match (drag, target) {
            (
                Drag::Size {
                    rows,
                    line,
                    start,
                    end,
                    moved: true,
                    ..
                },
                _,
            ) => self.resize(rows, line, end - start),
            (Drag::Fill { source, .. }, Some(target)) if target != source => {
                // Ctrl turns copying into counting and back.
                let mode = if mods.ctrl || mods.alt {
                    "alternate"
                } else {
                    "series"
                };
                self.book.borrow_mut().run(
                    "edit.autoFill",
                    json!({"source": source.a1(), "target": target.a1(), "mode": mode}),
                );
            }
            (Drag::Move { pos, .. }, None) | (Drag::Fill { pos, .. }, None) => {
                // Never dragged: a plain click on the cell there. On the handle itself it
                // leaves the selection as it is, so that a second one can fill.
                let handle = match drag {
                    Drag::Fill { source, .. } => self.with_view(|v| handle_at(v, source)).flatten(),
                    _ => None,
                };
                let on = HANDLE + 1.0;
                let on_handle =
                    handle.is_some_and(|h| (pos.x - h.x).abs() <= on && (pos.y - h.y).abs() <= on);
                if let Some(cell) = self.nearest(pos).filter(|_| !on_handle) {
                    let mut book = self.book.borrow_mut();
                    let mut selection = gridcraft_engine::Selection::at(cell);
                    if super::input::command(mods) {
                        selection = book.selection();
                        super::modes::toggle(&mut selection, RangeRef::cell(cell));
                    }
                    book.select(selection);
                }
            }
            // Whole columns dropped with Shift go in between the others.
            (Drag::Move { source, .. }, Some(target))
                if target != source && mods.shift && source.is_full_cols() =>
            {
                let (from, to) = (source.start.col, target.start.col);
                let wide = source.end.col - from + 1;
                let before = if to > from { to + wide } else { to };
                let mut book = self.book.borrow_mut();
                let params = json!({"cols": source.a1(), "before": before});
                let done = book.run("sheet.moveColumns", params);
                if done.is_some() {
                    book.select(gridcraft_engine::Selection::range(target));
                }
            }
            (Drag::Move { source, .. }, Some(target)) if target != source => {
                self.book.borrow_mut().invoke(Invoke::new(
                    "range.move",
                    json!({
                        "range": source.a1(),
                        "to": target.start.a1(),
                        // Ctrl leaves the cells where they were too.
                        "copy": mods.ctrl || mods.alt,
                    }),
                ));
            }
            _ => {}
        }
        agg_gui::animation::request_draw();
    }

    /// The lines a header edge stands for: every selected one, when its line is among whole
    /// selected rows or columns.
    fn sized_lines(&self, rows: bool, line: u32) -> String {
        let whole: Vec<(u32, u32)> = self
            .book
            .borrow()
            .selection()
            .ranges
            .iter()
            .filter_map(|r| match rows {
                true if r.width() == MAX_COLS => Some((r.start.row, r.end.row)),
                false if r.height() == MAX_ROWS => Some((r.start.col, r.end.col)),
                _ => None,
            })
            .collect();
        if whole.iter().any(|(a, b)| (*a..=*b).contains(&line)) {
            let spans = whole.iter().map(|(a, b)| lines_a1(rows, *a, *b));
            spans.collect::<Vec<_>>().join(",")
        } else {
            lines_a1(rows, line, line)
        }
    }

    fn resize(&mut self, rows: bool, line: u32, pixels: f64) {
        let zoom = self.lines.as_ref().map_or(1.0, |l| l.2.zoom);
        let size = (pixels / zoom).max(0.0).round();
        let lines = self.sized_lines(rows, line);
        let mut book = self.book.borrow_mut();
        if rows {
            let height = size.min(546.0);
            book.run("home.rowHeight", json!({"rows": lines, "height": height}));
        } else {
            let width = size.min(1800.0);
            book.run("home.columnWidth", json!({"cols": lines, "width": width}));
        }
    }

    fn fit(&mut self, rows: bool, line: u32) {
        let lines = self.sized_lines(rows, line);
        let mut book = self.book.borrow_mut();
        if rows {
            book.run("home.autofitRowHeight", json!({"rows": lines}));
        } else {
            book.run("home.autofitColumnWidth", json!({"cols": lines}));
        }
    }

    /// Fills down as far as the column beside the selection has values: the one on its left, or
    /// else on its right.
    fn fill_down_beside(&mut self, source: RangeRef) {
        let mut book = self.book.borrow_mut();
        let below = source.end.row + 1;
        let last = book.sheet().and_then(|sheet| {
            let used = sheet.used_range()?.end.row;
            let sides = [
                source.start.col.checked_sub(1),
                Some(source.end.col + 1).filter(|c| *c < MAX_COLS),
            ];
            sides
                .into_iter()
                .flatten()
                .map(|col| sheet.last_contiguous_nonempty(col, below, used))
                .find(|last| *last >= below)
        });
        if let Some(row) = last {
            let target = RangeRef::new(source.start, CellRef::new(row, source.end.col));
            book.run(
                "edit.autoFill",
                json!({"source": source.a1(), "target": target.a1()}),
            );
        }
    }

    /// What a line's size would be if it were let go now, for the label beside the edge.
    pub(super) fn size_label(&self) -> Option<String> {
        let Some(Drag::Size {
            rows, start, end, ..
        }) = self.drag
        else {
            return None;
        };
        let zoom = self.lines.as_ref()?.2.zoom;
        let what = if rows { "Height" } else { "Width" };
        let size = ((end - start) / zoom).max(0.0).round();
        Some(format!("{what}: {size} pixels"))
    }
}

/// Too short a way to be a drag.
fn near_enough(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < 4.0 && (a.y - b.y).abs() < 4.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(a1: &str) -> RangeRef {
        RangeRef::parse(a1).expect("a range")
    }

    fn cell(a1: &str) -> CellRef {
        CellRef::parse(a1).expect("a cell")
    }

    #[test]
    fn a_fill_goes_one_way_only() {
        let fill = |to: &str| fill_target(range("C3:D4"), cell(to)).a1();
        assert_eq!(fill("D9"), "C3:D9");
        assert_eq!(fill("F5"), "C3:F4", "further right than down");
        assert_eq!(fill("C1"), "C1:D4");
        assert_eq!(fill("A3"), "A3:D4");
        assert_eq!(fill("D4"), "C3:D4", "inside changes nothing");
    }

    #[test]
    fn a_move_stays_on_the_sheet() {
        let moved = |held: &str, to: &str| {
            let source = range("B2:C3");
            move_target(source, cell(held), cell(to)).a1()
        };
        assert_eq!(moved("B2", "E5"), "E5:F6");
        assert_eq!(moved("C3", "E5"), "D4:E5");
        assert_eq!(moved("C3", "A1"), "A1:B2");
        assert_eq!(moved("B2", "XFD1048576"), "XFC1048575:XFD1048576");
        let column = move_target(range("B:B"), cell("B7"), cell("D9"));
        assert_eq!(column, range("D:D"));
    }
}
