//! The formula bar above the grid: the Name Box, the buttons of an open edit, and the active
//! cell's content, or what a refused command said.
//!
//! The text is a second view of the cell editor's: a press on it opens the editor and places the
//! caret there, and the keyboard stays with the editor. So everything the editor does (pointing
//! at cells, completion, undo) works from here as well.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::text::measure_advance;
use agg_gui::{
    Color, CursorIcon, DrawCtx, Event, EventResult, Font, Key, MouseButton, Point, Rect, Size,
    TextField, Widget, set_cursor_icon,
};

use crate::book::SharedBook;
use crate::commands::Invoke;
use crate::formula;
use crate::grid::{ACCENT, GRID_FOCUS};
use crate::strips::{
    BASELINE, DIM, ERROR, FIELD, FONT_SIZE, HEIGHT, RULE, STRIP, TEXT, fill, is_dark,
};

const ENTER: crate::strips::Ink = crate::strips::Ink::new(0x1b874b, 0x6fd39a);
const NAME_BOX: f64 = 112.0;
const BUTTON: f64 = 26.0;
const PAD: f64 = 8.0;
/// Characters shown of a cell that is not being edited, and of one that is.
const SHOWN: usize = 400;
const SHOWN_EDITING: usize = 4000;

macro_rules! parent {
    ($name:literal) => {
        fn type_name(&self) -> &'static str {
            $name
        }
        fn bounds(&self) -> Rect {
            self.bounds
        }
        fn set_bounds(&mut self, bounds: Rect) {
            self.bounds = bounds;
        }
        fn children(&self) -> &[Box<dyn Widget>] {
            &self.children
        }
        fn children_mut(&mut self) -> &mut Vec<Box<dyn Widget>> {
            &mut self.children
        }
    };
}

pub struct FormulaStrip {
    bounds: Rect,
    /// The Name Box.
    children: Vec<Box<dyn Widget>>,
    book: SharedBook,
    font: Arc<Font>,
    /// How far the text is scrolled to the left to show the caret.
    scroll: f64,
    /// The text is being selected with the pointer.
    selecting: bool,
}

/// The buttons between the Name Box and the text.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Cancel,
    Enter,
    Function,
    Text,
}

/// The text the bar shows.
struct Shown {
    text: String,
    color: Color,
    /// Caret and anchor, while the cell is being edited.
    caret: Option<(usize, usize)>,
}

impl FormulaStrip {
    pub fn new(book: SharedBook, font: Arc<Font>) -> Self {
        let name_box = NameBox::new(Rc::clone(&book), Arc::clone(&font));
        Self {
            bounds: Rect::default(),
            children: vec![Box::new(name_box)],
            book,
            font,
            scroll: 0.0,
            selecting: false,
        }
    }

    fn text_left(&self) -> f64 {
        NAME_BOX + 3.0 * BUTTON
    }

    fn part(&self, x: f64) -> Option<Part> {
        let at = x - NAME_BOX;
        Some(match at {
            a if a < 0.0 => return None,
            a if a < BUTTON => Part::Cancel,
            a if a < 2.0 * BUTTON => Part::Enter,
            a if a < 3.0 * BUTTON => Part::Function,
            _ => Part::Text,
        })
    }

    fn shown(&self) -> Shown {
        let book = self.book.borrow();
        // One line: a line break takes the room of a space, so that offsets stay the same.
        let line = |text: &str, most: usize| -> String {
            text.chars()
                .take(most)
                .map(|c| if c == '\n' || c == '\t' { ' ' } else { c })
                .collect()
        };
        match (&book.draft, &book.message) {
            (None, Some(message)) => Shown {
                text: line(message, SHOWN),
                color: ERROR.now(),
                caret: None,
            },
            (Some(draft), _) => {
                let state = draft.borrow();
                let text = line(&state.text, SHOWN_EDITING);
                let caret = (state.cursor.min(text.len()), state.anchor.min(text.len()));
                Shown {
                    text,
                    color: TEXT.now(),
                    caret: Some(caret),
                }
            }
            (None, None) => {
                let cell = book.selection().active;
                // The formula it comes from, which is changed in the cell that has it.
                let spilled = book.spilled_formula(cell);
                let color = if spilled.is_some() { DIM } else { TEXT };
                Shown {
                    text: line(&spilled.unwrap_or_else(|| book.edit_text(cell)), SHOWN),
                    color: color.now(),
                    caret: None,
                }
            }
        }
    }

    fn wide(&self, text: &str) -> f64 {
        measure_advance(&self.font, text, FONT_SIZE)
    }

    /// The place in the text nearest to a position in the bar.
    fn caret_at(&self, x: f64) -> usize {
        let text = self.shown().text;
        let x = x - self.text_left() - PAD + self.scroll;
        let ends = text
            .char_indices()
            .map(|(i, _)| i)
            .chain([text.len()])
            .collect::<Vec<_>>();
        // The first place past the middle of the letter before it.
        let after = ends.partition_point(|&i| self.wide(&text[..i]) < x);
        let (Some(&right), left) = (ends.get(after), after.checked_sub(1).map(|i| ends[i])) else {
            return text.len();
        };
        match left {
            Some(left) if x - self.wide(&text[..left]) < self.wide(&text[..right]) - x => left,
            _ => right,
        }
    }

    fn press(&mut self, x: f64) -> EventResult {
        let Some(part) = self.part(x) else {
            return EventResult::Ignored;
        };
        let editing = self.book.borrow().draft.is_some();
        match part {
            Part::Cancel | Part::Enter if !editing => {}
            Part::Cancel => self.finish(Key::Escape),
            Part::Enter => self.finish(Key::Enter),
            Part::Function => {
                let invoke = Invoke::new("formulas.insertFunction", serde_json::json!({}));
                self.book.borrow_mut().invoke(invoke);
            }
            Part::Text => {
                let at = self.caret_at(x);
                self.selecting = true;
                let mut book = self.book.borrow_mut();
                if let Some(draft) = &book.draft {
                    let mut state = draft.borrow_mut();
                    (state.cursor, state.anchor) = (at, at);
                } else {
                    // A message is in the way of the text until the editor opens.
                    let whole = book.message.is_some();
                    book.edit_request = Some(None);
                    book.edit_caret = (!whole).then_some(at);
                }
            }
        }
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
        EventResult::Consumed
    }

    /// Has the grid finish the edit as this key does, without moving on.
    fn finish(&self, key: Key) {
        self.book.borrow_mut().finish_edit = Some(key == Key::Enter);
    }

    fn paint_text(&mut self, ctx: &mut dyn DrawCtx, shown: &Shown) {
        let (left, h) = (self.text_left(), self.bounds.height);
        let room = (self.bounds.width - left - 2.0 * PAD).max(20.0);
        let text = &shown.text;
        self.scroll = match shown.caret {
            Some((caret, _)) => {
                let at = self.wide(&text[..caret]);
                let end = (self.wide(text) + 2.0 - room).max(0.0);
                self.scroll.clamp((at - room).max(0.0), at).min(end)
            }
            None => 0.0,
        };
        let x0 = left + PAD - self.scroll;
        ctx.save();
        ctx.clip_rect(
            left + 1.0,
            0.0,
            (self.bounds.width - left - 1.0).max(0.0),
            h,
        );
        if let Some((caret, anchor)) = shown.caret
            && caret != anchor
        {
            let (a, b) = (caret.min(anchor), caret.max(anchor));
            let (a, b) = (self.wide(&text[..a]), self.wide(&text[..b]));
            fill(ctx, ACCENT.with_alpha(0.25), x0 + a, 5.0, b - a, h - 10.0);
        }
        ctx.set_font(Arc::clone(&self.font));
        ctx.set_font_size(FONT_SIZE);
        let mut at = 0;
        let references = match shown.caret {
            Some(_) => formula::references(text),
            None => Vec::new(),
        };
        for r in &references {
            ctx.set_fill_color(shown.color);
            ctx.fill_text(&text[at..r.at.start], x0 + self.wide(&text[..at]), BASELINE);
            // The colours are for paper; on a dark bar they are too deep to read.
            let lighter = if is_dark() { 0.45 } else { 0.0 };
            ctx.set_fill_color(r.color.lerp(Color::white(), lighter));
            let x = x0 + self.wide(&text[..r.at.start]);
            ctx.fill_text(&text[r.at.clone()], x, BASELINE);
            at = r.at.end;
        }
        ctx.set_fill_color(shown.color);
        ctx.fill_text(&text[at..], x0 + self.wide(&text[..at]), BASELINE);
        if let Some((caret, _)) = shown.caret {
            let x = (x0 + self.wide(&text[..caret])).round();
            fill(ctx, TEXT.now(), x, 6.0, 1.0, h - 12.0);
        }
        ctx.restore();
    }
}

/// A line through these points.
fn stroke(ctx: &mut dyn DrawCtx, color: Color, points: &[(f64, f64)]) {
    ctx.set_stroke_color(color);
    ctx.set_line_width(1.6);
    ctx.begin_path();
    for (i, (x, y)) in points.iter().enumerate() {
        if i == 0 {
            ctx.move_to(*x, *y);
        } else {
            ctx.line_to(*x, *y);
        }
    }
    ctx.stroke();
}

impl Widget for FormulaStrip {
    parent!("FormulaStrip");

    fn keeps_focus_on_press(&self) -> bool {
        true
    }

    fn layout(&mut self, available: Size) -> Size {
        if !self.book.borrow().session.prefs.formula_bar {
            if let Some(name) = self.children.first_mut() {
                name.set_bounds(Rect::default());
            }
            return Size::new(available.width, 0.0);
        }
        if let Some(name) = self.children.first_mut() {
            name.layout(Size::new(NAME_BOX, HEIGHT - 1.0));
            name.set_bounds(Rect::new(0.0, 1.0, NAME_BOX, HEIGHT - 1.0));
        }
        Size::new(available.width, HEIGHT)
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let (w, h) = (self.bounds.width, self.bounds.height);
        if h < 1.0 {
            return;
        }
        let left = self.text_left();
        fill(ctx, STRIP.now(), 0.0, 0.0, w, h);
        fill(ctx, FIELD.now(), left, 1.0, w - left, h);
        fill(ctx, RULE.now(), NAME_BOX, 0.0, 1.0, h);
        fill(ctx, RULE.now(), left, 0.0, 1.0, h);

        let shown = self.shown();
        let editing = shown.caret.is_some();
        let (cancel, enter) = if editing {
            (ERROR.now(), ENTER.now())
        } else {
            (RULE.now(), RULE.now())
        };
        let (x, y) = (NAME_BOX + BUTTON / 2.0, h / 2.0);
        stroke(ctx, cancel, &[(x - 4.0, y - 4.0), (x + 4.0, y + 4.0)]);
        stroke(ctx, cancel, &[(x - 4.0, y + 4.0), (x + 4.0, y - 4.0)]);
        let x = x + BUTTON;
        stroke(
            ctx,
            enter,
            &[(x - 5.0, y), (x - 1.5, y - 4.0), (x + 5.0, y + 4.5)],
        );
        ctx.set_font(Arc::clone(&self.font));
        ctx.set_font_size(FONT_SIZE);
        ctx.set_fill_color(DIM.now());
        ctx.fill_text("fx", x + BUTTON - self.wide("fx") / 2.0, BASELINE);

        self.paint_text(ctx, &shown);
        fill(ctx, RULE.now(), 0.0, 0.0, w, 1.0);
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::MouseDown {
                pos,
                button: MouseButton::Left,
                ..
            } => self.press(pos.x),
            Event::MouseMove { pos } if self.selecting => {
                let at = self.caret_at(pos.x);
                if let Some(draft) = &self.book.borrow().draft {
                    draft.borrow_mut().cursor = at;
                }
                agg_gui::animation::request_layout();
                agg_gui::animation::request_draw();
                EventResult::Consumed
            }
            Event::MouseMove { pos } => {
                set_cursor_icon(match self.part(pos.x) {
                    Some(Part::Text) => CursorIcon::Text,
                    _ => CursorIcon::Default,
                });
                EventResult::Ignored
            }
            Event::MouseUp { .. } | Event::MouseCaptureLost => {
                self.selecting = false;
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }
}

/// The active cell's address, or a place or name to go to typed over it.
struct NameBox {
    bounds: Rect,
    /// The field.
    children: Vec<Box<dyn Widget>>,
    book: SharedBook,
    text: Rc<RefCell<String>>,
    focused: bool,
}

impl NameBox {
    fn new(book: SharedBook, font: Arc<Font>) -> Self {
        let text = Rc::new(RefCell::new(String::new()));
        let go = Rc::clone(&book);
        let field = TextField::new(font)
            .with_font_size(FONT_SIZE)
            .with_text_cell(Rc::clone(&text))
            .with_frame(false)
            .with_padding(PAD)
            .with_autocorrect(false)
            .with_select_all_on_focus(true)
            .on_enter(move |typed| {
                // A formula left open because it was refused keeps its message.
                let mut book = go.borrow_mut();
                if book.draft.is_none() {
                    book.go_to(typed);
                }
                agg_gui::focus::request_focus(GRID_FOCUS);
                agg_gui::animation::request_layout();
            })
            .with_name("Name Box");
        Self {
            bounds: Rect::default(),
            children: vec![Box::new(field)],
            book,
            text,
            focused: false,
        }
    }

    /// The name of the selection, or the address of the active cell.
    fn place(&mut self) {
        if !self.focused {
            let place = self.book.borrow().place_name();
            if *self.text.borrow() != place {
                *self.text.borrow_mut() = place;
            }
        }
        let size = Size::new(self.bounds.width, self.bounds.height);
        if let Some(field) = self.children.first_mut() {
            let used = field.layout(size);
            // Level with the text beside it.
            let y = (size.height - used.height) / 2.0 - 1.5;
            field.set_bounds(Rect::new(0.0, y, size.width, used.height));
        }
    }
}

impl Widget for NameBox {
    parent!("NameBox");

    fn layout(&mut self, available: Size) -> Size {
        (self.bounds.width, self.bounds.height) = (available.width, available.height);
        self.place();
        available
    }

    fn paint(&mut self, _ctx: &mut dyn DrawCtx) {
        // The selection can have moved without a layout.
        self.place();
    }

    fn preview_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::FocusGained => self.focused = true,
            Event::FocusLost => {
                self.focused = false;
                agg_gui::animation::request_layout();
            }
            Event::KeyDown {
                key: Key::Escape, ..
            } => {
                agg_gui::focus::request_focus(GRID_FOCUS);
                agg_gui::animation::request_layout();
                return EventResult::Consumed;
            }
            _ => {}
        }
        EventResult::Ignored
    }

    fn on_event(&mut self, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn hit_test(&self, pos: Point) -> bool {
        pos.x >= 0.0 && pos.x < self.bounds.width && pos.y >= 0.0 && pos.y < self.bounds.height
    }
}
