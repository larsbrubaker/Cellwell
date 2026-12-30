//! What the keyboard does in the grid, and the commands waiting for it.

use agg_gui::grid::{Motion, move_cell};
use agg_gui::{Event, EventResult, Key, Modifiers};
use gridcraft_engine::Selection;
use gridcraft_engine::core::CellRef;
use serde_json::json;

use super::Grid;
use super::editor::After;
use super::input::command;
use crate::commands::shortcuts;
use crate::geometry::{cell_ref, pos as cell_pos};

impl Grid {
    pub(super) fn key(&mut self, key: &Key, mut mods: Modifiers) -> EventResult {
        // Windows reports AltGr, which types the symbols of many keyboards, as Ctrl and Alt.
        let symbol = |c: char| !c.is_alphanumeric() && !matches!(c, ' ' | '=' | '+' | '-');
        if matches!(key, Key::Char(c) if symbol(*c)) && mods.ctrl && mods.alt && !mods.meta {
            (mods.ctrl, mods.alt) = (false, false);
        }
        if *key == Key::Escape && self.drag.is_some() {
            self.end_drag();
            return EventResult::Consumed;
        }
        if *key == Key::Escape && self.edit.is_none() && self.put_down() {
            return EventResult::Consumed;
        }
        if *key == Key::Escape && std::mem::take(&mut self.book.borrow_mut().painting) {
            agg_gui::animation::request_draw();
            return EventResult::Consumed;
        }
        if self.edit.is_some() {
            // The editor opens focused from the next layout on; keys typed before that arrive
            // here and are passed on, so fast typing loses nothing.
            let taken = self.preview_editor_event(&Event::KeyDown {
                key: key.clone(),
                modifiers: mods,
            });
            if taken.is_consumed() {
                return taken;
            }
            let taken = match self.children.first_mut() {
                Some(field) => field.on_event(&Event::KeyDown {
                    key: key.clone(),
                    modifiers: mods,
                }),
                None => EventResult::Ignored,
            };
            if taken.is_consumed() {
                return taken;
            }
            return self.shortcut(key, mods);
        }
        if self.object_key(key, mods) {
            return EventResult::Consumed;
        }
        if self.button_key(key, mods)
            || self.check_key(key, mods)
            || self.own_key(key, mods)
            || self.shortcut(key, mods).is_consumed()
        {
            return EventResult::Consumed;
        }
        let cmd = command(mods);
        // The next column can be on the left.
        let right = if self.mirrored() { -1 } else { 1 };
        match key {
            Key::ArrowUp => self.go(-1, 0, mods),
            Key::ArrowDown => self.go(1, 0, mods),
            Key::ArrowLeft => self.go(0, -right, mods),
            Key::ArrowRight => self.go(0, right, mods),
            Key::PageUp | Key::PageDown if mods.alt => {
                self.page_across(*key == Key::PageDown, mods);
            }
            Key::PageUp => self.page(Motion::PageUp, mods),
            Key::PageDown => self.page(Motion::PageDown, mods),
            Key::Home => {
                let row = if cmd { 0 } else { self.moving_end().row };
                self.go_to(CellRef::new(row, 0), mods);
            }
            Key::End => {
                let end = self.lines.as_ref().and_then(|l| l.2.used);
                let end = end.map_or_else(CellRef::default, |u| u.end);
                let row = if cmd { end.row } else { self.moving_end().row };
                self.go_to(CellRef::new(row, end.col), mods);
            }
            Key::Enter => {
                let (dr, dc) = self.book.borrow().enter_step(mods.shift);
                self.step(dr, dc);
            }
            Key::Tab => self.step(0, if mods.shift { -1 } else { 1 }),
            Key::Char(c) if !cmd && !c.is_control() => {
                self.begin_edit(Some(&c.to_string()));
                self.complete("");
            }
            _ => return EventResult::Ignored,
        }
        EventResult::Consumed
    }

    /// Runs the command a key stands for. What is being typed is entered first.
    pub(super) fn shortcut(&mut self, key: &Key, mods: Modifiers) -> EventResult {
        // Left to the dialog beside the grid, whose Cancel it is.
        if *key == Key::Escape && self.edit.is_none() && self.book.borrow().floating().is_some() {
            return EventResult::Ignored;
        }
        if self.book.borrow_mut().macro_key(key, mods) {
            return EventResult::Consumed;
        }
        let Some(invoke) = shortcuts::find(key, mods) else {
            return EventResult::Ignored;
        };
        // The keys a cell's own editor uses for its text.
        let edits_text = matches!(key, Key::Char('a' | 'c' | 'v' | 'x' | 'y' | 'z'));
        // Inserting a function or a name is about what is being typed.
        let adds = matches!(key, Key::F(3)) && self.book.borrow().adds_to_formula(&invoke.id);
        if self.edit.is_some() && !adds && (edits_text || !(mods.ctrl || mods.meta || mods.alt)) {
            return EventResult::Ignored;
        }
        // About the window alone, so what is being typed stays open.
        if invoke.id == crate::settings::TALL_BAR {
            self.book.borrow_mut().invoke(invoke);
            return EventResult::Consumed;
        }
        // With nothing to redo, the key does the last thing again.
        let redo = invoke.id == "edit.redo";
        let nothing = |book: &crate::Book| book.doc().is_some_and(|d| d.redo.is_empty());
        if redo && self.edit.is_none() && nothing(&self.book.borrow()) && self.repeat() {
            return EventResult::Consumed;
        }
        self.book.borrow_mut().queue(invoke);
        self.run_pending();
        EventResult::Consumed
    }

    /// Runs the commands waiting for the grid, and shows where they left the active cell.
    pub(crate) fn run_pending(&mut self) {
        let mut proposes = false;
        loop {
            let next = self.book.borrow_mut().pending.pop_front();
            let Some(invoke) = next else { break };
            if let Some(view) = self.view() {
                let area = view.cells();
                self.book.borrow_mut().room = (area.width(), area.height());
            }
            // A formula that is refused stays open, and the command does not run on the old one.
            // One that adds to the formula leaves it open.
            let adds = self.book.borrow().adds_to_formula(&invoke.id);
            if !adds && !self.commit_edit(After::Stay) {
                self.book.borrow_mut().pending.clear();
                break;
            }
            proposes |= invoke.id == "formulas.autoSum";
            let mut book = self.book.borrow_mut();
            let before = (book.key().sheet, book.selection());
            book.invoke(invoke);
            book.reveal |= before != (book.key().sheet, book.selection());
        }
        if std::mem::take(&mut self.book.borrow_mut().reveal) {
            self.reveal_selection();
        }
        let finish = self.book.borrow_mut().finish_edit.take();
        match finish {
            Some(true) => {
                self.commit_edit(After::Stay);
            }
            Some(false) => self.give_up(),
            None => {}
        }
        let edit = self.book.borrow_mut().edit_request.take();
        let caret = self.book.borrow_mut().edit_caret.take();
        if let Some(text) = edit {
            self.begin_edit(text.as_deref());
            if proposes {
                self.propose();
            }
            if let (Some(edit), Some(caret)) = (&self.edit, caret) {
                let mut state = edit.state.borrow_mut();
                let caret = state.text.floor_char_boundary(caret);
                (state.cursor, state.anchor) = (caret, caret);
            }
        }
    }

    pub(super) fn moving_end(&self) -> CellRef {
        self.book.borrow().selection().moving_end()
    }

    fn go(&mut self, dr: i64, dc: i64, mods: Modifiers) {
        self.moving(mods.shift, |book, extend| {
            let params = json!({"dr": dr, "dc": dc, "extend": extend, "jump": command(mods)});
            book.run("selection.move", params);
        });
        self.reveal_selection();
        agg_gui::animation::request_draw();
    }

    pub(super) fn go_to(&mut self, cell: CellRef, mods: Modifiers) {
        self.moving(mods.shift, |book, extend| {
            let mut selection = book.selection();
            if extend {
                selection.extend_to(cell);
            } else {
                selection = Selection::at(cell);
            }
            book.select(selection);
        });
        self.reveal_selection();
        agg_gui::animation::request_draw();
    }

    /// Moves by the rows in view, and scrolls by as much.
    fn page(&mut self, page: Motion, mods: Modifiers) {
        let from = cell_pos(self.moving_end());
        let Some((to, height)) = self.with_view(|v| {
            let height = v.scrolled().height().max(0.0);
            let to = move_cell(from, page, v.rows, v.cols, height / v.zoom);
            (to, height)
        }) else {
            return;
        };
        let Some(to) = to else { return };
        let down = if page == Motion::PageUp {
            -height
        } else {
            height
        };
        self.scroll_by(0.0, down);
        self.go_to(cell_ref(to), mods);
    }
}
