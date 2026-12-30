//! Commands on several selected areas, and those that ask before they lose or mix up something.

mod rig;

use agg_gui::Key;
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

#[test]
fn sorting_one_column_asks_about_those_beside_it() {
    let list = [
        ("A1", "Name"),
        ("B1", "Count"),
        ("A2", "a"),
        ("B2", "3"),
        ("A3", "b"),
        ("B3", "1"),
        ("A4", "c"),
        ("B4", "2"),
    ];
    let sorted = |range: &str, answer: Option<&str>| {
        let mut rig = column(&list);
        rig.run("selection.set", json!({"range": range}));
        pick(&mut rig, "data.sortAscending", json!({}));
        assert_eq!(rig.book.borrow().dialog.is_some(), answer.is_some());
        if let Some(answer) = answer {
            if answer == "alone" {
                // By keyboard: to the choice, which opens and takes the next one.
                rig.key(Key::Tab, NONE);
                rig.key(Key::Char(' '), NONE);
                rig.key(Key::ArrowDown, NONE);
                rig.key(Key::Enter, NONE);
            }
            press_button(&mut rig, "Sort");
            assert!(rig.book.borrow().dialog.is_none());
        }
        texts(&rig, ["A1", "A2", "A3", "A4", "B1", "B2", "B3", "B4"])
    };
    let rows = "Name b c a Count 1 2 3";
    assert_eq!(sorted("B2:B4", Some("rows")), rows);
    assert_eq!(sorted("B:B", Some("rows")), rows);
    assert_eq!(sorted("B2:B4", Some("alone")), "Name a b c Count 1 2 3");
    assert_eq!(sorted("B2", None), rows);
    // A column by itself is only sorted.
    let mut rig = column(&[("D2", "2"), ("D3", "1")]);
    rig.run("selection.set", json!({"range": "D2:D3"}));
    pick(&mut rig, "data.sortAscending", json!({}));
    assert_eq!(texts(&rig, ["D2", "D3"]), "1 2");
}

#[test]
fn splitting_text_asks_before_it_writes_over_what_is_beside() {
    let mut rig = column(&[("A1", "x,y"), ("A2", "z"), ("B2", "kept")]);
    let split = |rig: &mut Rig| {
        rig.run("selection.set", json!({"range": "A1:A2"}));
        pick(rig, "data.textToColumns", json!({}));
        press_button(rig, "OK");
    };
    let asks = |rig: &Rig| matches!(rig.book.borrow().dialog, Some(Dialog::Confirm { .. }));
    // Only the first has two parts, and B1 is free.
    split(&mut rig);
    assert!(!asks(&rig));
    assert_eq!(texts(&rig, ["A1", "B1", "B2"]), "x y kept");
    rig.run("edit.undo", json!({}));
    rig.set("B1", "there");
    split(&mut rig);
    assert!(asks(&rig));
    assert_eq!(texts(&rig, ["A1", "B1", "B2"]), "x,y there kept");
    press_button(&mut rig, "Replace");
    assert_eq!(texts(&rig, ["A1", "B1", "B2"]), "x y kept");
}
