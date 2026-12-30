//! The lists of names and formatting rules, dialogs whose fields depend on a choice, and the
//! analysis they run.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use cellwell_core::dialogs::Dialog;
use rig::*;
use serde_json::{Value as Json, json};

fn pick(rig: &mut Rig, id: &str) {
    rig.book.borrow_mut().queue(Invoke::plain(id));
    rig.frame();
    rig.frame();
}

fn press_button(rig: &mut Rig, label: &str) {
    let r = button(rig, label).unwrap_or_else(|| panic!("a button says {label}"));
    press_at(rig, r.x + r.width / 2.0, r.y + r.height / 2.0);
    rig.frame();
}

/// Picks one of a field's choices by going down to it from the first.
fn choose(rig: &mut Rig, field: &str, down: usize) {
    let r = named(rig, field).unwrap_or_else(|| panic!("a field called {field}"));
    press_at(rig, r.x + 20.0, r.y + r.height / 2.0);
    for _ in 0..down {
        rig.key(Key::ArrowDown, NONE);
    }
    rig.key(Key::Enter, NONE);
    rig.frame();
}

fn type_in(rig: &mut Rig, field: &str, text: &str) {
    let r = named(rig, field).unwrap_or_else(|| panic!("a field called {field}"));
    press_at(rig, r.x + 20.0, r.y + r.height / 2.0);
    rig.type_text(text);
    rig.frame();
}

fn rows(rig: &Rig) -> Vec<[String; 3]> {
    match &rig.book.borrow().dialog {
        Some(Dialog::Manager(open)) => open.rows.borrow().clone(),
        _ => panic!("the list is open"),
    }
}

fn sent(rig: &Rig) -> Json {
    match &rig.book.borrow().dialog {
        Some(Dialog::Form(open)) => open.params().expect("complete"),
        _ => panic!("a form is open"),
    }
}

#[test]
fn a_rule_is_made_changed_moved_and_removed() {
    let mut rig = Rig::new(Book::new());
    for (i, n) in ["1", "5", "9"].iter().enumerate() {
        rig.set(&format!("A{}", i + 1), n);
    }
    rig.run("selection.set", json!({"range": "A1:A3"}));
    pick(&mut rig, "home.manageRules");
    assert!(rows(&rig).is_empty());
    press_button(&mut rig, "New...");
    // Only the fields of the first kind of rule are there.
    assert!(named(&mut rig, "Compared").is_some() && named(&mut rig, "Icons").is_none());
    type_in(&mut rig, "Value", "4");
    press_button(&mut rig, "OK");
    // Back in the list, with it.
    assert_eq!(rows(&rig)[0][..2], ["Value is greater than 4", "A1:A3"]);

    press_button(&mut rig, "New...");
    choose(&mut rig, "Format cells whose", 6);
    assert!(named(&mut rig, "Compared").is_none());
    press_button(&mut rig, "OK");
    assert_eq!(rows(&rig)[0][0], "Top 10");
    press_button(&mut rig, "Move Down");
    assert_eq!(rows(&rig)[1][0], "Top 10");

    press_button(&mut rig, "Edit...");
    assert!(named(&mut rig, "Cells").is_none(), "its cells stay");
    type_in(&mut rig, "How many", "2");
    press_button(&mut rig, "OK");
    let words: Vec<String> = rows(&rig).into_iter().map(|r| r[0].clone()).collect();
    assert_eq!(words, ["Value is greater than 4", "Top 2"]);
    press_button(&mut rig, "Delete");
    assert_eq!(rows(&rig).len(), 1);
    press_button(&mut rig, "Close");
    assert!(rig.book.borrow().dialog.is_none());
}

#[test]
fn opening_a_rule_and_pressing_ok_changes_nothing() {
    let rules = [
        json!({"type": "cellIs", "operator": "between", "value": "2", "value2": "=B1", "preset": "greenFill"}),
        json!({"type": "cellIs", "operator": "equal", "value": "say \"hi\"", "style": {"font": {"bold": true}}}),
        json!({"type": "expression", "formula": "=$A1>3", "preset": "yellowFill"}),
        json!({"type": "containsText", "text": "x", "preset": "redText"}),
        json!({"type": "notContainsText", "text": "x"}),
        json!({"type": "beginsWith", "text": "x"}),
        json!({"type": "endsWith", "text": "x"}),
        json!({"type": "blanks"}),
        json!({"type": "noBlanks"}),
        json!({"type": "errors"}),
        json!({"type": "noErrors"}),
        json!({"type": "duplicate"}),
        json!({"type": "unique"}),
        json!({"type": "top10", "rank": 3, "bottom": true, "percent": true}),
        json!({"type": "aboveAverage", "below": true}),
        json!({"type": "timePeriod", "period": "lastWeek"}),
        json!({"type": "colorScale"}),
        json!({"type": "colorScale", "colors": ["#112233", "#778899"]}),
        json!({"type": "dataBar", "color": "#FF0000", "gradient": false}),
        json!({"type": "iconSet", "set": "5Quarters", "reverse": true}),
    ];
    for rule in rules {
        let mut rig = Rig::new(Book::new());
        rig.run(
            "home.conditionalFormat",
            json!({"range": "A1:A9", "rule": rule}),
        );
        let made = |rig: &Rig| {
            rig.book.borrow().sheet().unwrap().cond_formats[0]
                .rule
                .clone()
        };
        let before = made(&rig);
        pick(&mut rig, "home.manageRules");
        press_button(&mut rig, "Edit...");
        assert!(
            matches!(rig.book.borrow().dialog, Some(Dialog::Form(_))),
            "{rule}"
        );
        press_button(&mut rig, "OK");
        assert!(
            matches!(rig.book.borrow().dialog, Some(Dialog::Manager(_))),
            "{rule}"
        );
        assert_eq!(made(&rig), before);
    }
}

#[test]
fn a_rule_with_more_to_it_than_the_dialog_shows_is_left_alone() {
    let mut rig = Rig::new(Book::new());
    let rule = json!({"type": "dataBar", "min": {"type": "num", "value": 3}});
    rig.run(
        "home.conditionalFormat",
        json!({"range": "A1:A9", "rule": rule}),
    );
    pick(&mut rig, "home.manageRules");
    press_button(&mut rig, "Edit...");
    assert!(matches!(rig.book.borrow().dialog, Some(Dialog::Manager(_))));
}

#[test]
fn a_name_is_made_and_used() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "7");
    pick(&mut rig, "formulas.nameManager");
    press_button(&mut rig, "New...");
    type_in(&mut rig, "Name", "rate");
    press_button(&mut rig, "OK");
    assert_eq!(rows(&rig), [["rate", "=Sheet1!$A$1", "Workbook"]]);
    press_button(&mut rig, "Close");
    rig.run("selection.set", json!({"range": "B2"}));
    pick(&mut rig, "formulas.useInFormula");
    press_button(&mut rig, "Use in Formula");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("B2"), "7");
    // Into a formula that is being typed, where the caret is.
    rig.run("selection.set", json!({"range": "C3"}));
    rig.type_text("=2*");
    pick(&mut rig, "formulas.pasteName");
    press_button(&mut rig, "Use in Formula");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("C3"), "14");
    pick(&mut rig, "formulas.nameManager");
    press_button(&mut rig, "Delete");
    assert!(rows(&rig).is_empty());
}

#[test]
fn solver_finds_the_best_and_says_so() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    rig.set("B1", "=A1*3");
    rig.run("selection.set", json!({"range": "B1"}));
    pick(&mut rig, "data.solver");
    type_in(&mut rig, "By changing cells", "A1");
    type_in(&mut rig, "While, as B5 <= 10, B2 int", "A1 <= 5");
    choose(&mut rig, "Method", 1);
    press_button(&mut rig, "Solve");
    assert_eq!(rig.text("B1"), "15");
    assert!(matches!(
        rig.book.borrow().dialog,
        Some(Dialog::Notice { .. })
    ));
}

#[test]
fn the_analysis_tools_ask_only_for_what_they_take() {
    let mut rig = Rig::new(Book::new());
    for (i, n) in ["1", "2", "4", "8"].iter().enumerate() {
        rig.set(&format!("A{}", i + 1), n);
    }
    rig.run("selection.set", json!({"range": "A1"}));
    pick(&mut rig, "data.analysisToolPak");
    let first = sent(&rig);
    assert_eq!(first["range"], json!("A1:A4"));
    assert!(first.get("alpha").is_none() && first.get("inputY").is_none());
    press_button(&mut rig, "OK");
    assert!(rig.book.borrow().dialog.is_none());
    assert_eq!(rig.book.borrow().workbook().unwrap().sheets.len(), 2);
}

#[test]
fn every_analysis_tool_accepts_what_its_dialog_sends() {
    let choices = 18;
    for tool in 0..choices {
        let mut rig = Rig::new(Book::new());
        for row in 0..8u32 {
            for (col, name) in ["A", "B", "C"].iter().enumerate() {
                let n = (row * 7 + col as u32 * 5) % 11 + row;
                rig.set(&format!("{name}{}", row + 1), &n.to_string());
            }
        }
        rig.run("selection.set", json!({"range": "A1:C8"}));
        pick(&mut rig, "data.analysisToolPak");
        choose(&mut rig, "Tool", tool);
        let name = sent(&rig)["tool"].clone();
        let fill = |rig: &mut Rig, field: &str, text: &str| {
            if named(rig, field).is_some() {
                let r = named(rig, field).unwrap();
                press_at(rig, r.x + 20.0, r.y + r.height / 2.0);
                rig.type_text(text);
                rig.frame();
            }
        };
        for (field, text) in [
            ("First cells", "A1:A8"),
            ("Second cells", "B1:B8"),
            ("Y cells", "A1:A8"),
            ("X cells", "B1:B8"),
            ("First variance", "2"),
            ("Second variance", "3"),
            ("Rows for each sample", "2"),
        ] {
            fill(&mut rig, field, text);
        }
        let line = ["movingAverage", "exponentialSmoothing", "fourierAnalysis"];
        if line.iter().any(|l| name == *l) {
            fill(&mut rig, "Cells", "A1:A8");
        }
        if name == "anovaTwoFactorWith" {
            // Its first row and column are labels, so there is a sample's rows and one more.
            fill(&mut rig, "Cells", "A1:C7");
        }
        press_button(&mut rig, "OK");
        let book = rig.book.borrow();
        let refused = match &book.dialog {
            Some(Dialog::Form(open)) => open.refusal(),
            _ => String::new(),
        };
        assert!(book.dialog.is_none(), "{name}: {refused}");
    }
}

#[test]
fn arrows_follow_a_formula_and_go_away() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    rig.set("A2", "2");
    rig.set("C3", "=SUM(A1:A2)");
    rig.set("D5", "=C3*2");
    rig.run("selection.set", json!({"range": "C3"}));
    pick(&mut rig, "formulas.tracePrecedents");
    pick(&mut rig, "formulas.traceDependents");
    let ends: Vec<String> = {
        let book = rig.book.borrow();
        let end = |a: &cellwell_core::trace::Arrow| format!("{}>{}", a.from.1.a1(), a.to.1.a1());
        book.arrows.iter().map(end).collect()
    };
    assert_eq!(ends, ["A1:A2>C3", "C3>D5"]);
    // Again adds nothing, and says why.
    pick(&mut rig, "formulas.tracePrecedents");
    assert_eq!(rig.book.borrow().arrows.len(), 2);
    pick(&mut rig, "formulas.removeArrows");
    assert!(rig.book.borrow().arrows.is_empty());
}

#[test]
fn a_kind_of_function_opens_the_list_on_it() {
    let mut rig = Rig::new(Book::new());
    pick(&mut rig, "formulas.logical");
    let found = match &rig.book.borrow().dialog {
        Some(Dialog::Functions(open)) => open.picked().map(|f| f.category.clone()),
        _ => None,
    };
    assert_eq!(found.as_deref(), Some("Logical"));
}

#[test]
fn one_escape_closes_a_dialog_that_opens_filled_in() {
    let mut rig = Rig::new(Book::new());
    rig.run(
        "formulas.defineName",
        json!({"name": "rate", "refersTo": "=5"}),
    );
    pick(&mut rig, "formulas.nameManager");
    press_button(&mut rig, "Edit...");
    assert!(matches!(rig.book.borrow().dialog, Some(Dialog::Form(_))));
    rig.key(agg_gui::Key::Escape, NONE);
    assert!(matches!(rig.book.borrow().dialog, Some(Dialog::Manager(_))));
}
