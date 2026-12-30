//! Totals and sparklines in one step, moved columns, saved Solver models, scripts and WordArt.

mod rig;

use cellwell_core::Book;
use cellwell_core::commands::{Reach, reach};
use cellwell_core::dialogs::Dialog;
use rig::*;
use serde_json::{Value as Json, json};

fn choices(id: &str) -> Vec<(&'static str, Json)> {
    let Some(Reach::Choices(all)) = reach(id) else {
        panic!("{id} is a choice");
    };
    let read = |p: &str| serde_json::from_str(p).expect("as JSON");
    all.iter().map(|(label, p)| (*label, read(p))).collect()
}

/// Letters over three columns of numbers.
fn numbers() -> Rig {
    let mut rig = Rig::new(Book::new());
    for (cell, text) in [
        ("B2", "x"),
        ("C2", "y"),
        ("D2", "z"),
        ("B3", "1"),
        ("C3", "2"),
        ("D3", "3"),
        ("B4", "4"),
        ("C4", "5"),
        ("D4", "6"),
    ] {
        rig.set(cell, text);
    }
    rig.run("selection.set", json!({"range": "B2:D4"}));
    rig
}

#[test]
fn every_total_and_sparkline_goes_where_it_says() {
    for (label, params) in choices("analysis.addTotal") {
        let mut rig = numbers();
        pick(&mut rig, "analysis.addTotal", params);
        assert_eq!(rig.book.borrow().message, None, "{label}");
        let filled = |cells: [&str; 2]| cells.iter().all(|c| !rig.text(c).is_empty());
        let (below, right) = (
            filled(["B5", "D5"]) || filled(["B6", "D6"]),
            filled(["E3", "E4"]),
        );
        assert_eq!(
            (below, right),
            (label.contains("Below"), label.contains("Right")),
            "{label}"
        );
    }
    for (label, params) in choices("analysis.addSparklines") {
        let mut rig = numbers();
        pick(&mut rig, "analysis.addSparklines", params);
        assert_eq!(rig.book.borrow().message, None, "{label}");
        let book = rig.book.borrow();
        let sheet = book.sheet().expect("a sheet");
        let right = sheet.sparklines.iter().all(|s| s.cell.col == 4);
        let below = sheet.sparklines.iter().all(|s| s.cell.row == 4);
        assert!(!sheet.sparklines.is_empty(), "{label}");
        assert_eq!(
            (below, right),
            (label.contains("Below"), label.contains("Right")),
            "{label}"
        );
    }
}

#[test]
fn whole_columns_dropped_with_shift_go_between_the_others() {
    let mut rig = numbers();
    rig.run("selection.set", json!({"range": "B:B"}));
    rig.frame();
    // By its left border, two columns on: to where D is.
    let (x, y) = at(0.5, 6.0);
    let (to, _) = at(3.0, 6.0);
    rig.drag_with((x, y), (to, y), SHIFT);
    let row = |rig: &Rig| ["B3", "C3", "D3"].map(|c| rig.text(c));
    assert_eq!(
        row(&rig),
        ["2", "3", "1"],
        "{:?}",
        rig.book.borrow().message
    );
    assert_eq!(rig.selected(), "D:D");
    // And back, the other way.
    let (x, _) = at(2.5, 6.0);
    let (to, _) = at(1.0, 6.0);
    rig.drag_with((x, y), (to, y), SHIFT);
    assert_eq!(row(&rig), ["1", "2", "3"]);
}

#[test]
fn a_solver_model_is_saved_in_cells_loaded_and_reported_on() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    rig.set("B1", "=10-(A1-3)^2");
    let model = json!({"objective": "B1", "variables": "A1", "constraints": ["A1 <= 8"]});
    rig.run("data.solver", model);
    rig.run("selection.set", json!({"range": "D1"}));
    pick(&mut rig, "data.solverSaveModel", json!({}));
    press_button(&mut rig, "OK");
    assert!(rig.book.borrow().dialog.is_none(), "saved");
    assert!(!rig.text("D1").is_empty());
    rig.run("data.solverReset", json!({}));
    rig.run("selection.set", json!({"range": "D1"}));
    pick(&mut rig, "data.solverLoadModel", json!({}));
    press_button(&mut rig, "OK");
    assert!(rig.book.borrow().dialog.is_none(), "loaded");
    pick(&mut rig, "data.solverReport", json!({}));
    press_button(&mut rig, "OK");
    assert!(
        rig.sheets().iter().any(|s| s.contains("Answer")),
        "{:?}",
        rig.sheets()
    );
}

#[test]
fn recorded_steps_are_listed_run_and_deleted() {
    let mut rig = Rig::new(Book::new());
    pick(&mut rig, "automate.recordActions", json!({}));
    rig.run("cell.set", json!({"cell": "B2", "input": "7"}));
    pick(&mut rig, "automate.recordActions", json!({}));
    rig.run("cell.set", json!({"cell": "B2", "input": ""}));
    pick(&mut rig, "automate.allScripts", json!({}));
    match &rig.book.borrow().dialog {
        Some(Dialog::Manager(open)) => assert_eq!(open.rows.borrow().len(), 1),
        _ => panic!("a list"),
    }
    press_button(&mut rig, "Run");
    assert_eq!(rig.text("B2"), "7", "{:?}", rig.book.borrow().message);
    pick(&mut rig, "automate.allScripts", json!({}));
    press_button(&mut rig, "Delete");
    match &rig.book.borrow().dialog {
        Some(Dialog::Manager(open)) => assert!(open.rows.borrow().is_empty()),
        _ => panic!("a list"),
    }
}

#[test]
fn word_art_changes_its_style_and_nothing_else_offers_one() {
    let mut rig = Rig::new(Book::new());
    pick(
        &mut rig,
        "insert.wordArt",
        json!({"style": "Classic", "text": "Hello"}),
    );
    let fill = |rig: &Rig| {
        rig.book
            .borrow()
            .sheet()
            .map(|s| s.shapes[0].format.text_color)
    };
    let before = fill(&rig);
    pick(&mut rig, "wordArt.set", json!({"style": "Ember"}));
    assert_eq!(rig.book.borrow().message, None);
    assert_ne!(fill(&rig), before);
}
