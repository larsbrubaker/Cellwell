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
use crate::commands::{Invoke, shortcuts};
use crate::context;
use crate::geometry::{cell_ref, pos as cell_pos};
use crate::objects::hand::Held;
use crate::objects::ink::Tool;
use crate::objects::widgets::{Press, Working};

/// What a held left button is doing.
#[derive(Clone, Copy, Debug)]
pub(super) enum Drag {
    Cells {
        pos: Point,
    },
    Rows {
        pos: Point,
    },
    Cols {
        pos: Point,
    },
    VBar,
    HBar,
    /// A chart, picture or shape.
    Object(Held),
    /// A button or slider on the sheet.
    Work(Working),
    /// The pen or the eraser.
    Draw(Tool),
    /// A row's or column's far edge: from `start` to `end`, once it has `moved`.
    Size {
        rows: bool,
        line: u32,
        start: f64,
        grab: f64,
        end: f64,
        moved: bool,
    },
    /// The fill handle.
    Fill {
        pos: Point,
        from: Point,
        source: RangeRef,
    },
    /// The selection's border, taken at the cell `held`.
    Move {
        pos: Point,
        from: Point,
        source: RangeRef,
        held: CellRef,
    },
}

impl Drag {
    /// The pointer, for a drag that scrolls when it leaves the window.
    fn pos(self) -> Option<Point> {
        match self {
            Drag::Cells { pos }
            | Drag::Rows { pos }
            | Drag::Cols { pos }
            | Drag::Fill { pos, .. }
            | Drag::Move { pos, .. } => Some(pos),
            Drag::VBar
            | Drag::HBar
            | Drag::Size { .. }
            | Drag::Object(_)
            | Drag::Work(_)
            | Drag::Draw(_) => None,
        }
    }
}

/// Command on a Mac, Ctrl elsewhere; either works on both.
fn command(mods: Modifiers) -> bool {
    mods.ctrl || mods.meta
}

pub(super) fn whole_rows(a: u32, b: u32) -> RangeRef {
    RangeRef::new(
        CellRef::new(a.min(b), 0),
        CellRef::new(a.max(b), MAX_COLS - 1),
    )
}

pub(super) fn whole_cols(a: u32, b: u32) -> RangeRef {
    RangeRef::new(
        CellRef::new(0, a.min(b)),
        CellRef::new(MAX_ROWS - 1, a.max(b)),
    )
}

pub(super) fn whole_lines(active: CellRef, range: RangeRef) -> Selection {
    Selection {
        active,
        anchor: active,
        ranges: vec![range],
    }
}

impl Grid {
    pub(super) fn handle_event(&mut self, event: &Event) -> EventResult {
        if let Some(result) = self.menu.event(event) {
            return result;
        }
        match event {
            Event::MouseWheel {
                delta_y, modifiers, ..
            } if command(*modifiers) => {
                self.zoom_by(*delta_y);
                EventResult::Consumed
            }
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
                if dx == 0.0 && self.scroll_slicer(self.pointer, dy) {
                    return EventResult::Consumed;
                }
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
            Event::MouseDown {
                pos,
                button: MouseButton::Right,
                ..
            } => self.open_menu(*pos),
            Event::MouseUp {
                button: MouseButton::Left,
                modifiers,
                ..
            } => {
                let held = self.drag.is_some();
                let chose = matches!(
                    self.drag,
                    Some(Drag::Cells { .. } | Drag::Rows { .. } | Drag::Cols { .. })
                );
                if let Some(Drag::Object(held)) = self.drag {
                    self.drop_object(held);
                }
                if let Some(Drag::Draw(_)) = self.drag {
                    self.drag = None;
                    self.finish_stroke();
                    return EventResult::Consumed;
                }
                if let Some(Drag::Work(working)) = self.drag {
                    self.drag = None;
                    self.finish_work(working);
                    return EventResult::Consumed;
                }
                self.let_go(*modifiers);
                if chose && self.edit.is_none() && !self.book.borrow().picks() {
                    self.book.borrow_mut().paint_formats();
                }
                self.end_drag();
                if held {
                    EventResult::Consumed
                } else {
                    EventResult::Ignored
                }
            }
            Event::MouseLeave => {
                self.hover(None);
                EventResult::Ignored
            }
            Event::MouseCaptureLost => {
                self.end_drag();
                EventResult::Ignored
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
            // An input method began on the cell: the editor opens and shows it.
            Event::ImePreedit { text, .. } if self.edit.is_none() && !text.is_empty() => {
                self.begin_edit(Some(""));
                self.pass_on(event)
            }
            Event::TextInput { .. } | Event::ImePreedit { .. } => self.pass_on(event),
            _ => EventResult::Ignored,
        }
    }

    /// Passes on what arrived before the editor had the keyboard.
    fn pass_on(&mut self, event: &Event) -> EventResult {
        match self.children.first_mut() {
            Some(field) => field.on_event(event),
            None => EventResult::Ignored,
        }
    }

    /// Forgets the drag without carrying it out.
    fn end_drag(&mut self) {
        self.v_bar.dragging = false;
        self.h_bar.dragging = false;
        if self.drag.take().is_some() {
            agg_gui::animation::request_draw();
        }
    }

    /// Zooms by wheel notches, a tenth each.
    fn zoom_by(&mut self, notches: f64) {
        let mut book = self.book.borrow_mut();
        let Some(zoom) = book.sheet().map(|s| f64::from(s.zoom)) else {
            return;
        };
        self.zoom_owed += notches * 10.0;
        // A trackpad sends small parts of a notch; the engine counts in whole percents.
        let step = self.zoom_owed.trunc();
        if step != 0.0 {
            self.zoom_owed -= step;
            let percent = (zoom + step).clamp(10.0, 400.0);
            book.run("view.zoom", json!({"percent": percent as i64}));
            agg_gui::animation::request_draw();
        }
    }

    /// The menu for what is under the pointer, which is selected first unless it already is.
    fn open_menu(&mut self, pos: Point) -> EventResult {
        if self.book.borrow().picks() || !self.commit_edit(After::Stay) {
            return EventResult::Consumed;
        }
        let down = y_down(pos, self.bounds.height);
        if let Some(held) = self.object_at(down) {
            self.book.borrow_mut().select_object(Some(held.object));
            self.end_drag();
            self.menu.open(held.menu(), pos);
            return EventResult::Consumed;
        }
        let Some(Some(hit)) = self.with_view(|v| v.hit(down)) else {
            return EventResult::Ignored;
        };
        self.book.borrow_mut().select_object(None);
        let mut book = self.book.borrow_mut();
        let selection = book.selection();
        let has = |range: RangeRef| selection.ranges.iter().any(|r| r.union(&range) == *r);
        let ids = match hit {
            GridHit::RowHeader(row) => {
                let range = whole_rows(row as u32, row as u32);
                if !has(range) {
                    book.select(whole_lines(range.start, range));
                }
                context::ROWS
            }
            GridHit::ColHeader(col) => {
                let range = whole_cols(col as u32, col as u32);
                if !has(range) {
                    book.select(whole_lines(range.start, range));
                }
                context::COLS
            }
            GridHit::Cell(cell) => {
                let cell = cell_ref(cell);
                if !selection.contains(cell) {
                    book.select(Selection::at(cell));
                }
                // On whole rows or columns, inserting and deleting mean those.
                let now = book.selection().current();
                if now.height() == MAX_ROWS && now.width() < MAX_COLS {
                    context::COLS
                } else if now.width() == MAX_COLS && now.height() < MAX_ROWS {
                    context::ROWS
                } else {
                    context::CELLS
                }
            }
            _ => return EventResult::Ignored,
        };
        book.message = None;
        drop(book);
        self.end_drag();
        let mut ids = ids.to_vec();
        if ids == context::CELLS {
            ids.extend(context::about_cell(&self.book.borrow()));
        }
        self.menu.open(&ids, pos);
        EventResult::Consumed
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
        if self.pointing() {
            let down = y_down(pos, self.bounds.height);
            let hit = self.with_view(|v| v.hit(down)).flatten();
            self.point_press(hit, down, mods);
            return EventResult::Consumed;
        }
        if !self.commit_edit(After::Stay) {
            return EventResult::Consumed;
        }
        let pos = y_down(pos, self.bounds.height);
        // With a dialog waiting for cells, a press only selects.
        let picks = self.book.borrow().picks();
        if let Some(asked) = self.outline_press(pos) {
            if let Some(invoke) = asked.filter(|_| !picks) {
                self.book.borrow_mut().queue(invoke);
                self.run_pending();
            }
            return EventResult::Consumed;
        }
        if !picks
            && let Some(tool) = self.tool()
            && self.view().is_some_and(|v| v.cells().contains(pos))
        {
            self.book.borrow_mut().select_object(None);
            self.drag = Some(Drag::Draw(tool));
            self.draw_to(tool, pos);
            return EventResult::Consumed;
        }
        if !picks && let Some(held) = self.object_at(pos) {
            match self.press_on(held, pos, command(mods)) {
                Press::Hold(held) => self.drag = self.take_object(held).map(Drag::Object),
                other => {
                    self.book.borrow_mut().select_object(None);
                    match other {
                        Press::Work(working) => self.drag = Some(Drag::Work(working)),
                        Press::Run(invoke) => {
                            self.book.borrow_mut().queue(invoke);
                            self.run_pending();
                            return EventResult::Consumed;
                        }
                        _ => {}
                    }
                    agg_gui::animation::request_draw();
                }
            }
            self.book.borrow_mut().message = None;
            return EventResult::Consumed;
        }
        self.book.borrow_mut().select_object(None);
        if !picks && let Some(button) = self.button_at(pos) {
            self.press_button(button);
            return EventResult::Consumed;
        }
        if !picks
            && command(mods)
            && let Some(cell) = self.link_at(pos)
        {
            let invoke = Invoke::new("link.open", json!({"cell": cell.a1()}));
            self.book.borrow_mut().queue(invoke);
            self.run_pending();
            return EventResult::Consumed;
        }
        if !picks
            && !mods.shift
            && !command(mods)
            && let Some(grip) = self.grip(pos)
        {
            self.take(grip, pos);
            self.book.borrow_mut().message = None;
            return EventResult::Consumed;
        }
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
        if picks {
            book.pick(true);
        }
        drop(book);
        if !picks
            && agg_gui::event::current_click_count() == 2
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
        self.pointer = down;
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
            (Some(Drag::Work(working)), _) => {
                let working = *working;
                self.drag = Some(Drag::Work(self.work(working, down)));
                agg_gui::animation::request_draw();
            }
            (Some(Drag::Draw(tool)), _) => {
                let tool = *tool;
                self.draw_to(tool, down);
            }
            (Some(Drag::Object(held)), _) => {
                held.to = down;
                agg_gui::animation::request_draw();
            }
            (Some(Drag::Fill { pos, .. } | Drag::Move { pos, .. }), _) => {
                *pos = down;
                agg_gui::animation::request_draw();
            }
            (
                Some(Drag::Size {
                    rows,
                    start,
                    grab,
                    end,
                    moved,
                    ..
                }),
                _,
            ) => {
                let to = (if *rows { down.y } else { down.x } + *grab).max(*start);
                *moved |= (to - *end).abs() >= 1.0;
                if *moved {
                    *end = to;
                    agg_gui::animation::request_draw();
                }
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
                self.hover((!on_bar).then_some(down));
                if self.tool().is_some() && on_cells && !on_bar {
                    set_cursor_icon(CursorIcon::Crosshair);
                    return EventResult::Consumed;
                }
                let object = self.object_at(down).filter(|_| !on_bar);
                if let Some(held) = object {
                    let hold = matches!(self.press_on(held, down, false), Press::Hold(_));
                    set_cursor_icon(if hold {
                        held.cursor()
                    } else {
                        CursorIcon::PointingHand
                    });
                    return EventResult::Ignored;
                }
                let button = !on_bar && self.button_at(down).is_some();
                let grip = if on_bar { None } else { self.grip(down) };
                set_cursor_icon(match grip {
                    _ if button => CursorIcon::PointingHand,
                    Some(grip) => grip.cursor(),
                    None if on_cells && !on_bar => CursorIcon::Cell,
                    None => CursorIcon::Default,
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
        let Some(view) = self.view() else { return };
        // Past an edge, the nearest in view; scrolling brings the next ones.
        let area = view.cells();
        let x = pos.x.clamp(area.left, (area.right - 1.0).max(area.left));
        let y = pos.y.clamp(area.top, (area.bottom - 1.0).max(area.top));
        let to = match drag {
            Drag::Rows { .. } => view.nearest_row(y).map(|row| CellRef::new(row as u32, 0)),
            Drag::Cols { .. } => view.nearest_col(x).map(|col| CellRef::new(0, col as u32)),
            _ => view.nearest_cell(Point::new(x, y)).map(cell_ref),
        };
        let Some(to) = to else { return };
        let stretch = |selection: &mut Selection| {
            let anchor = selection.anchor;
            let lines = match drag {
                Drag::Rows { .. } => whole_rows(anchor.row, to.row),
                Drag::Cols { .. } => whole_cols(anchor.col, to.col),
                _ => return selection.extend_to(to),
            };
            if let Some(last) = selection.ranges.last_mut() {
                *last = lines;
            }
        };
        if self.edit.is_some() {
            return self.point_drag(stretch);
        }
        let mut book = self.book.borrow_mut();
        let mut selection = book.selection();
        stretch(&mut selection);
        if selection != book.selection() {
            book.select(selection);
            if book.picks() {
                book.pick(false);
            }
            agg_gui::animation::request_draw();
        }
    }

    /// Keeps scrolling while a selection is dragged past an edge. Runs once per frame.
    pub(super) fn drag_past_edge(&mut self) {
        let Some(drag) = self.drag else { return };
        let Some(pos) = drag.pos() else { return };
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
        if self.button_key(key, mods) || self.shortcut(key, mods).is_consumed() {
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
        if self.edit.is_some() && (edits_text || !(mods.ctrl || mods.meta || mods.alt)) {
            return EventResult::Ignored;
        }
        self.book.borrow_mut().queue(invoke);
        self.run_pending();
        EventResult::Consumed
    }

    /// Runs the commands waiting for the grid, and shows where they left the active cell.
    pub(crate) fn run_pending(&mut self) {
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
            if let (Some(edit), Some(caret)) = (&self.edit, caret) {
                let mut state = edit.state.borrow_mut();
                let caret = state.text.floor_char_boundary(caret);
                (state.cursor, state.anchor) = (caret, caret);
            }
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
