//! Slicers, buttons, sliders, spin buttons and equations on the sheet.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use cellwell_core::dialogs::Dialog;
use gridcraft_engine::model::ObjKind;
use rig::*;
use serde_json::{Value as Json, json};

fn pick(rig: &mut Rig, id: &str, params: Json) {
    rig.book.borrow_mut().queue(Invoke::new(id, params));
    rig.frame();
    rig.frame();
}

/// The top left corner of a cell.
fn corner(col: f64, row: f64) -> (f64, f64) {
    let (x, y) = at(col, row);
    (x - 32.0, y - 10.0)
}

fn sent(rig: &Rig) -> Json {
    match &rig.book.borrow().dialog {
        Some(Dialog::Form(open)) => open.params().expect("complete"),
        _ => panic!("a dialog"),
    }
}

fn message(rig: &Rig) -> Option<String> {
    rig.book.borrow().message.clone()
}

/// A table of three places, with a slicer of them at D1.
fn sliced() -> Rig {
    let mut rig = Rig::new(Book::new());
    let rows = [
        ("Place", "Sold"),
        ("East", "1"),
        ("West", "2"),
        ("East", "3"),
        ("North", "4"),
    ];
    for (i, (a, b)) in rows.into_iter().enumerate() {
        rig.set(&format!("A{}", i + 1), a);
        rig.set(&format!("B{}", i + 1), b);
    }
    rig.run(
        "insert.table",
        json!({"range": "A1:B5", "hasHeaders": true}),
    );
    rig.run("selection.set", json!({"range": "A2"}));
    pick(&mut rig, "insert.slicer", json!({}));
    assert_eq!(sent(&rig)["column"], json!("Place"));
    rig.key(Key::Enter, NONE);
    assert_eq!(message(&rig), None);
    let id = rig
        .book
        .borrow()
        .object()
        .expect("the new one is selected")
        .id;
    rig.run(
        "object.move",
        json!({"kind": "slicer", "id": id, "at": "D1", "dx": 0, "dy": 0}),
    );
    rig.frame();
    rig
}

fn hidden(rig: &Rig) -> Vec<u32> {
    let book = rig.book.borrow();
    let sheet = book.sheet().unwrap();
    (0..5).filter(|r| sheet.is_row_hidden(*r)).collect()
}

/// The middle of a slicer's tile, counted from 0.
fn tile(i: f64) -> (f64, f64) {
    let (x, y) = corner(3.0, 0.0);
    (x + 60.0, y + 28.0 + 6.0 + 12.0 + 27.0 * i)
}

#[test]
fn a_slicers_values_filter_the_table_and_its_cross_shows_all() {
    let mut rig = sliced();
    let (x, y) = tile(1.0);
    rig.click(x, y, NONE);
    let slicers = rig.book.borrow().sheet().unwrap().slicers.clone();
    assert_eq!(
        hidden(&rig),
        [1, 3, 4],
        "only West shows: {:?} {slicers:?}",
        message(&rig)
    );
    let (x, y) = tile(0.0);
    rig.click(x, y, CTRL);
    assert_eq!(hidden(&rig), [4], "East as well");
    let (x, y) = corner(3.0, 0.0);
    rig.click(x + 168.0 - 12.0, y + 14.0, NONE);
    assert!(hidden(&rig).is_empty());
}

#[test]
fn a_slicer_is_moved_by_its_header() {
    let mut rig = sliced();
    let (x, y) = corner(3.0, 0.0);
    rig.drag((x + 40.0, y + 14.0), (x + 40.0 + 64.0, y + 14.0 + 20.0));
    let book = rig.book.borrow();
    let anchor = book.sheet().unwrap().slicers[0].anchor;
    assert_eq!(
        (anchor.cell.a1().as_str(), anchor.dx, anchor.dy),
        ("E2", 0.0, 0.0)
    );
}

#[test]
fn a_slider_sets_its_cell_in_one_step_that_can_be_undone() {
    let mut rig = Rig::new(Book::new());
    rig.run(
        "insert.slider",
        json!({"at": "D4", "link": "$A$1", "width": 218, "height": 20, "value": 0}),
    );
    rig.frame();
    let (x, y) = corner(3.0, 3.0);
    let y = y + 10.0;
    rig.press(x + 9.0, y, NONE);
    for step in 1..=5 {
        rig.move_to(x + 9.0 + f64::from(step) * 20.0, y);
        rig.frame();
    }
    rig.release(x + 109.0, y);
    rig.frame();
    // The thumb is 18 wide, so it travels 200: half way is 50, give or take a pixel.
    let half = rig.text("A1");
    assert!(half == "50" || half == "51", "{half}");
    rig.run("edit.undo", json!({}));
    assert_ne!(rig.text("A1"), half);
}

#[test]
fn a_spin_button_goes_up_and_down_by_its_step() {
    let mut rig = Rig::new(Book::new());
    rig.run(
        "insert.spinButton",
        json!({"at": "D4", "link": "$A$1", "width": 24, "height": 40, "step": 5, "value": 10}),
    );
    rig.frame();
    let (x, y) = corner(3.0, 3.0);
    rig.click(x + 12.0, y + 8.0, NONE);
    assert_eq!(rig.text("A1"), "15");
    rig.click(x + 12.0, y + 32.0, NONE);
    rig.click(x + 12.0, y + 32.0, NONE);
    assert_eq!(rig.text("A1"), "5");
}

#[test]
fn a_button_is_given_something_to_do_and_does_it_when_let_go_on() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "7");
    rig.run(
        "insert.button",
        json!({"at": "D4", "text": "Clear", "width": 100, "height": 30}),
    );
    rig.frame();
    let (x, y) = corner(3.0, 3.0);
    // Ctrl takes hold of it in place of pressing it.
    rig.click(x + 50.0, y + 15.0, CTRL);
    assert_eq!(
        rig.book.borrow().object().map(|o| o.kind),
        Some(ObjKind::Control)
    );
    pick(&mut rig, "control.assign", json!({}));
    assert_eq!(sent(&rig)["command"], json!("formulas.calculateNow"));
    let field = named(&mut rig, "Command").expect("the command");
    press_at(&mut rig, field.x + 20.0, field.y + 10.0);
    rig.key(Key::Char('a'), CTRL);
    rig.type_text("edit.clearContents");
    rig.key(Key::Enter, NONE);
    assert_eq!(message(&rig), None);
    let (cx, cy) = at(0.0, 0.0);
    rig.click(cx, cy, NONE);
    // Sliding off it before letting go does nothing.
    rig.drag((x + 50.0, y + 15.0), (x + 50.0, y + 80.0));
    assert_eq!(rig.text("A1"), "7");
    rig.click(x + 50.0, y + 15.0, NONE);
    if rig.book.borrow().dialog.is_some() {
        let run = button(&mut rig, "Run").expect("asks first");
        press_at(&mut rig, run.x + 10.0, run.y + 10.0);
        rig.frame();
    }
    assert_eq!(message(&rig), None);
    assert_eq!(rig.text("A1"), "");
}

#[test]
fn an_equation_is_drawn_in_its_colour_and_edited() {
    let mut rig = Rig::new(Book::new());
    rig.run("selection.set", json!({"range": "D4"}));
    pick(&mut rig, "insert.equation", json!({}));
    assert_eq!(sent(&rig)["color"], json!("auto"));
    rig.key(Key::Enter, NONE);
    assert_eq!(message(&rig), None);
    assert_eq!(
        rig.book.borrow().object().map(|o| o.kind),
        Some(ObjKind::Equation)
    );
    let anchor = rig.book.borrow().sheet().unwrap().shapes[0].anchor;
    let (x, y) = corner(3.0, 3.0);
    let pixels = rig.pixels.pixels_flipped();
    let mut dark = 0;
    for row in 4..anchor.height as usize - 4 {
        for col in 4..anchor.width as usize - 4 {
            let i = ((y + MENU) as usize + row) * SIZE.width as usize + x as usize + col;
            dark += usize::from(pixels[i * 4..i * 4 + 3].iter().all(|c| *c < 110));
        }
    }
    assert!(dark > 80, "{dark}");
    pick(&mut rig, "equation.edit", json!({}));
    assert!(
        sent(&rig)["latex"]
            .as_str()
            .is_some_and(|t| t.contains("frac"))
    );
}
