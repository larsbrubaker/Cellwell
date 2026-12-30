//! Opening workbooks that ask for a password, and the clipboard shared with other programs.

mod rig;

use std::path::PathBuf;

use agg_gui::Key;
use cellwell_core::Book;
use gridcraft_engine::model::{PasswordHash, WriteReservation};
use rig::*;
use serde_json::json;

/// A workbook with "secret" in A1, made with these passwords to change it and to open it.
fn file(name: &str, change: Option<&str>, open: Option<&str>) -> PathBuf {
    let mut book = Book::new();
    book.run("cell.set", json!({"cell": "A1", "input": "secret"}));
    if let Some(password) = change {
        let doc = book.session.active_mut().unwrap();
        std::sync::Arc::make_mut(&mut doc.wb).write_reservation = Some(WriteReservation {
            user_name: "Ann".into(),
            read_only_recommended: false,
            password: Some(PasswordHash::new_sha512(password, b"fedcba9876543210")),
        });
    }
    let path = std::env::temp_dir().join(format!("cellwell-{}-{name}.xlsx", std::process::id()));
    book.run("file.saveAs", json!({"path": path.to_string_lossy()}))
        .expect("saved");
    if let Some(password) = open {
        let plain = std::fs::read(&path).unwrap();
        std::fs::write(
            &path,
            gridcraft_xlsx::testing::encrypt_workbook(&plain, password),
        )
        .unwrap();
    }
    path
}

fn text(rig: &Rig) -> String {
    rig.text("A1")
}

#[test]
fn a_protected_workbook_asks_for_its_password() {
    let path = file("open", None, Some("pear"));
    let mut rig = Rig::new(Book::new());
    assert!(!rig.book.borrow_mut().open(&path));
    rig.frame();
    assert_eq!(text(&rig), "");
    rig.type_text("apple");
    rig.key(Key::Enter, NONE);
    assert!(
        refusal(&rig).contains("The password is incorrect."),
        "it stays open"
    );
    assert_eq!(text(&rig), "");
    for _ in 0..5 {
        rig.key(Key::Backspace, NONE);
    }
    rig.type_text("pear");
    press_button(&mut rig, "Open");
    assert_eq!(text(&rig), "secret");
    assert!(rig.book.borrow().dialog.is_none());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn one_to_open_it_can_be_followed_by_one_to_change_it() {
    let path = file("both", Some("fig"), Some("pear"));
    let mut rig = Rig::new(Book::new());
    rig.book.borrow_mut().open(&path);
    rig.frame();
    rig.type_text("pear");
    press_button(&mut rig, "Open");
    assert_eq!(text(&rig), "");
    // Without the second one it can only be read.
    press_button(&mut rig, "Open");
    assert_eq!(text(&rig), "");
    let given = json!({"path": path.to_string_lossy(), "password": "pear", "readOnly": true});
    rig.run("file.open", given);
    assert_eq!(text(&rig), "secret");
    rig.run("file.close", json!({}));
    rig.frame();
    rig.type_text("fig");
    press_button(&mut rig, "Open");
    assert_eq!(text(&rig), "secret");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn other_programs_get_cells_with_their_looks() {
    let _clipboard = agg_gui::clipboard::simulate();
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "Total");
    rig.run("home.bold", json!({"range": "A1"}));
    rig.key(Key::Char('c'), CTRL);
    let html = agg_gui::clipboard::get_html().expect("formatted cells");
    assert!(html.contains("<table") && html.contains("bold"), "{html}");
    assert_eq!(
        agg_gui::clipboard::get_text().as_deref().map(str::trim),
        Some("Total")
    );
    // What comes from elsewhere as a table keeps the number behind its text.
    let table = r#"<table><tr><td x:num="0.123456">12%</td></tr></table>"#;
    agg_gui::clipboard::set_rich_text("12%", table);
    rig.run("selection.set", json!({"range": "C1"}));
    rig.key(Key::Char('v'), CTRL);
    assert_eq!(rig.text("C1"), "12%");
}

#[test]
fn a_copied_picture_is_put_over_the_cells() {
    let _clipboard = agg_gui::clipboard::simulate();
    let mut rig = Rig::new(Book::new());
    assert!(agg_gui::clipboard::set_image_rgba(
        &[200; 40 * 30 * 4],
        40,
        30
    ));
    rig.key(Key::Char('v'), CTRL);
    assert_eq!(rig.book.borrow().sheet().unwrap().images.len(), 1);
    assert!(rig.book.borrow().object().is_some(), "it is selected");
}

fn refusal(rig: &Rig) -> String {
    match &rig.book.borrow().dialog {
        Some(cellwell_core::dialogs::Dialog::Form(open)) => open.refusal(),
        _ => String::new(),
    }
}
