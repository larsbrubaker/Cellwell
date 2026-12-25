//! Typing in a cell. The editor is an agg-gui `TextField` placed over the cell as the grid's
//! only child. The grid sees its keys first ([`Widget::preview_event`]) and takes the ones that
//! finish the edit: Enter, Tab, Escape, and the arrows when the edit began by typing.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::text::measure_advance;
use agg_gui::{
    Color, Event, EventResult, Font, Insets, Key, Modifiers, Rect, Size, TextField, Widget,
    widgets::TextFieldTheme,
};
use gridcraft_engine::core::{CellRef, RangeRef};
use serde_json::json;

use super::{ACCENT, EDITOR_FOCUS, GRID_FOCUS, Grid};
use crate::fonts::PX_PER_POINT;

pub(super) struct Edit {
    sheet: usize,
    cell: CellRef,
    text: Rc<RefCell<String>>,
    /// The cell's text when the edit began; committing it unchanged is no edit.
    original: String,
    /// Began by typing over the cell: arrow keys then finish the edit instead of moving the
    /// caret, as in Excel.
    typed_over: bool,
    font: Arc<Font>,
    size: f64,
}

/// Where to go after an edit.
#[derive(Clone, Copy)]
pub(super) enum After {
    Stay,
    Move { dr: i64, dc: i64 },
}

impl Grid {
    pub fn is_editing(&self) -> bool {
        self.edit.is_some()
    }

    /// Opens the editor on the active cell, holding `typed` or else the cell's own text.
    pub(super) fn begin_edit(&mut self, typed: Option<&str>) {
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
            let style = wb.styles.get(sheet.style_id(cell)).font.clone();
            (key.sheet, cell, book.edit_text(cell), style)
        };
        let zoom = self.lines.as_ref().map_or(1.0, |l| l.2.zoom);
        let font = Arc::clone(self.fonts.face(&style.name, style.bold, style.italic));
        let size = f64::from(style.size) * PX_PER_POINT * zoom;
        let text = Rc::new(RefCell::new(typed.unwrap_or(&original).to_string()));

        let field = TextField::new(Arc::clone(&font))
            .with_text(text.borrow().clone())
            .with_text_cell(Rc::clone(&text))
            .with_font_size(size)
            .with_padding(crate::look::PAD * zoom + 1.0)
            .with_text_insets(Insets::ZERO)
            .with_focus_id(EDITOR_FOCUS)
            .with_theme(TextFieldTheme {
                background: Some(Color::white()),
                background_hovered: Some(Color::white()),
                background_focused: Some(Color::white()),
                text_color: Some(Color::black()),
                text_color_focused: Some(Color::black()),
                border_color: Some(ACCENT),
                border_color_hovered: Some(ACCENT),
                ..TextFieldTheme::default()
            });
        self.book.borrow_mut().draft = Some(Rc::clone(&text));
        self.book.borrow_mut().message = None;
        self.edit = Some(Edit {
            sheet,
            cell,
            text,
            original,
            typed_over: typed.is_some(),
            font,
            size,
        });
        let mut field: Box<dyn Widget> = Box::new(field);
        // The app moves the keyboard here at the next layout. Keys typed before then are passed
        // on by the grid, and a field that is not focused would drop them.
        field.on_event(&Event::FocusGained);
        self.children = vec![field];
        self.place_editor();
        agg_gui::focus::request_focus(EDITOR_FOCUS);
        agg_gui::animation::request_draw();
    }

    /// Puts the editor over its cell, widened to the right for long text.
    pub(super) fn place_editor(&mut self) {
        let Some(edit) = &self.edit else { return };
        let wide = measure_advance(&edit.font, &edit.text.borrow(), edit.size) + edit.size;
        let range = self
            .book
            .borrow()
            .sheet()
            .and_then(|s| s.merge_at(edit.cell))
            .unwrap_or(RangeRef::cell(edit.cell));
        let Some(view) = self.view() else { return };
        let mut area = view.range(range);
        area.right = area
            .right
            .max((area.left + wide).min(view.width - 2.0))
            .max(area.left + 1.0);
        let bounds = Rect::new(
            area.left - 1.0,
            view.height - area.bottom - 1.0,
            area.width() + 2.0,
            area.height() + 2.0,
        );
        if let Some(field) = self.children.first_mut() {
            field.layout(Size::new(bounds.width, bounds.height));
            field.set_bounds(bounds);
        }
    }

    fn close_editor(&mut self) {
        self.edit = None;
        self.children.clear();
        self.book.borrow_mut().draft = None;
        agg_gui::focus::request_focus(GRID_FOCUS);
        agg_gui::animation::request_draw();
    }

    /// Enters what was typed. When the engine refuses it (a formula that does not parse), the
    /// editor stays open with the reason in the formula strip.
    pub(super) fn commit_edit(&mut self, after: After) -> bool {
        if let Some(edit) = &self.edit {
            let text = edit.text.borrow().clone();
            if text != edit.original && !self.book.borrow_mut().enter(edit.sheet, edit.cell, &text)
            {
                agg_gui::animation::request_draw();
                return false;
            }
            self.close_editor();
        }
        if let After::Move { dr, dc } = after {
            self.step(dr, dc);
        }
        true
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
                book.run("selection.move", json!({"dr": dr, "dc": dc}));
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
            Event::FocusLost => {
                self.commit_edit(After::Stay);
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }

    fn editor_key(&mut self, key: &Key, mods: Modifiers) -> EventResult {
        let arrows = self.edit.as_ref().is_some_and(|e| e.typed_over)
            && !(mods.shift || mods.ctrl || mods.meta || mods.alt);
        let after = match key {
            Key::Enter if mods.alt => return self.insert_line_break(),
            Key::Enter => After::Move {
                dr: if mods.shift { -1 } else { 1 },
                dc: 0,
            },
            Key::Tab => After::Move {
                dr: 0,
                dc: if mods.shift { -1 } else { 1 },
            },
            Key::ArrowUp if arrows => After::Move { dr: -1, dc: 0 },
            Key::ArrowDown if arrows => After::Move { dr: 1, dc: 0 },
            Key::ArrowLeft if arrows => After::Move { dr: 0, dc: -1 },
            Key::ArrowRight if arrows => After::Move { dr: 0, dc: 1 },
            Key::Escape => {
                self.book.borrow_mut().message = None;
                self.close_editor();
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

    fn insert_line_break(&mut self) -> EventResult {
        // `TextField` is a one-line editor, so a break can be kept but not typed yet.
        self.book.borrow_mut().message =
            Some("Line breaks can't be typed in a cell yet.".to_string());
        agg_gui::animation::request_draw();
        EventResult::Consumed
    }
}
