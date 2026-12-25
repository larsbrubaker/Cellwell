//! The whole app driven as a person drives it: through `App`'s pointer, wheel, key and paint
//! entry points, with the bundled font and agg-gui's software renderer (no window, no GPU).

use std::sync::Arc;

use agg_gui::{App, Framebuffer, GfxCtx, Key, Modifiers, MouseButton, Size};
use cellwell_core::{Book, FontBook, Grid, SharedBook, build_app, share};
use gridcraft_engine::core::CellRef;
use serde_json::json;

const SIZE: Size = Size {
    width: 900.0,
    height: 600.0,
};
const NONE: Modifiers = Modifiers {
    shift: false,
    ctrl: false,
    alt: false,
    meta: false,
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};
const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };

struct Rig {
    app: App,
    book: SharedBook,
    pixels: Framebuffer,
}

impl Rig {
    fn new(book: Book) -> Self {
        let _ = agg_gui::clipboard::simulate();
        let book = share(book);
        let mut rig = Self {
            app: build_app(book.clone(), Arc::new(FontBook::bundled())),
            book,
            pixels: Framebuffer::new(SIZE.width as u32, SIZE.height as u32),
        };
        rig.frame();
        rig
    }

    fn frame(&mut self) {
        self.app.layout(SIZE);
        self.app.paint(&mut GfxCtx::new(&mut self.pixels));
    }

    fn key_only(&mut self, key: Key, mods: Modifiers) {
        self.app.on_key_down(key, mods);
    }

    fn key(&mut self, key: Key, mods: Modifiers) {
        self.key_only(key, mods);
        self.frame();
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Key::Char(c), NONE);
        }
    }

    /// Down from the top-left, as the shell reports positions.
    fn press(&mut self, x: f64, y: f64, mods: Modifiers) {
        self.app.on_mouse_move(x, y);
        self.app.on_mouse_down(x, y, MouseButton::Left, mods);
    }

    fn click(&mut self, x: f64, y: f64, mods: Modifiers) {
        self.press(x, y, mods);
        self.app.on_mouse_up(x, y, MouseButton::Left, mods);
        self.frame();
    }

    fn grid(&mut self) -> &mut Grid {
        self.app.root_mut().children_mut()[1]
            .as_any_mut()
            .and_then(|w| w.downcast_mut())
            .expect("the grid is the middle strip")
    }

    fn selected(&self) -> String {
        self.book.borrow().selection().a1()
    }

    fn text(&self, cell: &str) -> String {
        let cell = CellRef::parse(cell).expect("a cell address");
        self.book.borrow().cell_text(cell)
    }

    fn set(&mut self, cell: &str, input: &str) {
        let done = self
            .book
            .borrow_mut()
            .run("cell.set", json!({"cell": cell, "input": input}));
        assert!(done.is_some(), "{cell}: {:?}", self.book.borrow().message);
    }
}

/// The middle of a cell on an unscrolled sheet with default sizes, for a click. The strip above
/// the grid is 28 high, the column headers 22.
fn at(col: f64, row: f64) -> (f64, f64) {
    (36.0 + 64.0 * col + 32.0, 50.0 + 20.0 * row + 10.0)
}

#[test]
fn typing_enters_values_and_formulas_and_recalculates() {
    let mut rig = Rig::new(Book::new());
    rig.type_text("12");
    assert!(rig.grid().is_editing());
    rig.key(Key::Enter, NONE);
    assert!(!rig.grid().is_editing());
    assert_eq!(
        (rig.text("A1").as_str(), rig.selected().as_str()),
        ("12", "A2")
    );

    rig.type_text("30");
    rig.key(Key::Enter, NONE);
    rig.type_text("=SUM(A1:A2)");
    rig.key(Key::Tab, NONE);
    assert_eq!(
        (rig.text("A3").as_str(), rig.selected().as_str()),
        ("42", "B3")
    );

    // Changing an input recalculates, and undo puts both back.
    rig.set("A1", "100");
    assert_eq!(rig.text("A3"), "130");
    rig.key(Key::Char('z'), CTRL);
    assert_eq!(
        (rig.text("A1").as_str(), rig.text("A3").as_str()),
        ("12", "42")
    );
}

/// Keys can arrive faster than frames, before the editor has the keyboard.
#[test]
fn keys_typed_before_the_next_frame_are_not_lost() {
    let mut rig = Rig::new(Book::new());
    for c in "fast".chars() {
        rig.key_only(Key::Char(c), NONE);
    }
    rig.key_only(Key::Enter, NONE);
    for c in "typing".chars() {
        rig.key_only(Key::Char(c), NONE);
    }
    rig.key_only(Key::Enter, NONE);
    rig.frame();
    assert_eq!(
        (rig.text("A1").as_str(), rig.text("A2").as_str()),
        ("fast", "typing")
    );
}

#[test]
fn escape_drops_an_edit_and_f2_keeps_the_text() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "keep");
    rig.type_text("lost");
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.text("A1"), "keep");
    rig.key(Key::F(2), NONE);
    rig.type_text("!");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A1"), "keep!");
}

/// A one-line field must not cost a cell its line breaks.
#[test]
fn editing_a_cell_keeps_its_line_breaks() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "one\ntwo");
    rig.key(Key::F(2), NONE);
    rig.type_text("!");
    rig.key(Key::Enter, NONE);
    let text = rig.book.borrow().edit_text(CellRef::new(0, 0));
    assert_eq!(text, "one\ntwo!");
}

#[test]
fn a_refused_formula_keeps_the_editor_open() {
    let mut rig = Rig::new(Book::new());
    rig.type_text("=SUM(");
    rig.type_text("(");
    rig.key(Key::Enter, NONE);
    let refused = rig.book.borrow().message.is_some();
    assert_eq!(rig.grid().is_editing(), refused);
    rig.key(Key::Escape, NONE);
    assert!(!rig.grid().is_editing());
}

#[test]
fn clicks_drags_and_shift_select() {
    let mut rig = Rig::new(Book::new());
    let (x, y) = at(1.0, 2.0);
    rig.click(x, y, NONE);
    assert_eq!(rig.selected(), "B3");
    let (x2, y2) = at(3.0, 5.0);
    rig.click(x2, y2, SHIFT);
    assert_eq!(rig.selected(), "B3:D6");

    rig.press(x, y, NONE);
    rig.app.on_mouse_move(x2, y);
    rig.app.on_mouse_up(x2, y, MouseButton::Left, NONE);
    assert_eq!(rig.selected(), "B3:D3");

    // Headers select whole columns and rows.
    rig.click(x, 40.0, NONE);
    assert_eq!(
        rig.book.borrow().selection().current().start,
        CellRef::new(0, 1)
    );
    assert_eq!(rig.book.borrow().selection().current().end.row, 1_048_575);
}

#[test]
fn a_click_elsewhere_commits_the_edit() {
    let mut rig = Rig::new(Book::new());
    rig.type_text("7");
    let (x, y) = at(2.0, 2.0);
    rig.click(x, y, NONE);
    assert_eq!(
        (rig.text("A1").as_str(), rig.selected().as_str()),
        ("7", "C3")
    );
}

#[test]
fn switching_sheets_commits_to_the_sheet_being_edited() {
    let mut rig = Rig::new(Book::new());
    rig.book.borrow_mut().run("home.insertSheet", json!({}));
    rig.book
        .borrow_mut()
        .run("sheet.activate", json!({"sheet": 0}));
    rig.frame();
    rig.type_text("first");
    rig.click(100.0, 590.0, NONE);
    eprintln!(
        "DBG tab {} {:?}",
        rig.book.borrow().key().sheet,
        rig.book.borrow().message
    );
    rig.frame();
    assert_eq!(
        rig.book.borrow().key().sheet,
        1,
        "the second tab was clicked"
    );
    assert_eq!(rig.text("A1"), "");
    rig.book
        .borrow_mut()
        .run("sheet.activate", json!({"sheet": 0}));
    assert_eq!(rig.text("A1"), "first");
}

#[test]
fn the_wheel_scrolls_and_moving_brings_the_cell_back_into_view() {
    let mut rig = Rig::new(Book::large(500));
    rig.app.on_mouse_wheel(400.0, 300.0, -10.0);
    rig.frame();
    assert_eq!(rig.grid().scroll(), (0.0, 400.0));
    rig.key(Key::ArrowDown, NONE);
    assert_eq!(
        (rig.selected().as_str(), rig.grid().scroll().1),
        ("A2", 20.0)
    );
    rig.key(Key::End, CTRL);
    assert_eq!(rig.selected(), "T500");
    assert!(rig.grid().scroll().1 > 9000.0);
    rig.key(Key::Home, CTRL);
    assert_eq!(
        (rig.selected().as_str(), rig.grid().scroll()),
        ("A1", (0.0, 0.0))
    );
}

/// Holding the pointer still below the window keeps scrolling: each frame asks for the next.
#[test]
fn dragging_past_the_edge_keeps_scrolling_and_selecting() {
    let mut rig = Rig::new(Book::large(500));
    let (x, y) = at(1.0, 2.0);
    rig.press(x, y, NONE);
    rig.app.on_mouse_move(x, 640.0);
    let mut last = 0.0;
    for _ in 0..5 {
        agg_gui::animation::clear_draw_request();
        rig.frame();
        assert!(rig.app.wants_draw(), "the next frame is asked for");
        let now = rig.grid().scroll().1;
        assert!(now > last, "{now} after {last}");
        last = now;
    }
    let range = rig.book.borrow().selection().current();
    assert_eq!(range.start, CellRef::new(2, 1));
    assert!(
        range.end.row > 27,
        "it reaches rows that scrolled in: {range:?}"
    );
    rig.app.on_mouse_up(x, 640.0, MouseButton::Left, NONE);
    rig.frame();
    assert_eq!(rig.grid().scroll().1, last, "letting go stops it");
}

#[test]
fn frozen_rows_stay_put() {
    let mut rig = Rig::new(Book::large(500));
    rig.book
        .borrow_mut()
        .run("view.freezeTopRow", json!({}))
        .expect("the row freezes");
    rig.frame();
    rig.app.on_mouse_wheel(400.0, 300.0, -10.0);
    rig.frame();
    let (x, y) = at(0.0, 0.0);
    rig.click(x, y, NONE);
    assert_eq!(rig.selected(), "A1");
    let (x, y) = at(0.0, 1.0);
    rig.click(x, y, NONE);
    assert_eq!(rig.selected(), "A22", "400 pixels are 20 rows further on");
}

#[test]
fn copy_and_paste_move_formulas() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "5");
    rig.set("B1", "=A1*2");
    rig.set("A2", "8");
    rig.key(Key::ArrowRight, NONE);
    rig.key(Key::Char('c'), CTRL);
    rig.key(Key::ArrowDown, NONE);
    rig.key(Key::Char('v'), CTRL);
    assert_eq!(rig.text("B2"), "16");
}

/// The engine's samples cover styles, merges, tables, conditional formats and freezes.
#[test]
fn an_xlsx_file_opens_edits_and_draws() {
    for name in ["sales", "budget", "grades"] {
        let path =
            std::env::temp_dir().join(format!("cellwell-{}-{name}.xlsx", std::process::id()));
        let mut saved = Book::sample(name).expect("a sample");
        saved
            .run("file.saveAs", json!({"path": path.to_string_lossy()}))
            .expect("it saves");
        let mut book = Book::new();
        assert!(book.open(&path), "{name}: {:?}", book.message);
        let _ = std::fs::remove_file(&path);

        let mut rig = Rig::new(book);
        for row in 0..20 {
            for col in 0..10 {
                let cell = CellRef::new(row, col);
                assert_eq!(
                    rig.book.borrow().cell_text(cell),
                    saved.cell_text(cell),
                    "{name} {}",
                    cell.a1()
                );
            }
        }
        let before = rig.pixels.pixels().to_vec();
        rig.type_text("edited");
        rig.key(Key::Enter, NONE);
        assert_ne!(before, rig.pixels.pixels(), "{name} redraws after an edit");
    }
}

#[test]
fn a_file_that_is_not_a_workbook_is_refused_with_a_reason() {
    let mut book = Book::new();
    assert!(!book.open(std::path::Path::new("/no/such/file.xlsx")));
    assert!(book.message.is_some());
    assert!(book.sheet().is_some(), "the open workbook stays");
}
