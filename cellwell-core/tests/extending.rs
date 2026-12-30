//! What an entry next to a list takes from it, and pasting only values.

mod rig;

use agg_gui::{Key, Modifiers};
use cellwell_core::Book;
use gridcraft_engine::core::CellRef;
use rig::*;
use serde_json::json;

fn list(cells: &[(&str, &str)]) -> Rig {
    let mut rig = Rig::new(Book::new());
    for (cell, text) in cells {
        rig.set(cell, text);
    }
    rig
}

fn enter(rig: &mut Rig, cell: &str, text: &str) {
    rig.run("selection.set", json!({"range": cell}));
    rig.type_text(text);
    rig.key(Key::Enter, NONE);
}

fn formula(rig: &Rig, cell: &str) -> String {
    let cell = CellRef::parse(cell).unwrap();
    rig.book.borrow().edit_text(cell)
}

#[test]
fn a_total_counts_what_is_typed_right_above_or_before_it() {
    let mut rig = list(&[("A1", "1"), ("A2", "2"), ("A4", "=SUM(A1:A2)")]);
    enter(&mut rig, "A3", "10");
    assert_eq!(
        (formula(&rig, "A4"), rig.text("A4")),
        ("=SUM(A1:A3)".into(), "13".into())
    );
    rig.run("edit.undo", json!({}));
    assert_eq!(
        (formula(&rig, "A4"), rig.text("A3")),
        ("=SUM(A1:A2)".into(), "10".into())
    );

    let mut rig = list(&[("A1", "1"), ("B1", "2"), ("D1", "=SUBTOTAL(9,A1:B1)")]);
    enter(&mut rig, "C1", "4");
    assert_eq!(formula(&rig, "D1"), "=SUBTOTAL(9,A1:C1)");

    // Not text, not with fixed addresses, not one that leaves out more, and not what is no total.
    for (total, text) in [
        ("=SUM(A1:A2)", "note"),
        ("=SUM(A1:A2)", "=A4*2"),
        ("=SUM(A$1:A$2)", "3"),
        ("=SUM(A1:A1)", "3"),
        ("=SUM(A1:A2)+1", "3"),
        ("=ROWS(A1:A2)", "3"),
    ] {
        let mut rig = list(&[("A1", "1"), ("A2", "2"), ("A4", total)]);
        enter(&mut rig, "A3", text);
        assert_eq!(formula(&rig, "A4"), total, "{text}");
    }
}

#[test]
fn an_entry_below_a_list_looks_like_it() {
    let mut rig = list(&[("A1", "1"), ("A2", "2"), ("A3", "3")]);
    rig.run("home.bold", json!({"range": "A1:A2"}));
    enter(&mut rig, "A4", "4");
    assert!(
        !rig.style("A4").font.bold,
        "two are too few, and the last is plain"
    );
    rig.run("edit.clearAll", json!({"range": "A4"}));
    rig.run("home.bold", json!({"range": "A3"}));
    rig.run(
        "home.numberFormat",
        json!({"range": "A1:A3", "format": "Currency"}),
    );
    enter(&mut rig, "A4", "4");
    assert!(rig.style("A4").font.bold);
    assert_eq!(rig.text("A4"), rig.text("A3").replace('3', "4"));
    enter(&mut rig, "A5", "text");
    assert!(rig.style("A5").font.bold);
    // One step takes back both.
    rig.run("edit.undo", json!({}));
    assert!(!rig.style("A5").font.bold && rig.text("A5").is_empty());
    enter(&mut rig, "C4", "elsewhere");
    assert!(!rig.style("C4").font.bold);
}

#[test]
fn only_values_are_pasted_with_shift() {
    let _clipboard = agg_gui::clipboard::simulate();
    let mac = cfg!(target_os = "macos");
    let cmd = Modifiers {
        ctrl: !mac,
        meta: mac,
        ..NONE
    };
    let shift = Modifiers { shift: true, ..cmd };
    let mut rig = list(&[("A1", "2"), ("A2", "=A1*2")]);
    rig.run("home.bold", json!({"range": "A2"}));
    rig.run("selection.set", json!({"range": "A2"}));
    rig.key(Key::Char('c'), cmd);
    rig.run("selection.set", json!({"range": "C5"}));
    rig.key(Key::Char('V'), shift);
    assert_eq!(formula(&rig, "C5"), "4");
    assert!(!rig.style("C5").font.bold);
    // From elsewhere it is the text without its looks.
    let html = "<table><tr><td><b>x</b></td></tr></table>";
    agg_gui::clipboard::set_rich_text("x", html);
    rig.run("selection.set", json!({"range": "C6"}));
    rig.key(Key::Char('V'), shift);
    assert_eq!(rig.text("C6"), "x");
    assert!(!rig.style("C6").font.bold);
}
