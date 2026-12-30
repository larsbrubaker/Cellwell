//! Function Arguments: a field for each argument of a call.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::dialogs::Dialog;
use rig::*;
use serde_json::json;

fn title(rig: &Rig) -> Option<&'static str> {
    match &rig.book.borrow().dialog {
        Some(Dialog::Form(open)) => Some(open.form.title),
        _ => None,
    }
}

fn args(rig: &Rig) -> serde_json::Value {
    match &rig.book.borrow().dialog {
        Some(Dialog::Form(open)) => open.params().unwrap()["args"].clone(),
        _ => panic!("no fields"),
    }
}

fn numbers() -> Rig {
    let mut rig = Rig::new(Book::new());
    for (cell, n) in [("A1", "1"), ("A2", "2"), ("A3", "3")] {
        rig.set(cell, n);
    }
    rig
}

fn formula(rig: &Rig, cell: &str) -> String {
    let at = gridcraft_engine::core::CellRef::parse(cell).unwrap();
    rig.book.borrow().edit_text(at)
}

#[test]
fn the_call_at_the_caret_is_filled_in_with_cells_picked_on_the_sheet() {
    let mut rig = numbers();
    rig.run("selection.set", json!({"range": "C1"}));
    rig.type_text("=1+SUM(");
    rig.key(Key::F(3), SHIFT);
    rig.frame();
    assert_eq!(title(&rig), Some("SUM Arguments"));
    assert!(rig.book.borrow().draft.is_none(), "the fields have it now");
    rig.drag(at(0.0, 0.0), at(0.0, 2.0));
    assert_eq!(args(&rig), json!(["A1:A3"]));
    press_button(&mut rig, "OK");
    assert_eq!(formula(&rig, "C1"), "=1+SUM(A1:A3)");
    assert_eq!(rig.text("C1"), "7");
    assert_eq!(rig.selected(), "C1");
}

#[test]
fn a_formula_there_is_changed_in_its_place() {
    let mut rig = numbers();
    rig.set("C1", "=IF(A1>5,\"yes\",)&\"!\"");
    rig.run("selection.set", json!({"range": "C1"}));
    rig.key(Key::F(3), SHIFT);
    rig.frame();
    assert_eq!(title(&rig), Some("IF Arguments"));
    // The keyboard is in the first field, all of it selected.
    rig.type_text("A3>2");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(formula(&rig, "C1"), "=IF(A3>2,\"yes\",)&\"!\"");
    assert_eq!(rig.text("C1"), "yes!");
}

#[test]
fn giving_up_goes_back_to_what_was_typed() {
    let mut rig = numbers();
    rig.run("selection.set", json!({"range": "C1"}));
    rig.type_text("=ROUND(A1,");
    rig.key(Key::F(3), SHIFT);
    rig.frame();
    assert!(title(&rig).is_some());
    rig.key(Key::Escape, NONE);
    rig.frame();
    let typed = rig
        .book
        .borrow()
        .draft
        .as_ref()
        .map(|d| d.borrow().text.clone());
    assert_eq!(typed.as_deref(), Some("=ROUND(A1,"));
    rig.type_text("1)");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C1"), "1");
}

#[test]
fn a_function_from_the_list_can_be_filled_in_at_once() {
    let mut rig = numbers();
    rig.run("selection.set", json!({"range": "C1"}));
    pick(&mut rig, "formulas.insertFunction", json!({}));
    rig.type_text("average");
    rig.frame();
    press_button(&mut rig, "Fill In Arguments…");
    rig.frame();
    let opened = title(&rig).expect("fields");
    assert!(opened.starts_with("AVERAGE"), "{opened}");
    rig.drag(at(0.0, 0.0), at(0.0, 2.0));
    press_button(&mut rig, "OK");
    assert_eq!(rig.text("C1"), "2");
}

#[test]
fn enter_leaves_a_merged_cell_from_its_first_column() {
    let mut rig = Rig::new(Book::new());
    rig.run("home.mergeCells", json!({"range": "B2:D4"}));
    let (x, y) = at(3.0, 3.0);
    rig.click(x, y, NONE);
    rig.type_text("new");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("B2"), "new");
    assert_eq!(rig.selected(), "B5");
}

#[test]
fn f3_puts_a_name_in_the_formula_being_typed() {
    let mut rig = numbers();
    rig.run(
        "formulas.defineName",
        json!({"name": "Rate", "refersTo": "=Sheet1!$A$3"}),
    );
    rig.run("selection.set", json!({"range": "C1"}));
    rig.type_text("=2*");
    rig.key(Key::F(3), NONE);
    rig.frame();
    assert!(rig.book.borrow().dialog.is_some());
    rig.key(Key::Enter, NONE);
    rig.frame();
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C1"), "6");
}
