//! The lists the engine keeps, and what View shows and hides.

mod rig;

use agg_gui::{Key, Modifiers};
use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use cellwell_core::dialogs::Dialog;
use rig::*;
use serde_json::{Value as Json, json};

fn pick(rig: &mut Rig, id: &str, params: Json) {
    rig.book.borrow_mut().queue(Invoke::new(id, params));
    rig.frame();
    rig.frame();
}

fn press_button(rig: &mut Rig, label: &str) {
    rig.frame();
    let found = button(rig, label).unwrap_or_else(|| panic!("no button {label:?}"));
    press_at(
        rig,
        found.x + found.width / 2.0,
        found.y + found.height / 2.0,
    );
    rig.frame();
}

fn listed(rig: &Rig) -> Vec<[String; 3]> {
    match &rig.book.borrow().dialog {
        Some(Dialog::Manager(open)) => open.rows.borrow().clone(),
        _ => panic!("a list, not {:?}", rig.book.borrow().message),
    }
}

fn refusal(rig: &Rig) -> Option<String> {
    rig.book.borrow().message.clone()
}

#[test]
fn a_second_workbook_does_not_hide_the_first_for_good() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "first");
    rig.run("file.new", json!({}));
    rig.frame();
    assert_eq!(rig.text("A1"), "");
    pick(&mut rig, "view.switchWindows", json!({}));
    let rows = listed(&rig);
    assert_eq!(rows.len(), 2, "{rows:?}");
    let first = rows
        .iter()
        .position(|r| r[2].is_empty())
        .expect("not shown");
    assert_eq!(rows[first][1], "Not saved");
    // The list has the keyboard once it is pressed; Enter shows the picked one.
    let shown = button(&mut rig, "Show").expect("the button");
    let top = shown.y + shown.height + 8.0 + 24.0;
    press_at(&mut rig, shown.x + 30.0, top + 24.0 * first as f64 + 12.0);
    press_button(&mut rig, "Show");
    assert_eq!(rig.text("A1"), "first");
    assert!(rig.book.borrow().dialog.is_none());
}

#[test]
fn a_macro_is_recorded_run_by_its_keys_renamed_and_deleted() {
    let mut rig = Rig::new(Book::new());
    rig.run("selection.set", json!({"range": "B2"}));
    pick(&mut rig, "macro.record", json!({}));
    rig.type_text("Greet");
    rig.key(Key::Tab, NONE);
    rig.type_text("M");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(refusal(&rig), None);
    assert!(rig.book.borrow().session.is_recording());
    rig.type_text("hello");
    rig.key(Key::Enter, NONE);
    pick(&mut rig, "macro.record", json!({}));
    assert!(!rig.book.borrow().session.is_recording());
    rig.run("selection.set", json!({"range": "D5"}));
    let keys = Modifiers {
        ctrl: true,
        shift: true,
        ..NONE
    };
    rig.key(Key::Char('M'), keys);
    rig.frame();
    assert_eq!(refusal(&rig), None);
    assert_eq!(rig.text("D5"), "hello");
    pick(&mut rig, "view.macros", json!({}));
    assert_eq!(listed(&rig)[0][0], "Greet");
    press_button(&mut rig, "Rename...");
    rig.key(
        Key::Char('a'),
        if cfg!(target_os = "macos") {
            Modifiers { meta: true, ..NONE }
        } else {
            CTRL
        },
    );
    rig.type_text("Hail");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(listed(&rig)[0][0], "Hail");
    press_button(&mut rig, "Delete");
    assert!(listed(&rig).is_empty());
    // Nothing is picked now, and the buttons do nothing.
    press_button(&mut rig, "Run");
    assert!(listed(&rig).is_empty());
}

#[test]
fn a_cell_is_watched_from_another_sheet() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "4");
    rig.set("B1", "=A1*2");
    rig.run("selection.set", json!({"range": "B1"}));
    pick(&mut rig, "formulas.watchWindow", json!({}));
    press_button(&mut rig, "Watch This Cell");
    assert_eq!(
        listed(&rig),
        [["Sheet1!B1", "=A1*2", "8"].map(String::from)]
    );
    press_button(&mut rig, "Close");
    rig.run("sheet.insert", json!({}));
    pick(&mut rig, "formulas.watchWindow", json!({}));
    press_button(&mut rig, "Go To");
    assert_eq!(rig.selected(), "B1");
    pick(&mut rig, "formulas.watchWindow", json!({}));
    press_button(&mut rig, "Stop Watching");
    assert!(listed(&rig).is_empty());
}

#[test]
fn views_edit_ranges_and_objects_are_listed() {
    let mut rig = Rig::new(Book::new());
    rig.run("selection.set", json!({"range": "C3:D4"}));
    pick(&mut rig, "view.customViews", json!({}));
    press_button(&mut rig, "Save This View...");
    rig.type_text("Corner");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(
        listed(&rig)[0],
        ["Corner", "C3:D4", "100%"].map(String::from)
    );
    rig.run("selection.set", json!({"range": "A1"}));
    press_button(&mut rig, "Show");
    assert_eq!(rig.selected(), "C3:D4");

    pick(&mut rig, "review.allowEditRanges", json!({}));
    press_button(&mut rig, "New...");
    rig.type_text("Input");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(
        listed(&rig)[0],
        ["Input", "C3:D4", "None"].map(String::from)
    );
    press_button(&mut rig, "Edit...");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(listed(&rig).len(), 1);
    press_button(&mut rig, "Delete");
    assert!(listed(&rig).is_empty());
    press_button(&mut rig, "Close");

    rig.run("insert.slider", json!({"at": "B8"}));
    pick(&mut rig, "arrange.selectionPane", json!({}));
    assert_eq!(listed(&rig).len(), 1);
    press_button(&mut rig, "Select");
    assert!(rig.book.borrow().object().is_some());
    assert_eq!(refusal(&rig), None);
}

#[test]
fn a_recommended_pivot_table_is_created() {
    let mut rig = Rig::new(Book::new());
    for (cell, text) in [
        ("A1", "Place"),
        ("B1", "Sold"),
        ("A2", "East"),
        ("B2", "5"),
        ("A3", "West"),
        ("B3", "7"),
        ("A4", "East"),
        ("B4", "1"),
    ] {
        rig.set(cell, text);
    }
    rig.run("selection.set", json!({"range": "A1"}));
    pick(&mut rig, "insert.recommendedPivotTables", json!({}));
    assert!(!listed(&rig).is_empty());
    press_button(&mut rig, "Create");
    assert_eq!(refusal(&rig), None);
    assert_eq!(rig.book.borrow().sheet().unwrap().pivots.len(), 1);
}

#[test]
fn control_enter_puts_the_text_in_every_selected_cell() {
    let mut rig = Rig::new(Book::new());
    rig.set("C1", "3");
    rig.set("C2", "4");
    rig.run("selection.set", json!({"range": "A1:B2"}));
    rig.frame();
    rig.type_text("=$C1");
    rig.key(Key::Enter, CTRL);
    assert_eq!((rig.text("B1"), rig.text("A2")), ("3".into(), "4".into()));
    assert_eq!(rig.selected(), "A1:B2");
    rig.type_text("=(");
    rig.key(Key::Enter, CTRL);
    assert!(refusal(&rig).is_some(), "it says what is wrong");
}

#[test]
fn the_formula_bar_tabs_and_objects_go_and_come_back() {
    let mut rig = Rig::new(Book::new());
    rig.run("insert.slider", json!({"at": "B8"}));
    rig.run("selection.set", json!({"range": "A1"}));
    rig.frame();
    let before = rig.pixels.pixels_flipped();
    for id in ["view.formulaBar", "view.showSheetTabs", "view.showObjects"] {
        pick(&mut rig, id, json!({}));
        assert_eq!(refusal(&rig), None);
        assert_ne!(rig.pixels.pixels_flipped(), before, "{id} hides something");
        pick(&mut rig, id, json!({}));
        assert_eq!(rig.pixels.pixels_flipped(), before, "{id} shows it again");
    }
}

#[test]
fn every_preference_dialog_is_accepted_as_it_opens() {
    let mut rig = Rig::new(Book::new());
    for id in [
        "view.statusBar",
        "view.defaultZoom",
        "options.newWorkbookColumnWidth",
        "options.defaultAccounting",
        "app.region",
    ] {
        pick(&mut rig, id, json!({}));
        assert!(
            matches!(rig.book.borrow().dialog, Some(Dialog::Form(_))),
            "{id}"
        );
        press_button(&mut rig, "OK");
        let said = match &rig.book.borrow().dialog {
            Some(Dialog::Form(open)) => open.refusal(),
            _ => String::new(),
        };
        assert_eq!(said, "", "{id}");
        assert!(rig.book.borrow().dialog.is_none(), "{id}");
    }
}

#[test]
fn a_scroll_bar_goes_when_the_workbook_has_none() {
    let mut rig = Rig::new(Book::sample("sales").expect("the sample"));
    let before = rig.pixels.pixels_flipped();
    pick(&mut rig, "view.showVerticalScrollBar", json!({}));
    assert_ne!(rig.pixels.pixels_flipped(), before);
}

#[test]
fn tab_goes_round_a_dialogs_fields_and_never_behind_it() {
    let mut rig = Rig::new(Book::new());
    pick(&mut rig, "macro.record", json!({}));
    // Far more than it has: whatever comes round, the sheet behind gets no letter.
    for _ in 0..12 {
        rig.type_text("q");
        rig.key(Key::Tab, NONE);
    }
    let sent = match &rig.book.borrow().dialog {
        Some(Dialog::Form(open)) => open.params().expect("complete"),
        _ => panic!("it is still open"),
    };
    for name in ["name", "shortcut", "description"] {
        assert!(
            sent[name].as_str().is_some_and(|t| t.contains('q')),
            "{sent}"
        );
    }
    let back = Modifiers {
        shift: true,
        ..NONE
    };
    rig.key(Key::Tab, back);
    rig.key(Key::Escape, NONE);
    assert!(rig.book.borrow().dialog.is_none());
    assert_eq!(rig.text("A1"), "");
    rig.type_text("7");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A1"), "7", "the grid has the keyboard again");
}
