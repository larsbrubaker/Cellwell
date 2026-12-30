//! Changing the sheet with the pointer: resizing, filling, moving, the menus a right click opens,
//! and the sheet tabs.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::dialogs::Dialog;
use rig::*;
use serde_json::json;

/// On the edge after column `col` in the header.
fn col_edge(col: f64) -> (f64, f64) {
    (36.0 + 64.0 * (col + 1.0) - 1.0, 40.0)
}

/// The fill handle of a selection ending at this cell.
fn handle(col: f64, row: f64) -> (f64, f64) {
    let (x, y) = at(col, row);
    (x + 31.0, y + 9.0)
}

fn modal(rig: &Rig) -> bool {
    agg_gui::widget::active_modal_path(rig.app.root()).is_some()
}

#[test]
fn dragging_a_header_edge_resizes_that_line() {
    let mut rig = Rig::new(Book::new());
    let (x, y) = col_edge(1.0);
    rig.drag((x, y), (x + 40.0, y));
    assert_eq!(rig.width(1), 104.0);
    assert_eq!((rig.width(0), rig.width(2)), (64.0, 64.0));
    assert_eq!(rig.selected(), "A1", "the header is not picked");
    // From just past the edge, in the next header, it is the same edge.
    let (x, y) = (x + 40.0 + 3.0, y);
    rig.drag((x, y), (x - 40.0, y));
    assert_eq!(rig.width(1), 64.0);

    rig.drag((10.0, 69.0), (10.0, 99.0));
    assert_eq!(rig.row_height(0), 50.0);
    rig.key(Key::Char('z'), CTRL);
    assert_eq!(rig.row_height(0), 20.0, "one undo step");
}

#[test]
fn escape_and_a_press_without_a_drag_change_nothing() {
    let mut rig = Rig::new(Book::new());
    let (x, y) = col_edge(0.0);
    rig.press(x, y, NONE);
    rig.move_to(x + 50.0, y);
    rig.key(Key::Escape, NONE);
    rig.release(x + 50.0, y);
    rig.frame();
    rig.click(x, y, NONE);
    assert_eq!(rig.width(0), 64.0);
    assert!(!rig.dirty());
}

#[test]
fn every_selected_column_takes_the_new_width() {
    let mut rig = Rig::new(Book::new());
    rig.run("selection.set", json!({"range": "B:D"}));
    let (x, y) = col_edge(2.0);
    rig.drag((x, y), (x - 24.0, y));
    let widths: Vec<f32> = (0..5).map(|c| rig.width(c)).collect();
    assert_eq!(widths, [64.0, 40.0, 40.0, 40.0, 64.0]);
}

#[test]
fn a_column_dragged_shut_is_hidden_and_a_double_click_fits_one() {
    let mut rig = Rig::new(Book::new());
    let (x, y) = col_edge(1.0);
    rig.drag((x, y), (x - 200.0, y));
    assert_eq!(rig.width(1), 0.0);
    assert!(rig.width(0) == 64.0);

    let mut rig = Rig::new(Book::new());
    rig.set("A1", "a rather long piece of text in one cell");
    let (x, y) = col_edge(0.0);
    rig.double_click(x, y);
    assert!(rig.width(0) > 150.0, "{}", rig.width(0));
}

#[test]
fn the_fill_handle_continues_a_series() {
    let mut rig = Rig::new(Book::new());
    rig.set("B1", "1");
    rig.set("B2", "3");
    rig.run("selection.set", json!({"range": "B1:B2"}));
    rig.drag(handle(1.0, 1.0), at(1.0, 5.0));
    let filled: Vec<String> = ["B3", "B4", "B5", "B6"].map(|c| rig.text(c)).to_vec();
    assert_eq!(filled, ["5", "7", "9", "11"]);
    assert_eq!(rig.text("B7"), "");
    assert_eq!(rig.selected(), "B1:B6");
}

#[test]
fn a_double_click_on_the_handle_fills_beside_the_data() {
    let mut rig = Rig::new(Book::new());
    for row in 1..=30 {
        rig.set(&format!("A{row}"), "x");
    }
    rig.set("B1", "=ROW()");
    rig.run("selection.set", json!({"range": "B1"}));
    let (x, y) = handle(1.0, 0.0);
    rig.double_click(x, y);
    assert_eq!(rig.text("B30"), "30");
    assert_eq!(rig.text("B31"), "");
}

#[test]
fn dragging_the_border_moves_cells_and_asks_before_replacing() {
    let mut rig = Rig::new(Book::new());
    rig.set("B2", "moved");
    rig.set("D5", "kept");
    rig.run("selection.set", json!({"range": "B2"}));
    // The top edge of B2.
    let edge = |col: f64, row: f64| (at(col, row).0, at(col, row).1 - 10.0);
    rig.drag(edge(1.0, 1.0), at(2.0, 3.0));
    assert_eq!(
        (rig.text("C4"), rig.text("B2")),
        ("moved".into(), "".into())
    );
    assert_eq!(rig.selected(), "C4");

    rig.drag(edge(2.0, 3.0), at(3.0, 4.0));
    assert!(matches!(
        rig.book.borrow().dialog,
        Some(Dialog::Confirm { .. })
    ));
    assert_eq!(rig.text("D5"), "kept");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(
        (rig.text("D5"), rig.text("C4")),
        ("moved".into(), "".into())
    );
}

/// The border and the handle lie over cells, which a plain click there still picks.
#[test]
fn a_click_on_the_border_picks_the_cell() {
    let mut rig = Rig::new(Book::new());
    rig.run("selection.set", json!({"range": "B2:C4"}));
    let (x, y) = at(1.0, 2.0);
    rig.click(x - 31.0, y, NONE);
    assert_eq!(rig.selected(), "B3");

    // Beside the handle, in the next cell.
    rig.run("selection.set", json!({"range": "B2:C4"}));
    let (x, y) = handle(2.0, 3.0);
    rig.click(x + 5.0, y, NONE);
    assert_eq!(rig.selected(), "D4");
    assert!(!rig.dirty());
}

#[test]
fn a_right_click_picks_the_cell_and_opens_its_menu() {
    let mut rig = Rig::new(Book::new());
    let (x, y) = at(2.0, 2.0);
    rig.right_click(x, y);
    assert_eq!(rig.selected(), "C3");
    assert!(modal(&rig));
    // A press elsewhere closes it, and does nothing else.
    let (x, y) = at(0.0, 0.0);
    rig.click(x, y, NONE);
    assert!(!modal(&rig));
    assert_eq!(rig.selected(), "C3");

    // Inside a selection, the menu is for all of it.
    rig.run("selection.set", json!({"range": "B2:D4"}));
    let (x, y) = at(2.0, 2.0);
    rig.right_click(x, y);
    assert_eq!(rig.selected(), "B2:D4");
    rig.key(Key::Escape, NONE);
    assert!(!modal(&rig));
}

#[test]
fn the_header_menu_acts_on_the_whole_column() {
    let mut rig = Rig::new(Book::new());
    rig.set("B1", "b");
    rig.right_click(at(1.0, 0.0).0, 40.0);
    assert_eq!(rig.selected(), "B:B");
    // Cut and Copy, then Insert: with nothing copied, Paste is off and passed over.
    for _ in 0..3 {
        rig.key(Key::ArrowDown, NONE);
    }
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!((rig.text("B1"), rig.text("C1")), ("".into(), "b".into()));
}

#[test]
fn command_and_the_wheel_zoom() {
    let mut rig = Rig::new(Book::new());
    rig.app
        .on_mouse_wheel_xy_mods(400.0, 300.0 + MENU, 0.0, 2.0, CTRL);
    rig.frame();
    let zoom = |rig: &Rig| rig.book.borrow().sheet().expect("a sheet").zoom;
    assert_eq!(zoom(&rig), 120);
    // The minus at the right end of the strip below.
    rig.click(SIZE.width - 85.0, 590.0, NONE);
    rig.frame();
    assert_eq!(zoom(&rig), 110);
}

#[test]
fn sheets_are_added_moved_and_renamed_at_their_tabs() {
    let mut rig = Rig::new(Book::new());
    rig.run("home.insertSheet", json!({"name": "Two"}));
    rig.run("home.insertSheet", json!({"name": "Three"}));
    rig.run("sheet.activate", json!({"sheet": "Sheet1"}));
    let first = rig.sheets();
    assert_eq!(first.len(), 3);

    // The first tab, dragged past the last.
    rig.drag((20.0, 590.0), (400.0, 590.0));
    rig.frame();
    let moved = [first[1].clone(), first[2].clone(), first[0].clone()];
    assert_eq!(rig.sheets(), moved);
    rig.drag((20.0, 590.0), (22.0, 590.0));
    assert_eq!(rig.sheets(), moved, "a click moves nothing");

    rig.double_click(20.0, 590.0);
    rig.frame();
    rig.type_text("Renamed");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(rig.sheets()[0], "Renamed");
}

#[test]
fn the_end_of_the_frozen_rows_and_columns_is_dragged() {
    let mut rig = Rig::new(Book::large(500));
    rig.run("view.freezePanes", json!({"cell": "B2"}));
    rig.frame();
    let frozen = |rig: &Rig| rig.book.borrow().sheet().unwrap().freeze;
    // Where a row starts and a column does, on the default sizes from the first.
    let row = |r: f64| 50.0 + 20.0 * r;
    let first = f64::from(rig.width(0));
    let col = |c: f64| 36.0 + if c < 1.0 { first * c } else { first };
    rig.drag((300.0, row(1.0)), (300.0, row(4.0) + 4.0));
    assert_eq!(frozen(&rig), Some((4, 1)));
    // One undo takes it back.
    rig.key(Key::Char('z'), CTRL);
    assert_eq!(frozen(&rig), Some((1, 1)));
    // Scrolled, it goes to the row that is seen there, and that one stays in view.
    rig.app.on_mouse_wheel(400.0, 300.0 + MENU, -10.0);
    rig.frame();
    rig.drag((col(1.0), 400.0), (col(0.0) + 3.0, 400.0));
    assert_eq!(frozen(&rig), Some((1, 0)));
    rig.drag((300.0, row(1.0)), (300.0, row(2.0)));
    assert_eq!(frozen(&rig), Some((22, 0)));
    assert_eq!(rig.grid().scroll().1, 0.0);
    // Escape leaves it, and a plain click selects the cell there.
    rig.press(300.0, row(22.0), NONE);
    rig.move_to(300.0, row(10.0));
    rig.key(Key::Escape, NONE);
    rig.release(300.0, row(10.0));
    assert_eq!(frozen(&rig), Some((22, 0)));
    rig.click(300.0, row(22.0) - 2.0, NONE);
    assert!(rig.selected().ends_with("22"), "{}", rig.selected());
    // At the start of the sheet, nothing is frozen any more. Taken beside the selected cell, whose
    // border would be taken before the line.
    rig.drag((500.0, row(22.0)), (500.0, row(0.0) + 3.0));
    assert_eq!(frozen(&rig), None);
}
