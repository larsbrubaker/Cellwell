//! The dialogs that leave the grid in use: finding, and picking cells for a field.

mod rig;

use agg_gui::{Key, Rect};
use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use cellwell_core::dialogs::Dialog;
use rig::*;

fn press(rig: &mut Rig, r: Rect) {
    press_at(rig, r.x + r.width / 2.0, r.y + r.height / 2.0);
}

fn press_button(rig: &mut Rig, label: &str) {
    let r = button(rig, label).unwrap_or_else(|| panic!("a button says {label}"));
    press(rig, r);
}

fn press_field(rig: &mut Rig, name: &str) {
    let r = named(rig, name).unwrap_or_else(|| panic!("a field is called {name}"));
    press(rig, r);
}

fn open(rig: &mut Rig, id: &str) {
    let invoke = Invoke::new(id, serde_json::json!({}));
    rig.book.borrow_mut().queue(invoke);
    rig.frame();
    rig.frame();
}

fn is_open(rig: &Rig) -> bool {
    matches!(rig.book.borrow().dialog, Some(Dialog::Form(_)))
}

fn fruit() -> Rig {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "apple");
    rig.set("A3", "pear");
    rig.set("B4", "pineapple");
    rig
}

#[test]
fn finding_goes_round_and_leaves_the_grid_in_use() {
    let mut rig = fruit();
    open(&mut rig, "edit.find");
    rig.type_text("apple");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.selected(), "B4");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.selected(), "A1", "from the end it begins again");
    // The grid can be used with the window open.
    let (x, y) = at(0.0, 2.0);
    rig.click(x, y, NONE);
    assert_eq!(rig.selected(), "A3");
    assert!(is_open(&rig));
    rig.type_text("plum");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A3"), "plum");
    rig.key(Key::Escape, NONE);
    assert!(!is_open(&rig));
}

#[test]
fn everything_found_is_listed_and_can_be_gone_to() {
    let mut rig = fruit();
    open(&mut rig, "edit.find");
    rig.type_text("apple");
    press_button(&mut rig, "Find All");
    let say = named(&mut rig, "Table").expect("the list");
    press_at(&mut rig, say.x + 30.0, say.y + 22.0 + 11.0);
    assert_eq!(rig.selected(), "B4");
    assert!(is_open(&rig));
}

#[test]
fn replacing_goes_one_at_a_time_or_all_at_once() {
    let mut rig = fruit();
    open(&mut rig, "edit.replace");
    rig.type_text("apple");
    press_field(&mut rig, "Replace with");
    rig.type_text("fig");
    press_button(&mut rig, "Replace");
    assert_eq!(rig.text("A1"), "fig");
    assert_eq!(rig.text("B4"), "pineapple");
    assert_eq!(rig.selected(), "B4", "on to the next");
    press_button(&mut rig, "Replace All");
    assert_eq!(rig.text("B4"), "pinefig");
    rig.run("edit.undo", serde_json::json!({}));
    assert_eq!(rig.text("B4"), "pineapple");
}

#[test]
fn cells_picked_on_the_grid_go_into_the_field_with_the_keyboard() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "2");
    rig.set("A2", "=A1*3");
    let (x, y) = at(0.0, 1.0);
    rig.click(x, y, NONE);
    open(&mut rig, "data.goalSeek");
    press_field(&mut rig, "To value");
    rig.type_text("30");
    press_field(&mut rig, "By changing cell");
    let (x, y) = at(0.0, 0.0);
    rig.click(x, y, NONE);
    assert!(is_open(&rig));
    // The keyboard is still in the dialog.
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A1"), "10");
    assert_eq!(rig.selected(), "A2", "what was selected before is again");
}

#[test]
fn a_field_for_several_ranges_takes_one_after_another() {
    let mut rig = Rig::new(Book::new());
    for (cell, value) in [("A1", "1"), ("A2", "2"), ("B1", "10"), ("B2", "20")] {
        rig.set(cell, value);
    }
    let (x, y) = at(0.0, 5.0);
    rig.click(x, y, NONE);
    open(&mut rig, "data.consolidate");
    press_field(&mut rig, "Ranges, as Sheet1!A1:B9, Sheet2!A1:B9");
    rig.drag(at(0.0, 0.0), at(0.0, 1.0));
    rig.drag(at(1.0, 0.0), at(1.0, 1.0));
    press_button(&mut rig, "OK");
    assert_eq!((rig.text("A6"), rig.text("A7")), ("11".into(), "22".into()));
}

#[test]
fn escape_gives_the_selection_back() {
    let mut rig = Rig::new(Book::new());
    rig.drag(at(0.0, 0.0), at(1.0, 1.0));
    open(&mut rig, "data.sort");
    let (x, y) = at(2.0, 8.0);
    rig.click(x, y, NONE);
    rig.double_click(x, y);
    assert!(rig.book.borrow().draft.is_none(), "no editing meanwhile");
    rig.key(Key::Escape, NONE);
    assert!(!is_open(&rig));
    assert_eq!(rig.selected(), "A1:B2");
}
