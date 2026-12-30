//! Selecting with the keyboard alone, and the keys that do more than run one command.
//!
//! F8 extends the selection with every move and press until it is pressed again; Shift+F8 adds
//! areas to it.

use agg_gui::grid::LineSizes;
use agg_gui::{EventResult, Key, Modifiers, Point};
use gridcraft_engine::calc::now_serial;
use gridcraft_engine::core::date::serial_in_system;
use gridcraft_engine::core::{CellRef, MAX_COLS, MAX_ROWS, RangeRef, Value};
use gridcraft_engine::{Selection, display, numfmt};

use super::Grid;
use super::input::command;
use crate::book::Book;
use crate::commands::Invoke;
use crate::context;
use crate::formula;
use crate::geometry::block;

/// What moving about does to the selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Selecting {
    /// Starts it again.
    #[default]
    Plain,
    /// Stretches it.
    Extend,
    /// Leaves this many areas as they are.
    Add { kept: usize },
}

impl Selecting {
    /// What the strip under the grid says.
    pub fn text(self) -> &'static str {
        match self {
            Self::Plain => "",
            Self::Extend => "Extend Selection",
            Self::Add { .. } => "Add or Remove Selection",
        }
    }
}

/// `area` without `hole`, in up to four pieces.
fn without(area: RangeRef, hole: RangeRef) -> Vec<RangeRef> {
    let Some(hole) = area.intersection(&hole) else {
        return vec![area];
    };
    let (a, h) = (area, hole);
    let piece = |r0: u32, c0: u32, r1: u32, c1: u32| {
        RangeRef::new(CellRef::new(r0, c0), CellRef::new(r1, c1))
    };
    let mut out = Vec::new();
    if h.start.row > a.start.row {
        out.push(piece(a.start.row, a.start.col, h.start.row - 1, a.end.col));
    }
    if h.start.col > a.start.col {
        out.push(piece(h.start.row, a.start.col, h.end.row, h.start.col - 1));
    }
    if h.end.col < a.end.col {
        out.push(piece(h.start.row, h.end.col + 1, h.end.row, a.end.col));
    }
    if h.end.row < a.end.row {
        out.push(piece(h.end.row + 1, a.start.col, a.end.row, a.end.col));
    }
    out
}

/// Adds an area to a selection, or takes it out of one that holds all of it. Says whether it was
/// added. The last cells stay: something is always selected.
pub(super) fn toggle(selection: &mut Selection, area: RangeRef) -> bool {
    let holds = |r: &RangeRef| r.union(&area) == *r;
    if selection.ranges.iter().any(holds) {
        let left = selection.ranges.iter().flat_map(|r| without(*r, area));
        let left: Vec<RangeRef> = left.collect();
        if let Some(last) = left.last() {
            (selection.active, selection.anchor) = (last.start, last.start);
            selection.ranges = left;
            return false;
        }
    }
    selection.ranges.push(area);
    (selection.active, selection.anchor) = (area.start, area.start);
    true
}

/// A number as it is typed, with every digit it has.
fn typed(value: &Value, book: &Book) -> Option<String> {
    match value {
        Value::Number(n) => numfmt::format_general_fit_in(*n, 21, book.session.region()),
        _ => None,
    }
}

impl Grid {
    /// The modifiers a press or a move counts as having been made with.
    pub(super) fn as_selecting(&self, mut mods: Modifiers) -> Modifiers {
        match self.book.borrow().selecting {
            Selecting::Plain => {}
            Selecting::Extend => mods.shift = true,
            Selecting::Add { .. } => mods.ctrl = true,
        }
        mods
    }

    /// Moves in the selection with `go`, which is told whether to stretch it. The areas that
    /// were added before stay.
    pub(super) fn moving(&mut self, shift: bool, go: impl FnOnce(&mut Book, bool)) {
        let mut book = self.book.borrow_mut();
        match book.selecting {
            Selecting::Plain => go(&mut book, shift),
            Selecting::Extend => go(&mut book, true),
            Selecting::Add { kept } => {
                let now = book.selection();
                let mut kept = kept.min(now.ranges.len());
                // What was stretched is an area of its own now.
                if !shift && !now.current().is_single() {
                    kept = now.ranges.len();
                }
                let mut ranges = now.ranges[..kept].to_vec();
                let mut step = if kept < now.ranges.len() {
                    Selection {
                        ranges: vec![now.current()],
                        ..now
                    }
                } else {
                    Selection::at(now.active)
                };
                if !shift {
                    step = Selection::at(step.active);
                }
                book.select(step);
                go(&mut book, shift);
                let there = book.selection();
                ranges.extend(there.ranges);
                book.select(Selection { ranges, ..there });
                book.selecting = Selecting::Add { kept };
            }
        }
    }

    /// Goes back to selecting in the usual way. Says whether it was not already.
    pub(super) fn stop_selecting(&mut self) -> bool {
        let was = std::mem::take(&mut self.book.borrow_mut().selecting);
        agg_gui::animation::request_draw();
        was != Selecting::Plain
    }

    /// The keys that are the grid's own, before those of the commands.
    pub(super) fn own_key(&mut self, key: &Key, mods: Modifiers) -> bool {
        let cmd = command(mods);
        let bare = !cmd && !mods.alt;
        match key {
            Key::F(8) if bare => {
                let mut book = self.book.borrow_mut();
                let to = if mods.shift {
                    let kept = book.selection().ranges.len();
                    Selecting::Add { kept }
                } else {
                    Selecting::Extend
                };
                let same = std::mem::discriminant(&book.selecting) == std::mem::discriminant(&to);
                book.selecting = if same { Selecting::Plain } else { to };
            }
            Key::Escape if self.stop_selecting() => {}
            Key::F(4) if bare && !mods.shift => return self.repeat(),
            // Pastes what is outlined as copied, once.
            Key::Enter if bare && !mods.shift && self.book.borrow().is_copying() => {
                for id in ["edit.paste", "edit.clearClipboard"] {
                    self.book.borrow_mut().queue(Invoke::plain(id));
                }
                self.run_pending();
            }
            // Back to the active cell alone.
            Key::Backspace if bare && mods.shift => {
                let mut book = self.book.borrow_mut();
                let active = book.selection().active;
                book.select(Selection::at(active));
            }
            // To the Name Box, and with Shift+Tab from there to the tools. F6 comes back.
            Key::F(6) if bare => {
                agg_gui::focus::request_focus(crate::bar::NAME_FOCUS);
                agg_gui::animation::request_draw();
            }
            Key::F(10) if bare && mods.shift => self.menu_at_selection(None),
            Key::Char('q') if mods.ctrl && !mods.alt && !mods.shift && !mods.meta => {
                self.menu_at_selection(Some(context::ANALYSIS));
            }
            Key::Char('=' | '+' | '-') if cmd && mods.alt => {
                self.book.borrow_mut().zoom_step(*key != Key::Char('-'));
                self.run_pending();
            }
            Key::Char('-') if cmd && !mods.alt && !mods.shift => {
                self.lines_or_cells(["home.deleteRows", "home.deleteColumns", "home.deleteCells"]);
            }
            Key::Char('+' | '=') if cmd && !mods.alt && (mods.shift || *key == Key::Char('+')) => {
                self.lines_or_cells(["home.insertRows", "home.insertColumns", "home.insertCells"]);
            }
            Key::Char('\'' | '"') if mods.ctrl && !mods.alt => {
                self.copy_from_above(mods.shift || *key == Key::Char('"'));
            }
            Key::Char(';' | ':') if cmd && !mods.alt => {
                // On a Mac Control gives the date and Command the time.
                let time = mods.shift || *key == Key::Char(':') || mods.meta;
                let text = self.now(time);
                self.begin_edit(Some(&text));
            }
            _ => return false,
        }
        agg_gui::animation::request_draw();
        true
    }

    /// The date or the time, as it is typed in this region.
    pub(super) fn now(&self, time: bool) -> String {
        let book = self.book.borrow();
        let Some(wb) = book.workbook() else {
            return String::new();
        };
        let now = now_serial() + f64::from((book.local_minutes)()) / 1440.0;
        let now = serial_in_system(wb.date_system, now);
        let (value, format) = if time {
            (now, "h:mm AM/PM")
        } else {
            (now.floor(), "m/d/yyyy")
        };
        display::format(&Value::Number(value), format, wb).text
    }

    /// Whole rows and columns are inserted and deleted as they are; for cells it is asked which
    /// way the others go.
    fn lines_or_cells(&mut self, [rows, cols, cells]: [&str; 3]) {
        let current = self.book.borrow().selection().current();
        let id = if current.height() == MAX_ROWS && current.width() < MAX_COLS {
            cols
        } else if current.width() == MAX_COLS && current.height() < MAX_ROWS {
            rows
        } else {
            cells
        };
        self.book.borrow_mut().queue(Invoke::plain(id));
        self.run_pending();
    }

    /// Starts typing with what is in the cell above: its formula as it stands, or its value.
    fn copy_from_above(&mut self, value: bool) {
        let text = {
            let book = self.book.borrow();
            let cell = book.selection().active;
            let Some(row) = cell.row.checked_sub(1) else {
                return;
            };
            let above = CellRef::new(row, cell.col);
            let number = book.sheet().and_then(|s| typed(&s.value(above), &book));
            let formula = formula::is_formula(&book.edit_text(above));
            match number {
                _ if !(value && formula) => book.edit_text(above),
                Some(number) => number,
                None => book.cell_text(above),
            }
        };
        self.begin_edit(Some(&text));
    }

    /// Runs the last change of format or of rows and columns again, on what is selected now.
    pub(super) fn repeat(&mut self) -> bool {
        let last = self.book.borrow().last.clone();
        let Some(last) = last else { return false };
        self.book.borrow_mut().queue(last);
        self.run_pending();
        true
    }

    /// Opens a menu at the end of the selection: these commands, or those of a right click.
    fn menu_at_selection(&mut self, ids: Option<&[&'static str]>) {
        self.reveal_selection();
        let height = self.bounds.height;
        let range = self.book.borrow().selection().current();
        let Some(at) = self.with_view(|v| {
            let (a, cells) = (v.range(block(range)), v.cells());
            let x = a.right.clamp(cells.left, cells.right - 20.0);
            Point::new(x, height - a.bottom.clamp(cells.top, cells.bottom - 20.0))
        }) else {
            return;
        };
        match ids {
            Some(ids) => self.menu.open(ids, at),
            None => {
                let ids = context::with_cell(&self.book.borrow(), context::of_cells(range));
                self.menu.open(&ids, at);
            }
        }
    }

    /// Alt and Page Up or Down: a screen to the left or to the right.
    pub(super) fn page_across(&mut self, right: bool, mods: Modifiers) {
        let from = self.moving_end();
        let Some((to, width)) = self.with_view(|v| {
            let width = v.scrolled().width().max(0.0);
            let step = width / v.zoom;
            let start = v.cols.start(from.col as usize);
            let to = if right {
                v.cols.at(start + step)
            } else {
                // The first column that starts in that screen, so that it undoes going right.
                let edge = (start - step).max(0.0);
                let col = v.cols.at(edge);
                col.map(|c| c + usize::from(v.cols.start(c) < edge))
            };
            let last = v.cols.prev_sized(MAX_COLS as usize - 1);
            (to.or(last), width)
        }) else {
            return;
        };
        let Some(to) = to else { return };
        self.scroll_by(if right { width } else { -width }, 0.0);
        self.go_to(CellRef::new(from.row, to as u32), mods);
    }

    /// Writes the names of a function's arguments where they go, for the person to replace.
    pub(super) fn write_arguments(&mut self) -> EventResult {
        let Some(edit) = &self.edit else {
            return EventResult::Ignored;
        };
        let found = {
            let state = edit.state.borrow();
            formula::arguments_at(&state.text, state.cursor).map(|a| (state.cursor, a))
        };
        if let Some((caret, (text, first))) = found {
            self.replace_draft(caret..caret, &text);
            if let Some(edit) = &self.edit {
                let mut state = edit.state.borrow_mut();
                (state.anchor, state.cursor) = (caret + first.start, caret + first.end);
            }
        }
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
        EventResult::Consumed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(text: &str) -> RangeRef {
        RangeRef::parse(text).expect(text)
    }

    #[test]
    fn taking_cells_out_leaves_the_others() {
        let area = range("B2:E6");
        for hole in ["B2", "C3:D4", "E6", "B2:E2", "C2:C6", "A1:B9"] {
            let left = without(area, range(hole));
            for row in 0..8 {
                for col in 0..8 {
                    let cell = CellRef::new(row, col);
                    let times = left.iter().filter(|r| r.contains(cell)).count();
                    let stays = area.contains(cell) && !range(hole).contains(cell);
                    assert_eq!(times, usize::from(stays), "{hole} {}", cell.a1());
                }
            }
        }
    }

    #[test]
    fn something_stays_selected() {
        let mut selection = Selection::at(CellRef::new(1, 1));
        toggle(&mut selection, range("B2"));
        assert!(selection.contains(CellRef::new(1, 1)));
    }
}
