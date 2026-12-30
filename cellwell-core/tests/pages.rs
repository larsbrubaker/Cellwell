//! Page breaks on the grid, and printing.

mod rig;

use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use rig::*;
use serde_json::{Value as Json, json};

fn pick(rig: &mut Rig, id: &str, params: Json) {
    rig.book.borrow_mut().queue(Invoke::new(id, params));
    rig.frame();
    rig.frame();
    assert_eq!(rig.book.borrow().message, None);
}

fn pixel(rig: &Rig, x: f64, y: f64) -> [u8; 3] {
    let i = ((y + MENU) as usize * SIZE.width as usize + x as usize) * 4;
    let pixels = rig.pixels.pixels_flipped();
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn filled() -> Rig {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    rig.set("C12", "2");
    rig.frame();
    rig
}

#[test]
fn the_preview_greys_what_is_not_printed_and_normal_brings_it_back() {
    let mut rig = filled();
    let (x, y) = at(8.0, 5.0);
    assert_eq!(pixel(&rig, x, y), [255; 3]);
    pick(&mut rig, "view.pageBreakPreview", json!({}));
    // The view has a zoom of its own; far right is outside at any.
    assert!(pixel(&rig, 800.0, y)[0] < 240);
    pick(&mut rig, "view.normal", json!({}));
    assert_eq!(pixel(&rig, x, y), [255; 3]);
}

#[test]
fn a_break_made_by_hand_shows_as_a_dashed_line_in_the_normal_view() {
    let mut rig = filled();
    rig.run("selection.set", json!({"range": "A6"}));
    rig.run("pageLayout.breaks", json!({"insert": true}));
    let before = rig.pixels.pixels_flipped();
    pick(&mut rig, "view.showPageBreaks", json!({}));
    let after = rig.pixels.pixels_flipped();
    let row = |pixels: &[u8], y: f64| {
        let from = ((y + MENU) as usize * SIZE.width as usize + 400) * 4;
        pixels[from..from + 400].to_vec()
    };
    // The line between rows 5 and 6.
    let (_, y) = at(0.0, 5.0);
    let near = (-12..=-8).any(|d| row(&before, y + f64::from(d)) != row(&after, y + f64::from(d)));
    assert!(near);
}

#[test]
fn printing_makes_a_pdf_for_the_systems_viewer() {
    let mut rig = filled();
    pick(&mut rig, "file.print", json!({}));
    let files = std::mem::take(&mut rig.book.borrow_mut().open_files);
    assert_eq!(files.len(), 1);
    let bytes = std::fs::read(&files[0]).expect("written");
    assert!(bytes.starts_with(b"%PDF"));
    let _ = std::fs::remove_file(&files[0]);
    let _ = files[0].parent().map(std::fs::remove_dir);
}
