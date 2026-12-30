//! The button that stays after a fill or a paste.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use rig::*;
use serde_json::json;

fn offered(rig: &Rig) -> Option<String> {
    rig.book.borrow().offered().map(|r| r.a1())
}

fn instead(rig: &mut Rig, id: &str, params: serde_json::Value) {
    let invoke = Invoke::new("app.instead", json!({"id": id, "params": params}));
    rig.book.borrow_mut().queue(invoke);
    rig.frame();
    rig.frame();
}

/// The first two cells, dragged down to the fifth by the fill handle.
fn filled() -> Rig {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    rig.set("A2", "2");
    rig.run("selection.set", json!({"range": "A1:A2"}));
    rig.frame();
    let (x, y) = at(0.5, 1.5);
    rig.drag((x, y), at(0.0, 4.0));
    rig.frame();
    rig
}

#[test]
fn a_fill_can_be_changed_to_a_copy() {
    let mut rig = filled();
    assert_eq!(rig.text("A5"), "5");
    assert_eq!(offered(&rig).as_deref(), Some("A1:A5"));
    let params = json!({"source": "A1:A2", "target": "A1:A5", "mode": "copy"});
    instead(&mut rig, "edit.autoFill", params);
    assert_eq!(rig.text("A5"), "1");
    assert_eq!(offered(&rig).as_deref(), Some("A1:A5"), "and again");
    // One undo takes it back, as if it had been done that way at first.
    rig.key(Key::Char('z'), CTRL);
    assert_eq!((rig.text("A3"), rig.text("A2")), ("".into(), "2".into()));
    assert_eq!(offered(&rig), None);
}

#[test]
fn its_button_opens_the_ways() {
    let mut rig = filled();
    let without = rig.pixels.pixels_flipped();
    // Under the corner of A5.
    let (x, y) = at(0.5, 4.5);
    rig.click(x + 14.0, y + 12.0, NONE);
    rig.frame();
    assert_ne!(without, rig.pixels.pixels_flipped(), "a menu is open");
    assert_eq!(rig.text("A5"), "5");
    assert_eq!(rig.selected(), "A1:A5", "no cell was pressed");
    // The first way copies.
    rig.key(Key::ArrowDown, NONE);
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(rig.text("A5"), "1");
}

#[test]
fn a_paste_can_be_changed_to_values() {
    let _clipboard = agg_gui::clipboard::simulate();
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "4");
    rig.set("B1", "=A1*2");
    rig.run("selection.set", json!({"range": "B1"}));
    rig.key(Key::Char('c'), CTRL);
    rig.run("selection.set", json!({"range": "D3"}));
    rig.key(Key::Char('v'), CTRL);
    assert_eq!(
        (rig.text("D3"), offered(&rig)),
        ("0".into(), Some("D3".into()))
    );
    instead(
        &mut rig,
        "edit.pasteSpecial",
        json!({"what": "values", "at": "D3"}),
    );
    assert_eq!(rig.text("D3"), "8");
    // Anything else ends it, and it can no longer be asked for.
    rig.set("F1", "x");
    assert_eq!(offered(&rig), None);
    instead(
        &mut rig,
        "edit.pasteSpecial",
        json!({"what": "all", "at": "D3"}),
    );
    assert_eq!((rig.text("D3"), rig.text("F1")), ("8".into(), "x".into()));
}

#[test]
fn a_way_that_is_refused_leaves_it_as_it_was() {
    let mut rig = filled();
    let params = json!({"source": "A1:A2", "target": "C1:C5", "mode": "copy"});
    instead(&mut rig, "edit.autoFill", params);
    assert_eq!(rig.text("A5"), "5");
}
