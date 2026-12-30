//! The whole app without a window, for the tests: the bundled font, agg-gui's software renderer,
//! and the pointer and keyboard as the shell reports them.
#![allow(dead_code)] // Each test file uses its own part of this.

use std::sync::Arc;

use agg_gui::grid::LineSizes;
use agg_gui::{App, Framebuffer, GfxCtx, Key, Modifiers, MouseButton, Rect, Size, Widget};
use cellwell_core::geometry::Lines;
use cellwell_core::{Book, FontBook, Grid, SharedBook, build_app, share};
use gridcraft_engine::core::CellRef;
use serde_json::json;

pub const SIZE: Size = Size {
    width: 900.0,
    height: 600.0 + MENU,
};
/// The height of the menus and the toolbar. Positions given to the rig count from below them.
pub const MENU: f64 = 26.0 + cellwell_core::toolbar::HEIGHT;
pub const NONE: Modifiers = Modifiers {
    shift: false,
    ctrl: false,
    alt: false,
    meta: false,
};
pub const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};
pub const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };

pub struct Rig {
    pub app: App,
    pub book: SharedBook,
    pub pixels: Framebuffer,
    size: Size,
}

impl Rig {
    pub fn new(book: Book) -> Self {
        Self::sized(book, SIZE)
    }

    /// In a window of another width; its height has to be [`SIZE`]'s.
    pub fn sized(book: Book, size: Size) -> Self {
        let _ = agg_gui::clipboard::simulate();
        let book = share(book);
        let mut rig = Self {
            app: build_app(book.clone(), Arc::new(FontBook::bundled())),
            book,
            pixels: Framebuffer::new(size.width as u32, size.height as u32),
            size,
        };
        rig.frame();
        rig
    }

    pub fn frame(&mut self) {
        self.app.layout(self.size);
        let mut ctx = GfxCtx::new(&mut self.pixels);
        // As the shell does before each frame.
        ctx.clear(agg_gui::current_visuals().bg_color);
        self.app.paint(&mut ctx);
    }

    pub fn key_only(&mut self, key: Key, mods: Modifiers) {
        self.app.on_key_down(key, mods);
    }

    pub fn key(&mut self, key: Key, mods: Modifiers) {
        self.key_only(key, mods);
        self.frame();
    }

    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Key::Char(c), NONE);
        }
    }

    /// Down from the top-left, as the shell reports positions.
    pub fn press(&mut self, x: f64, y: f64, mods: Modifiers) {
        self.move_to(x, y);
        self.app.on_mouse_down(x, y + MENU, MouseButton::Left, mods);
    }

    pub fn move_to(&mut self, x: f64, y: f64) {
        self.app.on_mouse_move(x, y + MENU);
    }

    pub fn release(&mut self, x: f64, y: f64) {
        self.app.on_mouse_up(x, y + MENU, MouseButton::Left, NONE);
    }

    /// Presses at one place and lets go at another, passing between them.
    pub fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        self.drag_with(from, to, NONE);
    }

    /// The same, with keys held when it is let go.
    pub fn drag_with(&mut self, from: (f64, f64), to: (f64, f64), mods: Modifiers) {
        self.press(from.0, from.1, NONE);
        self.move_to((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        self.frame();
        self.move_to(to.0, to.1);
        self.frame();
        self.app
            .on_mouse_up(to.0, to.1 + MENU, MouseButton::Left, mods);
        self.frame();
    }

    pub fn double_click(&mut self, x: f64, y: f64) {
        self.click(x, y, NONE);
        self.app
            .on_mouse_down_clicks(x, y + MENU, MouseButton::Left, NONE, 2);
        self.release(x, y);
        self.frame();
    }

    /// Drags with the right button, passing between the two places.
    pub fn right_drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        self.move_to(from.0, from.1);
        self.app
            .on_mouse_down(from.0, from.1 + MENU, MouseButton::Right, NONE);
        self.move_to((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        self.frame();
        self.move_to(to.0, to.1);
        self.frame();
        self.app
            .on_mouse_up(to.0, to.1 + MENU, MouseButton::Right, NONE);
        self.frame();
    }

    pub fn right_click(&mut self, x: f64, y: f64) {
        self.move_to(x, y);
        self.app
            .on_mouse_down(x, y + MENU, MouseButton::Right, NONE);
        self.app.on_mouse_up(x, y + MENU, MouseButton::Right, NONE);
        self.frame();
    }

    pub fn width(&self, col: u32) -> f32 {
        self.book.borrow().sheet().expect("a sheet").col_width(col)
    }

    pub fn sheets(&self) -> Vec<String> {
        let book = self.book.borrow();
        let wb = book.workbook().expect("a workbook");
        wb.sheets.iter().map(|s| s.name.to_string()).collect()
    }

    pub fn click(&mut self, x: f64, y: f64, mods: Modifiers) {
        self.press(x, y, mods);
        self.release(x, y);
        self.frame();
    }

    pub fn grid(&mut self) -> &mut Grid {
        fn find(widget: &mut dyn Widget) -> Option<&mut Grid> {
            if widget.as_any().is_some_and(|w| w.is::<Grid>()) {
                return widget.as_any_mut()?.downcast_mut();
            }
            let children = widget.children_mut().iter_mut();
            children.map(|c| c.as_mut()).find_map(|c| find(c))
        }
        find(self.app.root_mut()).expect("the grid")
    }

    /// Where the open editor is, in the grid.
    pub fn editor(&mut self) -> Rect {
        self.grid().children()[0].bounds()
    }

    /// The first and last pixel rows with dark letters in column B, whose text starts at x 101.
    /// The letters end before x 118, and the caret comes after them.
    pub fn ink(&self) -> (usize, usize) {
        let pixels = self.pixels.pixels_flipped();
        let width = SIZE.width as usize;
        let dark = |y: &usize| {
            (101..116).any(|x| {
                let i = (y * width + x) * 4;
                // By average: subpixel text has coloured edges.
                pixels[i..i + 3].iter().map(|c| u32::from(*c)).sum::<u32>() < 3 * 150
            })
        };
        let mut rows = (72 + MENU as usize..300 + MENU as usize).filter(dark);
        let first = rows.next().expect("some text");
        (first, rows.next_back().unwrap_or(first))
    }

    pub fn row_height(&self, row: u32) -> f64 {
        let book = self.book.borrow();
        let lines = Lines::of(book.sheet().expect("a sheet"));
        lines.rows.size(row as usize)
    }

    pub fn selected(&self) -> String {
        self.book.borrow().selection().a1()
    }

    pub fn text(&self, cell: &str) -> String {
        let cell = CellRef::parse(cell).expect("a cell address");
        self.book.borrow().cell_text(cell)
    }

    pub fn style(&self, cell: &str) -> gridcraft_engine::model::Style {
        let cell = CellRef::parse(cell).expect("a cell address");
        let book = self.book.borrow();
        let id = book.sheet().expect("a sheet").style_id(cell);
        book.workbook().expect("a workbook").styles.get(id).clone()
    }

    pub fn dirty(&self) -> bool {
        self.book.borrow().doc().is_some_and(|d| d.is_dirty())
    }

    pub fn run(&mut self, id: &str, params: serde_json::Value) {
        let done = self.book.borrow_mut().run(id, params);
        assert!(done.is_some(), "{id}: {:?}", self.book.borrow().message);
        self.frame();
    }

    pub fn set(&mut self, cell: &str, input: &str) {
        let done = self
            .book
            .borrow_mut()
            .run("cell.set", json!({"cell": cell, "input": input}));
        assert!(done.is_some(), "{cell}: {:?}", self.book.borrow().message);
    }
}

/// The middle of a cell on an unscrolled sheet with default sizes, for a click. The strip above
/// the grid is 28 high, the column headers 22.
pub fn at(col: f64, row: f64) -> (f64, f64) {
    (36.0 + 64.0 * col + 32.0, 50.0 + 20.0 * row + 10.0)
}

/// Every widget with this name, and where it is in the window (Y down).
pub fn named(rig: &mut Rig, name: &str) -> Option<Rect> {
    fn search(widget: &dyn Widget, name: &str, x: f64, y: f64) -> Option<Rect> {
        if !widget.is_visible() {
            return None;
        }
        let b = widget.bounds();
        let (x, y) = (x + b.x, y + b.y);
        if widget.id() == Some(name) || widget.type_name() == name {
            return Some(Rect::new(x, y, b.width, b.height));
        }
        widget
            .children()
            .iter()
            .rev()
            .find_map(|c| search(c.as_ref(), name, x, y))
    }
    let r = search(rig.app.root(), name, 0.0, 0.0)?;
    Some(Rect::new(
        r.x,
        SIZE.height - r.y - r.height,
        r.width,
        r.height,
    ))
}

/// The button that says `label`, and where it is in the window (Y down).
pub fn button(rig: &mut Rig, label: &str) -> Option<Rect> {
    fn search(widget: &dyn Widget, label: &str, x: f64, y: f64) -> Option<Rect> {
        let b = widget.bounds();
        let (x, y) = (x + b.x, y + b.y);
        let says = widget
            .access_node()
            .is_some_and(|a| a.name.as_deref() == Some(label));
        if says && widget.type_name() == "Button" {
            return Some(Rect::new(x, y, b.width, b.height));
        }
        widget
            .children()
            .iter()
            .rev()
            .find_map(|c| search(c.as_ref(), label, x, y))
    }
    let r = search(rig.app.root(), label, 0.0, 0.0)?;
    Some(Rect::new(
        r.x,
        SIZE.height - r.y - r.height,
        r.width,
        r.height,
    ))
}

/// Whether a label somewhere says exactly this.
pub fn says(rig: &mut Rig, text: &str) -> bool {
    fn search(widget: &dyn Widget, text: &str) -> bool {
        let said = |p: &(&str, String)| p.0 == "text" && p.1 == text;
        widget.properties().iter().any(said)
            || widget.children().iter().any(|c| search(c.as_ref(), text))
    }
    search(rig.app.root(), text)
}

/// Presses at a place in the window, not counted from under the toolbar as [`Rig::click`] does.
pub fn press_at(rig: &mut Rig, x: f64, y: f64) {
    rig.app.on_mouse_move(x, y);
    rig.app.on_mouse_down(x, y, MouseButton::Left, NONE);
    rig.app.on_mouse_up(x, y, MouseButton::Left, NONE);
    rig.frame();
    rig.frame();
}

/// Presses the button with this label.
pub fn press_button(rig: &mut Rig, label: &str) {
    rig.frame();
    let b = button(rig, label).unwrap_or_else(|| panic!("no button says {label:?}"));
    press_at(rig, b.x + b.width / 2.0, b.y + b.height / 2.0);
    rig.frame();
}

/// Picks a command as a menu does, and lets the grid carry it out.
pub fn pick(rig: &mut Rig, id: &str, params: serde_json::Value) {
    let invoke = cellwell_core::commands::Invoke::new(id, params);
    rig.book.borrow_mut().queue(invoke);
    rig.frame();
    rig.frame();
}
