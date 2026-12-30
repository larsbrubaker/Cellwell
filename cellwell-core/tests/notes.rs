//! Notes, comments and links on cells.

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

/// The colour in the middle of a box beside B2's right edge.
fn beside(rig: &Rig) -> [u8; 3] {
    let (x, y) = at(1.0, 1.0);
    let (x, y) = (x + 32.0 + 40.0, y + MENU);
    let pixels = rig.pixels.pixels_flipped();
    let row = |y: f64| (y as usize * SIZE.width as usize + x as usize) * 4;
    // Two rows up from the text, in the paper.
    let i = row(y - 12.0);
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

const PAPER: [u8; 3] = [0xff, 0xfb, 0xe0];

fn noted() -> Rig {
    let mut rig = Rig::new(Book::new());
    rig.run(
        "review.newNote",
        json!({"cell": "B2", "text": "Check this figure"}),
    );
    rig.frame();
    rig
}

#[test]
fn a_note_marks_its_cell_and_shows_under_the_pointer_only() {
    let mut rig = noted();
    let (x, y) = at(1.0, 1.0);
    let pixels = rig.pixels.pixels_flipped();
    // Just inside the top right corner.
    let i = ((y - 9.0 + MENU) as usize * SIZE.width as usize + (x + 29.0) as usize) * 4;
    assert!(
        pixels[i] > 180 && pixels[i + 1] < 90,
        "{:?}",
        &pixels[i..i + 3]
    );
    assert_ne!(beside(&rig), PAPER);
    rig.move_to(x, y);
    rig.frame();
    assert_eq!(beside(&rig), PAPER);
    rig.move_to(x, y + 100.0);
    rig.frame();
    assert_ne!(beside(&rig), PAPER);
}

#[test]
fn a_note_can_be_left_open_and_all_of_them_shown() {
    let mut rig = noted();
    rig.run("selection.set", json!({"range": "B2"}));
    pick(&mut rig, "review.showNote", json!({}));
    assert_eq!(beside(&rig), PAPER);
    pick(&mut rig, "review.showNote", json!({}));
    assert_ne!(beside(&rig), PAPER);
    pick(&mut rig, "review.showAllNotes", json!({}));
    assert_eq!(beside(&rig), PAPER);
}

#[test]
fn the_list_has_every_sheets_comments_and_answers_them() {
    let mut rig = Rig::new(Book::new());
    rig.run(
        "review.newComment",
        json!({"cell": "C3", "text": "Is this right?"}),
    );
    rig.run("home.insertSheet", json!({}));
    rig.run("review.newNote", json!({"cell": "A1", "text": "A note"}));
    pick(&mut rig, "review.showComments", json!({}));
    let rows = |rig: &Rig| match &rig.book.borrow().dialog {
        Some(Dialog::Manager(open)) => open.rows.borrow().clone(),
        _ => panic!("the list"),
    };
    let first = rows(&rig);
    assert_eq!(first.len(), 2);
    assert_eq!(
        (first[0][0].as_str(), first[0][1].as_str()),
        ("Sheet1!C3", "Is this right?")
    );
    press_button(&mut rig, "Reply...");
    rig.frame();
    rig.type_text("Yes");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert_eq!(rows(&rig)[0][1], "Is this right? (1 reply)");
    press_button(&mut rig, "Resolve");
    assert_eq!(rows(&rig)[0][1], "Resolved: Is this right? (1 reply)");
    press_button(&mut rig, "Delete");
    assert_eq!(rows(&rig).len(), 1);
}

#[test]
fn a_link_to_a_cell_is_followed_with_ctrl_and_a_web_one_asks_with_its_address() {
    let mut rig = Rig::new(Book::new());
    rig.run(
        "insert.link",
        json!({"cell": "B2", "target": "Sheet1!D9", "text": "There"}),
    );
    rig.run(
        "insert.link",
        json!({"cell": "B4", "target": "https://example.com/real", "text": "https://bank.example"}),
    );
    rig.frame();
    let (x, y) = at(1.0, 1.0);
    rig.click(x, y, CTRL);
    assert_eq!(rig.selected(), "D9");
    let (x, y) = at(1.0, 3.0);
    rig.click(x, y, CTRL);
    match &rig.book.borrow().dialog {
        Some(Dialog::Confirm { text, .. }) => {
            assert!(text.contains("https://example.com/real"), "{text}");
        }
        _ => panic!("asks first"),
    }
    assert!(rig.book.borrow().open_urls.is_empty());
    press_button(&mut rig, "Open");
    rig.frame();
    assert_eq!(rig.book.borrow().open_urls, ["https://example.com/real"]);
    // A plain press only selects.
    rig.click(x, y, NONE);
    assert_eq!(rig.selected(), "B4");
    assert!(rig.book.borrow().dialog.is_none());
}
