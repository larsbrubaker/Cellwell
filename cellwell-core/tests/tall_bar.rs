//! The formula bar when it shows several lines.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use rig::*;
use serde_json::json;

const CTRL_SHIFT: agg_gui::Modifiers = agg_gui::Modifiers {
    ctrl: true,
    shift: true,
    ..NONE
};

fn height(rig: &mut Rig) -> f64 {
    named(rig, "FormulaStrip").unwrap().height
}

fn caret(rig: &Rig) -> usize {
    let book = rig.book.borrow();
    let draft = book.draft.as_ref().expect("an open editor").borrow();
    draft.cursor
}

#[test]
fn it_grows_and_shrinks_with_its_key_and_its_button() {
    let mut rig = Rig::new(Book::new());
    let low = height(&mut rig);
    rig.key(Key::Char('u'), CTRL_SHIFT);
    rig.frame();
    let tall = height(&mut rig);
    assert!(tall > 3.0 * low);
    assert!(rig.book.borrow().settings().contains("\"tallBar\": true"));
    let bar = named(&mut rig, "FormulaStrip").unwrap();
    press_at(&mut rig, bar.x + bar.width - 10.0, bar.y + 14.0);
    assert_eq!(height(&mut rig), low);
}

#[test]
fn what_is_being_typed_stays_open() {
    let mut rig = Rig::new(Book::new());
    rig.type_text("=1+");
    rig.key(Key::Char('u'), CTRL_SHIFT);
    rig.frame();
    rig.type_text("2");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A1"), "3");
}

#[test]
fn a_press_on_a_lower_line_puts_the_caret_there() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "first\nsecond\nthird");
    rig.book.borrow_mut().tall_bar = true;
    rig.run("selection.set", json!({"range": "A1"}));
    rig.frame();
    rig.frame();
    let bar = named(&mut rig, "FormulaStrip").unwrap();
    let line = |i: f64| bar.y + 14.0 + i * 18.0;
    // Far to the right of the text is the end of its line, before the break.
    press_at(&mut rig, bar.x + 700.0, line(1.0));
    assert_eq!(caret(&rig), "first\nsecond".len());
    press_at(&mut rig, bar.x + 700.0, line(0.0));
    assert_eq!(caret(&rig), "first".len());
    press_at(&mut rig, bar.x + 700.0, line(4.0));
    assert_eq!(caret(&rig), "first\nsecond\nthird".len());
}
