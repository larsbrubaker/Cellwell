//! Pointer and keyboard on the grid: selecting, scrolling, moving, and the commands behind the
//! usual shortcuts.

use agg_gui::grid::GridHit;
use agg_gui::{CursorIcon, Event, EventResult, Modifiers, MouseButton, Point, set_cursor_icon};
use gridcraft_engine::Selection;
use gridcraft_engine::core::{CellRef, MAX_COLS, MAX_ROWS, RangeRef};
use serde_json::json;

use super::breaks::Break;
use super::chart_cells::Source;
use super::editor::After;
use super::freeze::Freeze;
use super::hand::Grip;
use super::modes::{Selecting, toggle};
use super::ruler::Edge;
use super::{Grid, y_down};
use crate::commands::Invoke;
use crate::context;
use crate::geometry::cell_ref;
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
    /// A line between two pages.
    Break(Break),
    /// The edge of a margin, on a ruler.
    Edge(Edge),
    /// The end of the frozen rows or columns.
    Freeze(Freeze),
    /// A corner of the cells a chart is drawn from.
    Source(Source),
    /// A row's or column's far edge: from `start` to `end`, once it has `moved`. Counted along
    /// the lines, so down from zero where the columns run from right to left.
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
            | Drag::Draw(_)
            | Drag::Break(_)
            | Drag::Edge(_)
            | Drag::Freeze(_)
            | Drag::Source(_) => None,
        }
    }
}

/// Command on a Mac, Ctrl elsewhere; either works on both.
pub(super) fn command(mods: Modifiers) -> bool {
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
                self.scroll_by(self.along(-dx * step), -dy * step);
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
                button: MouseButton::Right,
                pos,
                ..
            } if self.asks => {
                if !self.ask_where_dropped(*pos) {
                    return self.open_menu(*pos);
                }
                EventResult::Consumed
            }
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
                if let Some(Drag::Break(held)) = self.drag {
                    self.drop_break(held);
                    self.drag = None;
                    return EventResult::Consumed;
                }
                if let Some(edge) = self.held_edge() {
                    self.drop_edge(edge);
                    self.drag = None;
                    return EventResult::Consumed;
                }
                if let Some(Drag::Freeze(held)) = self.drag {
                    self.drag = None;
                    self.drop_freeze(held);
                    return EventResult::Consumed;
                }
                if let Some(Drag::Source(held)) = self.drag {
                    self.drag = None;
                    self.drop_source(held);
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
    pub(super) fn end_drag(&mut self) {
        self.v_bar.dragging = false;
        self.h_bar.dragging = false;
        self.asks = false;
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
        if !self.asks
            && let Some(grip @ (Grip::Fill | Grip::Border)) = self.grip(down)
        {
            // Dragged on, it asks what to do; let go here, it is a plain right click.
            self.take_to_ask(grip, down);
            return EventResult::Consumed;
        }
        self.asks = false;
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
                context::of_cells(book.selection().current())
            }
            _ => return EventResult::Ignored,
        };
        book.message = None;
        drop(book);
        self.end_drag();
        let ids = context::with_cell(&self.book.borrow(), ids);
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
                self.set_scroll((self.bar_scroll(self.h_bar.offset), self.scroll.1));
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
        if !picks
            && mods.shift
            && let Some(held) = self.object_at(pos)
        {
            self.book.borrow_mut().add_object(held.object);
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
        if let Some(edge) = self.edge_at(pos) {
            self.drag = edge.filter(|_| !picks).map(Drag::Edge);
            return EventResult::Consumed;
        }
        if !picks && let Some(held) = self.source_at(pos) {
            self.drag = Some(Drag::Source(held));
            return EventResult::Consumed;
        }
        self.book.borrow_mut().select_object(None);
        if !picks && let Some(button) = self.button_at(pos) {
            self.press_button(button);
            return EventResult::Consumed;
        }
        if !picks
            && !command(mods)
            && !mods.shift
            && let Some(Some(cell)) = self.with_view(|_| ()).map(|()| {
                let view = self.view()?;
                self.check_at(&view, pos)
            })
        {
            self.press_check(cell);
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
        if !picks && self.margin_at(pos).is_some() {
            let invoke = Invoke::new("pageLayout.headerFooter", json!({}));
            self.book.borrow_mut().queue(invoke);
            self.run_pending();
            return EventResult::Consumed;
        }
        if !picks && let Some(held) = self.break_at(pos) {
            self.drag = Some(Drag::Break(held));
            return EventResult::Consumed;
        }
        if !picks
            && !mods.shift
            && self.book.borrow().selecting == Selecting::Plain
            && let Some(grip) = self.grip(pos)
            // Ctrl on the border copies the cells.
            && (!command(mods) || grip == Grip::Border)
        {
            self.take(grip, pos);
            self.book.borrow_mut().message = None;
            return EventResult::Consumed;
        }
        if !picks
            && mods == Modifiers::default()
            && let Some(held) = self.freeze_at(pos)
        {
            self.drag = Some(Drag::Freeze(held));
            return EventResult::Consumed;
        }
        let Some(hit) = self.with_view(|v| v.hit(pos)) else {
            return EventResult::Ignored;
        };
        let mods = if picks { mods } else { self.as_selecting(mods) };
        let mut book = self.book.borrow_mut();
        let mut selection = book.selection();
        let anchor = selection.anchor;
        let adds = command(mods) && !mods.shift;
        // Shift extends from the anchor's line; without it the pressed one is the anchor.
        let from = |anchor: u32, pressed: u32| if mods.shift { anchor } else { pressed };
        match hit {
            Some(GridHit::Corner) => {
                book.run("selection.set", json!({"range": "A1:XFD1048576"}));
                self.drag = None;
            }
            Some(GridHit::RowHeader(row)) if adds => {
                let added = toggle(&mut selection, whole_rows(row as u32, row as u32));
                book.select(selection);
                self.drag = added.then_some(Drag::Rows { pos });
            }
            Some(GridHit::ColHeader(col)) if adds => {
                let added = toggle(&mut selection, whole_cols(col as u32, col as u32));
                book.select(selection);
                self.drag = added.then_some(Drag::Cols { pos });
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
                // A merged cell is one, wherever it is pressed: the arrows leave from its first.
                let merged = book.sheet().and_then(|s| s.merge_at(cell));
                let cell = merged.map_or(cell, |m| m.start);
                if mods.shift {
                    selection.extend_to(cell);
                } else if adds {
                    if !toggle(&mut selection, RangeRef::cell(cell)) {
                        book.select(selection);
                        drop(book);
                        agg_gui::animation::request_draw();
                        return EventResult::Consumed;
                    }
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
            self.open_cell();
        }
        agg_gui::animation::request_draw();
        EventResult::Consumed
    }

    fn pointer_moved(&mut self, pos: Point) -> EventResult {
        let style = Self::bar_style();
        let bars = self.bars();
        let down = y_down(pos, self.bounds.height);
        self.pointer = down;
        let mirrored = self.mirrored();
        match (&mut self.drag, bars) {
            (Some(Drag::VBar), Some([(vh, v), _])) => {
                self.v_bar.drag_to(pos, vh, style, v);
                self.set_scroll((self.scroll.0, self.v_bar.offset));
            }
            (Some(Drag::HBar), Some([_, (vw, h)])) => {
                self.h_bar.drag_to(pos, vw, style, h);
                self.set_scroll((self.bar_scroll(self.h_bar.offset), self.scroll.1));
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
            (Some(Drag::Freeze(held)), _) => {
                *held = held.moved(down);
                set_cursor_icon(held.cursor());
                agg_gui::animation::request_draw();
            }
            (Some(Drag::Break(held)), _) => {
                *held = held.moved(down);
                set_cursor_icon(held.cursor());
                agg_gui::animation::request_draw();
            }
            (Some(Drag::Edge(edge)), _) => {
                *edge = edge.moved(down);
                set_cursor_icon(edge.cursor());
                agg_gui::animation::request_draw();
            }
            (Some(Drag::Source(held)), _) => {
                let held = *held;
                set_cursor_icon(held.cursor());
                self.drag = Some(Drag::Source(self.stretch_source(held, down)));
                agg_gui::animation::request_draw();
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
                let across = if mirrored { -down.x } else { down.x };
                let to = (if *rows { down.y } else { across } + *grab).max(*start);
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
                if let Some(edge) = self.edge_at(down) {
                    set_cursor_icon(edge.map_or(CursorIcon::Default, Edge::cursor));
                    return EventResult::Ignored;
                }
                let object = self.object_at(down).filter(|_| !on_bar);
                if object.is_none() && !on_bar && self.point_at_margin(down) {
                    set_cursor_icon(CursorIcon::PointingHand);
                    return EventResult::Ignored;
                }
                if object.is_none()
                    && !on_bar
                    && let Some(line) = self.break_at(down)
                {
                    set_cursor_icon(line.cursor());
                    return EventResult::Ignored;
                }
                if let Some(held) = object {
                    let hold = matches!(self.press_on(held, down, false), Press::Hold(_));
                    set_cursor_icon(if hold {
                        held.cursor()
                    } else {
                        CursorIcon::PointingHand
                    });
                    return EventResult::Ignored;
                }
                if !on_bar && let Some(corner) = self.source_at(down) {
                    set_cursor_icon(corner.cursor());
                    return EventResult::Ignored;
                }
                let check = self.view().and_then(|v| self.check_at(&v, down)).is_some();
                let button = !on_bar && (check || self.button_at(down).is_some());
                let grip = if on_bar { None } else { self.grip(down) };
                set_cursor_icon(match grip {
                    _ if button => CursorIcon::PointingHand,
                    Some(grip) => grip.cursor(),
                    None if !on_bar && let Some(line) = self.freeze_at(down) => line.cursor(),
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
        let dx = self.along(dx);
        if (dx, dy) != (0.0, 0.0) && self.scroll_by(dx, dy) {
            self.drag_selection();
            agg_gui::animation::request_draw();
        }
    }
}
