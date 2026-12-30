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
    AccessAction, AccessActionKind, AccessExt, AccessNode, AccessRole, AccessVirtualChild, Color,
    CursorIcon, DrawCtx, Event, EventResult, Font, Key, MouseButton, Point, Rect, Size, TextField,
    Widget, set_cursor_icon,
};

use crate::bar_rows::Rows;
use crate::book::SharedBook;
use crate::commands::Invoke;
use crate::formula;
use crate::grid::{ACCENT, GRID_FOCUS};
use crate::strips::{
    BASELINE, DIM, ERROR, FIELD, FONT_SIZE, HEIGHT, RULE, STRIP, TEXT, fill, is_dark,
};

const ENTER: crate::strips::Ink = crate::strips::Ink::new(0x1b874b, 0x6fd39a);
/// The Name Box, for F6.
pub const NAME_FOCUS: agg_gui::focus::FocusId = 0x6e61_6d65;

const NAME_BOX: f64 = 112.0;
const BUTTON: f64 = 26.0;
const PAD: f64 = 8.0;
/// The button that makes the bar taller.
const FOLD: f64 = 22.0;
/// How many lines a tall bar shows, and how far apart they are.
const TALL: usize = 5;
const STEP: f64 = 18.0;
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
    /// Several lines are shown, from this row of the text on.
    tall: bool,
    first: usize,
    /// Where the caret was when last drawn; when it moves, its row is brought into view.
    caret: Option<(usize, usize)>,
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
    /// Makes the bar taller, or lower again.
    Fold,
}

/// The text the bar shows.
struct Shown {
    text: String,
    /// Where it has line breaks, which are spaces in `text`.
    breaks: Vec<usize>,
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
            tall: false,
            first: 0,
            caret: None,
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
            _ if x > self.bounds.width - FOLD => Part::Fold,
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
        let breaks = |text: &str, most: usize| -> Vec<usize> {
            let shown = text.char_indices().take(most);
            shown.filter(|(_, c)| *c == '\n').map(|(i, _)| i).collect()
        };
        match (&book.draft, &book.message) {
            (None, Some(message)) => Shown {
                text: line(message, SHOWN),
                breaks: breaks(message, SHOWN),
                color: ERROR.now(),
                caret: None,
            },
            (Some(draft), _) => {
                let state = draft.borrow();
                let text = line(&state.text, SHOWN_EDITING);
                let caret = (state.cursor.min(text.len()), state.anchor.min(text.len()));
                Shown {
                    text,
                    breaks: breaks(&state.text, SHOWN_EDITING),
                    color: TEXT.now(),
                    caret: Some(caret),
                }
            }
            (None, None) => {
                let cell = book.selection().active;
                // The formula it comes from, which is changed in the cell that has it.
                let spilled = book.spilled_formula(cell);
                let color = if spilled.is_some() { DIM } else { TEXT };
                let text = spilled.unwrap_or_else(|| book.bar_text(cell));
                let most = if self.tall { SHOWN_EDITING } else { SHOWN };
                Shown {
                    text: line(&text, most),
                    breaks: breaks(&text, most),
                    color: color.now(),
                    caret: None,
                }
            }
        }
    }

    fn wide(&self, text: &str) -> f64 {
        measure_advance(&self.font, text, FONT_SIZE)
    }

    fn room(&self) -> f64 {
        (self.bounds.width - self.text_left() - 2.0 * PAD - FOLD).max(20.0)
    }

    fn rows(&self, shown: &Shown) -> Rows {
        if self.tall {
            Rows::wrapped(&shown.text, &shown.breaks, self.room(), |t| self.wide(t))
        } else {
            Rows::one(&shown.text)
        }
    }

    /// The baseline of a row on screen, counted up from the bar's foot.
    fn baseline(&self, row: usize) -> f64 {
        self.bounds.height - HEIGHT + BASELINE - STEP * (row as f64 - self.first as f64)
    }

    /// The place in the text nearest to a position in the bar.
    fn caret_at(&self, pos: Point) -> usize {
        let shown = self.shown();
        let rows = self.rows(&shown);
        let down = ((self.bounds.height - pos.y - 4.0) / STEP).floor().max(0.0) as usize;
        let row = (self.first + down).min(rows.0.len() - 1);
        let row = rows.0[row].clone();
        let text = &shown.text[row.clone()];
        // The end of a row that goes on is before the space or break it ends with.
        let text = if row.end < shown.text.len() || shown.breaks.contains(&(row.end.max(1) - 1)) {
            &text[..text.char_indices().next_back().map_or(0, |(i, _)| i)]
        } else {
            text
        };
        let x = pos.x - self.text_left() - PAD + self.scroll;
        let ends = text
            .char_indices()
            .map(|(i, _)| i)
            .chain([text.len()])
            .collect::<Vec<_>>();
        // The first place past the middle of the letter before it.
        let after = ends.partition_point(|&i| self.wide(&text[..i]) < x);
        let (Some(&right), left) = (ends.get(after), after.checked_sub(1).map(|i| ends[i])) else {
            return row.start + text.len();
        };
        row.start
            + match left {
                Some(left) if x - self.wide(&text[..left]) < self.wide(&text[..right]) - x => left,
                _ => right,
            }
    }

    /// The buttons and the text, for a screen reader.
    fn tell(&self) -> AccessNode {
        let mut node = AccessNode::new(AccessRole::Group).with_name("Formula bar");
        let (w, h) = (self.bounds.width, self.bounds.height);
        if h < 1.0 {
            return node;
        }
        let book = self.book.borrow();
        let editing = book.draft.is_some();
        let fold = if self.tall {
            "Show one line"
        } else {
            "Show more lines"
        };
        let button = |i: f64| (NAME_BOX + i * BUTTON, BUTTON);
        let buttons = [
            (Part::Cancel, "Cancel", button(0.0), editing),
            (Part::Enter, "Enter", button(1.0), editing),
            (Part::Function, "Insert Function", button(2.0), true),
            (Part::Fold, fold, (w - FOLD, FOLD), true),
        ];
        for (part, name, (x, wide), on) in buttons {
            let told = AccessNode::new(AccessRole::Button)
                .with_name(name)
                .with_disabled(!on)
                .with_action(AccessActionKind::Click);
            let at = Rect::new(x, h - HEIGHT, wide, HEIGHT);
            node = node.with_virtual_child(AccessVirtualChild::new(part as u64, at, told));
        }
        // While a cell is typed in, its editor tells of the text.
        if !editing {
            let said = book.message.is_some();
            drop(book);
            let text = AccessNode::new(AccessRole::Label)
                .with_name(self.shown().text)
                // What a refused command said is heard at once.
                .with_live(said);
            let at = Rect::new(self.text_left(), 0.0, self.room(), h);
            let key = Part::Text as u64;
            node = node.with_virtual_child(AccessVirtualChild::new(key, at, text));
        }
        node
    }

    fn press(&mut self, pos: Point) -> EventResult {
        let Some(part) = self.part(pos.x) else {
            return EventResult::Ignored;
        };
        self.press_part(part, pos)
    }

    fn press_part(&mut self, part: Part, pos: Point) -> EventResult {
        let editing = self.book.borrow().draft.is_some();
        match part {
            Part::Cancel | Part::Enter if !editing => {}
            Part::Cancel => self.finish(Key::Escape),
            Part::Enter => self.finish(Key::Enter),
            Part::Function => {
                let invoke = Invoke::new("formulas.insertFunction", serde_json::json!({}));
                self.book.borrow_mut().invoke(invoke);
            }
            Part::Fold => {
                let invoke = Invoke::plain(crate::settings::TALL_BAR);
                self.book.borrow_mut().invoke(invoke);
            }
            Part::Text => {
                let at = self.caret_at(pos);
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
        let room = self.room();
        let text = &shown.text;
        let rows = self.rows(shown);
        let lines = if self.tall { TALL } else { 1 };
        self.first = self.first.min(rows.0.len().saturating_sub(lines));
        if let Some((caret, _)) = shown.caret.filter(|c| self.caret != Some(*c)) {
            let row = rows.of(caret);
            self.first = self.first.clamp((row + 1).saturating_sub(lines), row);
        }
        self.caret = shown.caret;
        self.scroll = match shown.caret {
            Some((caret, _)) if !self.tall => {
                let at = self.wide(&text[..caret]);
                let end = (self.wide(text) + 2.0 - room).max(0.0);
                self.scroll.clamp((at - room).max(0.0), at).min(end)
            }
            _ => 0.0,
        };
        let x0 = left + PAD - self.scroll;
        ctx.save();
        ctx.clip_rect(left + 1.0, 0.0, room + 2.0 * PAD - 1.0, h);
        ctx.set_font(Arc::clone(&self.font));
        ctx.set_font_size(FONT_SIZE);
        // The parts of the text in their colours.
        let mut parts = Vec::new();
        let mut at = 0;
        let references = match shown.caret {
            Some(_) => formula::references(text),
            None => Vec::new(),
        };
        for r in &references {
            parts.push((at..r.at.start, shown.color));
            // The colours are for paper; on a dark bar they are too deep to read.
            let lighter = if is_dark() { 0.45 } else { 0.0 };
            parts.push((r.at.clone(), r.color.lerp(Color::white(), lighter)));
            at = r.at.end;
        }
        parts.push((at..text.len(), shown.color));
        for (i, row) in rows.0.iter().enumerate().skip(self.first).take(lines) {
            let y = self.baseline(i);
            let to = |at: usize| x0 + self.wide(&text[row.start..at.clamp(row.start, row.end)]);
            if let Some((caret, anchor)) = shown.caret
                && caret != anchor
            {
                let (a, b) = (to(caret.min(anchor)), to(caret.max(anchor)));
                fill(
                    ctx,
                    ACCENT.with_alpha(0.25),
                    a,
                    y - 5.0,
                    b - a,
                    HEIGHT - 10.0,
                );
            }
            for (part, color) in &parts {
                let (from, end) = (part.start.max(row.start), part.end.min(row.end));
                if from < end {
                    ctx.set_fill_color(*color);
                    ctx.fill_text(&text[from..end], to(from), y);
                }
            }
            if let Some((caret, _)) = shown.caret
                && rows.of(caret) == i
            {
                fill(
                    ctx,
                    TEXT.now(),
                    to(caret).round(),
                    y - 4.0,
                    1.0,
                    HEIGHT - 12.0,
                );
            }
        }
        ctx.restore();
        // The button that makes the bar taller or lower again.
        let (x, y) = (self.bounds.width - FOLD / 2.0, h - HEIGHT / 2.0);
        let up = if self.tall { -2.5 } else { 2.5 };
        stroke(
            ctx,
            DIM.now(),
            &[(x - 4.0, y + up), (x, y - up), (x + 4.0, y + up)],
        );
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

    fn access_node(&self) -> Option<AccessNode> {
        Some(self.tell())
    }

    fn perform_access_action(&mut self, action: &AccessAction, part: Option<u64>) -> bool {
        let buttons = [Part::Cancel, Part::Enter, Part::Function, Part::Fold];
        let part = buttons.into_iter().find(|p| Some(*p as u64) == part);
        let Some(part) = part.filter(|_| *action == AccessAction::Click) else {
            return false;
        };
        self.press_part(part, Point::default()).is_consumed()
    }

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
        self.tall = self.book.borrow().tall_bar;
        let tall = HEIGHT
            + if self.tall {
                STEP * (TALL - 1) as f64
            } else {
                0.0
            };
        if let Some(name) = self.children.first_mut() {
            name.layout(Size::new(NAME_BOX, HEIGHT - 1.0));
            let up = tall - HEIGHT;
            name.set_bounds(Rect::new(0.0, up + 1.0, NAME_BOX, HEIGHT - 1.0));
        }
        Size::new(available.width, tall)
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
        let (x, y) = (NAME_BOX + BUTTON / 2.0, h - HEIGHT / 2.0);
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
        ctx.fill_text(
            "fx",
            x + BUTTON - self.wide("fx") / 2.0,
            h - HEIGHT + BASELINE,
        );

        self.paint_text(ctx, &shown);
        fill(ctx, RULE.now(), 0.0, 0.0, w, 1.0);
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::MouseDown {
                pos,
                button: MouseButton::Left,
                ..
            } => self.press(*pos),
            Event::MouseMove { pos } if self.selecting => {
                let at = self.caret_at(*pos);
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
            Event::MouseWheel { delta_y, .. } if self.tall => {
                // Past the last row is put right when it is drawn.
                self.first = if *delta_y > 0.0 {
                    self.first.saturating_sub(1)
                } else {
                    self.first + 1
                };
                agg_gui::animation::request_draw();
                EventResult::Consumed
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
            .with_focus_id(NAME_FOCUS)
            .with_name("Name Box")
            .with_access_name("Name Box");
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
                key: Key::Escape | Key::F(6),
                ..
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
