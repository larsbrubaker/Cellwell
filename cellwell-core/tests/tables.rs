//! Typing in a table: a formula goes down its column, and Tab in the last cell starts a row.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use gridcraft_engine::core::CellRef;
use rig::*;
use serde_json::json;

fn table() -> Rig {
    table_over("")
}

/// With this text right below it.
fn table_over(below: &str) -> Rig {
    let mut rig = Rig::new(Book::new());
    rig.set("B5", below);
    for (cell, text) in [
        ("A1", "Item"),
        ("B1", "Count"),
        ("C1", "Double"),
        ("A2", "x"),
        ("B2", "4"),
        ("A3", "y"),
        ("B3", "5"),
        ("A4", "z"),
        ("B4", "6"),
    ] {
        rig.set(cell, text);
    }
    rig.run("insert.table", json!({"range": "A1:C4"}));
    rig
}

fn enter(rig: &mut Rig, cell: &str, text: &str, key: Key) {
    rig.run("selection.set", json!({"range": cell}));
    rig.type_text(text);
    rig.key(key, NONE);
}

fn formula(rig: &Rig, cell: &str) -> String {
    let cell = CellRef::parse(cell).unwrap();
    rig.book.borrow().edit_text(cell)
}

fn range(rig: &Rig) -> String {
    rig.book.borrow().sheet().unwrap().tables[0].range.a1()
}

#[test]
fn a_formula_fills_its_column() {
    let mut rig = table();
    enter(&mut rig, "C3", "=b3*2", Key::Enter);
    assert_eq!(["C2", "C3", "C4"].map(|c| rig.text(c)), ["8", "10", "12"]);
    assert_eq!(formula(&rig, "C4"), "=B4*2");
    assert_eq!(rig.selected(), "C4", "Enter went on as ever");
    // Undone by itself, leaving what was typed.
    rig.run("edit.undo", json!({}));
    assert_eq!(["C2", "C3", "C4"].map(|c| rig.text(c)), ["", "10", ""]);
    rig.run("edit.redo", json!({}));
    // Changed in one row it changes in all.
    enter(&mut rig, "C4", "=B4*3", Key::Enter);
    assert_eq!(["C2", "C3", "C4"].map(|c| rig.text(c)), ["12", "15", "18"]);
    // With something else in the column it stays where it is.
    enter(&mut rig, "C2", "1", Key::Enter);
    enter(&mut rig, "C3", "=B3*4", Key::Enter);
    assert_eq!(["C2", "C3", "C4"].map(|c| rig.text(c)), ["1", "20", "18"]);
}

#[test]
fn tab_in_the_last_cell_starts_a_row() {
    for (totals, below) in [(false, false), (false, true), (true, false)] {
        let mut rig = table_over(if below { "below" } else { "" });
        enter(&mut rig, "C2", "=B2*2", Key::Enter);
        if totals {
            rig.run("table.totalRow", json!({"table": "Table1"}));
        }
        rig.run("home.fillColor", json!({"range": "B4", "color": "#FF0000"}));
        rig.run("selection.set", json!({"range": "C4"}));
        rig.key(Key::Tab, NONE);
        let end = if totals { "A1:C6" } else { "A1:C5" };
        assert_eq!((range(&rig), rig.selected()), (end.into(), "A5".into()));
        assert_eq!(formula(&rig, "C5"), "=B5*2");
        assert_eq!(rig.style("B5").fill, rig.style("B4").fill);
        assert_eq!(rig.text("B6"), if below { "below" } else { "" });
        // Filled in, and on to another.
        for text in ["w", "7", ""] {
            rig.type_text(text);
            rig.key(Key::Tab, NONE);
        }
        assert_eq!((rig.text("C5"), rig.selected()), ("14".into(), "A6".into()));
        rig.run("edit.undo", json!({}));
        assert_eq!(range(&rig), end);
        // Shift+Tab, and Tab outside a table, only move.
        rig.run("selection.set", json!({"range": "C5"}));
        rig.key(Key::Tab, SHIFT);
        assert_eq!((range(&rig), rig.selected()), (end.into(), "B5".into()));
    }
}

#[test]
fn a_new_table_shows_its_headers() {
    let mut rig = Rig::new(Book::new());
    rig.set("B1", "A long name for it");
    rig.run("home.columnWidth", json!({"cols": "C:C", "width": 30}));
    let before = rig.width(0);
    let given = json!({"range": "A1:C3", "header": true});
    pick(&mut rig, "insert.table", given);
    assert_eq!(range(&rig), "A1:C3");
    assert!(rig.width(0) > before, "Column1 and its button");
    assert!(rig.width(1) > 1.5 * rig.width(0));
    assert!(rig.width(2) < before, "a width set by hand is kept");
    rig.run("edit.undo", json!({}));
    assert_eq!((range_count(&rig), rig.width(0)), (0, before));
}

fn range_count(rig: &Rig) -> usize {
    rig.book.borrow().sheet().unwrap().tables.len()
}
