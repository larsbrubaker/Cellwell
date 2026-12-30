//! Several objects at once, and icons.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::commands::{Invoke, Reach, reach};
use rig::*;
use serde_json::{Value as Json, json};

fn pick(rig: &mut Rig, id: &str, params: Json) {
    rig.book.borrow_mut().queue(Invoke::new(id, params));
    rig.frame();
    rig.frame();
}

/// Where the shapes start, in the sheet's units.
fn lefts(rig: &Rig) -> Vec<f64> {
    let book = rig.book.borrow();
    let sheet = book.sheet().expect("a sheet");
    let left = |a: gridcraft_engine::model::Anchor| sheet.col_left(a.cell.col) + f64::from(a.dx);
    sheet.shapes.iter().map(|s| left(s.anchor)).collect()
}

fn with_two() -> Rig {
    let mut rig = Rig::new(Book::new());
    for (at, text) in [("B3", "one"), ("D9", "two")] {
        let params =
            json!({"kind": "rectangle", "at": at, "width": 80, "height": 40, "text": text});
        rig.run("insert.shape", params);
    }
    rig.book.borrow_mut().select_object(None);
    rig.frame();
    let (first, second) = (at(1.0, 2.5), at(3.0, 8.5));
    rig.click(first.0 + 30.0, first.1 + 10.0, NONE);
    rig.click(second.0 + 30.0, second.1 + 10.0, SHIFT);
    assert_eq!(rig.book.borrow().objects().len(), 2);
    rig
}

#[test]
fn objects_picked_with_shift_are_aligned_moved_and_deleted_together() {
    let mut rig = with_two();
    let before = lefts(&rig);
    assert!((before[1] - before[0]).abs() > 50.0);
    rig.key(Key::ArrowRight, NONE);
    let moved = lefts(&rig);
    for (a, b) in before.iter().zip(&moved) {
        assert!((b - a - 1.0).abs() < 0.2, "{before:?} {moved:?}");
    }
    rig.run("edit.undo", json!({}));
    assert_eq!(lefts(&rig), before, "one step");
    pick(&mut rig, "arrange.align", json!({"align": "left"}));
    let now = lefts(&rig);
    assert!((now[1] - now[0]).abs() < 0.2, "{now:?}");
    rig.key(Key::Delete, NONE);
    assert!(lefts(&rig).is_empty());
}

#[test]
fn dragging_one_of_several_takes_the_others() {
    let mut rig = with_two();
    let before = lefts(&rig);
    let (x, y) = at(3.0, 8.5);
    rig.drag((x + 30.0, y + 10.0), (x + 70.0, y + 10.0));
    let after = lefts(&rig);
    for (a, b) in before.iter().zip(&after) {
        assert!((b - a - 40.0).abs() < 1.5, "{before:?} {after:?}");
    }
    // Pressed without moving it, one is picked alone.
    rig.click(x + 70.0, y + 10.0, NONE);
    assert_eq!(rig.book.borrow().objects().len(), 1);
}

#[test]
fn aligning_one_object_says_how_to_pick_more() {
    let mut rig = with_two();
    rig.key(Key::Escape, NONE);
    let (x, y) = at(1.0, 2.5);
    rig.click(x + 30.0, y + 10.0, NONE);
    pick(&mut rig, "arrange.align", json!({"align": "left"}));
    let said = rig.book.borrow().message.clone();
    assert!(said.is_some_and(|m| m.contains("Shift")));
}

#[test]
fn every_icon_is_a_drawing_of_its_own() {
    let Some(Reach::Choices(icons)) = reach("insert.icons") else {
        panic!("a choice of icons");
    };
    let mut seen = Vec::new();
    for (label, params) in icons {
        let mut rig = Rig::new(Book::new());
        rig.run("selection.set", json!({"range": "C4"}));
        pick(
            &mut rig,
            "insert.icons",
            serde_json::from_str(params).expect("as JSON"),
        );
        assert_eq!(rig.book.borrow().message, None, "{label}");
        rig.book.borrow_mut().select_object(None);
        rig.frame();
        let pixels = rig.pixels.pixels_flipped();
        assert!(!seen.contains(&pixels), "{label}");
        seen.push(pixels);
    }
    assert_eq!(seen.len(), 12);
}
