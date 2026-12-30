//! Page breaks on the grid, and printing.

mod rig;

use agg_gui::Key;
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

#[test]
fn a_pdf_that_shows_letters_as_others_says_so() {
    let mut rig = filled();
    let mut said = |text: &str| {
        rig.set("B3", text);
        rig.book.borrow_mut().queue(Invoke::plain("file.print"));
        rig.frame();
        for file in std::mem::take(&mut rig.book.borrow_mut().open_files) {
            let _ = std::fs::remove_file(&file);
            let _ = file.parent().map(std::fs::remove_dir);
        }
        rig.book.borrow_mut().message.take()
    };
    assert_eq!(said("Größe, œuvre, 日本語"), None);
    assert!(said("Русский").is_some_and(|m| m.contains("B3")));
}

/// Nothing in this workbook is as a new one has it.
fn set_up() -> Rig {
    let mut rig = filled();
    for (id, params) in [
        (
            "pageLayout.pageSetup",
            json!({"orientation": "landscape", "paper": "B5", "margins": {"left": 0.3, "top": 1.25},
                "titleRows": "1:2", "titleCols": "A:B", "centerH": true, "gridlines": true}),
        ),
        ("pageLayout.scaleToFit", json!({"width": 2, "height": 0})),
        (
            "pageLayout.headerFooter",
            json!({"header": "&LLeft", "footer": "&C&P", "differentFirst": true,
                "firstHeader": "Cover", "scaleWithDoc": false}),
        ),
        (
            "formulas.calculationOptions",
            json!({"mode": "manual", "iterative": true, "maxIterations": 7, "maxChange": 0.5}),
        ),
        (
            "data.outlineSettings",
            json!({"summaryBelow": false, "summaryRight": false}),
        ),
        (
            "file.properties",
            json!({"title": "Report", "author": "Someone"}),
        ),
        ("home.defaultWidth", json!({"width": 80})),
    ] {
        rig.run(id, params);
    }
    rig
}

const SETTINGS: [&str; 8] = [
    "pageLayout.pageSetup",
    "pageLayout.scaleToFit",
    "pageLayout.headerFooter",
    "pageLayout.printTitles",
    "formulas.calculationOptions",
    "data.outlineSettings",
    "file.properties",
    "home.defaultWidth",
];

/// The settings a dialog shows are the workbook's own, so that OK alone changes nothing.
#[test]
fn a_settings_dialog_opened_and_closed_with_ok_changes_nothing() {
    for id in SETTINGS {
        let mut rig = set_up();
        let now = |rig: &Rig| {
            let book = rig.book.borrow();
            serde_json::to_value(book.workbook().expect("a workbook")).expect("as JSON")
        };
        let before = now(&rig);
        pick(&mut rig, id, json!({}));
        press_button(&mut rig, "OK");
        assert!(rig.book.borrow().dialog.is_none(), "{id} is done");
        let after = now(&rig);
        let parts = before.as_object().expect("an object").iter();
        for (part, was) in parts {
            assert!(after[part] == *was, "{id} changed {part}");
        }
    }
}

#[test]
fn a_header_can_be_taken_away_and_the_rest_stays() {
    let mut rig = set_up();
    pick(&mut rig, "pageLayout.headerFooter", json!({}));
    let field = named(&mut rig, "Header").expect("a field");
    press_at(&mut rig, field.x + 5.0, field.y + field.height / 2.0);
    rig.key(Key::Char('a'), CTRL);
    rig.key(Key::Delete, NONE);
    press_button(&mut rig, "OK");
    let book = rig.book.borrow();
    let print = &book.sheet().expect("a sheet").print;
    assert_eq!((print.header.as_str(), print.footer.as_str()), ("", "&C&P"));
    assert_eq!(print.first_header, "Cover");
}

/// A sheet is millions of pixels tall, and what is far from the window must cost nothing.
#[test]
fn pages_and_dotted_borders_of_a_whole_sheet_are_drawn_at_once() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    rig.set("BZ1048576", "2");
    rig.run("home.mergeCells", json!({"range": "F1:F1048576"}));
    let dotted = json!({"range": "F1:F1048576", "preset": "outside", "style": "dotted"});
    rig.run("home.borders", dotted);
    for view in ["view.pageBreakPreview", "view.normal"] {
        rig.run(view, json!({}));
        rig.frame();
        let start = std::time::Instant::now();
        for _ in 0..5 {
            rig.frame();
        }
        let took = start.elapsed().as_millis();
        assert!(took < 1500, "{view}: five frames took {took} ms");
    }
}
