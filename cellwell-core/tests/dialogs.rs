//! The dialogs that leave the grid in use: finding, and picking cells for a field.

mod rig;

use agg_gui::{Key, Rect};
use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use cellwell_core::dialogs::Dialog;
use gridcraft_engine::model::{Color, PatternType};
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

/// Presses a tab of the open dialog, whose tabs share its width.
fn press_tab(rig: &mut Rig, index: usize) {
    let r = named(rig, "TabView").expect("the tabs");
    press_at(rig, r.x + r.width * (index as f64 + 0.5) / 6.0, r.y + 16.0);
}

#[test]
fn format_cells_changes_only_what_was_changed() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1234.5");
    rig.run("home.italic", serde_json::json!({"range": "A2"}));
    rig.drag(at(0.0, 0.0), at(0.0, 1.0));
    open(&mut rig, "home.formatCells");
    rig.type_text("#,##0.0");
    press_tab(&mut rig, 2);
    press_field(&mut rig, "Bold");
    press_button(&mut rig, "OK");
    assert!(!is_open(&rig), "{:?}", rig.book.borrow().message);
    assert_eq!(rig.text("A1"), "1,234.5");
    assert!(rig.style("A1").font.bold && rig.style("A2").font.bold);
    assert!(rig.style("A2").font.italic && !rig.style("A1").font.italic);
    rig.run("edit.undo", serde_json::json!({}));
    assert!(!rig.style("A1").font.bold && rig.text("A1") == "1234.5");
}

#[test]
fn a_colour_field_opens_the_palette_and_works_from_the_keyboard() {
    let mut rig = Rig::new(Book::new());
    // A plain colour, which a theme's has to take the place of.
    let plain = serde_json::json!({"color": "#123456"});
    rig.run("home.fillColor", plain);
    open(&mut rig, "home.formatCells");
    press_tab(&mut rig, 4);
    press_field(&mut rig, "Fill color");
    // From "No fill" down to the theme's row, and along it to the first accent.
    for key in [Key::ArrowDown, Key::ArrowDown] {
        rig.key(key, NONE);
    }
    for _ in 0..4 {
        rig.key(Key::ArrowRight, NONE);
    }
    rig.key(Key::Enter, NONE);
    press_button(&mut rig, "OK");
    assert!(!is_open(&rig));
    let fill = rig.style("A1").fill;
    assert_eq!(fill.fg, Color::Theme(4, 0));
    assert_eq!(fill.pattern, PatternType::Solid);
    rig.run("edit.undo", serde_json::json!({}));
    assert_eq!(rig.style("A1").fill.fg, Color::Rgb(0x123456), "in one step");
}

#[test]
fn a_line_and_its_colour_are_set_together() {
    let mut rig = Rig::new(Book::new());
    open(&mut rig, "home.formatCells");
    press_tab(&mut rig, 3);
    press_field(&mut rig, "Top");
    for key in [Key::ArrowDown, Key::ArrowDown, Key::Enter] {
        rig.key(key, NONE);
    }
    press_field(&mut rig, "Line color");
    for key in [Key::ArrowDown, Key::ArrowDown, Key::Enter] {
        rig.key(key, NONE);
    }
    press_button(&mut rig, "OK");
    let borders = rig.style("A1").borders;
    assert!(!borders.top.is_none());
    assert_eq!(borders.top.color, Color::Theme(0, 0));
    assert!(borders.left.is_none() && borders.left.color == Color::Auto);
}

#[test]
fn f4_turns_the_reference_in_a_field() {
    let mut rig = Rig::new(Book::new());
    pick(&mut rig, "data.goalSeek", serde_json::json!({}));
    let set = |rig: &Rig| match &rig.book.borrow().dialog {
        Some(cellwell_core::dialogs::Dialog::Form(open)) => open.params().unwrap()["set"].clone(),
        _ => panic!("no form"),
    };
    rig.type_text("B2");
    for turned in ["$B$2", "B$2", "$B2", "B2"] {
        rig.key(Key::F(4), NONE);
        assert_eq!(set(&rig), turned);
    }
}
