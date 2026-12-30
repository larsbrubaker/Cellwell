//! Patterned fills, letters one below another, and the rule a cell already has.

mod rig;

use agg_gui::Size;
use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use cellwell_core::dialogs::Dialog;
use rig::*;
use serde_json::json;

const RED: [u8; 3] = [200, 0, 0];

/// The part of a cell's pixels that are of a colour.
fn share(rig: &Rig, (x, y): (f64, f64), color: [u8; 3]) -> f64 {
    let pixels = rig.pixels.pixels_flipped();
    let mut hits = 0;
    for dy in 0..16 {
        for dx in 0..48 {
            let (x, y) = (x as usize - 24 + dx, (y + MENU) as usize - 8 + dy);
            let i = (y * SIZE.width as usize + x) * 4;
            hits += usize::from(pixels[i..i + 3] == color);
        }
    }
    f64::from(hits as u32) / f64::from(16 * 48)
}

#[test]
fn a_pattern_is_drawn_dot_for_dot() {
    let mut rig = Rig::new(Book::new());
    for (cell, pattern) in [
        ("B2", "Gray75"),
        ("B3", "Gray50"),
        ("B4", "LightHorizontal"),
    ] {
        let fill = json!({"pattern": pattern, "fg": {"Rgb": 0xC8_0000}});
        let params = json!({"range": cell, "style": {"fill": fill}});
        rig.run("home.formatCells", params);
    }
    rig.run("selection.set", json!({"range": "D9"}));
    rig.frame();
    for (row, ink) in [(1.0, 0.75), (2.0, 0.5), (3.0, 0.25)] {
        assert_eq!(share(&rig, at(1.0, row), RED), ink, "row {row}");
        assert_eq!(share(&rig, at(1.0, row), [255; 3]), 1.0 - ink);
    }
    assert_eq!(share(&rig, at(2.0, 1.0), RED), 0.0, "and only in its cell");
}

/// The pattern belongs to the sheet: scrolling moves it with the cells.
#[test]
fn a_pattern_scrolls_with_its_cell() {
    let mut rig = Rig::new(Book::new());
    let fill = json!({"pattern": "LightDown", "fg": {"Rgb": 0xC8_0000}});
    let params = json!({"range": "B2:C40", "style": {"fill": fill}});
    rig.run("home.formatCells", params);
    rig.run("selection.set", json!({"range": "F2"}));
    rig.frame();
    let row = |rig: &Rig, y: f64| {
        let start = ((y + MENU) as usize * SIZE.width as usize + at(1.0, 0.0).0 as usize - 20) * 4;
        rig.pixels.pixels_flipped()[start..start + 160].to_vec()
    };
    let y = at(0.0, 10.0).1;
    let before = row(&rig, y);
    assert!(
        before.chunks(4).any(|p| p[..3] == RED),
        "part of the pattern"
    );
    rig.app.on_mouse_wheel(400.0, 300.0 + MENU, -1.3);
    rig.frame();
    let after: Vec<Vec<u8>> = (0..120).map(|d| row(&rig, y - f64::from(d))).collect();
    assert!(after.contains(&before));
}

#[test]
fn stacked_letters_go_down_the_middle() {
    let mut rig = Rig::new(Book::new());
    rig.set("B2", "IIII");
    rig.run("home.rowHeight", json!({"rows": "2:2", "height": 120}));
    rig.run(
        "home.orientation",
        json!({"range": "B2", "angle": "vertical"}),
    );
    rig.run("selection.set", json!({"range": "D9"}));
    rig.frame();
    let pixels = rig.pixels.pixels_flipped();
    let dark = |x: usize, y: usize| pixels[(y * SIZE.width as usize + x) * 4] < 120;
    let (x, top) = (at(1.0, 0.0).0 as usize, (at(0.0, 0.5).1 + MENU) as usize);
    let rows: Vec<bool> = (top + 2..top + 158)
        .map(|y| (x - 28..x + 28).any(|x| dark(x, y)))
        .collect();
    let letters = rows.windows(2).filter(|w| !w[0] && w[1]).count();
    assert_eq!(letters, 4, "one below another");
    let wide = (x - 28..x + 28).filter(|x| (top + 2..top + 158).any(|y| dark(*x, y)));
    assert!(wide.count() < 12, "one letter wide");
}

fn validation(rig: &mut Rig) -> serde_json::Value {
    rig.book
        .borrow_mut()
        .queue(Invoke::new("data.validation", json!({})));
    rig.frame();
    rig.frame();
    let book = rig.book.borrow();
    match &book.dialog {
        Some(Dialog::Form(open)) => open.params().expect("complete"),
        _ => panic!("the dialog is open"),
    }
}

#[test]
fn the_validation_dialog_opens_on_the_rule_there_is() {
    let mut rig = Rig::sized(Book::new(), Size::new(1000.0, 900.0));
    for rule in [
        json!({"range": "B2:B9", "type": "list", "formula1": "Yes, No", "dropdown": true,
            "ignoreBlank": false, "errorStyle": "warning", "errorMessage": "Yes or no."}),
        json!({"range": "B2:B9", "type": "whole", "operator": "between", "formula1": "1",
            "formula2": "10", "ignoreBlank": true, "errorStyle": "stop", "inputMessage": "1 to 10"}),
        json!({"range": "B2:B9", "type": "textLength", "operator": "lessOrEqual",
            "formula1": "5", "ignoreBlank": true, "errorStyle": "information"}),
    ] {
        rig.run("data.validation", rule.clone());
        rig.run("selection.set", json!({"range": "B3"}));
        let shown = validation(&mut rig);
        for (key, value) in rule.as_object().expect("an object") {
            assert_eq!(&shown[key], value, "{key} of {rule}");
        }
        assert_eq!(
            shown.get("formula2").is_some(),
            rule.get("formula2").is_some()
        );
        rig.key(agg_gui::Key::Escape, NONE);
        rig.frame();
    }
}

#[test]
fn a_cell_without_a_rule_is_asked_nothing_about_one() {
    let mut rig = Rig::new(Book::new());
    let shown = validation(&mut rig);
    assert_eq!(shown["type"], "any");
    for key in ["operator", "formula1", "formula2", "errorStyle", "dropdown"] {
        assert!(shown.get(key).is_none(), "{key} is for a rule");
    }
}

#[test]
fn an_accounting_format_has_its_sign_at_one_side_and_its_number_at_the_other() {
    let mut rig = Rig::new(Book::new());
    rig.run("home.columnWidth", json!({"cols": "B:B", "width": 200}));
    rig.set("B2", "5");
    rig.run("selection.set", json!({"range": "D9"}));
    // Whether there is ink near the left, in the middle and near the right of the cell.
    let ink = |rig: &mut Rig, format: &str| {
        rig.run(
            "home.numberFormat",
            json!({"range": "B2", "format": format}),
        );
        rig.frame();
        let y = at(0.0, 1.0).1;
        [126.0, 200.0, 274.0].map(|x| share(rig, (x, y), [255; 3]) < 0.99)
    };
    assert_eq!(ink(&mut rig, "$0"), [false, false, true]);
    assert_eq!(ink(&mut rig, "$* 0"), [true, false, true]);
    assert_eq!(ink(&mut rig, "$*-0"), [true, true, true]);
}

#[test]
fn text_is_repeated_or_spread_over_its_cell() {
    let mut rig = Rig::new(Book::new());
    rig.run("home.columnWidth", json!({"cols": "B:B", "width": 200}));
    rig.run("home.rowHeight", json!({"rows": "2:2", "height": 60}));
    rig.run("selection.set", json!({"range": "D9"}));
    // Ink near the left, in the middle and near the right, in the first line.
    let ink = |rig: &mut Rig, h: &str, text: &str| {
        rig.set("B2", text);
        let style = json!({"align": {"h": h, "v": "Top", "wrap": true}});
        rig.run("home.formatCells", json!({"range": "B2", "style": style}));
        rig.frame();
        let y = at(0.0, 1.0).1;
        [126.0, 200.0, 274.0].map(|x| share(rig, (x, y), [255; 3]) < 0.99)
    };
    assert_eq!(ink(&mut rig, "Left", "ab"), [true, false, false]);
    assert_eq!(ink(&mut rig, "Fill", "ab"), [true, true, true]);
    // The first line reaches the right, and the last is left as it is.
    let long = "www ww wwwwwwwwwwwwwwww";
    assert_eq!(ink(&mut rig, "Left", long), [true, false, false]);
    assert_eq!(ink(&mut rig, "Justify", long), [true, false, true]);
    assert_eq!(ink(&mut rig, "Justify", "www ww"), [true, false, false]);
    assert_eq!(ink(&mut rig, "Distributed", "www ww"), [true, false, true]);
}

#[test]
fn a_row_makes_room_for_justified_text() {
    let mut rig = Rig::new(Book::new());
    rig.set(
        "B2",
        "words that take more than the one line there is room for",
    );
    let tall = |rig: &Rig| rig.book.borrow().sheet().unwrap().row_height(1);
    let one = tall(&rig);
    rig.run("selection.set", json!({"range": "B2"}));
    pick(&mut rig, "home.justify", json!({}));
    assert_eq!(
        rig.style("B2").align.h,
        gridcraft_engine::model::HAlign::Justify
    );
    assert!(tall(&rig) > one * 2.0, "{} and {one}", tall(&rig));
}

#[test]
fn a_header_does_not_show_beside_its_filter_button() {
    let mut rig = Rig::new(Book::new());
    rig.set("B2", "WWWWWWWWWWWWWW");
    rig.run("insert.table", json!({"range": "B2:B4"}));
    rig.run("home.columnWidth", json!({"cols": "B:B", "width": 64}));
    rig.run("selection.set", json!({"range": "D9"}));
    rig.frame();
    // The strip between the button and the end of the cell is all the header's own colour.
    let (x, y) = at(1.0, 1.0);
    let pixels = rig.pixels.pixels_flipped();
    let of = |dx: f64, dy: f64| {
        let i = ((y + MENU + dy) as usize * SIZE.width as usize + (x + dx) as usize) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };
    for dy in -7..7 {
        assert_eq!(of(29.0, f64::from(dy)), of(29.0, -9.0), "{dy}");
    }
}

#[test]
fn outlined_word_art_shows_its_outline() {
    let mut rig = Rig::new(Book::new());
    rig.run(
        "insert.wordArt",
        json!({"style": "Mint Outline", "text": "MMM", "at": "B2", "width": 180, "height": 70}),
    );
    rig.frame();
    // White letters edged in green, a line too thin here to have its full colour.
    let pixels = rig.pixels.pixels_flipped();
    let of = |x: usize, y: usize| &pixels[(y * SIZE.width as usize + x) * 4..][..3];
    let (left, top) = at(1.0, 1.0);
    let area = (top as usize + MENU as usize - 10..).take(70);
    let green = |p: &[u8]| p[1] > p[0] + 40 && p[1] > p[2];
    let edges = area
        .flat_map(|y| (left as usize - 32..left as usize + 148).map(move |x| (x, y)))
        .filter(|(x, y)| green(of(*x, *y)))
        .count();
    assert!(edges > 100, "{edges}");
}
