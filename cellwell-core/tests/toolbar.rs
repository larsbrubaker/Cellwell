//! The toolbar: what its tools do, what they show, and the lists and palettes they open.

mod rig;

use agg_gui::{Key, Rect};
use cellwell_core::Book;
use cellwell_core::dialogs::Dialog;
use gridcraft_engine::model::{Color, HAlign, Underline};
use rig::*;

/// A window with room for every tool.
fn wide() -> Rig {
    Rig::sized(
        Book::new(),
        agg_gui::Size {
            width: 1400.0,
            ..SIZE
        },
    )
}

fn place(rig: &mut Rig, name: &str) -> Rect {
    named(rig, name).unwrap_or_else(|| panic!("{name} is in the toolbar"))
}

fn press_tool(rig: &mut Rig, name: &str) -> Rect {
    let r = place(rig, name);
    press_at(rig, r.x + r.width / 2.0, r.y + r.height / 2.0);
    r
}

#[test]
fn a_tool_formats_the_selection_and_leaves_the_keyboard_in_the_grid() {
    let mut rig = wide();
    rig.drag(at(0.0, 0.0), at(1.0, 1.0));
    press_tool(&mut rig, "Bold");
    press_tool(&mut rig, "Underline");
    for cell in ["A1", "B2"] {
        assert!(rig.style(cell).font.bold, "{cell}");
        assert_eq!(rig.style(cell).font.underline, Underline::Single);
    }
    press_tool(&mut rig, "Bold");
    assert!(!rig.style("B2").font.bold, "a second press takes it off");
    rig.type_text("7");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A1"), "7");
}

#[test]
fn a_tool_enters_what_is_being_typed_first() {
    let mut rig = wide();
    rig.type_text("0.5");
    press_tool(&mut rig, "Percent Style");
    assert_eq!(rig.text("A1"), "50%");
    press_tool(&mut rig, "Undo");
    assert_eq!(rig.text("A1"), "0.5");
}

#[test]
fn the_format_painter_copies_formats_to_the_next_selection() {
    let mut rig = wide();
    press_tool(&mut rig, "Italic");
    rig.set("A1", "from");
    rig.set("B2", "to");
    press_tool(&mut rig, "Format Painter");
    let (x, y) = at(1.0, 1.0);
    rig.click(x, y, NONE);
    assert!(rig.style("B2").font.italic);
    assert_eq!(rig.text("B2"), "to");
    let (x, y) = at(2.0, 2.0);
    rig.click(x, y, NONE);
    assert!(!rig.style("C3").font.italic, "once only");
    // Escape puts it down.
    let (x, y) = at(0.0, 0.0);
    rig.click(x, y, NONE);
    press_tool(&mut rig, "Format Painter");
    rig.key(Key::Escape, NONE);
    let (x, y) = at(2.0, 2.0);
    rig.click(x, y, NONE);
    assert!(!rig.style("C3").font.italic);
}

#[test]
fn the_palette_gives_theme_and_standard_colours_and_none() {
    let mut rig = wide();
    let r = press_tool(&mut rig, "Fill Color");
    // The first row under "No Fill", its fifth colour.
    let below = r.y + r.height + 1.0;
    press_at(
        &mut rig,
        r.x + 10.0 + 4.5 * 20.0,
        below + 10.0 + 26.0 + 10.0,
    );
    assert_eq!(rig.style("A1").fill.fg, Color::Theme(4, 0));
    let r = press_tool(&mut rig, "Font Color");
    press_at(
        &mut rig,
        r.x + 10.0 + 1.5 * 20.0,
        below + 10.0 + 26.0 + 120.0 + 8.0 + 26.0 + 10.0,
    );
    assert_eq!(rig.style("A1").font.color, Color::Rgb(0xFF0000));
    let r = press_tool(&mut rig, "Fill Color");
    press_at(&mut rig, r.x + 60.0, below + 20.0);
    assert!(rig.style("A1").fill.fg == Color::Auto);

    // A press beside it only closes it.
    press_tool(&mut rig, "Fill Color");
    press_at(&mut rig, 20.0, 400.0);
    assert_eq!(rig.selected(), "A1");
    let r = press_tool(&mut rig, "Fill Color");
    press_at(&mut rig, r.x + 60.0, below + 250.0);
    assert!(matches!(
        rig.book.borrow().dialog,
        Some(Dialog::Color { .. })
    ));
}

#[test]
fn a_tool_with_an_arrow_opens_its_menu() {
    let mut rig = wide();
    let r = press_tool(&mut rig, "Borders");
    press_at(&mut rig, r.x + 40.0, r.y + r.height + 18.0);
    let borders = rig.style("A1").borders;
    assert_ne!(borders, Default::default());
}

#[test]
fn the_lists_show_the_active_cell_and_change_it() {
    let mut rig = wide();
    rig.run("home.fontSize", serde_json::json!({"size": 13.5}));
    let r = press_tool(&mut rig, "Font Size");
    // 13.5 is not a usual size, so it heads the list; 8 comes after it.
    press_at(&mut rig, r.x + 20.0, r.y + r.height + 36.0);
    assert_eq!(rig.style("A1").font.size, 8.0);
    rig.type_text("5");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A1"), "5", "the keyboard is back in the grid");
}

#[test]
fn a_narrow_window_leaves_whole_tools_out() {
    let mut rig = wide();
    assert!(place(&mut rig, "Find").width > 0.0);
    let mut rig = Rig::new(Book::new());
    assert!(place(&mut rig, "Bold").width > 0.0);
    assert_eq!(place(&mut rig, "Wrap Text").width, 0.0);
    assert_eq!(rig.style("A1").align.h, HAlign::General);
}

#[test]
fn a_colour_is_typed_and_offered_again() {
    let mut rig = wide();
    press_tool(&mut rig, "Fill Color");
    rig.type_text("1a73");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.style("A1").fill.fg, Color::Auto, "not whole yet");
    rig.type_text("e8");
    rig.key(Key::Enter, NONE);
    let blue = Color::Rgb(0x1A73E8);
    assert_eq!(rig.style("A1").fill.fg, blue);
    // For another cell and tool: the first of the recent ones, under the standard ones.
    rig.key(Key::ArrowDown, NONE);
    let r = press_tool(&mut rig, "Font Color");
    let standard = r.y + r.height + 1.0 + 10.0 + 26.0 + 120.0 + 8.0 + 26.0;
    press_at(&mut rig, r.x + 20.0, standard + 20.0 + 26.0 + 10.0);
    assert_eq!(rig.style("A2").font.color, blue);
}
