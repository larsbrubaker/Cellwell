//! Drags with the right button, which ask what to do; the menu of the sums; and a table's
//! headings in the column headers.

mod rig;

use agg_gui::{Key, MouseButton, Size};
use cellwell_core::Book;
use cellwell_core::dialogs::Dialog;
use rig::*;
use serde_json::json;

fn select(rig: &mut Rig, range: &str) {
    rig.run("selection.set", json!({"range": range}));
    rig.frame();
}

/// Picks the open menu's row with this number, from 1, not counting lines.
fn pick_row(rig: &mut Rig, row: usize) {
    for _ in 0..row {
        rig.key(Key::ArrowDown, NONE);
    }
    rig.key(Key::Enter, NONE);
    rig.frame();
}

/// The fill handle of the cell at a column and a row.
fn handle(col: f64, row: f64) -> (f64, f64) {
    let (x, y) = at(col, row);
    (x + 31.0, y + 9.0)
}

#[test]
fn a_right_drag_of_the_handle_asks_how_to_fill() {
    // Copy Cells, then Fill Series.
    for (row, last) in [(1, "1"), (2, "4")] {
        let mut rig = Rig::new(Book::new());
        rig.set("A1", "1");
        select(&mut rig, "A1");
        rig.right_drag(handle(0.0, 0.0), at(0.0, 3.0));
        assert_eq!(rig.text("A4"), "", "nothing before it is picked");
        assert!(rig.grid().menu_is_open());
        pick_row(&mut rig, row);
        assert_eq!(rig.text("A4"), last);
    }
}

#[test]
fn dates_can_be_filled_by_month() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "2026-01-31");
    select(&mut rig, "A1");
    rig.right_drag(handle(0.0, 0.0), at(0.0, 2.0));
    // Copy, series, formatting, values, days, weekdays, months.
    pick_row(&mut rig, 7);
    let month = |rig: &Rig, cell: &str| {
        let text = rig.text(cell);
        assert!(!text.is_empty(), "{cell} is empty");
        text
    };
    assert!(month(&rig, "A2").contains("28"), "{}", rig.text("A2"));
    assert!(month(&rig, "A3").contains("31"), "{}", rig.text("A3"));
}

#[test]
fn a_right_drag_of_the_border_asks_whether_to_copy() {
    // Move, copy, values only, link.
    for (row, stays, there) in [
        (1, "", "=1+1"),
        (2, "2", "=1+1"),
        (3, "2", "2"),
        (5, "2", "="),
    ] {
        let mut rig = Rig::new(Book::new());
        rig.set("B2", "=1+1");
        select(&mut rig, "B2");
        let (x, y) = at(1.0, 1.0);
        rig.right_drag((x, y - 10.0), at(3.0, 4.0));
        pick_row(&mut rig, row);
        assert_eq!(
            (rig.text("B2").as_str(), rig.text("D5").as_str()),
            (stays, "2"),
            "row {row}"
        );
        let cell = gridcraft_engine::core::CellRef::parse("D5").unwrap();
        let text = rig.book.borrow().edit_text(cell);
        assert!(text.starts_with(there), "row {row}: {text}");
    }
}

#[test]
fn a_right_click_on_the_border_is_a_plain_one() {
    let mut rig = Rig::new(Book::new());
    select(&mut rig, "B2");
    let (x, y) = at(1.0, 1.0);
    rig.right_click(x, y - 10.0);
    assert!(rig.grid().menu_is_open());
    rig.key(Key::Escape, NONE);
    // And Escape gives a drag up.
    rig.set("B2", "5");
    rig.move_to(x, y - 10.0);
    rig.app
        .on_mouse_down(x, y - 10.0 + MENU, MouseButton::Right, NONE);
    rig.move_to(x + 200.0, y + 60.0);
    rig.key(Key::Escape, NONE);
    rig.app
        .on_mouse_up(x + 200.0, y + 60.0 + MENU, MouseButton::Right, NONE);
    rig.frame();
    assert_eq!(rig.text("B2"), "5");
    assert!(!rig.grid().menu_is_open());
}

#[test]
fn the_sums_are_picked_from_their_menu() {
    let mut rig = Rig::sized(Book::sample("sales").unwrap(), Size::new(1400.0, 700.0));
    let shown = |rig: &Rig| rig.book.borrow().session.prefs.status_bar;
    assert!(!shown(&rig).maximum);
    let strip = 700.0 - MENU - 12.0;
    rig.right_click(1200.0, strip);
    // Average, Count, Count of numbers, Smallest, Largest.
    pick_row(&mut rig, 5);
    assert!(shown(&rig).maximum && shown(&rig).sum);
}

/// A table of 200 rows under "Name" and "Amount" in B2, with the active cell in it.
fn table() -> Rig {
    let mut rig = Rig::new(Book::new());
    rig.set("B2", "Name");
    rig.set("C2", "Amount");
    rig.run("range.fill", json!({"range": "B3:C200", "input": "4"}));
    rig.run("insert.table", json!({"range": "B2:C200"}));
    select(&mut rig, "B3");
    rig
}

#[test]
fn a_tables_headings_stay_when_its_header_is_scrolled_away() {
    let mut rig = table();
    let (x, _) = at(1.0, 0.0);
    // The button at the right of column B's header.
    let button = (x + 32.0 - 12.0, 39.0);
    rig.click(button.0, button.1, NONE);
    assert!(rig.book.borrow().dialog.is_none(), "its own header is seen");
    assert_eq!(rig.selected(), "B:B");

    select(&mut rig, "B3");
    rig.app.on_mouse_wheel(300.0, 300.0, -10.0);
    rig.frame();
    rig.click(button.0, button.1, NONE);
    rig.frame();
    let header = match &rig.book.borrow().dialog {
        Some(Dialog::Filter(open)) => open.header.a1(),
        _ => String::new(),
    };
    assert_eq!(header, "B2");
    rig.key(Key::Escape, NONE);

    // The rest of the header still selects the column; outside the table there are letters.
    rig.click(x - 20.0, 39.0, NONE);
    assert_eq!(rig.selected(), "B:B");
    let picture = |rig: &mut Rig, cell: &str| {
        select(rig, cell);
        rig.frame();
        let wide = rig.pixels.width() as usize;
        let pixels = rig.pixels.pixels_flipped();
        // Column C's header, which is not lit in either.
        let rows = (30..48).map(|y| y + MENU as usize);
        let row = |y: usize| pixels[(y * wide + 166) * 4..(y * wide + 226) * 4].to_vec();
        rows.flat_map(row).collect::<Vec<u8>>()
    };
    rig.run("selection.set", json!({"range": "B150"}));
    let named = picture(&mut rig, "B150");
    assert_ne!(named, picture(&mut rig, "E150"));
    assert_eq!(named, picture(&mut rig, "B150"));
}
