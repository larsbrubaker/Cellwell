//! A sheet whose columns run from right to left: Page Layout > Sheet Right-to-Left.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use rig::*;
use serde_json::json;

fn mirrored() -> Rig {
    let mut rig = Rig::new(Book::new());
    rig.run("view.rightToLeft", json!({"on": true}));
    rig.frame();
    rig
}

/// The middle of a cell, as [`at`] has it, on the other side.
fn there(col: f64, row: f64) -> (f64, f64) {
    let (x, y) = at(col, row);
    (SIZE.width - x, y)
}

#[test]
fn the_first_column_is_at_the_right_and_the_keys_follow_the_screen() {
    let mut rig = mirrored();
    let (x, y) = there(2.0, 1.0);
    rig.click(x, y, NONE);
    assert_eq!(rig.selected(), "C2");
    rig.key(Key::ArrowLeft, NONE);
    assert_eq!(rig.selected(), "D2");
    rig.key(Key::ArrowRight, SHIFT);
    assert_eq!(rig.selected(), "C2:D2");
    rig.key(Key::Tab, NONE);
    let tabbed = rig.book.borrow().selection().active;
    assert!(tabbed.col >= 2, "Tab goes on along the columns");
    // Rows by their names, which are at the right too.
    rig.click(SIZE.width - 10.0, there(0.0, 4.0).1, NONE);
    assert_eq!(rig.selected(), "5:5");
    // Cells are dragged over from right to left.
    rig.drag(there(0.0, 0.0), there(2.0, 2.0));
    assert_eq!(rig.selected(), "A1:C3");
}

#[test]
fn it_scrolls_to_the_left() {
    let mut rig = mirrored();
    rig.set("Z1", "far");
    rig.app.on_mouse_wheel_xy(400.0, 300.0 + MENU, 3.0, 0.0);
    rig.frame();
    let far = rig.grid().scroll().0;
    assert!(far > 0.0, "a wheel to the left goes on along the columns");
    // The bar's thumb starts at the right end and goes left.
    rig.app.on_mouse_wheel_xy(400.0, 300.0 + MENU, -30.0, 0.0);
    rig.frame();
    assert_eq!(rig.grid().scroll().0, 0.0);
    let bar = named(&mut rig, "Grid").expect("the grid");
    let y = bar.y + bar.height - 7.0 - MENU;
    rig.drag((SIZE.width - 80.0, y), (SIZE.width - 300.0, y));
    assert!(rig.grid().scroll().0 > 0.0);
    // Dragged past the left edge, more columns come.
    rig.run("selection.set", json!({"range": "A1"}));
    let before = rig.grid().scroll().0;
    let (x, y) = (300.0, 200.0);
    rig.press(x, y, NONE);
    rig.move_to(-40.0, y);
    rig.frame();
    rig.frame();
    assert!(rig.grid().scroll().0 > before);
    rig.release(-40.0, y);
}

#[test]
fn columns_are_sized_filled_and_frozen_from_the_other_side() {
    let mut rig = mirrored();
    // The far edge of column B is its left one.
    let edge = SIZE.width - (36.0 + 128.0) + 1.0;
    rig.drag((edge, 40.0), (edge - 30.0, 40.0));
    assert_eq!((rig.width(1), rig.width(0)), (94.0, 64.0));
    rig.set("A1", "1");
    rig.set("A2", "2");
    rig.run("selection.set", json!({"range": "A1:A2"}));
    rig.frame();
    // The handle is at the bottom left corner.
    let (x, y) = (SIZE.width - 36.0 - 64.0, 50.0 + 40.0 - 1.0);
    rig.drag((x, y), (x + 30.0, y + 60.0));
    assert_eq!(rig.text("A5"), "5");
    rig.run("view.freezePanes", json!({"cell": "B1"}));
    rig.frame();
    rig.drag((x, 400.0), (x - 94.0, 400.0));
    assert_eq!(rig.book.borrow().sheet().unwrap().freeze, Some((0, 2)));
}

#[test]
fn an_object_is_moved_the_way_the_pointer_goes() {
    let mut rig = mirrored();
    rig.set("A1", "1");
    rig.set("A2", "2");
    rig.run(
        "insert.shape",
        json!({"kind": "rect", "at": "C3", "width": 100, "height": 60}),
    );
    rig.frame();
    let place = |rig: &Rig| {
        let book = rig.book.borrow();
        let shape = &book.sheet().unwrap().shapes[0];
        64.0 * f64::from(shape.anchor.cell.col) + f64::from(shape.anchor.dx)
    };
    assert_eq!(place(&rig), 128.0);
    // It begins at its right side.
    let (x, y) = (SIZE.width - 36.0 - 128.0 - 50.0, 50.0 + 40.0 + 30.0);
    rig.drag((x, y), (x - 40.0, y));
    assert_eq!(place(&rig), 168.0);
    rig.key(Key::ArrowRight, NONE);
    assert_eq!(place(&rig), 167.0);
}
