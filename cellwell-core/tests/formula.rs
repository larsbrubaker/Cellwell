//! Writing formulas: pointing at cells, completion, the formula bar and the Name Box.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::dialogs::Dialog;
use rig::*;
use serde_json::json;

const DOWN: Key = Key::ArrowDown;
const RIGHT: Key = Key::ArrowRight;

fn draft(rig: &Rig) -> String {
    let book = rig.book.borrow();
    let draft = book.draft.as_ref().expect("an open editor");
    draft.borrow().text.clone()
}

/// Numbers 1 to 4 down column A, with the cursor on C1.
fn numbers() -> Rig {
    let mut rig = Rig::new(Book::new());
    for row in 1..=4 {
        rig.set(&format!("A{row}"), &row.to_string());
    }
    let (x, y) = at(2.0, 0.0);
    rig.click(x, y, NONE);
    rig
}

#[test]
fn clicking_a_cell_puts_it_in_the_formula() {
    let mut rig = numbers();
    rig.type_text("=");
    let (x, y) = at(0.0, 1.0);
    rig.click(x, y, NONE);
    assert_eq!(draft(&rig), "=A2");
    // Clicking again changes the reference; an operator makes room for another.
    let (x, y) = at(0.0, 2.0);
    rig.click(x, y, NONE);
    assert_eq!(draft(&rig), "=A3");
    rig.type_text("*");
    rig.click(x, y, NONE);
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C1"), "9");
    assert_eq!(rig.selected(), "C2");
}

#[test]
fn dragging_over_cells_puts_the_range_in() {
    let mut rig = numbers();
    rig.type_text("=sum(");
    rig.drag(at(0.0, 0.0), at(0.0, 3.0));
    assert_eq!(draft(&rig), "=sum(A1:A4");
    rig.type_text(")");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C1"), "10");
}

#[test]
fn shift_stretches_control_adds_and_headers_take_the_line() {
    let mut rig = numbers();
    rig.type_text("=SUM(");
    let (x, y) = at(0.0, 0.0);
    rig.click(x, y, NONE);
    let (x, y) = at(0.0, 1.0);
    rig.click(x, y, SHIFT);
    assert_eq!(draft(&rig), "=SUM(A1:A2");
    let (x, y) = at(1.0, 3.0);
    rig.click(x, y, CTRL);
    assert_eq!(draft(&rig), "=SUM(A1:A2,B4");
    rig.click(at(0.0, 0.0).0, 40.0, NONE);
    assert_eq!(draft(&rig), "=SUM(A:A");
    rig.click(10.0, 60.0, NONE);
    assert_eq!(draft(&rig), "=SUM(1:1");
}

#[test]
fn a_click_where_no_reference_fits_enters_the_formula() {
    let mut rig = numbers();
    rig.type_text("=A1+5");
    let (x, y) = at(3.0, 3.0);
    rig.click(x, y, NONE);
    assert!(rig.book.borrow().draft.is_none());
    assert_eq!(rig.text("C1"), "6");
    assert_eq!(rig.selected(), "D4");
}

#[test]
fn the_arrows_point_too() {
    let mut rig = numbers();
    rig.type_text("=");
    rig.key(Key::ArrowLeft, NONE);
    rig.key(Key::ArrowLeft, NONE);
    assert_eq!(draft(&rig), "=A1");
    rig.key(DOWN, SHIFT);
    assert_eq!(draft(&rig), "=A1:A2");
    let far = agg_gui::Modifiers {
        shift: true,
        ..CTRL
    };
    rig.key(DOWN, far);
    assert_eq!(draft(&rig), "=A1:A4");
    // After something typed they start again from the cell being edited.
    rig.type_text("+");
    rig.key(DOWN, NONE);
    assert_eq!(draft(&rig), "=A1:A4+C2");
    // F2 gives them back to the caret.
    rig.type_text("+");
    rig.key(Key::F(2), NONE);
    rig.key(Key::ArrowLeft, NONE);
    assert_eq!(draft(&rig), "=A1:A4+C2+");
}

#[test]
fn f4_fixes_the_reference_at_the_caret() {
    let mut rig = numbers();
    rig.type_text("=A1");
    rig.key(Key::F(4), NONE);
    assert_eq!(draft(&rig), "=$A$1");
    rig.key(Key::F(4), NONE);
    assert_eq!(draft(&rig), "=A$1");
}

#[test]
fn cells_of_another_sheet_can_be_pointed_at() {
    let mut rig = numbers();
    rig.run("home.insertSheet", json!({"before": 1}));
    rig.set("B2", "41");
    rig.run("sheet.activate", json!({"sheet": 0}));
    let (x, y) = at(2.0, 0.0);
    rig.click(x, y, NONE);
    rig.type_text("=1+");
    let tabs = named(&mut rig, "TabStrip").expect("the tabs");
    let y = tabs.y + tabs.height / 2.0 - MENU;
    // The second tab: past the first, before the add button.
    let mut x = 40.0;
    while rig.book.borrow().key().sheet == 0 && x < 300.0 {
        rig.click(x, y, NONE);
        x += 10.0;
    }
    assert_eq!(rig.book.borrow().key().sheet, 1);
    assert_eq!(draft(&rig), "=1+", "the formula is still open");
    let (x, y) = at(1.0, 1.0);
    rig.click(x, y, NONE);
    assert_eq!(draft(&rig), "=1+Sheet2!B2");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.book.borrow().key().sheet, 0, "back where it was typed");
    assert_eq!(rig.text("C1"), "42");
}

#[test]
fn a_word_completes_to_a_function() {
    let mut rig = numbers();
    rig.type_text("=av");
    rig.key(Key::Tab, NONE);
    assert_eq!(draft(&rig), "=AVERAGE(");
    rig.drag(at(0.0, 0.0), at(0.0, 3.0));
    // The engine closes the bracket.
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C1"), "2.5");
}

#[test]
fn enter_takes_what_is_typed_not_the_list() {
    let mut rig = numbers();
    rig.run(
        "formulas.defineName",
        json!({"name": "a", "refersTo": "=Sheet1!$A$4"}),
    );
    rig.type_text("=a");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C1"), "4");
}

#[test]
fn a_refused_formula_stays_open() {
    let mut rig = numbers();
    rig.type_text("=1+*2");
    rig.key(Key::Enter, NONE);
    assert_eq!(draft(&rig), "=1+*2");
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.text("C1"), "");
}

#[test]
fn the_formula_bar_edits_the_cell() {
    let mut rig = numbers();
    rig.set("C1", "=A1+A2");
    // On the left edge of the text, then past its end.
    rig.click(200.0, 14.0, NONE);
    rig.key(Key::Char('-'), NONE);
    assert_eq!(draft(&rig), "-=A1+A2");
    rig.key(Key::Backspace, NONE);
    rig.click(500.0, 14.0, NONE);
    rig.type_text("+A3");
    // The green mark enters it and stays on the cell.
    rig.click(112.0 + 39.0, 14.0, NONE);
    assert_eq!(rig.text("C1"), "6");
    assert_eq!(rig.selected(), "C1");
    rig.click(500.0, 14.0, NONE);
    rig.type_text("+100");
    rig.click(112.0 + 13.0, 14.0, NONE);
    assert_eq!(rig.text("C1"), "6", "the cross gives it up");
}

#[test]
fn a_drag_in_the_formula_bar_selects_text() {
    let mut rig = numbers();
    rig.type_text("=A1+A2");
    rig.drag((500.0, 14.0), (190.0, 14.0));
    rig.type_text("7");
    assert_eq!(draft(&rig), "7");
}

#[test]
fn the_name_box_goes_to_places_and_names_them() {
    let mut rig = numbers();
    let name_box = (40.0, 14.0);
    rig.click(name_box.0, name_box.1, NONE);
    rig.type_text("b7:c9");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.selected(), "B7:C9");
    rig.click(name_box.0, name_box.1, NONE);
    rig.type_text("Costs");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.book.borrow().place_name(), "Costs");
    rig.key(RIGHT, NONE);
    assert_eq!(rig.book.borrow().place_name(), "C7");
    rig.click(name_box.0, name_box.1, NONE);
    rig.type_text("costs");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.selected(), "B7:C9");
    // Typing goes to the cell again.
    rig.type_text("5");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("B7"), "5");
    // Something that is neither is refused, and said.
    rig.click(name_box.0, name_box.1, NONE);
    rig.type_text("two words");
    rig.key(Key::Enter, NONE);
    assert!(rig.book.borrow().message.is_some());
}

#[test]
fn insert_function_starts_a_formula_or_adds_to_one() {
    let mut rig = numbers();
    let fx = (112.0 + 65.0, 14.0);
    rig.click(fx.0, fx.1, NONE);
    assert!(matches!(
        rig.book.borrow().dialog,
        Some(Dialog::Functions(_))
    ));
    rig.type_text("maxi");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert!(rig.book.borrow().dialog.is_none());
    let started = draft(&rig);
    assert!(started.starts_with("=") && started.ends_with('('));
    rig.key(Key::Escape, NONE);

    rig.type_text("=1+");
    rig.click(fx.0, fx.1, NONE);
    rig.type_text("sum");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(draft(&rig), "=1+SUM(");
    rig.drag(at(0.0, 0.0), at(0.0, 1.0));
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C1"), "4");
}

#[test]
fn a_composition_can_begin_on_a_cell() {
    let mut rig = numbers();
    assert!(rig.app.wants_ime());
    let place = rig.app.ime_cursor_area().expect("a place");
    assert!((place.x - 164.0).abs() < 2.0, "{place:?}");
    rig.app.on_ime_preedit("に", None);
    rig.frame();
    assert_eq!(draft(&rig), "に");
    rig.app.on_ime_preedit("にほん", None);
    rig.app.on_text_input("日本");
    rig.frame();
    assert_eq!(draft(&rig), "日本");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C1"), "日本");
}

fn typed(rig: &Rig) -> String {
    let book = rig.book.borrow();
    let draft = book.draft.as_ref().expect("still typing");
    draft.borrow().text.clone()
}

#[test]
fn f9_puts_a_value_in_the_place_of_a_part() {
    let mut rig = Rig::new(Book::new());
    for (cell, input) in [("A1", "2"), ("A2", "say \"x\"")] {
        rig.set(cell, input);
    }
    rig.run("selection.set", json!({"range": "C1"}));
    rig.type_text("=LEN(A2)*SUM(A1,3)");
    // The last ten characters are the sum.
    for _ in 0..9 {
        rig.key(Key::ArrowLeft, SHIFT);
    }
    rig.key(Key::F(9), NONE);
    assert_eq!(typed(&rig), "=LEN(A2)*5");
    rig.key(Key::F(9), NONE);
    assert_eq!(typed(&rig), "=LEN(A2)*5", "the part that is still selected");
    rig.key(Key::End, NONE);
    rig.key(Key::F(9), NONE);
    assert_eq!(typed(&rig), "=35");
    rig.key(Key::Escape, NONE);
    rig.type_text("=A1:A2");
    rig.key(Key::F(9), NONE);
    assert_eq!(typed(&rig), "={2;\"say \"\"x\"\"\"}");
}

#[test]
fn an_array_formula_is_entered_once_and_spills() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    rig.set("A2", "2");
    rig.run("selection.set", json!({"range": "C1:C2"}));
    rig.type_text("=A1:A2*2");
    let both = agg_gui::Modifiers {
        shift: true,
        ..CTRL
    };
    rig.key(Key::Enter, both);
    assert_eq!((rig.text("C1"), rig.text("C2")), ("2".into(), "4".into()));
}
