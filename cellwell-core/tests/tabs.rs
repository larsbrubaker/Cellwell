//! The strip of sheet tabs, when there are more than fit.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use rig::*;
use serde_json::json;

/// The middle of the first arrow and the second.
const BACK: f64 = 18.0;
const ON: f64 = 38.0;

fn many() -> (Rig, f64) {
    let mut rig = Rig::new(Book::new());
    for i in 0..19 {
        rig.run("home.insertSheet", json!({"before": i + 1}));
    }
    rig.run("sheet.activate", json!({"sheet": 0}));
    rig.frame();
    let strip = named(&mut rig, "TabStrip").expect("the tabs");
    let y = strip.y + strip.height / 2.0;
    (rig, y)
}

fn active(rig: &Rig) -> usize {
    rig.book.borrow().key().sheet
}

/// The sheet whose tab is first after the arrows.
fn first_shown(rig: &mut Rig, y: f64) -> usize {
    press_at(rig, 56.0, y);
    active(rig)
}

#[test]
fn arrows_scroll_tabs_that_do_not_fit() {
    let (mut rig, y) = many();
    assert_eq!(first_shown(&mut rig, y), 0);
    for _ in 0..4 {
        press_at(&mut rig, ON, y);
    }
    assert_eq!(active(&rig), 0, "looking at the tabs changes nothing");
    let there = first_shown(&mut rig, y);
    assert!(there >= 3, "{there}");
    for _ in 0..19 {
        press_at(&mut rig, BACK, y);
    }
    assert_eq!(first_shown(&mut rig, y), 0);
}

#[test]
fn a_right_click_on_the_arrows_lists_the_sheets() {
    let (mut rig, y) = many();
    rig.right_click(ON, y - MENU);
    rig.frame();
    for _ in 0..3 {
        rig.key(Key::ArrowDown, NONE);
    }
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(active(&rig), 2);
}

#[test]
fn tabs_that_fit_have_no_arrows() {
    let mut rig = Rig::new(Book::new());
    rig.run("home.insertSheet", json!({"before": 1}));
    rig.frame();
    let strip = named(&mut rig, "TabStrip").expect("the tabs");
    press_at(&mut rig, BACK, strip.y + strip.height / 2.0);
    assert_eq!(active(&rig), 0);
}

#[test]
fn the_button_for_a_new_sheet_stays_in_sight() {
    let (mut rig, y) = many();
    let count = |rig: &Rig| rig.book.borrow().workbook().unwrap().sheets.len();
    let mut added = false;
    // It is right before the sums and the zoom.
    for x in (0..200).map(|i| SIZE.width - 100.0 - f64::from(i)) {
        if !added {
            press_at(&mut rig, x, y);
            added = count(&rig) == 21;
        }
    }
    assert!(added);
}
