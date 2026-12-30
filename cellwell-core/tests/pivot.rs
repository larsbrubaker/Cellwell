//! PivotTables: made, arranged in their field list, and changed from their menus.

mod rig;

use agg_gui::Key;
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
        _ => panic!("the field list"),
    }
}

/// A list of sales, and an empty PivotTable of it with its field list open.
fn started() -> Rig {
    let mut rig = Rig::new(Book::new());
    let rows = [
        ["Place", "Fruit", "Sold"],
        ["East", "Apple", "5"],
        ["West", "Pear", "3"],
        ["East", "Pear", "8"],
        ["West", "Apple", "1"],
    ];
    for (r, row) in rows.iter().enumerate() {
        for (c, text) in ["A", "B", "C"].iter().zip(row) {
            rig.set(&format!("{c}{}", r + 1), text);
        }
    }
    rig.run("selection.set", json!({"range": "A1"}));
    pick(&mut rig, "insert.pivotTable", json!({}));
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(listed(&rig).len(), 3, "{:?}", rig.book.borrow().message);
    rig
}

/// The list is under its buttons, after a gap and its headers.
fn click_row(rig: &mut Rig, row: usize) {
    rig.frame();
    let above = button(rig, "Rows").expect("the buttons");
    let top = above.y + above.height + 8.0 + 24.0;
    press_at(rig, above.x + 30.0, top + 24.0 * row as f64 + 12.0);
}

/// Every text on the sheet, so a test need not know where the report puts it.
fn texts(rig: &Rig) -> Vec<String> {
    let mut out = Vec::new();
    for row in 1..15 {
        for col in ["A", "B", "C", "D", "E"] {
            let text = rig.text(&format!("{col}{row}"));
            if !text.is_empty() {
                out.push(text);
            }
        }
    }
    out
}

#[test]
fn fields_are_put_in_rows_columns_and_values_and_taken_out() {
    let mut rig = started();
    click_row(&mut rig, 0);
    press_button(&mut rig, "Rows");
    click_row(&mut rig, 1);
    press_button(&mut rig, "Rows");
    click_row(&mut rig, 2);
    press_button(&mut rig, "Values");
    let rows = listed(&rig);
    assert_eq!(rows[0][1], "Rows, 1");
    assert_eq!(rows[1][1], "Rows, 2");
    assert_eq!(
        (rows[2][1].as_str(), rows[2][2].as_str()),
        ("Values", "Sum of Sold")
    );
    assert!(texts(&rig).contains(&"17".to_string()), "{:?}", texts(&rig));
    click_row(&mut rig, 1);
    press_button(&mut rig, "Up");
    assert_eq!(listed(&rig)[1][1], "Rows, 1");
    press_button(&mut rig, "Columns");
    assert_eq!(listed(&rig)[1][1], "Columns, 1", "it is in one place only");
    press_button(&mut rig, "Remove");
    assert_eq!(listed(&rig)[1][1], "");
    assert!(!texts(&rig).contains(&"Pear".to_string()));
}

#[test]
fn a_value_is_changed_to_an_average_and_a_field_shows_only_some_items() {
    let mut rig = started();
    click_row(&mut rig, 0);
    press_button(&mut rig, "Rows");
    click_row(&mut rig, 2);
    press_button(&mut rig, "Values");
    press_button(&mut rig, "Edit...");
    let sent = match &rig.book.borrow().dialog {
        Some(Dialog::Form(open)) => open.params().expect("complete"),
        _ => panic!("its settings"),
    };
    assert_eq!(
        (&sent["func"], &sent["showAs"]),
        (&json!("sum"), &json!("normal"))
    );
    rig.key(Key::Escape, NONE);
    rig.frame();
    let what = match &rig.book.borrow().dialog {
        Some(Dialog::Manager(_)) => "list",
        Some(Dialog::Form(_)) => "form",
        Some(_) => "other",
        None => "none",
    };
    assert_eq!(what, "list");
    // A field that is not summed up opens what it shows.
    click_row(&mut rig, 0);
    press_button(&mut rig, "Edit...");
    let only = named(&mut rig, "Show only").expect("the items");
    press_at(&mut rig, only.x + 20.0, only.y + 10.0);
    rig.type_text("East");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert!(
        !texts(&rig).contains(&"West".to_string()),
        "{:?}",
        texts(&rig)
    );
    assert!(texts(&rig).contains(&"13".to_string()));
}

#[test]
fn its_menus_come_with_it_and_every_choice_in_them_works() {
    let mut rig = started();
    click_row(&mut rig, 0);
    press_button(&mut rig, "Rows");
    click_row(&mut rig, 2);
    press_button(&mut rig, "Values");
    press_button(&mut rig, "Close");
    use cellwell_core::commands::{Reach, reach};
    let mut refused = Vec::new();
    for spec in gridcraft_engine::command_specs() {
        if !(spec.id.starts_with("pivot.") || spec.id == "insert.pivotChart")
            || matches!(spec.id, "pivot.delete" | "pivot.showDetails")
        {
            continue;
        }
        let given: Vec<Json> = match reach(spec.id) {
            Some(Reach::Run) => vec![json!({})],
            Some(Reach::Choices(c)) if spec.id != "insert.pivotChart" => {
                let read = |p: &str| serde_json::from_str(p).expect("as JSON");
                c.iter().map(|(_, p)| read(p)).collect()
            }
            Some(Reach::Choices(_)) => vec![json!({"type": "column"})],
            _ => continue,
        };
        for params in given {
            pick(&mut rig, spec.id, params.clone());
            if let Some(why) = &rig.book.borrow().message {
                refused.push(format!("{} {params}: {why}", spec.id));
            }
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
    pick(&mut rig, "pivot.delete", json!({}));
    assert!(rig.book.borrow().sheet().unwrap().pivots.is_empty());
}
