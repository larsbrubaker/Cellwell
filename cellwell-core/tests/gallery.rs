//! The styles as pictures to pick from.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use cellwell_core::dialogs::Dialog;
use rig::*;

/// As from a menu, with nothing given.
fn open(rig: &mut Rig, id: &str) {
    rig.book.borrow_mut().queue(Invoke::plain(id));
    rig.frame();
    rig.frame();
    let book = rig.book.borrow();
    let shown = matches!(book.dialog, Some(Dialog::Gallery(_)));
    assert!(shown, "{id}: {:?}", book.message);
}

fn table_style(rig: &Rig) -> String {
    rig.book.borrow().sheet().expect("a sheet").tables[0]
        .style
        .clone()
}

#[test]
fn a_cell_style_is_picked_with_the_keys() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "fine");
    let before = rig.style("A1").fill;
    open(&mut rig, "home.cellStyle");
    // The first key shows where the keyboard is: Normal, then Bad, then Good.
    for _ in 0..3 {
        rig.key(Key::ArrowRight, NONE);
    }
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert!(rig.book.borrow().dialog.is_none());
    assert_ne!(rig.style("A1").fill, before);
    assert_eq!(rig.text("A1"), "fine");
}

#[test]
fn the_keys_start_from_the_style_a_table_has() {
    let mut rig = Rig::new(Book::sample("sales").expect("a sample"));
    rig.run("selection.set", serde_json::json!({"range": "C5"}));
    rig.run(
        "table.style",
        serde_json::json!({"style": "TableStyleMedium2"}),
    );
    open(&mut rig, "table.style");
    rig.key(Key::ArrowRight, NONE);
    rig.key(Key::ArrowDown, NONE);
    rig.key(Key::ArrowRight, NONE);
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(
        table_style(&rig),
        "TableStyleMedium10",
        "a row down, and one on"
    );
}

#[test]
fn a_press_on_a_picture_picks_it_and_escape_picks_none() {
    let mut rig = Rig::new(Book::sample("sales").expect("a sample"));
    rig.run("selection.set", serde_json::json!({"range": "C5"}));
    let before = table_style(&rig);
    open(&mut rig, "table.style");
    rig.key(Key::ArrowRight, NONE);
    rig.key(Key::Escape, NONE);
    rig.frame();
    assert!(rig.book.borrow().dialog.is_none());
    assert_eq!(table_style(&rig), before);

    open(&mut rig, "table.style");
    // The middle of the window is on the fourth of seven, in some row.
    rig.click(SIZE.width / 2.0, SIZE.height / 2.0 - MENU, NONE);
    rig.frame();
    if rig.book.borrow().dialog.is_some() {
        // Between two rows.
        rig.click(SIZE.width / 2.0, SIZE.height / 2.0 - MENU + 14.0, NONE);
        rig.frame();
    }
    assert!(rig.book.borrow().dialog.is_none());
    assert_ne!(table_style(&rig), before);
}
