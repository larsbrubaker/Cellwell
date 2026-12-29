//! A panel that hangs from a cell. A press outside it or Escape closes it.

use agg_gui::widgets::RectAlign;
use agg_gui::{Color, DrawCtx, Event, EventResult, Key, Point, Rect, Size, Widget};

use crate::book::SharedBook;
use crate::strips::RULE;

pub(super) struct Popover {
    bounds: Rect,
    /// What is on the panel, whose place is the panel's.
    children: Vec<Box<dyn Widget>>,
    /// What it hangs from, in the window.
    anchor: Rect,
    size: Size,
    book: SharedBook,
}

impl Popover {
    pub fn new(content: Box<dyn Widget>, anchor: Rect, size: Size, book: SharedBook) -> Self {
        Self {
            bounds: Rect::default(),
            children: vec![content],
            anchor,
            size,
            book,
        }
    }

    fn panel(&self) -> Rect {
        self.children[0].bounds()
    }
}

impl Widget for Popover {
    fn type_name(&self) -> &'static str {
        "Popover"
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
        let size = Size::new(
            self.size.width.min(available.width - 16.0).max(0.0),
            self.size.height.min(available.height - 16.0).max(0.0),
        );
        let below = RectAlign::BOTTOM_START;
        let fits = self.anchor.y - size.height >= 8.0;
        let align = if fits { below } else { below.flip_y() };
        let place = align.place_child_clamped(self.anchor, size, 2.0, available);
        self.children[0].layout(size);
        self.children[0].set_bounds(place);
        available
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let p = self.panel();
        let mut round = |grow: f64, drop: f64, color: Color| {
            ctx.set_fill_color(color);
            ctx.begin_path();
            ctx.rounded_rect(
                p.x - grow,
                p.y - grow - drop,
                p.width + 2.0 * grow,
                p.height + 2.0 * grow,
                6.0 + grow,
            );
            ctx.fill();
        };
        for grow in [6.0, 4.0, 2.0] {
            round(grow, 3.0, Color::black().with_alpha(0.06));
        }
        round(1.0, 0.0, RULE.now());
        round(0.0, 0.0, agg_gui::current_visuals().window_fill);
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::MouseDown { pos, .. } if !self.panel().contains(Point::new(pos.x, pos.y)) => {
                self.book.borrow_mut().close_dialog();
                EventResult::Consumed
            }
            Event::KeyDown {
                key: Key::Escape, ..
            } => {
                self.book.borrow_mut().close_dialog();
                EventResult::Consumed
            }
            Event::MouseDown { .. } | Event::MouseWheel { .. } => EventResult::Consumed,
            _ => EventResult::Ignored,
        }
    }
}
