//! Charts, pictures and shapes over the cells, and sparklines in them.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::commands::{Invoke, Reach, reach};
use cellwell_core::dialogs::Dialog;
use gridcraft_engine::model::{Anchor, ObjKind};
use rig::*;
use serde_json::{Value as Json, json};

/// A few numbers with names, and a chart of them made from the menu, at D2.
fn charted() -> Rig {
    let mut rig = Rig::new(Book::new());
    for (i, (name, n)) in [
        ("Fruit", "Sold"),
        ("Apple", "5"),
        ("Pear", "3"),
        ("Plum", "8"),
    ]
    .into_iter()
    .enumerate()
    {
        rig.set(&format!("A{}", i + 1), name);
        rig.set(&format!("B{}", i + 1), n);
    }
    rig.run("selection.set", json!({"range": "A1:B4"}));
    pick(&mut rig, "insert.chart", json!({"type": "column"}));
    rig.run(
        "chart.set",
        json!({"at": "D2", "dx": 0, "dy": 0, "width": 300, "height": 200}),
    );
    rig.frame();
    rig
}

fn anchor(rig: &Rig) -> Anchor {
    let book = rig.book.borrow();
    let object = book.object().expect("one is selected");
    book.sheet()
        .and_then(|s| s.object_anchor(object))
        .expect("it is there")
}

/// The corner of cell D2, where the chart is, under the toolbar.
fn corner() -> (f64, f64) {
    let (x, y) = at(3.0, 1.0);
    (x - 32.0, y - 10.0)
}

/// How many pixels are within `by` of a colour, in each of its parts.
fn count_near(rig: &Rig, color: [u8; 3], by: u8) -> usize {
    let near = |p: &[u8]| (0..3).all(|i| p[i].abs_diff(color[i]) <= by);
    rig.pixels
        .pixels_flipped()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| near(*p))
        .count()
}

fn pixel(rig: &Rig, x: f64, y: f64) -> [u8; 3] {
    let i = ((y + MENU) as usize * SIZE.width as usize + x as usize) * 4;
    let pixels = rig.pixels.pixels_flipped();
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

#[test]
fn a_new_chart_is_selected_and_drawn_with_its_series_colour() {
    let mut rig = charted();
    assert_eq!(
        rig.book.borrow().object().map(|o| o.kind),
        Some(ObjKind::Chart)
    );
    let blue = [0x15, 0x60, 0x82];
    assert!(count_near(&rig, blue, 12) > 500, "its columns are there");
    rig.run("chart.delete", json!({}));
    rig.frame();
    assert!(count_near(&rig, blue, 12) < 20);
}

#[test]
fn it_is_moved_by_dragging_and_resized_by_a_corner() {
    let mut rig = charted();
    let (x, y) = corner();
    rig.drag((x + 50.0, y + 50.0), (x + 50.0 + 64.0, y + 50.0 + 25.0));
    let a = anchor(&rig);
    // One column over, one row and a bit down.
    assert_eq!((a.cell.a1().as_str(), a.dx, a.dy), ("E3", 0.0, 5.0));
    assert_eq!((a.width, a.height), (300.0, 200.0));
    let (x, y) = (x + 64.0, y + 25.0);
    rig.drag((x + 300.0, y + 200.0), (x + 260.0, y + 170.0));
    let a = anchor(&rig);
    assert_eq!((a.width, a.height), (260.0, 170.0));
    assert_eq!(a.cell.a1(), "E3");
    // Both can be undone, one at a time.
    rig.run("edit.undo", json!({}));
    assert_eq!(anchor(&rig).width, 300.0);
}

#[test]
fn escape_during_a_drag_leaves_it_where_it_was() {
    let mut rig = charted();
    let before = anchor(&rig);
    let (x, y) = corner();
    rig.press(x + 50.0, y + 50.0, NONE);
    rig.move_to(x + 150.0, y + 80.0);
    rig.key(Key::Escape, NONE);
    rig.release(x + 150.0, y + 80.0);
    assert_eq!(anchor(&rig), before);
}

#[test]
fn keys_nudge_it_and_delete_it_and_a_cell_takes_over_again() {
    let mut rig = charted();
    rig.key(Key::ArrowRight, NONE);
    rig.key(Key::ArrowDown, SHIFT);
    let a = anchor(&rig);
    assert_eq!((a.dx, a.dy), (1.0, 10.0));
    let (cx, cy) = at(0.0, 7.0);
    rig.click(cx, cy, NONE);
    assert!(rig.book.borrow().object().is_none());
    rig.key(Key::ArrowDown, NONE);
    assert_eq!(rig.book.borrow().selection().active.a1(), "A9");
    let (x, y) = corner();
    rig.click(x + 60.0, y + 60.0, NONE);
    rig.key(Key::Delete, NONE);
    assert!(
        rig.book
            .borrow()
            .sheet()
            .is_some_and(|s| s.charts.is_empty())
    );
    assert_eq!(rig.text("B2"), "5", "the cells under it are untouched");
}

#[test]
fn its_dialog_opens_as_it_is_and_changes_it() {
    let mut rig = charted();
    pick(&mut rig, "chart.set", json!({}));
    let sent = match &rig.book.borrow().dialog {
        Some(Dialog::Form(open)) => open.params().expect("complete"),
        _ => panic!("the dialog"),
    };
    assert_eq!(sent["gridlines"], json!(true));
    let title = named(&mut rig, "Title").expect("the title");
    press_at(&mut rig, title.x + 20.0, title.y + 10.0);
    // In place of the name it was given.
    rig.key(Key::Char('a'), CTRL);
    rig.type_text("Sales");
    rig.key(Key::Enter, NONE);
    let titled = |rig: &Rig| rig.book.borrow().sheet().unwrap().charts[0].title.clone();
    assert_eq!(titled(&rig).as_deref(), Some("Sales"));
    assert!(rig.book.borrow().object().is_some(), "it stays selected");
}

#[test]
fn every_kind_of_chart_is_drawn_without_trouble() {
    for kind in [
        "column",
        "bar",
        "line",
        "pie",
        "doughnut",
        "area",
        "scatter",
        "bubble",
        "radar",
        "combo",
        "histogram",
        "pareto",
        "waterfall",
        "funnel",
        "treemap",
        "sunburst",
        "boxWhisker",
    ] {
        let mut rig = charted();
        let before = rig.pixels.pixels_flipped();
        rig.run("chart.changeType", json!({"type": kind}));
        assert_eq!(rig.book.borrow().message, None, "{kind}");
        rig.frame();
        // With one series, a combination is all columns.
        if !matches!(kind, "column" | "combo") {
            assert!(before != rig.pixels.pixels_flipped(), "{kind}");
        }
    }
}

#[test]
fn shapes_and_text_boxes_are_drawn_filled_and_written_in() {
    let mut rig = Rig::new(Book::new());
    pick(
        &mut rig,
        "insert.shape",
        json!({"kind": "ellipse", "at": "C3", "width": 120, "height": 80, "fill": "#C00000"}),
    );
    // An ellipse fills pi / 4 of its box, less what its outline and the handles cover.
    let red = count_near(&rig, [0xc0, 0, 0], 8);
    let whole = 120.0 * 80.0 * std::f64::consts::FRAC_PI_4;
    assert!((red as f64 - whole).abs() < whole * 0.08, "{red}");
    pick(&mut rig, "insert.textBox", json!({"at": "F10"}));
    rig.key(Key::Enter, NONE);
    rig.frame();
    let text = named(&mut rig, "Text").expect("its text");
    press_at(&mut rig, text.x + 20.0, text.y + 10.0);
    rig.type_text("hello");
    rig.key(Key::Enter, NONE);
    let written = {
        let book = rig.book.borrow();
        let shapes = &book.sheet().unwrap().shapes;
        shapes.last().unwrap().text.clone()
    };
    assert_eq!(written, "hello");
}

#[test]
fn a_picture_file_is_put_on_the_sheet_the_right_way_up() {
    use base64_png::PNG;
    let mut rig = Rig::new(Book::new());
    let path = std::env::temp_dir().join(format!("cellwell-picture-{}.png", std::process::id()));
    std::fs::write(&path, PNG).expect("written");
    rig.book.borrow_mut().queue(Invoke::plain("insert.picture"));
    rig.frame();
    let ask = rig
        .book
        .borrow_mut()
        .file_ask
        .take()
        .expect("asks for the file");
    rig.book.borrow_mut().file_picked(ask, Some(&path));
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        rig.book.borrow().object().map(|o| o.kind),
        Some(ObjKind::Image)
    );
    let id = rig.book.borrow().object().unwrap().id;
    let place = json!({"kind": "image", "id": id, "at": "B2", "dx": 0, "dy": 0, "width": 100, "height": 100});
    rig.run("object.move", place);
    rig.frame();
    let (x, y) = at(1.0, 1.0);
    let (x, y) = (x - 32.0, y - 10.0);
    // Red above, blue below.
    let near = |rig: &Rig, y: f64| pixel(rig, x + 50.0, y);
    let (above, below) = (near(&rig, y + 25.0), near(&rig, y + 75.0));
    assert!(above[0] > 200 && above[2] < 60, "{above:?}");
    assert!(below[2] > 200 && below[0] < 60, "{below:?}");
}

/// A picture of one red pixel over one blue one.
mod base64_png {
    pub const PNG: &[u8] = include_bytes!("red_over_blue.png");
}

#[test]
fn a_sparkline_is_drawn_in_its_cell() {
    let mut rig = Rig::new(Book::new());
    for (cell, n) in [("A1", "1"), ("B1", "5"), ("C1", "2")] {
        rig.set(cell, n);
    }
    let before = rig.pixels.pixels_flipped();
    rig.frame();
    rig.run("selection.set", json!({"range": "A1:C1"}));
    pick(&mut rig, "insert.sparkline", json!({}));
    let sent = match &rig.book.borrow().dialog {
        Some(Dialog::Form(open)) => open.params().expect("complete"),
        _ => panic!("the dialog"),
    };
    assert_eq!(
        (&sent["range"], &sent["location"]),
        (&json!("A1:C1"), &json!("D1"))
    );
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert!(before != rig.pixels.pixels_flipped());
    assert_eq!(rig.book.borrow().sheet().unwrap().sparklines.len(), 1);
}

#[test]
fn a_right_click_selects_it_and_offers_its_commands() {
    let mut rig = charted();
    let (cx, cy) = at(0.0, 7.0);
    rig.click(cx, cy, NONE);
    let (x, y) = corner();
    rig.right_click(x + 60.0, y + 60.0);
    assert!(rig.book.borrow().object().is_some());
}

#[test]
fn a_text_file_is_brought_in_on_a_sheet_of_its_own() {
    let mut rig = Rig::new(Book::new());
    let path = std::env::temp_dir().join(format!("cellwell-text-{}.csv", std::process::id()));
    std::fs::write(&path, "Name;Sold\nPear;3\n").expect("written");
    pick(&mut rig, "data.fromTextCsv", json!({}));
    let ask = rig
        .book
        .borrow_mut()
        .file_ask
        .take()
        .expect("asks for the file");
    rig.book.borrow_mut().file_picked(ask, Some(&path));
    let _ = std::fs::remove_file(&path);
    assert_eq!(rig.sheets().len(), 2, "{:?}", rig.book.borrow().message);
    assert_eq!(
        (rig.text("A2").as_str(), rig.text("B2").as_str()),
        ("Pear", "3")
    );
}

/// Every row of the menus about charts and shapes does what it says to a selected one.
#[test]
fn the_commands_of_a_selected_object_work_on_it() {
    let mut refused = Vec::new();
    for spec in gridcraft_engine::command_specs() {
        let family = spec.id.split('.').next().unwrap_or("");
        if !matches!(family, "chart" | "object" | "arrange" | "shape") {
            continue;
        }
        let given: Vec<Json> = match reach(spec.id) {
            Some(Reach::Run) => vec![json!({})],
            Some(Reach::Choices(c)) => c
                .iter()
                .map(|(_, p)| serde_json::from_str(p).expect("as JSON"))
                .collect(),
            _ => continue,
        };
        for params in given {
            let mut rig = charted();
            if family != "chart" || spec.id.starts_with("chart.shape") {
                pick(
                    &mut rig,
                    "insert.shape",
                    json!({"kind": "rectangle", "at": "F20"}),
                );
            }
            // Lines are smoothed, not columns.
            if params["element"] == json!("smooth") {
                rig.run("chart.set", json!({"type": "line"}));
            }
            // Aligning takes two, apart both ways, so that every choice moves one of them.
            let aligns = spec.id == "arrange.align";
            if aligns {
                let first = rig.book.borrow().object().expect("the shape");
                let second = json!({"kind": "rectangle", "at": "C12", "width": 40, "height": 30});
                pick(&mut rig, "insert.shape", second);
                rig.book.borrow_mut().add_object(first);
            }
            let anchors = |rig: &Rig| -> Vec<gridcraft_engine::model::Anchor> {
                let book = rig.book.borrow();
                let sheet = book.sheet().expect("a sheet");
                sheet.shapes.iter().map(|s| s.anchor).collect()
            };
            let before = anchors(&rig);
            pick(&mut rig, spec.id, params.clone());
            if aligns && anchors(&rig) == before {
                refused.push(format!("{} {params}: nothing moved", spec.id));
            }
            if let Some(why) = &rig.book.borrow().message {
                refused.push(format!("{} {params}: {why}", spec.id));
            }
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

#[test]
fn shift_keeps_a_size_in_proportion_and_a_move_straight() {
    let mut rig = charted();
    let (x, y) = corner();
    let mut drag = |from: (f64, f64), to: (f64, f64)| {
        rig.press(from.0, from.1, NONE);
        rig.app.on_modifiers_changed(SHIFT);
        rig.move_to(to.0, to.1);
        rig.frame();
        let left = agg_gui::MouseButton::Left;
        rig.app.on_mouse_up(to.0, to.1 + MENU, left, SHIFT);
        rig.app.on_modifiers_changed(NONE);
        anchor(&rig)
    };
    // From 300 by 200.
    let a = drag((x + 300.0, y + 200.0), (x + 360.0, y + 204.0));
    assert_eq!((a.width, a.height), (360.0, 240.0));
    let a = drag((x + 50.0, y + 50.0), (x + 50.0 + 64.0, y + 70.0));
    assert_eq!((a.cell.a1().as_str(), a.dx, a.dy), ("E2", 0.0, 0.0));
}

#[test]
fn a_command_that_goes_to_cells_lets_go_of_the_chart() {
    let mut rig = charted();
    assert!(rig.book.borrow().object().is_some());
    rig.run("home.bold", json!({"range": "A1"}));
    assert!(rig.book.borrow().object().is_some(), "it went nowhere");
    let place = |rig: &Rig| rig.book.borrow().sheet().unwrap().charts[0].anchor;
    let before = place(&rig);
    rig.run("selection.set", json!({"range": "B2"}));
    rig.key(Key::ArrowDown, NONE);
    assert_eq!(rig.selected(), "B3");
    assert_eq!(place(&rig), before);
}

#[test]
fn a_copied_chart_is_a_picture_for_any_program() {
    let _clipboard = agg_gui::clipboard::simulate();
    let mut rig = charted();
    rig.key(Key::Char('c'), CTRL);
    rig.frame();
    let picture = agg_gui::clipboard::get_image_rgba().expect("a picture");
    // Twice as fine as the sheet, upright, and nothing around it.
    assert_eq!((picture.width(), picture.height()), (600, 400));
    let bar = |x: usize, y: usize| {
        let at = (y * 600 + x) * 4;
        let [r, g, b, a] = picture.rgba()[at..at + 4] else {
            unreachable!()
        };
        a == 255 && b > r && b > g
    };
    let blue = |rows: std::ops::Range<usize>| {
        let all = rows.flat_map(|y| (0..600).map(move |x| (x, y)));
        all.filter(|(x, y)| bar(*x, *y)).count()
    };
    assert!(blue(200..400) > blue(0..200), "bars stand on the ground");
    assert!(agg_gui::clipboard::get_text().is_none());
    // Pasting it makes a picture of it.
    rig.key(Key::Char('v'), CTRL);
    rig.frame();
    let made = rig.book.borrow().object().expect("selected");
    assert_eq!(made.kind, ObjKind::Image);
    // The chart is not lost to a Cut that could not bring it back.
    pick(&mut rig, "edit.undo", json!({}));
    let chart = rig.book.borrow().sheet().unwrap().charts[0].id;
    let chart = gridcraft_engine::model::ObjRef::new(ObjKind::Chart, chart);
    rig.book.borrow_mut().select_object(Some(chart));
    rig.key(Key::Char('x'), CTRL);
    rig.frame();
    assert_eq!(rig.book.borrow().sheet().unwrap().charts.len(), 1);
}
