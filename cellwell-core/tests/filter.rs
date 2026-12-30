//! Filter buttons and what they open, and the lists of cells whose values come from one.

mod rig;

use agg_gui::{Key, Modifiers};
use cellwell_core::Book;
use cellwell_core::dialogs::Dialog;
use rig::*;
use serde_json::json;

const ALT: Modifiers = Modifiers { alt: true, ..NONE };

/// Fruit and amounts below headers, filtered.
fn fruit() -> Rig {
    let mut rig = Rig::new(Book::new());
    let rows = [
        ("Fruit", "Count"),
        ("apple", "5"),
        ("pear", "3"),
        ("apple", "9"),
        ("plum", "1"),
    ];
    for (i, (a, b)) in rows.into_iter().enumerate() {
        rig.set(&format!("A{}", i + 1), a);
        rig.set(&format!("B{}", i + 1), b);
    }
    rig.run("selection.set", json!({"range": "A1"}));
    rig.run("data.filter", json!({}));
    rig.frame();
    rig
}

/// Presses the button at the right end of a cell.
fn press_cell_button(rig: &mut Rig, col: f64, row: f64) {
    let (x, y) = at(col, row);
    press_at(rig, x + 22.0, y + MENU);
}

fn hidden(rig: &Rig) -> Vec<u32> {
    let book = rig.book.borrow();
    let sheet = book.sheet().expect("a sheet");
    (0..8)
        .filter(|r| sheet.is_row_hidden(*r))
        .map(|r| r + 1)
        .collect()
}

fn labels(rig: &Rig) -> Vec<(String, bool)> {
    match &rig.book.borrow().dialog {
        Some(Dialog::Filter(open)) => open.list.items.borrow().clone(),
        Some(Dialog::List(open)) => open.list.items.borrow().clone(),
        _ => panic!("a list is open: {:?}", rig.book.borrow().message),
    }
}

#[test]
fn a_filter_button_offers_the_values_and_hides_what_is_cleared() {
    let mut rig = fruit();
    press_cell_button(&mut rig, 0.0, 0.0);
    let names: Vec<String> = labels(&rig).into_iter().map(|l| l.0).collect();
    assert_eq!(names, ["apple", "pear", "plum"]);
    // The first row of the list is under the search field and Select all.
    let table = named(&mut rig, "Table").expect("the list");
    press_at(&mut rig, table.x + 14.0, table.y + 12.0);
    assert_eq!(labels(&rig)[0], ("apple".into(), false));
    press_button(&mut rig, "OK");
    assert_eq!(hidden(&rig), [2, 4]);
    // The button says so, and the panel can show them all again.
    press_cell_button(&mut rig, 0.0, 0.0);
    assert!(!labels(&rig)[0].1 && labels(&rig)[1].1);
    press_button(&mut rig, "Show All");
    assert!(hidden(&rig).is_empty());
}

#[test]
fn sorting_from_the_button_leaves_the_header_and_moves_whole_rows() {
    let mut rig = fruit();
    press_cell_button(&mut rig, 1.0, 0.0);
    press_button(&mut rig, "Sort Z to A");
    let column = |rig: &Rig, c: &str| {
        let texts = (1..6).map(|r| rig.text(&format!("{c}{r}")));
        texts.collect::<Vec<_>>().join(" ")
    };
    assert_eq!(column(&rig, "B"), "Count 9 5 3 1");
    assert_eq!(column(&rig, "A"), "Fruit apple apple pear plum");
}

#[test]
fn a_search_filters_to_what_it_finds() {
    let mut rig = fruit();
    rig.key(Key::ArrowDown, ALT);
    rig.frame();
    rig.type_text("p");
    rig.type_text("l");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert!(rig.book.borrow().dialog.is_none());
    assert_eq!(hidden(&rig), [2, 3, 4]);
}

#[test]
fn escape_and_a_press_outside_close_it_and_change_nothing() {
    let mut rig = fruit();
    let revision = rig.book.borrow().key();
    for close in [true, false] {
        rig.key(Key::ArrowDown, ALT);
        rig.frame();
        assert!(rig.book.borrow().dialog.is_some());
        if close {
            rig.key(Key::Escape, NONE);
        } else {
            press_at(&mut rig, 850.0, 500.0);
        }
        rig.frame();
        assert!(rig.book.borrow().dialog.is_none());
    }
    assert_eq!(rig.book.borrow().key(), revision);
}

#[test]
fn a_condition_filters_by_comparison() {
    let mut rig = fruit();
    press_cell_button(&mut rig, 1.0, 0.0);
    press_button(&mut rig, "Condition...");
    let op = named(&mut rig, "Show rows where it").expect("the comparison");
    press_at(&mut rig, op.x + 20.0, op.y + 10.0);
    // "is more than" is the third.
    for key in [Key::ArrowDown, Key::ArrowDown, Key::Enter] {
        rig.key(key, NONE);
    }
    let value = named(&mut rig, "Value").expect("the value");
    press_at(&mut rig, value.x + 20.0, value.y + 10.0);
    rig.type_text("3");
    press_button(&mut rig, "OK");
    assert_eq!(hidden(&rig), [3, 5]);
    // The dialog opens with the condition there is.
    press_cell_button(&mut rig, 1.0, 0.0);
    press_button(&mut rig, "Condition...");
    let book = rig.book.borrow();
    let Some(Dialog::Form(open)) = &book.dialog else {
        panic!("the dialog");
    };
    let params = open.params();
    assert_eq!(
        params,
        Ok(json!({"column": "B", "custom": {"op": ">", "value": "3"}}))
    );
}

#[test]
fn a_table_that_is_not_filtered_yet_is_only_looked_at() {
    let mut rig = Rig::new(Book::sample("sales").expect("a sample"));
    let header = gridcraft_engine::core::CellRef::parse("B4").expect("a cell");
    let (key, undo) = {
        let book = rig.book.borrow();
        assert!(book.sheet().is_some_and(|s| s.has_filter_button(header)));
        (book.key(), book.doc().map(|d| d.undo.len()))
    };
    let anchor = agg_gui::Rect::new(100.0, 400.0, 80.0, 20.0);
    rig.book.borrow_mut().open_filter(header, anchor);
    rig.frame();
    assert_eq!(labels(&rig).len(), 6);
    assert_eq!(rig.book.borrow().doc().map(|d| d.undo.len()), undo);
    assert_eq!(rig.book.borrow().key().sheet, key.sheet);
    assert!(rig.book.borrow().doc().is_some_and(|d| !d.is_dirty()));
    rig.type_text("north");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(hidden(&rig), [6, 7, 8]);
    rig.run("edit.undo", json!({}));
    assert!(hidden(&rig).is_empty());
}

#[test]
fn a_cell_with_a_list_takes_its_value_from_it() {
    let mut rig = Rig::new(Book::new());
    rig.run(
        "data.validation",
        json!({"range": "B2:B5", "type": "list", "formula1": "red,green,blue"}),
    );
    let (x, y) = at(1.0, 1.0);
    rig.click(x, y, NONE);
    // Its button is beside it.
    press_at(&mut rig, x + 32.0 + 9.0, y + MENU);
    assert_eq!(labels(&rig).len(), 3);
    for key in [Key::ArrowDown, Key::ArrowDown, Key::Enter] {
        rig.key(key, NONE);
    }
    rig.frame();
    assert_eq!(rig.text("B2"), "green");
    // Opened again it is on the value the cell has.
    rig.key(Key::ArrowDown, ALT);
    rig.frame();
    rig.key(Key::ArrowDown, NONE);
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("B2"), "blue");
}

/// Only the apples are shown: rows 2 and 4 of five.
fn apples() -> Rig {
    let mut rig = fruit();
    let apples = json!({"column": "A", "values": ["apple"]});
    rig.run("data.filterBy", apples);
    assert_eq!(hidden(&rig), [3, 5]);
    rig
}

fn formula(rig: &Rig, cell: &str) -> String {
    let cell = gridcraft_engine::core::CellRef::parse(cell).unwrap();
    rig.book.borrow().edit_text(cell)
}

#[test]
fn what_a_filter_hides_is_not_deleted_or_formatted() {
    let mut rig = apples();
    rig.run("selection.set", json!({"range": "A2:B5"}));
    pick(&mut rig, "home.italic", json!({}));
    pick(&mut rig, "home.fillColor", json!({"color": "#FF0000"}));
    let plain = rig.style("D9").fill;
    let red = ["B2", "B3", "B4", "B5"].map(|c| rig.style(c).fill != plain);
    assert_eq!(red, [true, false, true, false]);
    let italic = ["A2", "A3", "A4", "A5"].map(|c| rig.style(c).font.italic);
    assert_eq!(italic, [true, false, true, false]);
    // Off again, by the active cell.
    pick(&mut rig, "home.italic", json!({}));
    assert!(!rig.style("A4").font.italic);

    // By key, whole rows, as the menu does.
    rig.run("selection.set", json!({"range": "2:5"}));
    pick(&mut rig, "home.deleteRows", json!({}));
    assert_eq!(
        ["A2", "A3", "A4"].map(|c| rig.text(c)),
        ["pear", "plum", ""]
    );
    rig.run("edit.undo", json!({}));
    assert_eq!(rig.text("A2"), "apple");
    assert_eq!(hidden(&rig), [3, 5]);

    // Rows hidden by hand go with the others.
    let mut rig = fruit();
    rig.run("home.hideRows", json!({"rows": "3:3"}));
    rig.run("home.deleteRows", json!({"rows": "2:4"}));
    assert_eq!(rig.text("A2"), "plum");
}

#[test]
fn filling_and_deleting_cells_leave_what_a_filter_hides() {
    let counts = |rig: &Rig| ["B2", "B3", "B4", "B5"].map(|c| rig.text(c)).join(" ");
    let fill = |source: &str, target: &str| {
        let mut rig = apples();
        let given = json!({"source": source, "target": target});
        rig.run("edit.autoFill", given);
        rig
    };
    assert_eq!(counts(&fill("B2", "B2:B5")), "5 3 5 1");
    assert_eq!(counts(&fill("B4", "B2:B4")), "9 3 9 1");
    let rig = fill("B2:B5", "B2:D5");
    assert_eq!(
        ["C2", "C3", "C4", "D5"].map(|c| rig.text(c)),
        ["5", "", "9", ""]
    );

    let mut rig = apples();
    for (id, given) in [
        ("edit.fillSeries", json!({"range": "B2:B5", "step": 1})),
        ("home.deleteCells", json!({"range": "B2:B5", "shift": "up"})),
    ] {
        assert_eq!(rig.book.borrow_mut().run(id, given), None, "{id}");
        assert_eq!(counts(&rig), "5 3 9 1");
    }
    rig.run("selection.set", json!({"range": "B2:B5"}));
    rig.run("home.deleteCells", json!({"shift": "row"}));
    assert_eq!(counts(&rig), "3 1  ");
}

#[test]
fn a_filtered_list_is_summed_as_shown() {
    let mut rig = apples();
    rig.run("selection.set", json!({"range": "B6"}));
    pick(&mut rig, "formulas.autoSum", json!({}));
    rig.key(Key::Enter, NONE);
    assert_eq!(formula(&rig, "B6"), "=SUBTOTAL(9,B2:B5)");
    assert_eq!(rig.text("B6"), "14");

    let mut rig = apples();
    rig.run("selection.set", json!({"range": "B2:B5"}));
    pick(&mut rig, "formulas.autoSum", json!({"function": "AVERAGE"}));
    assert_eq!(formula(&rig, "B6"), "=SUBTOTAL(1,B2:B5)");
    rig.run("edit.undo", json!({}));
    assert_eq!(rig.text("B6"), "");

    // Unfiltered it stays a sum, and whole columns get theirs right below what is in them.
    let mut rig = fruit();
    rig.set("D3", "4");
    rig.set("D4", "5");
    rig.run("selection.set", json!({"range": "B:XFD"}));
    pick(&mut rig, "formulas.autoSum", json!({}));
    assert_eq!(formula(&rig, "B6"), "=SUM(B1:B5)");
    assert_eq!(formula(&rig, "D5"), "=SUM(D3:D4)");
    assert_eq!(rig.text("C6"), "");
}

#[test]
fn a_formula_fills_the_hidden_rows_of_its_column() {
    let mut rig = Rig::new(Book::new());
    for (cell, text) in [
        ("A1", "Kind"),
        ("A2", "x"),
        ("A3", "y"),
        ("A4", "x"),
        ("B1", "Twice"),
    ] {
        rig.set(cell, text);
    }
    rig.run("insert.table", json!({"range": "A1:B4", "header": true}));
    rig.run("selection.set", json!({"range": "A2"}));
    rig.run("data.filterBy", json!({"column": "A", "values": ["x"]}));
    assert_eq!(hidden(&rig), [3]);
    rig.run("selection.set", json!({"range": "B2"}));
    rig.type_text("=A2&A2");
    rig.key(Key::Enter, NONE);
    assert_eq!(["B2", "B3", "B4"].map(|c| rig.text(c)), ["xx", "yy", "xx"]);
    assert_eq!(formula(&rig, "B3"), "=A3&A3");
}

#[test]
fn too_many_pieces_are_not_deleted_at_once() {
    let mut rig = Rig::new(Book::large(5_000));
    rig.run("data.filter", json!({"range": "A1:T5000"}));
    let every_fourth = json!({"column": "D", "values": ["North"]});
    rig.run("data.filterBy", every_fourth);
    let first = rig.text("A5");
    let mut book = rig.book.borrow_mut();
    let refused = book.run("home.deleteRows", json!({"rows": "2:5000"}));
    assert_eq!(refused, None);
    let why = book.message.clone().unwrap_or_default();
    drop(book);
    assert!(why.contains("pieces"), "{why}");
    assert_eq!(rig.text("A5"), first);
}
