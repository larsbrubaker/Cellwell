//! Commands on several selected areas, and merging cells that hold something.

mod rig;

use cellwell_core::Book;
use cellwell_core::dialogs::Dialog;
use gridcraft_engine::core::RangeRef;
use rig::*;
use serde_json::json;

fn column(cells: &[(&str, &str)]) -> Rig {
    let mut rig = Rig::new(Book::new());
    for (cell, text) in cells {
        rig.set(cell, text);
    }
    rig
}

fn texts<const N: usize>(rig: &Rig, cells: [&str; N]) -> String {
    cells.map(|c| rig.text(c)).join(" ")
}

#[test]
fn cells_are_deleted_and_inserted_in_every_area() {
    let list = [
        ("A1", "1"),
        ("A2", "2"),
        ("A3", "3"),
        ("A4", "4"),
        ("A5", "5"),
    ];
    let all = ["A1", "A2", "A3", "A4", "A5"];
    let mut rig = column(&list);
    rig.run("selection.set", json!({"range": "A2,A4"}));
    rig.run("home.deleteCells", json!({"shift": "up"}));
    assert_eq!(texts(&rig, all), "1 3 5  ");
    rig.run("edit.undo", json!({}));
    assert_eq!(texts(&rig, all), "1 2 3 4 5", "one step");
    rig.run("home.insertCells", json!({"shift": "down"}));
    assert_eq!(texts(&rig, all), "1  2 3 ");
    rig.run("edit.undo", json!({}));
    rig.run("home.deleteCells", json!({"shift": "row"}));
    assert_eq!(texts(&rig, all), "1 3 5  ");
}

#[test]
fn merging_asks_before_it_loses_something() {
    let asks = |rig: &Rig| matches!(rig.book.borrow().dialog, Some(Dialog::Confirm { .. }));
    let merged = |rig: &Rig| rig.book.borrow().sheet().unwrap().merges.clone();
    let mut rig = column(&[("A1", "a"), ("A2", "b"), ("C1", "c")]);
    // Nothing is lost.
    rig.run("selection.set", json!({"range": "C1:D2"}));
    pick(&mut rig, "home.mergeCenter", json!({}));
    assert!(!asks(&rig) && merged(&rig).len() == 1);
    // Taking it apart again neither.
    pick(&mut rig, "home.mergeCenter", json!({}));
    assert!(!asks(&rig) && merged(&rig).is_empty());

    // Each row for itself keeps both.
    rig.run("selection.set", json!({"range": "A1:B2"}));
    pick(&mut rig, "home.mergeAcross", json!({}));
    assert!(!asks(&rig) && merged(&rig).len() == 2);
    rig.run("edit.undo", json!({}));
    pick(&mut rig, "home.mergeCells", json!({}));
    assert!(asks(&rig) && merged(&rig).is_empty());
    press_button(&mut rig, "Merge");
    assert_eq!(merged(&rig), [RangeRef::parse("A1:B2").unwrap()]);
    assert_eq!(texts(&rig, ["A1", "A2"]), "a ");
}
