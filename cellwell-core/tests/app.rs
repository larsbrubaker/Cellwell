//! The whole app driven as a person drives it: through `App`'s pointer, wheel, key and paint
//! entry points, with the bundled font and agg-gui's software renderer (no window, no GPU).

use std::sync::Arc;

use agg_gui::grid::LineSizes;
use agg_gui::{App, Framebuffer, GfxCtx, Key, Modifiers, MouseButton, Rect, Size, Widget};
use cellwell_core::geometry::{Lines, col_name};
use cellwell_core::{Book, FontBook, Grid, SharedBook, build_app, share};
use gridcraft_engine::core::CellRef;
use gridcraft_engine::model::Sheet;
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

    /// Where the open editor is, in the grid.
    fn editor(&mut self) -> Rect {
        self.grid().children()[0].bounds()
    }

    /// The first and last pixel rows with dark letters in column B, whose text starts at x 101.
    /// The letters end before x 118, and the caret comes after them.
    fn ink(&self) -> (usize, usize) {
        let pixels = self.pixels.pixels_flipped();
        let width = SIZE.width as usize;
        let dark = |y: &usize| {
            (101..116).any(|x| {
                let i = (y * width + x) * 4;
                // By average: subpixel text has coloured edges.
                pixels[i..i + 3].iter().map(|c| u32::from(*c)).sum::<u32>() < 3 * 150
            })
        };
        let mut rows = (72..300).filter(dark);
        let first = rows.next().expect("some text");
        (first, rows.next_back().unwrap_or(first))
    }

    fn row_height(&self, row: u32) -> f64 {
        let book = self.book.borrow();
        let lines = Lines::of(book.sheet().expect("a sheet"));
        lines.rows.size(row as usize)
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

const ALT: Modifiers = Modifiers { alt: true, ..NONE };

#[test]
fn alt_enter_types_a_line_break_and_the_cell_shows_both_lines() {
    let mut rig = Rig::new(Book::new());
    let cell = CellRef::new(0, 0);
    let before = rig.row_height(0);
    rig.type_text("one");
    rig.key(Key::Enter, ALT);
    assert!(rig.grid().is_editing());
    rig.type_text("two");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.book.borrow().edit_text(cell), "one\ntwo");
    assert!(
        rig.row_height(0) > before * 1.5,
        "the row grows to two lines"
    );
    rig.key(Key::Char('z'), CTRL);
    assert_eq!(rig.book.borrow().edit_text(cell), "");
}

/// Also before the editor has the keyboard, as with fast typing.
#[test]
fn alt_enter_works_before_the_next_frame() {
    let mut rig = Rig::new(Book::new());
    rig.key_only(Key::Char('a'), NONE);
    rig.key_only(Key::Enter, ALT);
    rig.key_only(Key::Char('b'), NONE);
    rig.key_only(Key::Enter, NONE);
    rig.frame();
    assert_eq!(rig.book.borrow().edit_text(CellRef::new(0, 0)), "a\nb");
}

#[test]
fn editing_reaches_every_line_of_a_cell() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "one\ntwo");
    rig.key(Key::F(2), NONE);
    rig.type_text("!");
    rig.key(Key::ArrowUp, NONE);
    assert!(rig.grid().is_editing(), "F2 leaves the arrows to the text");
    rig.key(Key::End, NONE);
    rig.type_text("?");
    rig.key(Key::Enter, NONE);
    let text = rig.book.borrow().edit_text(CellRef::new(0, 0));
    assert_eq!(text, "one?\ntwo!");
}

/// Opening a cell and leaving it is no edit, however its line breaks are spelled.
#[test]
fn an_unchanged_edit_adds_no_undo_step() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "one\r\ntwo");
    let revision = rig.book.borrow().key().revision;
    rig.key(Key::F(2), NONE);
    rig.key(Key::Enter, NONE);
    let text = rig.book.borrow().edit_text(CellRef::new(0, 0));
    assert_eq!(text.replace('\r', ""), "one\ntwo");
    rig.key(Key::Char('z'), CTRL);
    assert_eq!(rig.text("A1"), "", "undo takes back the entry before it");
    assert!(rig.book.borrow().key().revision >= revision);
}

/// Opening the editor must not make the text jump.
#[test]
fn the_text_stays_where_it_was_when_the_editor_opens() {
    let mut rig = Rig::new(Book::new());
    for text in ["Hx", "Hx\nHx\nHx"] {
        rig.set("B2", text);
        let (x, y) = at(1.0, 1.0);
        rig.click(x, y, NONE);
        let cell = rig.ink();
        rig.key(Key::F(2), NONE);
        let editor = rig.ink();
        rig.key(Key::Escape, NONE);
        assert!(
            cell.0.abs_diff(editor.0) <= 1 && cell.1.abs_diff(editor.1) <= 1,
            "{text:?}: {cell:?} became {editor:?}"
        );
    }
}

/// The editor grows with its text, and near the window's bottom edge it grows upwards.
#[test]
fn the_editor_stays_inside_the_window() {
    let mut rig = Rig::new(Book::new());
    for row in [0.0, 24.0] {
        let (x, y) = at(1.0, row);
        rig.click(x, y, NONE);
        rig.type_text("x");
        let one = rig.editor();
        for _ in 0..5 {
            rig.key(Key::Enter, ALT);
        }
        let six = rig.editor();
        assert!(six.height > one.height * 4.0, "{one:?} to {six:?}");
        assert!(six.y >= 0.0, "row {row}: {six:?}");
        for _ in 0..60 {
            rig.key(Key::Enter, ALT);
        }
        let many = rig.editor();
        let room = rig.grid().bounds().height;
        assert!(
            many.y >= -2.0 && many.y + many.height <= room,
            "{many:?} in {room}"
        );
        rig.key(Key::Escape, NONE);
    }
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

/// Changes the sheet as opening a file would, with no undo step.
fn shape(rig: &mut Rig, change: impl FnOnce(&mut Sheet)) {
    let mut book = rig.book.borrow_mut();
    let doc = book.session.active_mut().expect("a workbook");
    change(Arc::make_mut(&mut doc.wb).sheet_mut(0).expect("a sheet"));
    doc.revision += 1;
    drop(book);
    rig.frame();
}

#[test]
fn a_press_picks_the_cell_drawn_there() {
    let mut rig = Rig::new(Book::new());
    // At 90% a column is 57.6 wide, so most edges are drawn up to half a pixel from their place.
    shape(&mut rig, |sheet| sheet.zoom = 90);
    let pixels = rig.pixels.pixels_flipped();
    let row = &pixels[80 * SIZE.width as usize * 4..][..SIZE.width as usize * 4];
    // The first pixel past each gridline of row 2.
    let edges: Vec<usize> = (0..SIZE.width as usize)
        .filter(|x| row[x * 4..x * 4 + 3] == [0xe1, 0xe4, 0xe8])
        .map(|x| x + 1)
        .collect();
    assert!(edges.len() > 10, "{edges:?}");
    for (col, x) in edges.into_iter().take(10).enumerate() {
        let name = |col: usize| format!("{}2", col_name(col as u32));
        rig.click(x as f64 - 1.0, 80.0, NONE);
        assert_eq!(rig.selected(), name(col), "left of {x}");
        rig.click(x as f64, 80.0, NONE);
        assert_eq!(rig.selected(), name(col + 1), "at {x}");
    }
}

#[test]
fn paging_moves_on_when_frozen_rows_fill_the_window() {
    let mut rig = Rig::new(Book::new());
    shape(&mut rig, |sheet| sheet.freeze = Some((60, 0)));
    rig.click(at(1.0, 2.0).0, at(1.0, 2.0).1, NONE);
    rig.key(Key::PageDown, NONE);
    assert_eq!(rig.selected(), "B4");
    rig.key(Key::PageUp, NONE);
    assert_eq!(rig.selected(), "B3");
}

#[test]
fn paging_passes_over_hidden_rows() {
    let mut rig = Rig::new(Book::new());
    shape(&mut rig, |sheet| {
        for row in 0..5 {
            sheet.rows.entry(row).or_default().hidden = true;
        }
    });
    rig.click(at(1.0, 2.0).0, at(1.0, 2.0).1, NONE);
    assert_eq!(rig.selected(), "B8");
    rig.key(Key::PageUp, NONE);
    assert_eq!(rig.selected(), "B6");
}

#[test]
fn a_row_too_thin_to_see_does_not_stop_paging() {
    let mut rig = Rig::new(Book::new());
    shape(&mut rig, |sheet| {
        sheet.rows.entry(0).or_default().size = Some(3e-7);
        sheet.rows.entry(206).or_default().hidden = true;
    });
    rig.book
        .borrow_mut()
        .run("selection.set", json!({"range": "A208"}));
    rig.key(Key::PageUp, NONE);
    let row = CellRef::parse(&rig.selected()).expect("one cell").row;
    assert!((150..206).contains(&row), "{row}");
}

/// Hiding every row or column leaves the headers of the other, which are the way back.
#[test]
fn headers_work_with_every_cell_hidden() {
    let picture = |rig: &mut Rig| {
        rig.pixels = Framebuffer::new(SIZE.width as u32, SIZE.height as u32);
        rig.frame();
        rig.pixels.pixels_flipped()
    };
    // The letters are drawn as they are with the rows shown.
    let mut rig = Rig::new(Book::new());
    let strip = |pixels: Vec<u8>| pixels[28 * SIZE.width as usize * 4..][..20 * 3600].to_vec();
    rig.key(Key::ArrowRight, NONE);
    let shown = strip(picture(&mut rig));
    shape(&mut rig, |sheet| sheet.default_row_height = 0.0);
    assert!(strip(picture(&mut rig)) == shown, "the column headers");

    let (e, _) = at(4.0, 0.0);
    rig.click(e, 35.0, NONE);
    assert_eq!(rig.selected(), "E:E");
    rig.press(e, 35.0, NONE);
    rig.app.on_mouse_move(at(6.0, 0.0).0, 35.0);
    rig.app.on_mouse_up(e, 35.0, MouseButton::Left, NONE);
    assert_eq!(rig.selected(), "E:G");

    shape(&mut rig, |sheet| {
        sheet.default_row_height = 20.0;
        sheet.default_col_width = 0.0;
    });
    rig.click(10.0, at(0.0, 2.0).1, NONE);
    assert_eq!(rig.selected(), "3:3");
    rig.click(10.0, 35.0, NONE);
    assert_eq!(rig.selected(), "A1:XFD1048576");
}

#[test]
fn a_press_past_the_last_row_selects_nothing() {
    let mut rig = Rig::new(Book::new());
    shape(&mut rig, |sheet| {
        for row in 0..10 {
            sheet.rows.entry(row).or_default().size = Some(20.0);
        }
        sheet.default_row_height = 0.0;
    });
    rig.click(at(2.0, 9.0).0, at(2.0, 9.0).1, NONE);
    assert_eq!(rig.selected(), "C10");
    rig.click(at(3.0, 12.0).0, at(3.0, 12.0).1, NONE);
    assert_eq!(rig.selected(), "C10");
}
