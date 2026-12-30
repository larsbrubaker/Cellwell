//! Page breaks and borders drawn with the pointer, misspelled words, and several windows.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::dialogs::Dialog;
use gridcraft_engine::model::BorderStyle;
use rig::*;
use serde_json::json;

fn breaks(rig: &Rig) -> (Vec<u32>, Vec<u32>) {
    let book = rig.book.borrow();
    let print = &book.sheet().expect("a sheet").print;
    (print.row_breaks.clone(), print.col_breaks.clone())
}

/// Two breaks made by hand, seen in Page Break Preview at full size.
fn paged() -> Rig {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    rig.set("H20", "2");
    rig.run("pageLayout.breaks", json!({"insert": true, "cell": "C6"}));
    pick(&mut rig, "view.pageBreakPreview", json!({}));
    rig.run("view.zoom", json!({"percent": 100}));
    rig.frame();
    assert_eq!(breaks(&rig), (vec![5], vec![2]));
    rig
}

#[test]
fn a_page_break_is_dragged_and_taken_out() {
    let mut rig = paged();
    // Between rows 5 and 6, to between 9 and 10.
    let (x, from) = at(4.0, 4.5);
    let (_, to) = at(4.0, 8.5);
    rig.drag((x, from), (x, to));
    assert_eq!(
        breaks(&rig),
        (vec![9], vec![2]),
        "{:?}",
        rig.book.borrow().message
    );
    rig.run("edit.undo", json!({}));
    assert_eq!(breaks(&rig), (vec![5], vec![2]), "one step");
    // Between columns B and C, to before F.
    let (from, y) = at(1.5, 12.0);
    let (to, _) = at(4.5, 12.0);
    rig.drag((from, y), (to, y));
    assert_eq!(breaks(&rig), (vec![5], vec![5]));
    // Dropped below the last printed row, it is gone.
    let (x, from) = at(3.0, 4.5);
    let (_, below) = at(3.0, 24.0);
    rig.drag((x, from), (x, below));
    assert_eq!(breaks(&rig), (vec![], vec![5]));
}

#[test]
fn a_page_break_stays_when_the_drag_is_given_up() {
    let mut rig = paged();
    let (x, from) = at(4.0, 4.5);
    let (_, to) = at(4.0, 8.5);
    rig.press(x, from, NONE);
    rig.move_to(x, to);
    rig.frame();
    rig.key(Key::Escape, NONE);
    rig.release(x, to);
    rig.frame();
    assert_eq!(breaks(&rig), (vec![5], vec![2]));
}

#[test]
fn borders_are_drawn_around_cells_as_a_grid_and_rubbed_out() {
    let mut rig = Rig::new(Book::new());
    let line = |rig: &Rig, cell: &str| {
        let b = &rig.style(cell).borders;
        [b.left, b.top, b.right, b.bottom].map(|l| l.style != BorderStyle::None)
    };
    let (from, to) = (at(1.0, 1.0), at(3.0, 3.0));
    pick(
        &mut rig,
        "home.drawBorder",
        json!({"pick": true, "edge": "outline"}),
    );
    rig.drag(from, to);
    assert_eq!(line(&rig, "B2"), [true, true, false, false]);
    assert_eq!(line(&rig, "C3"), [false; 4]);
    pick(
        &mut rig,
        "home.drawBorder",
        json!({"pick": true, "edge": "grid"}),
    );
    rig.drag(from, to);
    assert_eq!(line(&rig, "C3"), [true; 4]);
    pick(
        &mut rig,
        "home.drawBorder",
        json!({"pick": true, "edge": "none"}),
    );
    rig.drag(from, to);
    assert_eq!(line(&rig, "C3"), [false; 4]);
    assert_eq!(line(&rig, "B2"), [false; 4]);
    // Escape gives the pointer back to selecting.
    rig.key(Key::Escape, NONE);
    rig.drag(from, to);
    assert_eq!(rig.selected(), "B2:D4");
}

#[test]
fn a_misspelled_word_is_changed_or_kept() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "the hosue is here");
    rig.set("A2", "a qwxzt thing");
    let said = |rig: &mut Rig| {
        pick(rig, "review.spelling", json!({}));
        match &rig.book.borrow().dialog {
            Some(Dialog::Manager(open)) => Some(open.rows.borrow().clone()),
            _ => None,
        }
    };
    let Some(rows) = said(&mut rig) else {
        // A system without a word list has nothing to check against, and says so.
        assert!(rig.book.borrow().message.is_some());
        return;
    };
    if rows.is_empty() {
        assert!(rig.book.borrow().message.is_some());
        return;
    }
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!((rows[0][0].as_str(), rows[0][2].as_str()), ("hosue", "A1"));
    assert!(rows[0][1].contains("house"), "{rows:?}");
    press_button(&mut rig, "Change...");
    press_button(&mut rig, "OK");
    let now = rig.text("A1");
    assert!(!now.contains("hosue"), "{now}");
    // Back in the list, with the other word.
    press_button(&mut rig, "Add to Dictionary");
    match &rig.book.borrow().dialog {
        Some(Dialog::Manager(open)) => assert!(open.rows.borrow().is_empty()),
        _ => panic!("the list"),
    };
}

#[test]
fn each_window_has_its_own_place_in_the_workbook() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "here");
    rig.run("selection.set", json!({"range": "B2"}));
    pick(&mut rig, "view.newWindow", json!({}));
    rig.run("selection.set", json!({"range": "C90"}));
    rig.book.borrow_mut().reveal = true;
    pick(&mut rig, "view.zoom100", json!({}));
    let far = rig.pixels.pixels_flipped();
    let first = rig.book.borrow().session.windows()[0].id;
    pick(&mut rig, "view.switchWindows", json!({"window": first}));
    assert_eq!(rig.selected(), "B2");
    let near = rig.pixels.pixels_flipped();
    assert_ne!(far, near, "scrolled where it was");
    // It is one workbook.
    rig.set("A1", "changed");
    pick(&mut rig, "view.hideWindow", json!({}));
    assert_eq!(rig.selected(), "C90");
    assert_eq!(rig.text("A1"), "changed");
    pick(&mut rig, "view.hideWindow", json!({}));
    assert!(rig.book.borrow().message.is_some(), "the last one stays");
    pick(&mut rig, "view.unhideWindow", json!({}));
    assert_eq!(rig.selected(), "B2");
    pick(&mut rig, "window.close", json!({}));
    assert_eq!(rig.book.borrow().session.windows().len(), 1);
    assert_eq!(rig.text("A1"), "changed");
    // The last window is the workbook, and asks.
    pick(&mut rig, "window.close", json!({}));
    assert!(rig.book.borrow().dialog.is_some());
    assert_eq!(rig.book.borrow().session.windows().len(), 1);
}
