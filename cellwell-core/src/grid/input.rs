//! Pointer and keyboard on the grid: selecting, scrolling, moving, and the commands behind the
//! usual shortcuts.

use agg_gui::grid::{GridHit, Motion, move_cell};
use agg_gui::{
    CursorIcon, Event, EventResult, Key, Modifiers, MouseButton, Point, set_cursor_icon,
};
use gridcraft_engine::Selection;
use gridcraft_engine::core::{CellRef, MAX_COLS, MAX_ROWS, RangeRef};
use serde_json::json;

use super::editor::After;
use super::{Grid, y_down};
use crate::commands::shortcuts;
use crate::geometry::{cell_ref, pos as cell_pos};

/// What a held left button is doing.
#[derive(Clone, Copy, Debug)]
pub(super) enum Drag {
    Cells { pos: Point },
    Rows { pos: Point },
    Cols { pos: Point },
    VBar,
    HBar,
}

/// Command on a Mac, Ctrl elsewhere; either works on both.
fn command(mods: Modifiers) -> bool {
    mods.ctrl || mods.meta
}

fn whole_rows(a: u32, b: u32) -> RangeRef {
    RangeRef::new(
        CellRef::new(a.min(b), 0),
        CellRef::new(a.max(b), MAX_COLS - 1),
    )
}

fn whole_cols(a: u32, b: u32) -> RangeRef {
    RangeRef::new(
        CellRef::new(0, a.min(b)),
        CellRef::new(MAX_ROWS - 1, a.max(b)),
    )
}

fn whole_lines(active: CellRef, range: RangeRef) -> Selection {
    Selection {
        active,
        anchor: active,
        ranges: vec![range],
    }
}

impl Grid {
    pub(super) fn handle_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::MouseWheel {
                delta_x,
                delta_y,
                modifiers,
                ..
            } => {
                // Notches, positive towards the start; Shift turns a plain wheel sideways.
                let (dx, dy) = if modifiers.shift && *delta_x == 0.0 {
                    (*delta_y, 0.0)
                } else {
                    (*delta_x, *delta_y)
                };
                let step = agg_gui::wheel::PIXELS_PER_NOTCH;
                self.scroll_by(-dx * step, -dy * step);
                EventResult::Consumed
            }
            Event::MouseDown {
                pos,
                button: MouseButton::Left,
                modifiers,
            } => self.press(*pos, *modifiers),
            Event::MouseMove { pos } => self.pointer_moved(*pos),
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            }
            | Event::MouseCaptureLost => {
                self.v_bar.dragging = false;
                self.h_bar.dragging = false;
                if self.drag.take().is_some() {
                    EventResult::Consumed
                } else {
                    EventResult::Ignored
                }
            }
            Event::FileDropped { paths, .. } => {
                let Some(path) = paths.first() else {
                    return EventResult::Ignored;
                };
                if self.commit_edit(After::Stay) {
                    self.book.borrow_mut().open(path);
                }
                agg_gui::animation::request_draw();
                EventResult::Consumed
            }
            Event::KeyDown { key, modifiers } => self.key(key, *modifiers),
            Event::TextInput { text } if self.edit.is_none() => {
                self.begin_edit(Some(text));
                EventResult::Consumed
            }
            _ => EventResult::Ignored,
        }
    }

    fn press(&mut self, pos: Point, mods: Modifiers) -> EventResult {
        self.sync_bars();
        let style = Self::bar_style();
        if let Some([(vh, v), (vw, h)]) = self.bars() {
            // `page_at` looks only along the track, so whether the press is on the bar at all is
            // asked first.
            if self.v_bar.begin_drag(pos, vh, style, v)
                || (self.v_bar.pos_in_hover(pos, style, v) && self.v_bar.page_at(pos, vh, style, v))
            {
                self.drag = self.v_bar.dragging.then_some(Drag::VBar);
                self.set_scroll((self.scroll.0, self.v_bar.offset));
                return EventResult::Consumed;
            }
            if self.h_bar.begin_drag(pos, vw, style, h)
                || (self.h_bar.pos_in_hover(pos, style, h) && self.h_bar.page_at(pos, vw, style, h))
            {
                self.drag = self.h_bar.dragging.then_some(Drag::HBar);
                self.set_scroll((self.h_bar.offset, self.scroll.1));
                return EventResult::Consumed;
            }
        }
        if !self.commit_edit(After::Stay) {
            return EventResult::Consumed;
        }
        let pos = y_down(pos, self.bounds.height);
        let Some(hit) = self.with_view(|v| v.hit(pos)) else {
            return EventResult::Ignored;
        };
        let mut book = self.book.borrow_mut();
        let mut selection = book.selection();
        let anchor = selection.anchor;
        // Shift extends from the anchor's line; without it the pressed one is the anchor.
        let from = |anchor: u32, pressed: u32| if mods.shift { anchor } else { pressed };
        match hit {
            Some(GridHit::Corner) => {
                book.run("selection.set", json!({"range": "A1:XFD1048576"}));
                self.drag = None;
            }
            Some(GridHit::RowHeader(row)) => {
                let from = from(anchor.row, row as u32);
                let active = CellRef::new(from, 0);
                book.select(whole_lines(active, whole_rows(from, row as u32)));
                self.drag = Some(Drag::Rows { pos });
            }
            Some(GridHit::ColHeader(col)) => {
                let from = from(anchor.col, col as u32);
                let active = CellRef::new(0, from);
                book.select(whole_lines(active, whole_cols(from, col as u32)));
                self.drag = Some(Drag::Cols { pos });
            }
            Some(GridHit::Cell(cell)) => {
                let cell = cell_ref(cell);
                if mods.shift {
                    selection.extend_to(cell);
                } else if command(mods) {
                    selection.ranges.push(RangeRef::cell(cell));
                    (selection.active, selection.anchor) = (cell, cell);
                } else {
                    selection = Selection::at(cell);
                }
                book.select(selection);
                self.drag = Some(Drag::Cells { pos });
            }
            // Past the last line.
            _ => {}
        }
        book.message = None;
        drop(book);
        if agg_gui::event::current_click_count() == 2
            && matches!(self.drag, Some(Drag::Cells { .. }))
        {
            self.drag = None;
            self.begin_edit(None);
        }
        agg_gui::animation::request_draw();
        EventResult::Consumed
    }

    fn pointer_moved(&mut self, pos: Point) -> EventResult {
        let style = Self::bar_style();
        let bars = self.bars();
        let down = y_down(pos, self.bounds.height);
        match (&mut self.drag, bars) {
            (Some(Drag::VBar), Some([(vh, v), _])) => {
                self.v_bar.drag_to(pos, vh, style, v);
                self.set_scroll((self.scroll.0, self.v_bar.offset));
            }
            (Some(Drag::HBar), Some([_, (vw, h)])) => {
                self.h_bar.drag_to(pos, vw, style, h);
                self.set_scroll((self.h_bar.offset, self.scroll.1));
            }
            (Some(Drag::Cells { pos } | Drag::Rows { pos } | Drag::Cols { pos }), _) => {
                *pos = down;
                self.drag_selection();
            }
            (None, Some([(vh, v), (vw, h)])) => {
                self.sync_bars();
                let changed = self.v_bar.update_hover(pos, vh, style, v)
                    | self.h_bar.update_hover(pos, vw, style, h);
                if changed {
                    agg_gui::animation::request_draw();
                }
                let on_bar = self.v_bar.interact() || self.h_bar.interact();
                let on_cells = self
                    .with_view(|v| v.cells().contains(down))
                    .unwrap_or(false);
                set_cursor_icon(if on_cells && !on_bar {
                    CursorIcon::Cell
                } else {
                    CursorIcon::Default
                });
                return EventResult::Ignored;
            }
            _ => return EventResult::Ignored,
        }
        EventResult::Consumed
    }

    /// Extends the selection to the cell under a drag.
    fn drag_selection(&mut self) {
        let Some(drag) = self.drag else { return };
        let (Drag::Cells { pos } | Drag::Rows { pos } | Drag::Cols { pos }) = drag else {
            return;
        };
        self.sync();
        let mut book = self.book.borrow_mut();
        let mut selection = book.selection();
        let anchor = selection.anchor;
        let Some(view) = self.view() else { return };
        // Past an edge, the nearest in view; scrolling brings the next ones.
        let area = view.cells();
        let x = pos.x.clamp(area.left, (area.right - 1.0).max(area.left));
        let y = pos.y.clamp(area.top, (area.bottom - 1.0).max(area.top));
        match drag {
            Drag::Rows { .. } => {
                let Some(row) = view.nearest_row(y) else {
                    return;
                };
                selection.ranges = vec![whole_rows(anchor.row, row as u32)];
            }
            Drag::Cols { .. } => {
                let Some(col) = view.nearest_col(x) else {
                    return;
                };
                selection.ranges = vec![whole_cols(anchor.col, col as u32)];
            }
            _ => {
                let Some(cell) = view.nearest_cell(Point::new(x, y)) else {
                    return;
                };
                selection.extend_to(cell_ref(cell));
            }
        }
        if selection != book.selection() {
            book.select(selection);
            agg_gui::animation::request_draw();
        }
    }

    /// Keeps scrolling while a selection is dragged past an edge. Runs once per frame.
    pub(super) fn drag_past_edge(&mut self) {
        let Some(drag) = self.drag else { return };
        let (Drag::Cells { pos } | Drag::Rows { pos } | Drag::Cols { pos }) = drag else {
            return;
        };
        let Some((dx, dy)) = self.with_view(|v| {
            let area = v.cells();
            let past = |p: f64, lo: f64, hi: f64| {
                let d = if p < lo { p - lo } else { (p - hi).max(0.0) };
                (d * 0.4).clamp(-60.0, 60.0)
            };
            (
                past(pos.x, area.left, area.right),
                past(pos.y, area.top, area.bottom),
            )
        }) else {
            return;
        };
        let dx = if matches!(drag, Drag::Rows { .. }) {
            0.0
        } else {
            dx
        };
        let dy = if matches!(drag, Drag::Cols { .. }) {
            0.0
        } else {
            dy
        };
        if (dx, dy) != (0.0, 0.0) && self.scroll_by(dx, dy) {
            self.drag_selection();
            agg_gui::animation::request_draw();
        }
    }

    fn key(&mut self, key: &Key, mods: Modifiers) -> EventResult {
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
        if self.shortcut(key, mods).is_consumed() {
            return EventResult::Consumed;
        }
        let cmd = command(mods);
        match key {
            Key::ArrowUp => self.go(-1, 0, mods),
            Key::ArrowDown => self.go(1, 0, mods),
            Key::ArrowLeft => self.go(0, -1, mods),
            Key::ArrowRight => self.go(0, 1, mods),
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
            Key::Enter => self.step(if mods.shift { -1 } else { 1 }, 0),
            Key::Tab => self.step(0, if mods.shift { -1 } else { 1 }),
            Key::Char(c) if !cmd && !c.is_control() => self.begin_edit(Some(&c.to_string())),
            _ => return EventResult::Ignored,
        }
        EventResult::Consumed
    }

    /// Runs the command a key stands for. What is being typed is entered first.
    pub(super) fn shortcut(&mut self, key: &Key, mods: Modifiers) -> EventResult {
        let Some(invoke) = shortcuts::find(key, mods) else {
            return EventResult::Ignored;
        };
        // The keys a cell's own editor uses for its text.
        let edits_text = matches!(key, Key::Char('a' | 'c' | 'v' | 'x' | 'y' | 'z'));
        if self.edit.is_some() && (edits_text || !(mods.ctrl || mods.meta || mods.alt)) {
            return EventResult::Ignored;
        }
        self.book.borrow_mut().queue(invoke);
        self.run_pending();
        EventResult::Consumed
    }

    /// Runs the commands waiting for the grid, and shows where they left the active cell.
    pub(super) fn run_pending(&mut self) {
        loop {
            let next = self.book.borrow_mut().pending.pop_front();
            let Some(invoke) = next else { break };
            // A formula that is refused stays open, and the command does not run on the old one.
            if !self.commit_edit(After::Stay) {
                self.book.borrow_mut().pending.clear();
                break;
            }
            let mut book = self.book.borrow_mut();
            let before = (book.key().sheet, book.selection());
            book.invoke(invoke);
            book.reveal |= before != (book.key().sheet, book.selection());
        }
        if std::mem::take(&mut self.book.borrow_mut().reveal) {
            self.reveal_selection();
        }
        let edit = self.book.borrow_mut().edit_request.take();
        if let Some(text) = edit {
            self.begin_edit(text.as_deref());
        }
    }

    fn moving_end(&self) -> CellRef {
        self.book.borrow().selection().moving_end()
    }

    fn go(&mut self, dr: i64, dc: i64, mods: Modifiers) {
        self.book.borrow_mut().run(
            "selection.move",
            json!({"dr": dr, "dc": dc, "extend": mods.shift, "jump": command(mods)}),
        );
        self.reveal_selection();
        agg_gui::animation::request_draw();
    }

    fn go_to(&mut self, cell: CellRef, mods: Modifiers) {
        {
            let mut book = self.book.borrow_mut();
            let mut selection = book.selection();
            if mods.shift {
                selection.extend_to(cell);
            } else {
                selection = Selection::at(cell);
            }
            book.select(selection);
        }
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
