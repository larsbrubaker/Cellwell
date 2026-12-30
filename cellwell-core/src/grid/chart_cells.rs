//! The cells a selected chart is drawn from, outlined on the sheet: names in red, categories in
//! purple and values in blue. A corner of the values is dragged to chart other cells.

use agg_gui::grid::Area;
use agg_gui::{Color, CursorIcon, Point};
use gridcraft_engine::chart_data::{ChartData, chart_data};
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::model::ObjKind;
use serde_json::json;

use super::Grid;
use super::paint::Painter;
use crate::geometry::{View, block};

const NAMES: Color = Color::from_rgb8(0xc5, 0x3b, 0x3b);
const CATEGORIES: Color = Color::from_rgb8(0x84, 0x42, 0xb8);
const VALUES: Color = Color::from_rgb8(0x24, 0x68, 0xd8);
/// Half the side of a corner's square, and how near a press has to be.
const CORNER: f64 = 3.5;
const REACH: f64 = 6.0;

/// A corner of a chart's values in hand.
#[derive(Clone, Copy, Debug)]
pub(super) struct Source {
    chart: u32,
    data: ChartData,
    /// The corner is on the right, and at the bottom.
    side: (bool, bool),
    from: Point,
    pub at: Point,
    /// Where the values would be if it were let go now.
    to: RangeRef,
}

impl Source {
    pub fn cursor(self) -> CursorIcon {
        if self.side.0 == self.side.1 {
            CursorIcon::ResizeNwSe
        } else {
            CursorIcon::ResizeNeSw
        }
    }
}

impl Grid {
    /// The selected chart and where its data is, when that is one block on the sheet shown.
    fn source(&self) -> Option<(u32, ChartData)> {
        let book = self.book.borrow();
        let id = book.object().filter(|o| o.kind == ObjKind::Chart)?.id;
        let sheet = book.key().sheet;
        let chart = book.sheet()?.charts.iter().find(|c| c.id == id)?;
        let data = chart_data(book.workbook()?, sheet, chart)?;
        (data.sheet == sheet).then_some((id, data))
    }

    /// The corner of a chart's values at a place.
    pub(super) fn source_at(&self, pos: Point) -> Option<Source> {
        let view = self.view().filter(|v| v.cells().contains(pos))?;
        let (chart, data) = self.source()?;
        let a = view.range(block(data.values));
        let corners = [(true, true), (true, false), (false, true), (false, false)];
        let side = corners.into_iter().find(|(right, bottom)| {
            let x = if *right { a.right } else { a.left };
            let y = if *bottom { a.bottom } else { a.top };
            (pos.x - x).abs() <= REACH && (pos.y - y).abs() <= REACH
        })?;
        Some(Source {
            chart,
            data,
            side,
            from: pos,
            at: pos,
            to: data.values,
        })
    }

    /// The corner in hand after the pointer moved. A side it has not gone across stays.
    pub(super) fn stretch_source(&mut self, mut held: Source, pos: Point) -> Source {
        held.at = pos;
        let was = held.data.values;
        held.to = was;
        let Some(cell) = self.nearest(pos) else {
            return held;
        };
        let (right, bottom) = held.side;
        // Whether that side is the one the columns end at.
        let right = right != self.mirrored();
        // The corner is between two cells, and a small slip crosses to the next one.
        let went = |a: f64, b: f64| (a - b).abs() > REACH;
        let other = CellRef::new(
            if bottom { was.start.row } else { was.end.row },
            if right { was.start.col } else { was.end.col },
        );
        let mut near = CellRef::new(
            if bottom { was.end.row } else { was.start.row },
            if right { was.end.col } else { was.start.col },
        );
        if went(pos.y, held.from.y) {
            near.row = cell.row;
        }
        if went(pos.x, held.from.x) {
            near.col = cell.col;
        }
        // Not past the corner across from it: that would take in the names.
        near.row = if bottom {
            near.row.max(other.row)
        } else {
            near.row.min(other.row)
        };
        near.col = if right {
            near.col.max(other.col)
        } else {
            near.col.min(other.col)
        };
        held.to = RangeRef::new(
            CellRef::new(near.row.min(other.row), near.col.min(other.col)),
            CellRef::new(near.row.max(other.row), near.col.max(other.col)),
        );
        held
    }

    pub(super) fn drop_source(&mut self, held: Source) {
        if held.to != held.data.values {
            let params = json!({"chart": held.chart, "range": held.to.a1()});
            self.book.borrow_mut().run("chart.setValuesRange", params);
        }
        agg_gui::animation::request_draw();
    }

    pub(super) fn paint_source(&self, p: &mut Painter<'_>, view: &View<'_>, held: Option<Source>) {
        let Some((_, data)) = self.source() else {
            return;
        };
        let data = held.map_or(data, |h| h.data.moved(h.to));
        let parts = [
            (data.names, NAMES),
            (data.categories, CATEGORIES),
            (Some(data.values), VALUES),
        ];
        p.clipped(view.cells(), |p| {
            for (range, color) in parts {
                let Some(range) = range else { continue };
                let a = view.range(block(range));
                p.fill(a, color.with_alpha(0.08));
                let a = Area::new(a.left - 1.0, a.top - 1.0, a.right, a.bottom);
                p.frame(a, 1.5, color);
            }
            let a = view.range(block(data.values));
            for (x, y) in [
                (a.left, a.top),
                (a.right, a.top),
                (a.left, a.bottom),
                (a.right, a.bottom),
            ] {
                let square = |r: f64| Area::new(x - r, y - r, x + r, y + r);
                p.fill(square(CORNER + 1.0), Color::white());
                p.fill(square(CORNER), VALUES);
            }
        });
    }
}
