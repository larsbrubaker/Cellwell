//! Typing in a cell. The editor is an agg-gui `TextArea` placed over the cell as the grid's
//! only child. The grid sees its keys first ([`Widget::preview_event`]) and takes the ones that
//! finish the edit: Enter (Alt+Enter is a line break), Tab, Escape, and the arrows when the edit
//! began by typing. An open list of completions has its own keys, which come before those.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::grid::Area;
use agg_gui::text::{TextMetrics, measure_advance, measure_text_metrics};
use agg_gui::widgets::{
    TextArea, TextFieldTheme, TextSuggestion, TextSuggestionController, TextSuggestionList,
};
use agg_gui::{
    AccessExt, Color, Event, EventResult, Font, Key, Modifiers, Rect, Size, TextEditState, Widget,
};
use gridcraft_engine::Selection;
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::model::ErrorStyle;
use gridcraft_engine::model::{Alignment, VAlign};
use serde_json::json;

use super::point::{Pointed, References};
use super::{BAR_ROOM, EDITOR_FOCUS, GRID_FOCUS, Grid};
use crate::book::SharedBook;
use crate::commands::Invoke;
use crate::complete;
use crate::fonts::PX_PER_POINT;
use crate::formula;
use crate::geometry::block;
use crate::look::PAD;

/// How far the outline reaches into the cell.
const OUTLINE: f64 = 1.0;

pub(super) struct Edit {
    pub(super) sheet: usize,
    pub(super) cell: CellRef,
    /// Text and caret, shared with the `TextArea`.
    pub(super) state: Rc<RefCell<TextEditState>>,
    /// The cell's text when the edit began; committing it unchanged is no edit.
    original: String,
    /// Began by typing over the cell: arrow keys then finish the edit instead of moving the
    /// caret, as in Excel.
    typed_over: bool,
    /// The text as it was completed, and the entry it was completed to.
    completed: Option<(String, String)>,
    /// The reference last put in by pointing.
    pub(super) pointed: Option<Pointed>,
    /// Why the text was refused, until it is changed: its epoch then, and what was said.
    pub(super) refused: Option<(u64, String)>,
    /// Its cell's rule warned of the text as it was at this epoch.
    warned: Option<u64>,
    /// Its sheet comes back when the edit ends, if a formula was pointed at another. Not when
    /// the edit ended because the person went to that sheet.
    goes_back: bool,
    /// What the word being typed could become.
    pub(super) completion: TextSuggestionController,
    font: Arc<Font>,
    size: f64,
    metrics: TextMetrics,
    align: Alignment,
    /// How many lines the text took when the editor opened.
    opened_lines: Option<f64>,
    /// The white box the grid paints behind the text.
    pub(super) area: Area,
}

/// The `TextArea`'s own padding. With the outline beside it, text starts where the cell's does.
fn inner_pad(zoom: f64) -> f64 {
    (PAD * zoom - OUTLINE).max(0.0)
}

/// The functions, names and tables a word in a formula could be, as agg-gui's list wants them.
fn completions(book: &SharedBook, text: &str, caret: usize) -> TextSuggestionList {
    let Ok(book) = book.try_borrow() else {
        return TextSuggestionList::empty();
    };
    if !formula::is_formula(text) {
        let rows = complete::listed(&book, text, caret);
        let rows = rows.into_iter().map(TextSuggestion::new).collect();
        return TextSuggestionList::new(0, text.len(), rows);
    }
    let found = formula::completions(text, caret, book.workbook());
    let Some((at, words)) = found else {
        return TextSuggestionList::empty();
    };
    let rows = words
        .into_iter()
        .map(|word| {
            let label = word.text.trim_end_matches('(').to_string();
            TextSuggestion::new(word.text)
                .with_label(label)
                .with_description(word.detail)
        })
        .collect();
    TextSuggestionList::new(at.start, at.len(), rows)
}

impl Edit {
    /// What is entered: the text, or the entry it was completed to and left as.
    fn entered(&self) -> String {
        let text = self.state.borrow().text.clone();
        match &self.completed {
            Some((shown, entry)) if *shown == text => entry.clone(),
            _ => text,
        }
    }
}

/// Where to go after an edit.
#[derive(Clone, Copy)]
pub(super) enum After {
    Stay,
    Move {
        dr: i64,
        dc: i64,
    },
    Tab {
        back: bool,
    },
    /// An arrow: one cell on, as when nothing is typed.
    Go {
        dr: i64,
        dc: i64,
    },
}

impl Grid {
    pub fn menu_is_open(&self) -> bool {
        self.menu.is_open()
    }

    pub fn is_editing(&self) -> bool {
        self.edit.is_some()
    }

    /// A double click: a PivotTable's cells are not for typing in, so one of its values shows the
    /// records it was made from.
    pub(super) fn open_cell(&mut self) {
        let in_pivot = {
            let book = self.book.borrow();
            let cell = book.selection().active;
            let holds = |r: Option<RangeRef>| r.is_some_and(|r| r.contains(cell));
            book.sheet()
                .is_some_and(|s| s.pivots.iter().any(|p| holds(p.last_range)))
        };
        if in_pivot {
            let details = Invoke::plain("pivot.showDetails");
            self.book.borrow_mut().queue(details);
            self.run_pending();
        } else {
            self.begin_edit(None);
        }
    }

    /// Opens the editor on the active cell, holding `typed` or else the cell's own text.
    pub(super) fn begin_edit(&mut self, typed: Option<&str>) {
        self.stop_selecting();
        self.reveal_selection();
        let (sheet, cell, original, style) = {
            let mut book = self.book.borrow_mut();
            let key = book.key();
            let cell = book.selection().active;
            // A merged area keeps its content in its first cell.
            let cell = book
                .sheet()
                .and_then(|s| s.merge_at(cell))
                .map_or(cell, |m| m.start);
            if let Some(message) = book.session.locked_cell_message(key.sheet, cell) {
                book.message = Some(message);
                agg_gui::animation::request_draw();
                return;
            }
            let Some((wb, sheet)) = book.workbook().zip(book.sheet()) else {
                return;
            };
            let style = wb.styles.get(sheet.style_id(cell)).clone();
            (key.sheet, cell, book.edit_text(cell), style)
        };
        let zoom = self.lines.as_ref().map_or(1.0, |l| l.2.zoom);
        let font = Arc::clone(self.fonts.face(
            &style.font.name,
            style.font.bold,
            style.font.italic,
        ));
        let size = f64::from(style.font.size) * PX_PER_POINT * zoom;
        let metrics = measure_text_metrics(&font, "Ag", size);
        // One spelling of a line break, the editor's.
        let original = original.replace("\r\n", "\n").replace('\r', "\n");
        let text = typed.unwrap_or(&original).to_string();
        let end = text.len();
        let state = Rc::new(RefCell::new(TextEditState {
            text,
            cursor: end,
            anchor: end,
            ..TextEditState::default()
        }));

        let provider = Rc::clone(&self.book);
        let completion = TextSuggestionController::new(move |text: &str, caret: usize| {
            completions(&provider, text, caret)
        })
        .with_font(self.fonts.ui(), 13.0)
        .with_accept_on_enter(false);
        // Frameless: the grid paints the box, which is the cell grown to fit the text.
        let mut field = TextArea::new(Arc::clone(&font))
            .with_edit_state(Rc::clone(&state))
            .with_hint_text("")
            .with_font_size(size)
            .with_line_spacing(metrics.line_height / size)
            .with_padding(inner_pad(zoom))
            .with_frame(false)
            .with_focus_id(EDITOR_FOCUS)
            .with_autocorrect(false)
            .with_text_suggestions(completion.clone())
            .with_stateful_highlighter(References)
            .with_theme(TextFieldTheme {
                text_color: Some(Color::black()),
                text_color_focused: Some(Color::black()),
                cursor_color: Some(Color::black()),
                ..TextFieldTheme::default()
            })
            .with_access_name(format!("Editing {}", cell.a1()));
        self.book.borrow_mut().draft = Some(Rc::clone(&state));
        self.book.borrow_mut().draft_cell = Some((sheet, cell));
        self.book.borrow_mut().message = None;
        self.edit = Some(Edit {
            sheet,
            cell,
            state,
            original,
            typed_over: typed.is_some(),
            completed: None,
            pointed: None,
            refused: None,
            warned: None,
            goes_back: true,
            completion,
            font,
            size,
            metrics,
            align: style.align,
            opened_lines: None,
            area: Area::default(),
        });
        // The app moves the keyboard here at the next layout. Keys typed before then are passed
        // on by the grid, and a field that is not focused would drop them.
        field.on_event(&Event::FocusGained);
        self.children = vec![Box::new(field)];
        self.place_editor();
        agg_gui::focus::request_focus(EDITOR_FOCUS);
        agg_gui::animation::request_draw();
    }

    /// Puts the editor over its cell, grown to the right for long lines and down for more of
    /// them. A cell that wraps its text keeps its width. What does not fit the window scrolls.
    pub(super) fn place_editor(&mut self) {
        let Some(edit) = &self.edit else { return };
        // While another sheet is looked at, the formula bar alone shows the text.
        if self.book.borrow().key().sheet != edit.sheet {
            if let Some(field) = self.children.first_mut() {
                field.set_bounds(Rect::new(0.0, -10_000.0, 100.0, 20.0));
            }
            return;
        }
        let range = self
            .book
            .borrow()
            .sheet()
            .and_then(|s| s.merge_at(edit.cell))
            .unwrap_or(RangeRef::cell(edit.cell));
        let Some(view) = self.view() else { return };
        let (cells, height) = (view.cells(), view.height);
        let pad = inner_pad(view.zoom);
        let mut area = view.range(block(range));
        {
            let state = edit.state.borrow();
            if !edit.align.wrap || state.text.starts_with('=') {
                let widest = state
                    .text
                    .split('\n')
                    .map(|line| measure_advance(&edit.font, line, edit.size))
                    .fold(0.0, f64::max);
                // Room for the caret and the next letter.
                let wide = widest + edit.size + 2.0 * PAD;
                if view.mirrored {
                    area.left = area
                        .left
                        .min((area.right - wide).max(cells.left + BAR_ROOM));
                } else {
                    area.right = area
                        .right
                        .max((area.left + wide).min(cells.right - BAR_ROOM));
                }
            }
        }
        area.right = area.right.max(area.left + 24.0);

        let Some(field) = self.children.first_mut() else {
            return;
        };
        let width = area.width() - 1.0 - 2.0 * OUTLINE;
        // Laid out once for the number of lines, then at the height they take.
        field.layout(Size::new(width, area.height()));
        let lines = field
            .as_any()
            .and_then(|f| f.downcast_ref::<TextArea>())
            .map_or(1, TextArea::visual_line_count)
            .max(1) as f64;
        let line = edit.metrics.line_height;
        let block = line * lines;
        // Where the cell itself draws the text, so that opening the editor does not move it. A
        // line box is taller than its letters by `lead`, half above them and half below.
        let lead = line - (edit.metrics.ascent + edit.metrics.descent);
        let slack = |block: f64| area.height() - 2.0 - (block - lead);
        // Text that does not quite fit its row starts a little above it, as in the cell. Text far
        // too tall, and lines added since, grow the box down instead.
        let opened = slack(line * edit.opened_lines.unwrap_or(lines));
        let above = if opened > -line / 2.0 {
            opened.min(0.0)
        } else {
            0.0
        };
        let slack = slack(block).max(above);
        let first = match edit.align.v {
            VAlign::Top => 0.0,
            VAlign::Bottom => slack,
            _ => slack / 2.0,
        };
        let mut top = area.top + 1.0 + first - lead / 2.0;
        let end = top + block - lead / 2.0 + 1.0;
        let grown = end > area.bottom + 0.01;
        area.bottom = area.bottom.max(end);
        // Near the bottom of the window it grows upwards instead.
        let over = (area.bottom - (cells.bottom - BAR_ROOM)).max(0.0);
        let up = over.min((area.top - cells.top).max(0.0));
        if grown {
            area.top -= up;
            top -= up;
            area.bottom = (area.bottom - up).min(cells.bottom.max(area.top + line + 2.0));
        }
        let bottom = (top + block).min(area.bottom + lead / 2.0).max(top + line);
        let bounds = Rect::new(
            area.left + OUTLINE,
            height - bottom - pad,
            width,
            bottom - top + 2.0 * pad,
        );
        field.layout(Size::new(bounds.width, bounds.height));
        field.set_bounds(bounds);
        if let Some(edit) = &mut self.edit {
            edit.area = area;
            edit.opened_lines.get_or_insert(lines);
        }
    }

    fn close_editor(&mut self) {
        let Some(edit) = self.edit.take() else {
            return;
        };
        let away = edit.goes_back && self.book.borrow().key().sheet != edit.sheet;
        if away {
            let to = json!({"sheet": edit.sheet});
            let message = self.book.borrow_mut().message.take();
            self.book.borrow_mut().run("sheet.activate", to);
            self.book.borrow_mut().message = message;
        }
        self.children.clear();
        self.book.borrow_mut().draft = None;
        agg_gui::focus::request_focus(GRID_FOCUS);
        agg_gui::animation::request_draw();
    }

    /// Leaves the cell as it was.
    pub(super) fn give_up(&mut self) {
        self.book.borrow_mut().message = None;
        self.close_editor();
    }

    /// Enters what was typed. When the engine refuses it (a formula that does not parse), the
    /// editor stays open with the reason beside it.
    pub(super) fn commit_edit(&mut self, after: After) -> bool {
        let mut told = None;
        if let Some(edit) = &self.edit {
            let text = edit.entered();
            let changed = text != edit.original;
            let (sheet, cell) = (edit.sheet, edit.cell);
            if changed {
                match self.object_to(&text) {
                    Ok(note) => told = note,
                    Err(why) => return self.refuse(why),
                }
            }
            if changed && !self.book.borrow_mut().enter(sheet, cell, &text) {
                let why = self.book.borrow().message.clone().unwrap_or_default();
                return self.refuse(why);
            }
            self.close_editor();
            told = told.or(self.book.borrow_mut().message.take());
        }
        match after {
            After::Stay => {}
            After::Move { dr, dc } => self.step(dr, dc),
            After::Tab { back } => self.tab(back),
            After::Go { dr, dc } => {
                self.tabs = None;
                self.step(dr, dc);
                self.tabs = None;
            }
        }
        // Moving on takes the message away.
        if told.is_some() {
            self.book.borrow_mut().message = told;
        }
        true
    }

    /// Keeps the editor open, saying why.
    fn refuse(&mut self, why: String) -> bool {
        if let Some(edit) = &mut self.edit {
            edit.goes_back = true;
            let epoch = edit.state.borrow().epoch;
            edit.refused = Some((epoch, why));
        }
        agg_gui::animation::request_draw();
        false
    }

    /// Asks the cell's rule about a text: refused, or taken with something to tell. A warning is
    /// passed by entering the same text again.
    fn object_to(&mut self, text: &str) -> Result<Option<String>, String> {
        let Some(edit) = &mut self.edit else {
            return Ok(None);
        };
        let Some(found) = self.book.borrow().objection(edit.sheet, edit.cell, text) else {
            return Ok(None);
        };
        let epoch = edit.state.borrow().epoch;
        match found.style {
            ErrorStyle::Information => Ok(Some(found.text)),
            ErrorStyle::Warning if edit.warned == Some(epoch) => Ok(None),
            ErrorStyle::Warning => {
                edit.warned = Some(epoch);
                Err(format!("{} Enter it again to keep it.", found.text))
            }
            ErrorStyle::Stop => Err(found.text),
        }
    }

    fn typing_formula(&self) -> bool {
        let edit = self.edit.as_ref();
        edit.is_some_and(|e| formula::is_formula(&e.state.borrow().text))
    }

    /// Puts what the selected part of a formula comes to in its place, or the whole formula's.
    fn work_out(&mut self) {
        let Some(edit) = &self.edit else { return };
        let (text, at) = {
            let state = edit.state.borrow();
            let some = state.anchor.min(state.cursor)..state.anchor.max(state.cursor);
            (state.text.clone(), some)
        };
        let Some(body) = text.strip_prefix('=') else {
            return;
        };
        let whole = at.is_empty() || at == (0..text.len());
        let part = if whole { body } else { &text[at.clone()] };
        let worked = self.book.borrow().worked_out(edit.sheet, edit.cell, part);
        match worked {
            Some(with) if whole => self.replace_draft(1..text.len(), &with),
            Some(with) => {
                self.replace_draft(at.clone(), &with);
                // Still selected, to see what changed.
                if let Some(edit) = &self.edit {
                    edit.state.borrow_mut().anchor = at.start;
                }
            }
            None => {
                self.refuse("That part of the formula can't be worked out by itself.".into());
            }
        }
    }

    /// Enters what was typed in all the selected cells.
    fn fill_edit(&mut self) {
        let Some(edit) = &self.edit else { return };
        let (text, sheet) = (edit.entered(), edit.sheet);
        // Pointing at another sheet's cells can have left it shown.
        if self.book.borrow().key().sheet != sheet {
            self.commit_edit(After::Stay);
            return;
        }
        if let Err(why) = self.object_to(&text) {
            self.refuse(why);
            return;
        }
        let cell = self.book.borrow().selection().active;
        let input = self.book.borrow().as_typed(sheet, cell, &text);
        let filled = self
            .book
            .borrow_mut()
            .run("range.fill", json!({"input": input}));
        if filled.is_some() {
            self.close_editor();
        } else {
            // Says why, with the editor still open.
            self.commit_edit(After::Stay);
        }
    }

    /// Tab: a cell on, and from the last cell of a table to a new row of it.
    pub(super) fn tab(&mut self, back: bool) {
        let one = {
            let mut book = self.book.borrow_mut();
            let selection = book.selection();
            !back && selection.is_single_cell() && book.next_table_row(selection.active)
        };
        if one {
            self.tabs = None;
            self.reveal_selection();
            agg_gui::animation::request_draw();
        } else {
            self.step(0, if back { -1 } else { 1 });
        }
    }

    /// Enter and Tab: the next cell, or the next one inside a larger selection.
    pub(super) fn step(&mut self, dr: i64, dc: i64) {
        {
            let mut book = self.book.borrow_mut();
            let selection = book.selection();
            let one = selection.is_single_cell()
                || book
                    .sheet()
                    .is_some_and(|s| selection.is_one_merged_cell(s));
            if one {
                // Enter after a run of Tabs starts the next row where the run began.
                let run = self.tabs.take().filter(|(at, _)| *at == selection.active);
                let began = run.map_or(selection.active.col, |(_, col)| col);
                if dr > 0 && began != selection.active.col {
                    book.select(Selection::at(CellRef::new(selection.active.row, began)));
                }
                book.run("selection.move", json!({"dr": dr, "dc": dc}));
                if dc != 0 {
                    self.tabs = Some((book.selection().active, began));
                }
            } else {
                book.run(
                    "selection.next",
                    json!({"forward": dr + dc > 0, "byRow": dc != 0}),
                );
            }
        }
        self.reveal_selection();
        agg_gui::animation::request_draw();
    }

    /// The editor's events, before it sees them.
    pub(super) fn preview_editor_event(&mut self, event: &Event) -> EventResult {
        if self.edit.is_none() {
            return EventResult::Ignored;
        }
        match event {
            Event::KeyDown { key, modifiers } => self.editor_key(key, *modifiers),
            // The keyboard went elsewhere (a click on a sheet tab): keep what was typed.
            Event::FocusLost if self.book.borrow().editor_waits() => EventResult::Ignored,
            Event::FocusLost => {
                if let Some(edit) = &mut self.edit {
                    edit.goes_back = false;
                }
                self.commit_edit(After::Stay);
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }

    /// Types `more` at the end of the text and, when that leaves only one entry it can be, puts
    /// the rest of it after the caret, selected. Says whether it did.
    pub(super) fn complete(&mut self, more: &str) -> bool {
        let Some(edit) = self.edit.as_mut().filter(|e| e.typed_over) else {
            return false;
        };
        let mut state = edit.state.borrow_mut();
        let (from, to) = (
            state.cursor.min(state.anchor),
            state.cursor.max(state.anchor),
        );
        if to != state.text.len() {
            return false;
        }
        let typed = format!("{}{more}", &state.text[..from]);
        let Some((entry, rest)) = complete::entry(&self.book.borrow(), edit.cell, &typed) else {
            return false;
        };
        state.anchor = typed.len();
        state.text = typed + &rest;
        state.cursor = state.text.len();
        state.note_text_change();
        edit.completed = Some((state.text.clone(), entry));
        drop(state);
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
        true
    }

    fn editor_key(&mut self, key: &Key, mods: Modifiers) -> EventResult {
        let Some(edit) = &self.edit else {
            return EventResult::Ignored;
        };
        let plain = !(mods.shift || mods.ctrl || mods.meta || mods.alt);
        if edit.completion.is_open()
            && plain
            && matches!(
                key,
                Key::ArrowUp
                    | Key::ArrowDown
                    | Key::PageUp
                    | Key::PageDown
                    | Key::Tab
                    | Key::Escape
            )
        {
            agg_gui::animation::request_layout();
            return EventResult::Ignored;
        }
        match key {
            Key::F(4) if plain => {
                self.cycle_anchors();
                return EventResult::Consumed;
            }
            Key::F(9) if plain => {
                self.work_out();
                return EventResult::Consumed;
            }
            // Turns the arrows between moving the caret and pointing.
            Key::F(2) if plain => {
                if let Some(edit) = &mut self.edit {
                    edit.typed_over = !edit.typed_over;
                }
                return EventResult::Consumed;
            }
            _ => {}
        }
        let names = matches!(key, Key::Char('a' | 'A')) && mods.shift;
        if names && mods.ctrl && !mods.alt {
            return self.write_arguments();
        }
        if edit.typed_over && !mods.alt && self.pointing() && self.point_key(key, mods) {
            return EventResult::Consumed;
        }
        if let Key::Char(c) = key
            && !(mods.ctrl || mods.meta || mods.alt)
            && self.complete(c.encode_utf8(&mut [0; 4]))
        {
            return EventResult::Consumed;
        }
        let arrows = self.edit.as_ref().is_some_and(|e| e.typed_over) && plain;
        // The next column can be on the left.
        let right = if self.mirrored() { -1 } else { 1 };
        let after = match key {
            // The editor's own Enter: a line break.
            Key::Enter if mods.alt => return EventResult::Ignored,
            // How an array formula was entered. A formula's array now fills the cells it needs by
            // itself, from one cell.
            Key::Enter if (mods.ctrl || mods.meta) && mods.shift && self.typing_formula() => {
                self.commit_edit(After::Stay);
                return EventResult::Consumed;
            }
            // The same in every selected cell.
            Key::Enter if mods.ctrl || mods.meta => {
                self.fill_edit();
                return EventResult::Consumed;
            }
            Key::Enter => {
                let (dr, dc) = self.book.borrow().enter_step(mods.shift);
                After::Move { dr, dc }
            }
            Key::Tab => After::Tab { back: mods.shift },
            Key::ArrowUp if arrows => After::Go { dr: -1, dc: 0 },
            Key::ArrowDown if arrows => After::Go { dr: 1, dc: 0 },
            Key::ArrowLeft if arrows => After::Go { dr: 0, dc: -right },
            Key::ArrowRight if arrows => After::Go { dr: 0, dc: right },
            Key::Escape => {
                self.give_up();
                return EventResult::Consumed;
            }
            _ => {
                // The field takes it; its text may outgrow the cell.
                agg_gui::animation::request_layout();
                return EventResult::Ignored;
            }
        };
        self.commit_edit(after);
        EventResult::Consumed
    }
}
