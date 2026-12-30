//! What a saved file keeps.

mod rig;

use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use cellwell_core::dialogs::Dialog;
use cellwell_core::files::{FileAsk, Then};
use gridcraft_engine::core::{CellRef, Value};
use rig::*;
use serde_json::json;

#[test]
fn saving_says_that_an_excel_file_keeps_no_slicers_and_the_other_format_keeps_them() {
    let mut book = Book::new();
    let run = |book: &mut Book, id: &str, params| {
        assert!(book.run(id, params).is_some(), "{id}: {:?}", book.message);
    };
    for (cell, text) in [("A1", "Place"), ("A2", "East"), ("A3", "West")] {
        run(&mut book, "cell.set", json!({"cell": cell, "value": text}));
    }
    run(&mut book, "insert.table", json!({"range": "A1:A3"}));
    run(
        &mut book,
        "insert.slicer",
        json!({"table": "Table1", "column": "Place", "at": "D2"}),
    );
    let folder = std::env::temp_dir().join(format!("cellwell-slicers-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    for (name, kept) in [("a.xlsx", 0), ("a.json", 1)] {
        let path = folder.join(name);
        let ask = FileAsk::Save {
            name: name.into(),
            then: Then::Nothing,
        };
        book.file_picked(ask, Some(&path));
        let asked = match &book.dialog {
            Some(Dialog::Replace { text, .. }) => text.contains("Slicers"),
            _ => false,
        };
        assert_eq!(asked, kept == 0, "{name}");
        if asked {
            book.close_dialog();
            book.write(&path.to_string_lossy(), Then::Nothing);
            // Told once is enough.
            book.save(Then::Nothing);
            assert!(book.dialog.is_none());
        }
        let mut again = Book::new();
        assert!(again.open(&path));
        assert_eq!(
            again.sheet().expect("a sheet").slicers.len(),
            kept,
            "{name}"
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_chart_from_a_file_still_says_which_cells_it_shows() {
    let mut book = Book::new();
    let values = json!([
        ["", "May", "June", "July", "Aug"],
        ["Tea", 1, 2, 5, 6],
        ["Jam", 3, 4, 7, 8]
    ]);
    let path = std::env::temp_dir().join(format!("cellwell-chart-{}.xlsx", std::process::id()));
    for (id, params) in [
        (
            "range.setValues",
            json!({"range": "B2:F4", "values": values}),
        ),
        ("insert.chart", json!({"type": "column", "range": "B2:F4"})),
        ("file.saveAs", json!({"path": path})),
    ] {
        assert!(book.run(id, params).is_some(), "{id}: {:?}", book.message);
    }
    assert!(book.sheet().expect("a sheet").charts[0].by_rows);
    let mut again = Book::new();
    assert!(again.open(&path));
    std::fs::remove_file(&path).expect("it was written");
    let command = "chart.selectData";
    again.invoke(cellwell_core::commands::Invoke::new(command, json!({})));
    let Some(Dialog::Form(open)) = &again.dialog else {
        panic!("the dialog: {:?}", again.message);
    };
    let sent = open.params().expect("complete");
    assert_eq!(sent["range"], json!("Sheet1!B2:F4"));
    assert_eq!(sent["byRows"], json!(true));
}

#[test]
fn a_file_changed_by_another_program_is_not_written_over_unasked() {
    let path = std::env::temp_dir().join(format!("cellwell-changed-{}.csv", std::process::id()));
    std::fs::write(&path, "a,b\n").expect("a file");
    let mut book = Book::new();
    assert!(book.open(&path));
    let set = |book: &mut Book, text: &str| {
        assert!(
            book.run("cell.set", json!({"cell": "A1", "input": text}))
                .is_some()
        );
    };
    set(&mut book, "mine");
    book.write(&path.to_string_lossy(), Then::Nothing);
    set(&mut book, "mine again");
    book.save(Then::Nothing);
    assert!(book.dialog.is_none(), "Cellwell's own file is just saved");

    std::fs::write(&path, "theirs, and longer\n").expect("a file");
    set(&mut book, "mine at last");
    book.save(Then::Nothing);
    match &book.dialog {
        Some(Dialog::Replace { text, .. }) => assert!(text.contains("Another program"), "{text}"),
        _ => panic!("it asks"),
    }
    let now = std::fs::read_to_string(&path).expect("still there");
    assert_eq!(now, "theirs, and longer\n");
    std::fs::remove_file(&path).expect("it was written");
}

#[test]
fn copies_a_crash_left_are_opened_as_unsaved_workbooks() {
    let path = std::env::temp_dir().join(format!("cellwell-copy-{}.xlsx", std::process::id()));
    let mut lost = Book::new();
    let set = json!({"cell": "A1", "input": "kept"});
    assert!(lost.run("cell.set", set).is_some());
    let (bytes, _) =
        cellwell_core::files::copy_bytes(lost.workbook().expect("one")).expect("bytes");
    std::fs::write(&path, bytes).expect("a file");
    let mut book = Book::new();
    book.offer_copies(vec![("Budget.xlsx".into(), path.clone())]);
    let mut rig = Rig::new(book);
    press_button(&mut rig, "Open Them");
    std::fs::remove_file(&path).expect("it was written");
    let book = rig.book.borrow();
    assert_eq!(book.recovered, Some(true));
    let doc = book.doc().expect("open");
    assert!(doc.is_dirty() && doc.path.is_none(), "it is in no file yet");
    assert_eq!(doc.display_title(), "Budget.xlsx");
    assert!(
        book.recent.is_empty(),
        "the copy is no file of the person's"
    );
    assert_eq!(book.unsaved().count(), 1);
    drop(book);
    assert_eq!(rig.text("A1"), "kept");
}

#[test]
fn closing_the_window_enters_what_is_being_typed() {
    let mut rig = Rig::new(Book::new());
    rig.type_text("half");
    assert!(!rig.book.borrow_mut().close_window());
    rig.frame();
    rig.frame();
    assert_eq!(rig.text("A1"), "half");
    assert!(!rig.book.borrow().quit);
    assert!(matches!(
        rig.book.borrow().dialog,
        Some(Dialog::SaveChanges { .. })
    ));
}

#[test]
fn a_text_file_is_saved_plainly_and_says_what_it_leaves_out() {
    let path = std::env::temp_dir().join(format!("cellwell-text-{}.csv", std::process::id()));
    std::fs::write(&path, "a,b\n1,2\n").unwrap();
    let run = |book: &mut Book, id: &str, params| {
        assert!(book.run(id, params).is_some(), "{id}: {:?}", book.message);
    };
    let mut book = Book::new();
    assert!(book.open(&path));
    // Nothing is lost, so nothing is asked and nothing is left unsaved.
    run(&mut book, "cell.set", json!({"cell": "A2", "input": "5"}));
    book.save(Then::Nothing);
    assert!(book.dialog.is_none() && book.unsaved().count() == 0);
    let written = std::fs::read_to_string(&path).unwrap();
    assert_eq!(written.replace('\r', ""), "a,b\n5,2\n");

    let asked = |book: &mut Book, what: &str| {
        book.save(Then::Nothing);
        let Some(Dialog::Replace { text, .. }) = &book.dialog else {
            panic!("it asks: {:?}", book.message);
        };
        assert!(
            text.contains(what) && !text.contains("did not make"),
            "{text}"
        );
        book.close_dialog();
        book.write(&path.to_string_lossy(), Then::Nothing);
        assert!(book.message.as_ref().is_some_and(|m| m.contains(what)));
        assert_eq!(book.unsaved().count(), 1, "what is left out is not saved");
        // Not again for the same.
        book.save(Then::Nothing);
        assert!(book.dialog.is_none());
    };
    run(
        &mut book,
        "cell.set",
        json!({"cell": "A3", "input": "=A2*2"}),
    );
    asked(&mut book, "formulas");
    run(
        &mut book,
        "cell.set",
        json!({"cell": "B3", "input": "1.23456"}),
    );
    run(
        &mut book,
        "home.numberFormat",
        json!({"range": "B3", "code": "0.0"}),
    );
    asked(&mut book, "formulas and digits that are not shown");
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn codes_in_a_text_file_come_back_as_they_were() {
    let path = std::env::temp_dir().join(format!("cellwell-codes-{}.csv", std::process::id()));
    let text = "zip,id,phone,n,day,size\r\n01234,12345678901234567890,+15551234567,7,2026-01-05,3-4\r\n\
                10001,5,+4930123456,0.5,2026-02-05,1/2\r\n";
    std::fs::write(&path, text).unwrap();
    let mut book = Book::new();
    assert!(book.open(&path));
    let told = book.message.clone().unwrap_or_default();
    assert!(told.starts_with("8 values were kept as text"), "{told}");
    assert_eq!(book.unsaved().count(), 0);
    for (formula, sum) in [
        ("=SUM(A2:C3)", "0"),
        ("=SUM(D2:D3)", "7.5"),
        ("=LEN(A2)", "5"),
    ] {
        assert!(book.enter(0, CellRef::parse("G1").unwrap(), formula));
        let cell = book.session.execute("cell.get", json!({"cell": "G1"}));
        assert_eq!(cell.unwrap()["text"], sum, "{formula}");
    }
    let clear = json!({"range": "G1"});
    assert!(book.run("edit.clearAll", clear).is_some());
    // Changed by hand they stay text.
    assert!(book.enter(0, CellRef::parse("A2").unwrap(), "00077"));
    book.save(Then::Nothing);
    assert!(book.dialog.is_none(), "nothing is left out");
    let saved = std::fs::read_to_string(&path).unwrap();
    assert_eq!(saved, text.replace("01234,", "00077,"));

    // Nothing of the kind, and nothing to say.
    std::fs::write(&path, "a,b\r\n1,0.5\r\n0,2026-01-05\r\n-3,1/2/2026\r\n").unwrap();
    let mut book = Book::new();
    assert!(book.open(&path));
    assert_eq!(book.message, None);
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn pasting_codes_says_what_became_of_them_and_how_to_keep_them() {
    let _clipboard = agg_gui::clipboard::simulate();
    let mut book = Book::new();
    let mut paste = |text: &str| {
        agg_gui::clipboard::set_text(text);
        book.invoke(Invoke::plain("edit.paste"));
        let sheet = book.sheet().unwrap();
        let first = sheet.value(CellRef::default());
        (book.message.clone().unwrap_or_default(), first)
    };
    let (told, first) = paste("007\t3-4\n5\t2026-01-05\n");
    assert!(told.starts_with("2 values were changed"), "{told}");
    assert_eq!(first, Value::Number(7.0));
    assert_eq!(paste("5\t2026-01-05\n").0, "");
    // The advice works.
    let text = json!({"range": "A1:B2", "format": "Text"});
    book.run("home.numberFormat", text);
    agg_gui::clipboard::set_text("007\t3-4\n");
    book.invoke(Invoke::plain("edit.paste"));
    assert_eq!(book.message, None);
    let first = book.sheet().unwrap().value(CellRef::default());
    assert_eq!(first, Value::Text("007".into()));
}

#[test]
fn a_text_file_keeps_its_separator_line_ends_and_mark() {
    let path = std::env::temp_dir().join(format!("cellwell-form-{}.csv", std::process::id()));
    for (before, after) in [
        ("a;b\n1;2,5\n", "a;b\n7;2,5\n"),
        ("a,b\r\n1,2\r\n", "a,b\r\n7,2\r\n"),
        ("\u{feff}a,\u{fc}\r\n1,2\r\n", "\u{feff}a,\u{fc}\r\n7,2\r\n"),
        ("\u{feff}a,\"b\nc\"\n1,2\n", "\u{feff}a,\"b\nc\"\n7,2\n"),
    ] {
        std::fs::write(&path, before).unwrap();
        let mut book = Book::new();
        assert!(book.open(&path));
        // Twice: its own change to the file is not another program's.
        for value in ["6", "7"] {
            assert!(book.enter(0, CellRef::parse("A2").unwrap(), value));
            book.save(Then::Nothing);
            assert!(book.dialog.is_none());
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), after);
    }
    // Letters of an older encoding are told to be UTF-8 now.
    std::fs::write(&path, b"a,\xfc\n1,2\n").unwrap();
    let mut book = Book::new();
    assert!(book.open(&path));
    book.write(&path.to_string_lossy(), Then::Nothing);
    let saved = std::fs::read_to_string(&path).unwrap();
    assert_eq!(saved, "\u{feff}a,\u{fc}\n1,2\n");
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn quitting_does_not_ask_again_for_what_was_agreed_to() {
    let path = std::env::temp_dir().join(format!("cellwell-quit-{}.csv", std::process::id()));
    std::fs::write(&path, "1,2\n").unwrap();
    let mut book = Book::new();
    assert!(book.open(&path));
    assert!(book.enter(0, CellRef::parse("C1").unwrap(), "=A1+B1"));
    assert!(!book.ask_to_quit());
    assert!(matches!(book.dialog, Some(Dialog::SaveChanges { .. })));
    book.close_dialog();
    book.save(Then::Quit);
    assert!(
        matches!(book.dialog, Some(Dialog::Replace { .. })),
        "says what is lost"
    );
    book.close_dialog();
    book.write(&path.to_string_lossy(), Then::Quit);
    assert!(book.dialog.is_none() && book.ask_to_quit());
    // Something new is asked about.
    assert!(book.enter(0, CellRef::parse("C2").unwrap(), "=A1"));
    book.quit = false;
    assert!(!book.ask_to_quit());
    std::fs::remove_file(&path).unwrap();
}
