//! A field for a colour: what it is now, and the palette to change it.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{
    AccessAction, AccessActionKind, AccessNode, AccessRole, DrawCtx, Event, EventResult, Font, Key,
    MouseButton, Point, Rect, Size, Widget,
};
use gridcraft_engine::model::{Color as CellColor, Theme};

use super::TEXT_SIZE;
use crate::grid::ACCENT;
use crate::palette::{Answer, Palette, Picked, on_screen, remember};
use crate::strips::{FIELD, RULE, TEXT};

const HEIGHT: f64 = 26.0;

pub(super) struct ColorField {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    label: &'static str,
    /// What no colour is called.
    none: &'static str,
    color: Rc<Cell<CellColor>>,
    theme: Theme,
    font: Arc<Font>,
    focused: bool,
    palette: Option<Palette>,
}

impl ColorField {
    pub fn new(
        label: &'static str,
        none: &'static str,
        color: Rc<Cell<CellColor>>,
        theme: Theme,
        font: Arc<Font>,
    ) -> Self {
        Self {
            bounds: Rect::default(),
            children: Vec::new(),
            label,
            none,
            color,
            theme,
            font,
            focused: false,
            palette: None,
        }
    }

    fn open(&mut self) {
        let below = Point::new(0.0, -1.0);
        self.palette = Some(Palette::new(self.none, false, below, &self.theme));
        agg_gui::animation::request_draw();
    }

    /// Does what was picked in the open palette.
    fn answer(&mut self, answer: Answer) {
        match answer {
            Answer::Stays => {}
            Answer::Closes => self.palette = None,
            Answer::Picks(picked) => {
                self.palette = None;
                if let Picked::Color(color) = picked {
                    remember(color);
                    self.color.set(color);
                }
            }
        }
        agg_gui::animation::request_draw();
    }

    fn says(&self) -> String {
        match self.color.get() {
            CellColor::Auto => self.none.into(),
            color => color.hex(&self.theme).unwrap_or_default(),
        }
    }
}

impl Widget for ColorField {
    fn type_name(&self) -> &'static str {
        "ColorField"
    }
    fn id(&self) -> Option<&str> {
        Some(self.label)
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
    fn is_focusable(&self) -> bool {
        true
    }
    fn access_node(&self) -> Option<AccessNode> {
        let node = AccessNode::new(AccessRole::Button)
            .with_name(format!("{}: {}", self.label, self.says()))
            .with_action(AccessActionKind::Click);
        Some(match &self.palette {
            Some(palette) => palette.tell(node),
            None => node,
        })
    }
    fn perform_access_action(&mut self, action: &AccessAction, part: Option<u64>) -> bool {
        if let Some(palette) = &mut self.palette {
            let answer = palette.asked(action, part);
            let done = answer.is_some();
            self.answer(answer.unwrap_or(Answer::Stays));
            return done;
        }
        let click = *action == AccessAction::Click;
        if click {
            self.open();
        }
        click
    }

    fn layout(&mut self, available: Size) -> Size {
        Size::new(available.width, HEIGHT)
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let (w, h) = (self.bounds.width, self.bounds.height);
        ctx.set_fill_color(FIELD.now());
        ctx.set_stroke_color(if self.focused { ACCENT } else { RULE.now() });
        ctx.set_line_width(if self.focused { 1.5 } else { 1.0 });
        ctx.begin_path();
        ctx.rounded_rect(0.5, 0.5, w - 1.0, h - 1.0, 4.0);
        ctx.fill_and_stroke();
        let mut x = 8.0;
        if let Some(color) = on_screen(self.color.get(), &self.theme) {
            ctx.set_fill_color(color);
            ctx.set_stroke_color(RULE.now());
            ctx.set_line_width(1.0);
            ctx.begin_path();
            ctx.rect(x + 0.5, 5.5, 28.0, h - 11.0);
            ctx.fill_and_stroke();
            x += 38.0;
        }
        ctx.set_font(Arc::clone(&self.font));
        ctx.set_font_size(TEXT_SIZE);
        ctx.set_fill_color(TEXT.now());
        ctx.fill_text(&self.says(), x, 8.5);
        ctx.set_stroke_color(TEXT.now());
        ctx.set_line_width(1.5);
        ctx.begin_path();
        ctx.move_to(w - 16.0, h / 2.0 + 2.0);
        ctx.line_to(w - 12.0, h / 2.0 - 2.0);
        ctx.line_to(w - 8.0, h / 2.0 + 2.0);
        ctx.stroke();
    }

    fn paint_global_overlay(&mut self, ctx: &mut dyn DrawCtx) {
        if let Some(palette) = &mut self.palette {
            palette.paint(ctx, &self.font);
        }
    }
    fn has_active_modal(&self) -> bool {
        self.palette.is_some()
    }
    fn hit_test_global_overlay(&self, _pos: Point) -> bool {
        self.palette.is_some()
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if let Some(palette) = &mut self.palette {
            let answer = palette.event(event);
            self.answer(answer);
            return EventResult::Consumed;
        }
        match event {
            Event::FocusGained | Event::FocusLost => {
                self.focused = matches!(event, Event::FocusGained);
                agg_gui::animation::request_draw();
                EventResult::Ignored
            }
            Event::MouseDown {
                button: MouseButton::Left,
                ..
            }
            | Event::KeyDown {
                key: Key::Char(' ') | Key::ArrowDown,
                ..
            } => {
                self.open();
                EventResult::Consumed
            }
            _ => EventResult::Ignored,
        }
    }
}
