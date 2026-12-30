//! Rules about what a cell may hold, asked while entering.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use rig::*;
use serde_json::json;

/// A1 takes whole numbers from 1 to 10, with a rule of this style.
fn ruled(style: &str) -> Rig {
    let mut rig = Rig::new(Book::new());
    let rule = json!({
        "range": "A1:A5", "type": "whole", "operator": "between", "formula1": "1",
        "formula2": "10", "errorStyle": style, "errorTitle": "Rooms", "errorMessage": "1 to 10 only.",
    });
    rig.run("data.validation", rule);
    rig.run("selection.set", json!({"range": "A1"}));
    rig.frame();
    rig
}

fn editing(rig: &Rig) -> bool {
    rig.book.borrow().draft.is_some()
}

#[test]
fn a_rule_refuses_what_it_does_not_allow() {
    let mut rig = ruled("stop");
    rig.type_text("50");
    rig.key(Key::Enter, NONE);
    assert!(editing(&rig), "the text stays to be put right");
    assert_eq!((rig.text("A1"), rig.selected()), ("".into(), "A1".into()));
    rig.key(Key::Enter, NONE);
    assert!(editing(&rig), "asking twice changes nothing");
    rig.key(Key::Backspace, NONE);
    rig.key(Key::Enter, NONE);
    assert_eq!((rig.text("A1"), rig.selected()), ("5".into(), "A2".into()));
}

#[test]
fn escape_leaves_the_old_value() {
    let mut rig = ruled("stop");
    rig.type_text("7");
    rig.key(Key::Enter, CTRL);
    rig.type_text("70");
    rig.key(Key::Enter, CTRL);
    assert!(editing(&rig), "filling asks as well");
    rig.key(Key::Escape, NONE);
    assert_eq!((rig.text("A1"), editing(&rig)), ("7".into(), false));
}

#[test]
fn a_warning_is_passed_by_entering_it_again() {
    let mut rig = ruled("warning");
    rig.type_text("50");
    rig.key(Key::Enter, NONE);
    assert!(editing(&rig));
    // Another text is warned of anew.
    rig.type_text("0");
    rig.key(Key::Enter, NONE);
    assert!(editing(&rig));
    rig.key(Key::Enter, NONE);
    assert_eq!((rig.text("A1"), editing(&rig)), ("500".into(), false));
}

#[test]
fn information_only_tells() {
    let mut rig = ruled("information");
    rig.type_text("50");
    rig.key(Key::Enter, NONE);
    assert_eq!((rig.text("A1"), rig.selected()), ("50".into(), "A2".into()));
    assert!(rig.book.borrow().message.is_some(), "and tells");
}

#[test]
fn a_formula_is_judged_by_what_it_comes_to() {
    let mut rig = ruled("stop");
    rig.set("C1", "4");
    rig.run("selection.set", json!({"range": "A1"}));
    rig.type_text("=C1*2");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A1"), "8");
    rig.type_text("=C1*20");
    rig.key(Key::Enter, NONE);
    assert!(editing(&rig));
}

#[test]
fn circles_go_when_the_values_are_right() {
    let mut rig = ruled("stop");
    // A command is not asked, as a file or a paste is not.
    rig.set("A2", "99");
    rig.set("A3", "3");
    let plain = rig.pixels.pixels_flipped();
    let circle = |rig: &mut Rig| {
        let circle = cellwell_core::commands::Invoke::plain("data.circleInvalid");
        rig.book.borrow_mut().invoke(circle);
        rig.frame();
        let book = rig.book.borrow();
        let cells = book.circled().unwrap_or_default().iter();
        cells.map(|c| c.a1()).collect::<Vec<_>>()
    };
    assert_eq!(circle(&mut rig), ["A2"]);
    assert_ne!(plain, rig.pixels.pixels_flipped());
    rig.set("A2", "9");
    assert_eq!(rig.book.borrow().circled().map(<[_]>::len), Some(0));
    rig.set("A2", "11");
    assert_eq!(rig.book.borrow().circled().map(<[_]>::len), Some(1));
    assert!(
        circle(&mut rig).is_empty(),
        "asked again, they are taken away"
    );
}

#[test]
fn a_selected_cell_shows_its_message() {
    let mut rig = Rig::new(Book::new());
    rig.run("selection.set", json!({"range": "B2"}));
    rig.frame();
    let plain = rig.pixels.pixels_flipped();
    let rule = json!({"range": "B2", "type": "any", "inputTitle": "Date", "inputMessage": "The day it was sent"});
    rig.run("data.validation", rule);
    rig.frame();
    assert_ne!(plain, rig.pixels.pixels_flipped());
}
