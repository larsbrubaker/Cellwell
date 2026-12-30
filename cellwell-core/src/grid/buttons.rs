//! The buttons on cells: a filter button in each header of a filtered range or table, and the
//! button of the active cell's list.

use agg_gui::grid::Area;
use agg_gui::{Color, Key, Modifiers, Point, Rect};
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::model::Sheet;

use super::paint::Painter;
use super::{ACCENT, Grid};
use crate::geometry::{View, block};

/// A button on a cell, and where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum CellButton {
    Filter(CellRef),
    List(CellRef),
    /// The filter button of a table's header cell, shown in its column's header.
    Heading(CellRef, Area),
    /// The button that stays after a fill or a paste.
    Offer(Area),
    /// The button of a cell that may hold a mistake.
    Doubt(Area),
}

/// Whether the column under a header is filtered.
pub(crate) fn is_filtered(sheet: Option<&Sheet>, header: CellRef) -> bool {
    let Some(sheet) = sheet else { return false };
    let on = |range: RangeRef, offset: u32| {
        range.start.row == header.row && range.start.col + offset == header.col
    };
    let filter = sheet.autofilter.as_ref();
    filter.is_some_and(|f| f.criteria.iter().any(|c| on(f.range, c.0)))
        || sheet
            .tables
            .iter()
            .any(|t| t.filter.iter().any(|c| on(t.range, c.0)))
}

/// Where a cell's button is: in its bottom right corner, or the left one on a mirrored sheet.
pub(super) fn inside(a: Area, zoom: f64, mirrored: bool) -> Area {
    let side = (17.0 * zoom)
        .clamp(8.0, 26.0)
        .min(a.width())
        .min(a.height());
    let right = if mirrored {
        a.left + side
    } else {
        a.right - 2.0
    };
    let bottom = a.bottom - 2.0;
    Area::new(
        right - side + 1.0,
        (bottom - side + 1.0).max(a.top),
        right,
        bottom,
    )
}

/// The header cells in view with a filter button.
fn headers(view: &View<'_>, sheet: &Sheet) -> Vec<CellRef> {
    let filter = sheet.autofilter.iter().map(|f| f.range);
    let tables = sheet
        .tables
        .iter()
        .filter(|t| t.filter_button && t.header_row)
        .map(|t| t.range);
    let mut out = Vec::new();
    for range in filter.chain(tables) {
        let row = range.start.row;
        for pane in view.panes() {
            let seen = pane.rows.contains(&(row as usize));
            let from = range.start.col.max(pane.cols.start as u32);
            let to = (range.end.col + 1).min(pane.cols.end as u32);
            if seen {
                out.extend((from..to).map(|col| CellRef::new(row, col)));
            }
        }
    }
    out.sort_unstable_by_key(|c| (c.row, c.col));
    out.dedup();
    out
}

pub(super) fn draw(p: &mut Painter<'_>, a: Area, on: bool) {
    p.fill(a, if on { ACCENT } else { Color::white() });
    p.frame(
        a,
        1.0,
        if on {
            ACCENT
        } else {
            Color::from_rgb8(0xa8, 0xae, 0xb8)
        },
    );
    let ink = if on {
        Color::white()
    } else {
        Color::from_rgb8(0x4a, 0x52, 0x5e)
    };
    let (x, y) = (
        (a.left + a.right) / 2.0,
        p.height - (a.top + a.bottom) / 2.0,
    );
    let r = a.width() * 0.24;
    p.ctx.set_fill_color(ink);
    p.ctx.begin_path();
    if on {
        // A funnel.
        for (i, (dx, dy)) in [
            (-1.3, 1.1),
            (1.3, 1.1),
            (0.35, -0.1),
            (0.35, -1.3),
            (-0.35, -0.9),
            (-0.35, -0.1),
        ]
        .into_iter()
        .enumerate()
        {
            if i == 0 {
                p.ctx.move_to(x + dx * r, y + dy * r);
            } else {
                p.ctx.line_to(x + dx * r, y + dy * r);
            }
        }
    } else {
        p.ctx.move_to(x - r, y + r * 0.5);
        p.ctx.line_to(x + r, y + r * 0.5);
        p.ctx.line_to(x, y - r * 0.7);
    }
    p.ctx.close_path();
    p.ctx.fill();
}

impl Grid {
    /// The active cell's area and its list's button beside it, if it has one.
    fn list_button(&self, view: &View<'_>) -> Option<(CellRef, Area)> {
        let book = self.book.borrow();
        let cell = book.selection().active;
        book.list_rule(cell)?;
        let range = book.sheet()?.merge_at(cell).unwrap_or(RangeRef::cell(cell));
        let a = view.range(block(range));
        let side = (18.0 * view.zoom).clamp(12.0, 26.0);
        // Outside the cell, unless that is out of the window.
        let left = if view.mirrored {
            let outside = a.left - side;
            if outside > 14.0 { outside } else { a.left }
        } else if a.right + side + 14.0 < view.width {
            a.right
        } else {
            a.right - side
        };
        let button = Area::new(
            left,
            (a.bottom - side).max(a.top),
            left + side,
            a.bottom - 1.0,
        );
        let area = view.cells();
        let seen = button.left >= area.left && button.top >= area.top && a.top < area.bottom;
        seen.then_some((cell, button))
    }

    /// The button after a fill or a paste, under the corner of its cells.
    fn offer_button(&self, view: &View<'_>) -> Option<Area> {
        let book = self.book.borrow();
        if self.edit.is_some() || self.drag.is_some() {
            return None;
        }
        let a = view.range(block(book.offered()?));
        let (left, top) = (a.right + 5.0, a.bottom + 5.0);
        let button = Area::new(left, top, left + 22.0, top + 18.0);
        let room = view.cells();
        let seen = a.right > room.left
            && a.bottom > room.top
            && button.right < room.right
            && button.bottom < room.bottom;
        seen.then_some(button)
    }

    pub(super) fn paint_buttons(&self, p: &mut Painter<'_>, view: &View<'_>, sheet: &Sheet) {
        for cell in headers(view, sheet) {
            let a = inside(
                view.range(block(RangeRef::cell(cell))),
                view.zoom,
                view.mirrored,
            );
            let on = is_filtered(Some(sheet), cell);
            let pane = view.panes().into_iter().find(|pane| {
                pane.rows.contains(&(cell.row as usize)) && pane.cols.contains(&(cell.col as usize))
            });
            if let Some(pane) = pane {
                p.clipped(pane.clip, |p| draw(p, a, on));
            }
        }
        if self.edit.is_none()
            && let Some((_, a)) = self.list_button(view)
        {
            p.clipped(view.cells(), |p| draw(p, a, false));
        }
        self.paint_doubt_button(p, view);
        if let Some(a) = self.offer_button(view) {
            p.fill(a, Color::white());
            p.frame(a, 1.0, ACCENT);
            // A plus, and an arrow for the menu.
            let (x, y) = (a.left + 7.0, (a.top + a.bottom) / 2.0);
            p.fill(Area::new(x - 3.0, y - 0.5, x + 4.0, y + 0.5), ACCENT);
            p.fill(Area::new(x, y - 3.5, x + 1.0, y + 3.5), ACCENT);
            let (x, y) = (a.right - 7.0, p.height - y);
            p.ctx.set_fill_color(ACCENT);
            p.ctx.begin_path();
            p.ctx.move_to(x - 3.0, y + 1.5);
            p.ctx.line_to(x + 3.0, y + 1.5);
            p.ctx.line_to(x, y - 2.0);
            p.ctx.close_path();
            p.ctx.fill();
        }
    }

    /// The button at a place, counted down from the top left.
    pub(super) fn button_at(&mut self, pos: Point) -> Option<CellButton> {
        self.sync();
        let view = self.view()?;
        if let Some((cell, area)) = self.heading_button(&view, pos) {
            return Some(CellButton::Heading(cell, area));
        }
        if !view.cells().contains(pos) {
            return None;
        }
        if let Some(a) = self.offer_button(&view)
            && a.contains(pos)
        {
            return Some(CellButton::Offer(a));
        }
        if let Some(a) = self.doubt_button(&view)
            && a.contains(pos)
        {
            return Some(CellButton::Doubt(a));
        }
        if let Some((cell, a)) = self.list_button(&view)
            && a.contains(pos)
        {
            return Some(CellButton::List(cell));
        }
        let book = self.book.borrow();
        let agg_gui::grid::GridHit::Cell(cell) = view.hit(pos)? else {
            return None;
        };
        let cell = crate::geometry::cell_ref(cell);
        let sheet = book.sheet()?;
        let a = view.range(block(RangeRef::cell(cell)));
        (sheet.has_filter_button(cell) && inside(a, view.zoom, view.mirrored).contains(pos))
            .then_some(CellButton::Filter(cell))
    }

    /// Opens what a button opens, below its cell.
    pub(super) fn press_button(&mut self, button: CellButton) {
        let (cell, area) = match button {
            CellButton::Filter(cell) | CellButton::List(cell) => {
                let area = self.with_view(|v| v.range(block(RangeRef::cell(cell))));
                (cell, area)
            }
            CellButton::Heading(cell, area) => (cell, Some(area)),
            CellButton::Doubt(a) => return self.open_doubts(a),
            CellButton::Offer(a) => {
                let rows = self.book.borrow().other_ways();
                let at = Point::new(a.left, self.bounds.height - a.bottom);
                self.menu.open_with(rows, at);
                agg_gui::animation::request_draw();
                return;
            }
        };
        let Some(a) = area else { return };
        let anchor = Rect::new(
            self.origin.x + a.left,
            self.origin.y + self.bounds.height - a.bottom,
            a.width(),
            a.height(),
        );
        let mut book = self.book.borrow_mut();
        match button {
            CellButton::Filter(_) | CellButton::Heading(..) => book.open_filter(cell, anchor),
            CellButton::List(_) => book.open_list(cell, anchor),
            CellButton::Offer(_) | CellButton::Doubt(_) => {}
        }
        agg_gui::animation::request_draw();
    }

    /// Alt and the down arrow open the button of the active cell.
    pub(super) fn button_key(&mut self, key: &Key, mods: Modifiers) -> bool {
        if *key != Key::ArrowDown || !mods.alt || mods.ctrl || mods.meta || mods.shift {
            return false;
        }
        let button = {
            let book = self.book.borrow();
            let cell = book.selection().active;
            if book.list_rule(cell).is_some() {
                CellButton::List(cell)
            } else if book.sheet().is_some_and(|s| s.has_filter_button(cell)) {
                CellButton::Filter(cell)
            } else {
                return false;
            }
        };
        self.reveal_selection();
        self.press_button(button);
        true
    }
}
