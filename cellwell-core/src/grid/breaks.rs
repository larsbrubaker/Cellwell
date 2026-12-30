//! Moving page breaks by hand in Page Break Preview: the lines between pages are dragged, and one
//! dropped outside the printed cells is taken out.

use agg_gui::grid::Area;
use agg_gui::{Color, CursorIcon, DrawCtx, Point};
use gridcraft_engine::core::CellRef;
use gridcraft_engine::model::SheetViewMode;
use serde_json::json;

use super::Grid;
use super::input::Drag;
use crate::geometry::col_ends;

/// How near a line the pointer has to come.
const NEAR: f64 = 4.0;
const MOVING: Color = Color::from_rgb8(0xd9, 0x3a, 0x2b);

/// A line between two pages, while it is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Break {
    /// Whether it lies between rows.
    rows: bool,
    /// The row or column after it.
    line: u32,
    /// Whether a person put it there; the others follow from the paper.
    by_hand: bool,
    pos: Point,
}

impl Break {
    pub fn cursor(self) -> CursorIcon {
        if self.rows {
            CursorIcon::ResizeRow
        } else {
            CursorIcon::ResizeColumn
        }
    }

    pub fn moved(self, pos: Point) -> Break {
        Break { pos, ..self }
    }
}

impl Grid {
    /// The line between pages under the pointer.
    pub(super) fn break_at(&self, pos: Point) -> Option<Break> {
        let book = self.book.borrow();
        let sheet = book.sheet()?;
        if sheet.view != SheetViewMode::PageBreakPreview {
            return None;
        }
        let view = self.view()?;
        if !view.cells().contains(pos) {
            return None;
        }
        let near = |a: f64, b: f64| (a - b).abs() <= NEAR;
        self.pages.breaks().find_map(|(rows, line, area)| {
            let a = view.range(area);
            let found = if rows {
                near(view.row_span(line as usize).0, pos.y) && (a.left..=a.right).contains(&pos.x)
            } else {
                near(col_ends(&view, line as usize).0, pos.x) && (a.top..=a.bottom).contains(&pos.y)
            };
            let by_hand = if rows {
                sheet.print.row_breaks.contains(&line)
            } else {
                sheet.print.col_breaks.contains(&line)
            };
            found.then_some(Break {
                rows,
                line,
                by_hand,
                pos,
            })
        })
    }

    /// The row or column a held line would come before: the nearest edge between two; `None`
    /// outside the printed cells.
    fn break_target(&self, held: Break) -> Option<u32> {
        let view = self.view()?;
        let (at, lines) = if held.rows {
            (held.pos.y, view.nearest_row(held.pos.y)?)
        } else {
            (held.pos.x, view.nearest_col(held.pos.x)?)
        };
        let (start, end) = if held.rows {
            view.row_span(lines)
        } else {
            view.col_span(lines)
        };
        let past = (at > (start + end) / 2.0) != (view.mirrored && !held.rows);
        let line = lines as u32 + u32::from(past);
        self.pages.holds(held.rows, line).then_some(line)
    }

    /// Puts the page break where it was dropped.
    pub(super) fn drop_break(&mut self, held: Break) {
        let to = self.break_target(held);
        agg_gui::animation::request_draw();
        if to == Some(held.line) {
            return;
        }
        let cell = |line: u32| {
            let cell = if held.rows {
                CellRef::new(line, 0)
            } else {
                CellRef::new(0, line)
            };
            cell.a1()
        };
        let mut steps = Vec::new();
        if held.by_hand {
            let params = json!({"remove": true, "cell": cell(held.line)});
            steps.push(("pageLayout.breaks", params));
        }
        if let Some(to) = to {
            let params = json!({"insert": true, "cell": cell(to)});
            steps.push(("pageLayout.breaks", params));
        }
        let mut book = self.book.borrow_mut();
        if steps.is_empty() {
            book.message =
                Some("The paper ends there. A larger paper or smaller scale moves it.".into());
        } else if let Err(why) = book.ask_together("Move Page Break", &steps) {
            book.message = Some(why);
        }
    }

    /// The held line, where it would go.
    pub(super) fn paint_break(&self, ctx: &mut dyn DrawCtx) {
        let Some(Drag::Break(held)) = self.drag else {
            return;
        };
        let (Some(line), Some(view)) = (self.break_target(held), self.view()) else {
            return;
        };
        let cells = view.cells();
        let line = line as usize;
        let a = if held.rows {
            let y = view.row_span(line).0;
            Area::new(cells.left, y - 1.5, cells.right, y + 1.5)
        } else {
            let x = col_ends(&view, line).0;
            Area::new(x - 1.5, cells.top, x + 1.5, cells.bottom)
        };
        ctx.set_fill_color(MOVING);
        ctx.begin_path();
        ctx.rect(a.left, view.height - a.bottom, a.width(), a.height());
        ctx.fill();
    }
}
