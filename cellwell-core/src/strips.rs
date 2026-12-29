//! The one-line strips around the grid: the formula strip above it (the active cell's address
//! and content, or what a refused command said) and the sheet tabs below it (with the sums of
//! the selected cells).

use std::sync::Arc;

use agg_gui::text::measure_advance;
use agg_gui::{Color, DrawCtx, Event, EventResult, Font, MouseButton, Rect, Size, Widget};
use gridcraft_engine::display;
use gridcraft_engine::model::Visibility;
use serde_json::json;

use crate::book::{SharedBook, SheetKey};

const HEIGHT: f64 = 28.0;
const FONT_SIZE: f64 = 13.0;
const BASELINE: f64 = 10.0;

const STRIP: Color = Color::from_rgb8(0xf3, 0xf4, 0xf6);
const RULE: Color = Color::from_rgb8(0xd0, 0xd4, 0xda);
const TEXT: Color = Color::from_rgb8(0x20, 0x24, 0x2a);
const DIM: Color = Color::from_rgb8(0x6a, 0x72, 0x7d);
pub(crate) const ERROR: Color = Color::from_rgb8(0xb4, 0x23, 0x18);

fn fill(ctx: &mut dyn DrawCtx, color: Color, x: f64, y: f64, w: f64, h: f64) {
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
            Size::new(available.width, HEIGHT)
        }
        fn keeps_focus_on_press(&self) -> bool {
            true
        }
    };
}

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

pub struct TabStrip {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    book: SharedBook,
    font: Arc<Font>,
    /// Sheet index, left, right.
    tabs: Vec<(usize, f64, f64)>,
    /// The sums shown, for the selection they were added up from: adding up a whole column on
    /// every frame would slow scrolling.
    sums: Option<(SheetKey, String, String)>,
}

impl TabStrip {
    pub fn new(book: SharedBook, font: Arc<Font>) -> Self {
        Self {
            bounds: Rect::default(),
            children: Vec::new(),
            book,
            font,
            tabs: Vec::new(),
            sums: None,
        }
    }

    fn sums(&mut self) -> String {
        let book = self.book.borrow();
        let selection = book.selection();
        let (key, area) = (book.key(), selection.a1());
        if let Some((k, a, text)) = &self.sums
            && *k == key
            && *a == area
        {
            return text.clone();
        }
        let text = match book.sheet() {
            Some(sheet) if !selection.is_single_cell() => {
                let s = display::stats(sheet, &selection.ranges);
                if s.numeric > 0 {
                    let show = |n: f64| {
                        gridcraft_engine::numfmt::format_general_fit_in(
                            n,
                            11,
                            book.session.region(),
                        )
                        .unwrap_or_default()
                    };
                    format!(
                        "Average: {}   Count: {}   Sum: {}",
                        show(s.sum / s.numeric as f64),
                        s.count,
                        show(s.sum)
                    )
                } else if s.count > 1 {
                    format!("Count: {}", s.count)
                } else {
                    String::new()
                }
            }
            _ => String::new(),
        };
        drop(book);
        self.sums = Some((key, area, text.clone()));
        text
    }
}

impl Widget for TabStrip {
    leaf!("TabStrip");

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let (w, h) = (self.bounds.width, self.bounds.height);
        let sums = self.sums();
        fill(ctx, STRIP, 0.0, 0.0, w, h);
        fill(ctx, RULE, 0.0, h - 1.0, w, 1.0);
        ctx.set_font(Arc::clone(&self.font));
        ctx.set_font_size(FONT_SIZE);

        self.tabs.clear();
        let book = self.book.borrow();
        if let Some(wb) = book.workbook() {
            let mut x = 8.0;
            for (i, sheet) in wb.sheets.iter().enumerate() {
                if sheet.visibility != Visibility::Visible {
                    continue;
                }
                let wide = measure_advance(&self.font, &sheet.name, FONT_SIZE) + 24.0;
                let active = i == wb.active_sheet();
                if active {
                    fill(ctx, Color::white(), x, 3.0, wide, h - 3.0);
                    fill(ctx, crate::grid::ACCENT, x, 3.0, wide, 2.0);
                }
                ctx.set_fill_color(if active { TEXT } else { DIM });
                ctx.fill_text(&sheet.name, x + 12.0, BASELINE);
                self.tabs.push((i, x, x + wide));
                x += wide;
            }
        }
        let wide = measure_advance(&self.font, &sums, FONT_SIZE);
        fill(ctx, STRIP, w - wide - 24.0, 0.0, wide + 24.0, h - 1.0);
        ctx.set_fill_color(DIM);
        ctx.fill_text(&sums, w - wide - 12.0, BASELINE);
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if let Event::MouseDown {
            pos,
            button: MouseButton::Left,
            ..
        } = event
            && let Some(&(i, ..)) = self
                .tabs
                .iter()
                .find(|(_, left, right)| pos.x >= *left && pos.x < *right)
        {
            // Taking the keyboard back to the grid commits an open editor, to its own sheet.
            agg_gui::focus::request_focus(crate::grid::GRID_FOCUS);
            self.book
                .borrow_mut()
                .run("sheet.activate", json!({"sheet": i}));
            agg_gui::animation::request_draw();
            return EventResult::Consumed;
        }
        EventResult::Ignored
    }
}
