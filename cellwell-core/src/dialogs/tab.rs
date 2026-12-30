//! Tab in a dialog. The released agg-gui's modal sheet swallows the key, and its traversal would
//! walk on behind the sheet; both are fixed in agg-gui, and these go once that is released.

use agg_gui::{DrawCtx, Event, EventResult, Key, Modifiers, Rect, Size, Widget};

use crate::book::SharedBook;

/// Around a sheet's content: moves the keyboard on when nothing in it takes Tab.
pub(super) struct Tabs {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
}

impl Tabs {
    pub fn new(content: Box<dyn Widget>) -> Self {
        Self {
            bounds: Rect::default(),
            children: vec![content],
        }
    }
}

/// Around what is behind the dialogs: out of the keyboard's reach while a sheet is open.
pub(crate) struct Behind {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    book: SharedBook,
}

impl Behind {
    pub fn new(content: Box<dyn Widget>, book: SharedBook) -> Self {
        Self {
            bounds: Rect::default(),
            children: vec![content],
            book,
        }
    }
}

/// Fills the widget with its only child.
fn fill(children: &mut [Box<dyn Widget>], available: Size) -> Size {
    if let Some(child) = children.first_mut() {
        child.layout(available);
        child.set_bounds(Rect::new(0.0, 0.0, available.width, available.height));
    }
    available
}

impl Widget for Tabs {
    fn type_name(&self) -> &'static str {
        "DialogTabs"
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
        fill(&mut self.children, available)
    }
    fn paint(&mut self, _ctx: &mut dyn DrawCtx) {}
    fn on_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::KeyDown {
                key: Key::Tab,
                modifiers,
            } => {
                agg_gui::focus::request_focus_traversal(!modifiers.shift);
                EventResult::Consumed
            }
            _ => EventResult::Ignored,
        }
    }
    /// When nothing in the sheet has the keyboard yet, as in one without a text field.
    fn on_unconsumed_key(&mut self, key: &Key, modifiers: Modifiers) -> EventResult {
        let event = Event::KeyDown {
            key: key.clone(),
            modifiers,
        };
        self.on_event(&event)
    }
}

impl Widget for Behind {
    fn type_name(&self) -> &'static str {
        "Behind"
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
    fn blocks_child_interaction(&self) -> bool {
        self.book
            .try_borrow()
            .is_ok_and(|book| book.dialog.is_some() && book.floating().is_none())
    }
    fn layout(&mut self, available: Size) -> Size {
        fill(&mut self.children, available)
    }
    fn paint(&mut self, _ctx: &mut dyn DrawCtx) {}
    fn on_event(&mut self, _event: &Event) -> EventResult {
        EventResult::Ignored
    }
}
