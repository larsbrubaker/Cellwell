//! What a saved file keeps.

use cellwell_core::Book;
use cellwell_core::dialogs::Dialog;
use cellwell_core::files::{FileAsk, Then};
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
