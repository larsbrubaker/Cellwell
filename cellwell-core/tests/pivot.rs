//! PivotTables: made, arranged in their field list, and changed from their menus.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::dialogs::Dialog;
use rig::*;
use serde_json::{Value as Json, json};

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

#[test]
fn a_double_click_on_a_value_lists_its_records() {
    let mut rig = started();
    for (row, place) in [(0, "Rows"), (2, "Values")] {
        click_row(&mut rig, row);
        press_button(&mut rig, place);
    }
    rig.key(Key::Escape, NONE);
    rig.frame();
    let report = rig.book.borrow().sheet().unwrap().pivots[0].last_range;
    let start = report.expect("a report").start;
    let sheets = rig.sheets().len();
    // The heading is not a value: it says so and nothing opens.
    let (col, row) = (f64::from(start.col), f64::from(start.row));
    let (x, y) = at(col, row);
    rig.double_click(x, y);
    rig.frame();
    assert_eq!(rig.sheets().len(), sheets);
    assert!(rig.book.borrow().draft.is_none(), "nothing to type in");
    // The report has made its columns as wide as they need.
    let left: f64 = (0..=start.col).map(|c| f64::from(rig.width(c))).sum();
    let (x, y) = (36.0 + left + 10.0, at(col, row + 1.0).1);
    rig.double_click(x, y);
    rig.frame();
    assert_eq!(
        rig.sheets().len(),
        sheets + 1,
        "{:?}",
        rig.book.borrow().message
    );
    assert_eq!(
        (rig.text("A1"), rig.text("A2")),
        ("Place".into(), "East".into())
    );
    assert_eq!((rig.text("C2"), rig.text("C3")), ("5".into(), "8".into()));
}

/// Where the areas are in the window, and the names in them, by the engine's order.
fn arranged(rig: &Rig) -> [Vec<String>; 4] {
    let book = rig.book.borrow();
    let pivot = &book.sheet().unwrap().pivots[0];
    let axis = |f: &[gridcraft_engine::model::PivotField]| {
        f.iter().map(|f| f.source_col.clone()).collect::<Vec<_>>()
    };
    [
        pivot.filters.iter().map(|f| f.source_col.clone()).collect(),
        axis(&pivot.columns),
        axis(&pivot.rows),
        pivot.values.iter().map(|v| v.name.clone()).collect(),
    ]
}

/// The middle of the `row`th name of an area, or the `row`th field of the list for area 9.
fn spot(rig: &mut Rig, area: usize, row: f64) -> (f64, f64) {
    let b = named(rig, "Areas").expect("the areas");
    let (x, y) = if area == 9 {
        (b.x + 40.0, b.y + 24.0 + 24.0 * row + 12.0)
    } else {
        let width = b.width / 4.0;
        (
            b.x + width * (area as f64 + 0.5),
            b.y + b.height - 128.0 + 22.0 + 20.0 * row + 10.0,
        )
    };
    // The rig counts drags from under the menus.
    (x, y - MENU)
}

fn carry(rig: &mut Rig, from: (usize, f64), to: (usize, f64)) {
    let (from, to) = (spot(rig, from.0, from.1), spot(rig, to.0, to.1));
    rig.drag(from, to);
    rig.frame();
}

#[test]
fn fields_are_dragged_between_the_list_and_the_areas() {
    let mut rig = started();
    carry(&mut rig, (9, 0.0), (2, 0.0));
    carry(&mut rig, (9, 1.0), (2, 0.9));
    carry(&mut rig, (9, 2.0), (3, 0.0));
    assert_eq!(arranged(&rig)[2], ["Place", "Fruit"]);
    assert_eq!(arranged(&rig)[3], ["Sum of Sold"]);
    // Up in its own area, by letting go over the upper half of the first.
    carry(&mut rig, (2, 1.0), (2, -0.3));
    assert_eq!(arranged(&rig)[2], ["Fruit", "Place"]);
    // Let go where it was, it stays; and down again.
    carry(&mut rig, (2, 0.0), (2, 0.4));
    assert_eq!(arranged(&rig)[2], ["Fruit", "Place"]);
    carry(&mut rig, (2, 0.0), (2, 1.4));
    assert_eq!(arranged(&rig)[2], ["Place", "Fruit"]);
    // To another area, and by the list out of that again.
    carry(&mut rig, (2, 1.0), (1, 0.0));
    assert_eq!(arranged(&rig)[1..3], [vec!["Fruit"], vec!["Place"]]);
    carry(&mut rig, (9, 1.0), (0, 0.0));
    assert_eq!(arranged(&rig)[0], ["Fruit"]);
    assert!(arranged(&rig)[1].is_empty());
    // Out of them all.
    carry(&mut rig, (0, 0.0), (9, 1.0));
    assert!(arranged(&rig)[0].is_empty());
    // Escape puts it back, and the dialog stays.
    let (from, to) = (spot(&mut rig, 2, 0.0), spot(&mut rig, 1, 0.0));
    rig.press(from.0, from.1, NONE);
    rig.move_to(to.0, to.1);
    rig.key(Key::Escape, NONE);
    rig.release(to.0, to.1);
    rig.frame();
    assert_eq!(arranged(&rig)[2], ["Place"]);
    assert_eq!(listed(&rig).len(), 3);
}

#[test]
fn the_heading_of_several_values_has_a_place_too() {
    let mut rig = started();
    carry(&mut rig, (9, 0.0), (2, 0.0));
    carry(&mut rig, (9, 2.0), (3, 0.0));
    carry(&mut rig, (9, 2.0), (3, 0.9));
    assert_eq!(arranged(&rig)[3].len(), 2);
    let on_rows = |rig: &Rig| rig.book.borrow().sheet().unwrap().pivots[0].values_on_rows;
    assert!(!on_rows(&rig));
    carry(&mut rig, (1, 0.0), (2, 0.9));
    assert!(on_rows(&rig), "{:?}", arranged(&rig));
    carry(&mut rig, (2, 1.0), (1, 0.0));
    assert!(!on_rows(&rig));
}

#[test]
fn a_field_moved_to_another_area_keeps_how_it_was_sorted() {
    let mut rig = started();
    click_row(&mut rig, 0);
    press_button(&mut rig, "Rows");
    let id = rig.book.borrow().sheet().unwrap().pivots[0].id;
    rig.run(
        "pivot.sort",
        json!({"pivot": id, "field": "Place", "descending": true}),
    );
    let before = format!("{:?}", rig.book.borrow().sheet().unwrap().pivots[0].rows[0]);
    press_button(&mut rig, "Columns");
    let after = format!(
        "{:?}",
        rig.book.borrow().sheet().unwrap().pivots[0].columns[0]
    );
    assert_eq!(before, after);
}
