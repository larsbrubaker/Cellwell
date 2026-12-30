//! What the grid offers and shows without being asked: a range to sum, entries of a list, marks
//! on doubtful cells, the cells of a chart, and where a sheet was scrolled to.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use gridcraft_engine::model::{ObjKind, ObjRef};
use rig::*;
use serde_json::json;

fn numbers() -> Rig {
    let mut rig = Rig::new(Book::new());
    for (cell, n) in [
        ("B1", "1"),
        ("B2", "2"),
        ("B3", "3"),
        ("C1", "10"),
        ("C2", "20"),
    ] {
        rig.set(cell, n);
    }
    rig
}

fn draft(rig: &Rig) -> String {
    let book = rig.book.borrow();
    let draft = book.draft.as_ref().expect("an open editor").borrow();
    draft.text.clone()
}

fn auto_sum(rig: &mut Rig, cell: &str) {
    rig.run("selection.set", json!({"range": cell}));
    pick(rig, "formulas.autoSum", json!({"function": "SUM"}));
    rig.frame();
}

#[test]
fn a_press_or_an_arrow_takes_the_place_of_the_range_to_sum() {
    let mut rig = numbers();
    auto_sum(&mut rig, "B4");
    assert_eq!(draft(&rig), "=SUM(B1:B3)");
    rig.drag(at(2.0, 0.0), at(2.0, 1.0));
    assert_eq!(draft(&rig), "=SUM(C1:C2)");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("B4"), "30");

    auto_sum(&mut rig, "B4");
    rig.type_text("C1");
    assert_eq!(draft(&rig), "=SUM(C1)");
    rig.key(Key::Escape, NONE);

    // Nothing to sum: the caret waits between the parentheses.
    auto_sum(&mut rig, "H9");
    rig.type_text("B1");
    assert_eq!(draft(&rig), "=SUM(B1)");
}

#[test]
fn a_list_is_searched_by_any_of_its_words() {
    let mut rig = Rig::new(Book::new());
    let source = "Los Angeles,New York,New Orleans,York";
    let rule = json!({"range": "A1", "type": "list", "formula1": source});
    rig.run("data.validation", rule);
    rig.type_text("yor");
    rig.frame();
    rig.key(Key::ArrowDown, NONE);
    rig.key(Key::Tab, NONE);
    rig.key(Key::Enter, NONE);
    let entered = rig.text("A1");
    assert!(
        ["New York", "York"].contains(&entered.as_str()),
        "{entered}"
    );
}

#[test]
fn a_number_kept_as_text_is_marked_and_converted() {
    let mut rig = Rig::new(Book::new());
    rig.set("C3", "'12");
    rig.run("selection.set", json!({"range": "C3"}));
    rig.frame();
    // Beside the cell, on its left.
    let (x, y) = at(2.0, 2.0);
    let left = x - f64::from(rig.width(2)) / 2.0;
    rig.click(left - 14.0, y, NONE);
    assert!(rig.grid().menu_is_open());
    rig.key(Key::ArrowDown, NONE);
    rig.key(Key::Enter, NONE);
    rig.frame();
    rig.set("C4", "=C3*2");
    assert_eq!(rig.text("C4"), "24");
    let book = rig.book.borrow();
    let cell = gridcraft_engine::core::CellRef::new(2, 2);
    let value = book.sheet().unwrap().value(cell);
    assert!(value.is_number());
}

#[test]
fn a_formula_that_comes_back_to_itself_is_named() {
    let mut rig = Rig::new(Book::new());
    rig.set("B2", "=B2+1");
    rig.frame();
    let circular = rig.book.borrow().doc().unwrap().calc.circular.len();
    assert_eq!(circular, 1);
    assert_eq!(
        rig.book.borrow().circular().as_deref(),
        Some("Circular reference: B2")
    );
}

#[test]
fn a_corner_of_a_charts_values_takes_in_more_rows() {
    let mut rig = Rig::new(Book::new());
    for (i, n) in ["1", "2", "3", "4", "5"].iter().enumerate() {
        rig.set(&format!("A{}", i + 1), n);
    }
    rig.run(
        "insert.chart",
        json!({"type": "column", "range": "A1:A3", "at": "E2"}),
    );
    let id = rig.book.borrow().sheet().unwrap().charts[0].id;
    let chart = ObjRef::new(ObjKind::Chart, id);
    rig.book.borrow_mut().select_object(Some(chart));
    rig.frame();
    let values = |rig: &Rig| {
        rig.book.borrow().sheet().unwrap().charts[0].series[0]
            .values
            .clone()
    };
    let before = values(&rig);
    let (x, y) = at(0.0, 2.0);
    let half = (f64::from(rig.width(0)) / 2.0, rig.row_height(2) / 2.0);
    let corner = (x + half.0, y + half.1);
    let (_, down) = at(0.0, 4.0);
    rig.drag(corner, (corner.0, down));
    let after = values(&rig);
    assert_ne!(before, after);
    assert!(after.ends_with("$A$5"), "{before} became {after}");
    assert_eq!(rig.book.borrow().object(), Some(chart), "it stays selected");
}

#[test]
fn a_sheet_comes_back_where_it_was_scrolled_to() {
    let name = format!("cellwell-scrolled-{}.xlsx", std::process::id());
    let path = std::env::temp_dir().join(name);
    let mut rig = Rig::new(Book::new());
    rig.set("A200", "far");
    rig.frame();
    rig.grid().scroll_by(0.0, 1000.0);
    rig.frame();
    let was = rig.grid().scroll().1;
    assert!(was > 500.0);
    // Another tab in front of it moves it along; its place goes with it.
    rig.run("home.insertSheet", json!({}));
    rig.frame();
    assert_eq!(rig.grid().scroll().1, 0.0);
    let far = rig.sheets().iter().position(|s| s == "Sheet1").unwrap();
    rig.run("sheet.activate", json!({"sheet": far}));
    rig.frame();
    assert_eq!(rig.grid().scroll().1, was);
    rig.book
        .borrow_mut()
        .write(path.to_str().unwrap(), cellwell_core::files::Then::Nothing);

    let mut book = Book::new();
    let opened = book.open(&path);
    std::fs::remove_file(&path).unwrap();
    assert!(opened);
    let mut rig = Rig::new(book);
    rig.frame();
    let row = rig.row_height(0);
    assert!(
        (rig.grid().scroll().1 - was).abs() <= row,
        "{was} {}",
        rig.grid().scroll().1
    );
    assert!(!rig.dirty());
}

#[test]
fn the_active_row_is_tinted_when_asked() {
    let mut rig = Rig::new(Book::new());
    rig.frame();
    let plain = rig.pixels.pixels_flipped().to_vec();
    pick(&mut rig, "app.highlightRow", json!({}));
    rig.frame();
    assert_ne!(plain, rig.pixels.pixels_flipped().to_vec());
    assert!(rig.book.borrow().settings().contains("\"rowLight\": true"));
    assert!(!rig.dirty());
}
