//! The one-line strips around the grid. Here, the formula strip above it: the active cell's
//! address and content, or what a refused command said. [`crate::tabs`] is the one below.

use std::sync::Arc;

use agg_gui::{Color, DrawCtx, Event, EventResult, Font, Rect, Size, Widget};

use crate::book::SharedBook;

pub(crate) const HEIGHT: f64 = 28.0;
pub(crate) const FONT_SIZE: f64 = 13.0;
pub(crate) const BASELINE: f64 = 10.0;

pub(crate) const STRIP: Color = Color::from_rgb8(0xf3, 0xf4, 0xf6);
pub(crate) const RULE: Color = Color::from_rgb8(0xd0, 0xd4, 0xda);
pub(crate) const TEXT: Color = Color::from_rgb8(0x20, 0x24, 0x2a);
pub(crate) const DIM: Color = Color::from_rgb8(0x6a, 0x72, 0x7d);
pub(crate) const ERROR: Color = Color::from_rgb8(0xb4, 0x23, 0x18);

pub(crate) fn fill(ctx: &mut dyn DrawCtx, color: Color, x: f64, y: f64, w: f64, h: f64) {
    ctx.set_fill_color(color);
    ctx.begin_path();
    ctx.rect(x, y, w, h);
    ctx.fill();
}

/// The boilerplate a leaf widget needs.
macro_rules! leaf {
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
        fn layout(&mut self, available: Size) -> Size {
            Size::new(available.width, crate::strips::HEIGHT)
        }
        fn keeps_focus_on_press(&self) -> bool {
            true
        }
    };
}

pub(crate) use leaf;

pub struct FormulaStrip {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    book: SharedBook,
    font: Arc<Font>,
}

impl FormulaStrip {
    pub fn new(book: SharedBook, font: Arc<Font>) -> Self {
        Self {
            bounds: Rect::default(),
            children: Vec::new(),
            book,
            font,
        }
    }
}

impl Widget for FormulaStrip {
    leaf!("FormulaStrip");

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let (w, h) = (self.bounds.width, self.bounds.height);
        let book = self.book.borrow();
        let cell = book.selection().active;
        let (text, color) = match (&book.message, &book.draft) {
            (Some(message), _) => (message.clone(), ERROR),
            (None, Some(draft)) => (draft.borrow().text.clone(), TEXT),
            (None, None) => (book.edit_text(cell), TEXT),
        };
        // One line: a cell can hold thousands of characters and line breaks.
        let text: String = text
            .chars()
            .take(400)
            .map(|c| if c == '\n' { ' ' } else { c })
            .collect();

        fill(ctx, STRIP, 0.0, 0.0, w, h);
        fill(ctx, Color::white(), 80.0, 1.0, w - 80.0, h);
        fill(ctx, RULE, 80.0, 0.0, 1.0, h);
        fill(ctx, RULE, 0.0, 0.0, w, 1.0);
        ctx.set_font(Arc::clone(&self.font));
        ctx.set_font_size(FONT_SIZE);
        ctx.set_fill_color(TEXT);
        ctx.fill_text(&cell.a1(), 10.0, BASELINE);
        ctx.save();
        ctx.clip_rect(81.0, 0.0, (w - 81.0).max(0.0), h);
        ctx.set_fill_color(color);
        ctx.fill_text(&text, 90.0, BASELINE);
        ctx.restore();
    }

    fn on_event(&mut self, _event: &Event) -> EventResult {
        EventResult::Ignored
    }
}
