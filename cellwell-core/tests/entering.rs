//! What helps while entering: completing words, checkboxes, pasting with Enter, and the
//! formulas of spilled cells.

mod rig;

use agg_gui::{Key, Modifiers};
use cellwell_core::Book;
use rig::*;
use serde_json::json;

/// A column of names, with the cell under them selected.
fn names() -> Rig {
    let mut rig = Rig::new(Book::new());
    for (i, name) in ["Name", "North", "South", "East"].iter().enumerate() {
        rig.set(&format!("A{}", i + 1), name);
    }
    select(&mut rig, "A5");
    rig
}

fn select(rig: &mut Rig, range: &str) {
    rig.run("selection.set", json!({"range": range}));
    rig.frame();
}

fn draft(rig: &Rig) -> (String, usize, usize) {
    let book = rig.book.borrow();
    let state = book.draft.as_ref().expect("an open editor").borrow();
    (state.text.clone(), state.anchor, state.cursor)
}

#[test]
fn a_word_is_completed_from_its_column() {
    let mut rig = names();
    rig.type_text("no");
    assert_eq!(draft(&rig), ("north".into(), 2, 5), "the rest is selected");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A5"), "North", "as it is spelled above");

    // One letter is enough when nothing else begins with it.
    rig.type_text("s");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A6"), "South");
}

#[test]
fn a_completion_can_be_typed_over_or_taken_back() {
    let mut rig = names();
    rig.type_text("north");
    rig.type_text("ern");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A5"), "northern");
    rig.type_text("so");
    rig.key(Key::Backspace, NONE);
    assert_eq!(draft(&rig).0, "so");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A6"), "so");
    // Two entries begin like this.
    rig.type_text("n");
    assert_eq!(draft(&rig).0, "n");
}

#[test]
fn only_text_without_a_gap_is_offered() {
    let mut rig = names();
    select(&mut rig, "A6");
    rig.type_text("sou");
    assert_eq!(draft(&rig).0, "sou", "A5 is empty");
    rig.key(Key::Escape, NONE);
    rig.set("C1", "1234");
    select(&mut rig, "C2");
    rig.type_text("12");
    assert_eq!(draft(&rig).0, "12");
}

#[test]
fn a_cell_with_a_list_is_completed_from_it() {
    let mut rig = names();
    let list = json!({"range": "C1", "type": "list", "formula1": "red,green,grey"});
    rig.run("data.validation", list);
    select(&mut rig, "C1");
    rig.type_text("gre");
    assert_eq!(draft(&rig).0, "gre");
    rig.type_text("y");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C1"), "grey");
    select(&mut rig, "C1");
    rig.type_text("r");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C1"), "red");
}

#[test]
fn enter_pastes_what_is_outlined_once() {
    let mut rig = names();
    select(&mut rig, "C2");
    let plain = rig.pixels.pixels_flipped();
    select(&mut rig, "A2");
    rig.key(Key::Char('c'), CTRL);
    select(&mut rig, "C2");
    assert_ne!(plain, rig.pixels.pixels_flipped(), "A2 is outlined");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C2"), "North");
    assert_eq!(rig.selected(), "C2");
    rig.key(Key::Enter, NONE);
    assert_eq!((rig.selected(), rig.text("C3")), ("C3".into(), "".into()));
}

#[test]
fn a_change_ends_copying_but_the_clipboard_stays() {
    let mut rig = names();
    select(&mut rig, "A2");
    rig.key(Key::Char('c'), CTRL);
    select(&mut rig, "C1");
    rig.type_text("x");
    rig.key(Key::Enter, NONE);
    rig.key(Key::Enter, NONE);
    assert_eq!((rig.text("C2"), rig.selected()), ("".into(), "C3".into()));
    rig.key(Key::Char('v'), CTRL);
    assert_eq!(rig.text("C3"), "North");
}

#[test]
fn pasting_keeps_the_outline() {
    let mut rig = names();
    select(&mut rig, "A2");
    rig.key(Key::Char('c'), CTRL);
    for cell in ["C1", "C2"] {
        select(&mut rig, cell);
        rig.key(Key::Char('v'), CTRL);
    }
    select(&mut rig, "C3");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C3"), "North");
}

#[test]
fn checkboxes_are_ticked_by_a_press_or_space() {
    let mut rig = Rig::new(Book::new());
    rig.run("insert.checkbox", json!({"range": "B2:B4"}));
    select(&mut rig, "D1");
    let empty = rig.pixels.pixels_flipped();
    let (x, y) = at(1.0, 1.0);
    rig.click(x, y, NONE);
    assert_eq!(
        (rig.text("B2"), rig.selected()),
        ("TRUE".into(), "B2".into())
    );
    select(&mut rig, "D1");
    assert_ne!(empty, rig.pixels.pixels_flipped(), "the tick shows");
    // Beside the box a press only selects.
    let (x, y) = at(1.0, 2.0);
    rig.click(x - 25.0, y, NONE);
    assert_eq!(
        (rig.text("B3"), rig.selected()),
        ("FALSE".into(), "B3".into())
    );
    rig.key(Key::Char(' '), NONE);
    assert_eq!(rig.text("B3"), "TRUE");
    select(&mut rig, "B3:B4");
    rig.key(Key::Char(' '), NONE);
    assert_eq!(
        (rig.text("B3"), rig.text("B4")),
        ("FALSE".into(), "TRUE".into())
    );
    rig.key(Key::Char('z'), CTRL);
    assert_eq!(
        (rig.text("B3"), rig.text("B4")),
        ("TRUE".into(), "FALSE".into())
    );
}

#[test]
fn a_spilled_cell_names_the_formula_it_comes_from() {
    let mut rig = Rig::new(Book::new());
    rig.set("B1", "=SEQUENCE(3)");
    let formula = |rig: &Rig, cell: &str| {
        let cell = gridcraft_engine::core::CellRef::parse(cell).unwrap();
        rig.book.borrow().spilled_formula(cell)
    };
    assert_eq!(formula(&rig, "B3").as_deref(), Some("=SEQUENCE(3)"));
    assert_eq!(formula(&rig, "B1"), None, "it has it itself");
    assert_eq!(formula(&rig, "B4"), None);
}

#[test]
fn a_sign_begins_a_formula_to_point_in() {
    let mut rig = names();
    rig.type_text("+");
    rig.key(Key::ArrowUp, NONE);
    rig.type_text("*2");
    assert_eq!(draft(&rig).0, "+A4*2");
    rig.key(Key::Escape, NONE);
    // After a number the arrows leave the cell.
    rig.type_text("-5");
    rig.key(Key::ArrowRight, NONE);
    assert_eq!((rig.text("A5"), rig.selected()), ("-5".into(), "B5".into()));
}

#[test]
fn a_tab_dragged_with_ctrl_leaves_a_copy() {
    let mut rig = names();
    rig.run("home.insertSheet", json!({}));
    rig.frame();
    let y = SIZE.height - MENU - 12.0;
    rig.drag_with((30.0, y), (150.0, y), CTRL);
    rig.frame();
    let sheets = rig.sheets();
    assert_eq!(sheets.len(), 3);
    assert_eq!(
        (sheets[0].as_str(), sheets[2].as_str()),
        ("Sheet1", "Sheet1 (2)")
    );
}

#[test]
fn a_mac_has_keys_of_its_own() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let mut rig = names();
    select(&mut rig, "A1");
    let keys = Modifiers {
        meta: true,
        shift: true,
        ..NONE
    };
    rig.key(Key::Char('f'), keys);
    assert!(rig.book.borrow().sheet().unwrap().autofilter.is_some());
}
