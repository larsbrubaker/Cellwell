//! Formatting and content that is drawn rather than written.

mod rig;

use std::path::Path;

use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use rig::*;
use serde_json::json;

/// Whether a command changes what is drawn.
fn shows(rig: &mut Rig, id: &str, params: serde_json::Value) -> bool {
    rig.frame();
    let before = rig.pixels.pixels_flipped();
    rig.run(id, params);
    rig.frame();
    before != rig.pixels.pixels_flipped()
}

#[test]
fn diagonal_borders_and_raised_text_are_drawn() {
    let mut rig = Rig::new(Book::new());
    rig.set("B2", "10");
    let style = |style: serde_json::Value| json!({"range": "B2", "style": style});
    for style in [
        style(json!({"borders": {"diag_up": {"style": "Thin"}}})),
        style(json!({"borders": {"diag_down": {"style": "Double"}}})),
        style(json!({"font": {"vert": "Superscript"}})),
        style(json!({"font": {"vert": "Subscript"}})),
    ] {
        assert!(
            shows(&mut rig, "home.formatCells", style.clone()),
            "{style}"
        );
    }
}

#[test]
fn every_set_of_icons_has_its_own() {
    let mut seen = Vec::new();
    for set in [
        "3Arrows",
        "3ArrowsGray",
        "3Flags",
        "3TrafficLights1",
        "3TrafficLights2",
        "3Signs",
        "3Symbols",
        "3Symbols2",
        "3Stars",
        "3Triangles",
        "4Arrows",
        "4TrafficLights",
        "4RedToBlack",
        "4Rating",
        "5Arrows",
        "5Quarters",
        "5Boxes",
    ] {
        let mut rig = Rig::new(Book::new());
        for (i, col) in ["A", "B", "C", "D", "E"].iter().enumerate() {
            rig.set(&format!("{col}2"), &i.to_string());
        }
        let rule = json!({"range": "A2:E2", "rule": {"type": "iconSet", "set": set}});
        rig.run("home.conditionalFormat", rule);
        rig.frame();
        let pixels = rig.pixels.pixels_flipped();
        assert!(!seen.contains(&pixels), "{set} looks like another");
        seen.push(pixels);
    }
}

#[test]
fn a_picture_can_be_the_content_of_a_cell() {
    let mut rig = Rig::new(Book::new());
    rig.run("selection.set", json!({"range": "B2"}));
    let invoke = Invoke::new("insert.picture", json!({"placement": "cell"}));
    rig.book.borrow_mut().invoke(invoke);
    let ask = rig.book.borrow_mut().file_ask.take().expect("which file");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/red_over_blue.png");
    rig.book.borrow_mut().file_picked(ask, Some(&file));
    rig.run("selection.set", json!({"range": "D4"}));
    rig.frame();
    assert!(rig.book.borrow().sheet().unwrap().images.is_empty());
    let (x, y) = at(1.0, 1.0);
    let [r, g, b] = pixel(&rig, x, y - 5.0);
    assert!(r > 180 && g < 90 && b < 90, "its red half: {r} {g} {b}");
    // Typing takes its place.
    rig.set("B2", "x");
    assert!(rig.book.borrow().sheet().unwrap().cell_pictures.is_empty());
}

fn pixel(rig: &Rig, x: f64, y: f64) -> [u8; 3] {
    let i = ((y + MENU) as usize * SIZE.width as usize + x as usize) * 4;
    let pixels = rig.pixels.pixels_flipped();
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}
