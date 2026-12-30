//! The pen and the eraser, and a sheet's background picture.

mod rig;

use std::path::Path;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use cellwell_core::files::FileAsk;
use rig::*;
use serde_json::{Value as Json, json};

fn pick(rig: &mut Rig, id: &str, params: Json) {
    rig.book.borrow_mut().queue(Invoke::new(id, params));
    rig.frame();
    rig.frame();
    assert_eq!(rig.book.borrow().message, None);
}

fn strokes(rig: &Rig) -> usize {
    rig.book.borrow().sheet().expect("a sheet").shapes.len()
}

fn pixel(rig: &Rig, x: f64, y: f64) -> [u8; 3] {
    let i = ((y + MENU) as usize * SIZE.width as usize + x as usize) * 4;
    let pixels = rig.pixels.pixels_flipped();
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

#[test]
fn a_stroke_stays_where_it_is_drawn_and_the_eraser_takes_it_out() {
    let mut rig = Rig::new(Book::new());
    pick(
        &mut rig,
        "draw.pen",
        json!({"on": true, "color": "#D32F2F", "width": 5}),
    );
    let (from, to) = (at(2.0, 3.0), at(4.0, 6.0));
    let middle = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    rig.drag(from, to);
    assert_eq!(strokes(&rig), 1);
    assert_eq!(rig.selected(), "A1", "nothing was selected");
    rig.frame();
    let [r, g, _] = pixel(&rig, middle.0, middle.1);
    assert!(r > 180 && g < 120, "red across the middle");
    pick(&mut rig, "draw.eraser", json!({}));
    // Off the line it does nothing.
    let away = at(6.0, 2.0);
    rig.click(away.0, away.1, NONE);
    assert_eq!(strokes(&rig), 1);
    rig.click(middle.0, middle.1, NONE);
    assert_eq!(strokes(&rig), 0);
    rig.key(Key::Escape, NONE);
    rig.click(away.0, away.1, NONE);
    assert_ne!(rig.selected(), "A1", "the pointer selects again");
}

#[test]
fn a_stroke_lands_in_the_same_place_when_zoomed_and_scrolled() {
    let mut rig = Rig::new(Book::new());
    rig.run("view.zoom", json!({"percent": 150}));
    rig.run("selection.set", json!({"range": "A60"}));
    rig.frame();
    pick(
        &mut rig,
        "draw.pen",
        json!({"on": true, "color": "#000000", "width": 5}),
    );
    let (from, to) = ((200.0, 200.0), (420.0, 330.0));
    rig.drag(from, to);
    rig.key(Key::Escape, NONE);
    rig.frame();
    let [r, g, b] = pixel(&rig, 310.0, 265.0);
    assert!(r < 90 && g < 90 && b < 90, "{r} {g} {b}");
}

#[test]
fn a_background_picture_lies_under_the_cells_and_is_not_an_object() {
    let mut rig = Rig::new(Book::new());
    let (x, y) = at(5.0, 7.0);
    let plain = pixel(&rig, x, y);
    rig.run("home.fillColor", json!({"range": "B2", "color": "#00FF00"}));
    pick(&mut rig, "pageLayout.background", json!({"pick": true}));
    let ask = rig
        .book
        .borrow_mut()
        .file_ask
        .take()
        .expect("which picture");
    assert!(matches!(ask, FileAsk::Import { .. }));
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/red_over_blue.png");
    rig.book.borrow_mut().file_picked(ask, Some(&picture));
    rig.frame();
    assert_ne!(pixel(&rig, x, y), plain);
    assert!(rig.book.borrow().object().is_none());
    rig.click(x, y, NONE);
    assert!(
        rig.book.borrow().object().is_none(),
        "the press selects a cell"
    );
    let (bx, by) = at(1.0, 1.0);
    assert_eq!(
        pixel(&rig, bx + 20.0, by),
        [0, 255, 0],
        "a filled cell covers it"
    );
    pick(&mut rig, "pageLayout.background", json!({"clear": true}));
    rig.frame();
    assert!(
        rig.book
            .borrow()
            .sheet()
            .expect("a sheet")
            .images
            .is_empty()
    );
}
