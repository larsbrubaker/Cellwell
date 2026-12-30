//! Selecting and entering from the keyboard, as in other spreadsheets.

mod rig;

use agg_gui::{Key, Modifiers};
use cellwell_core::Book;
use cellwell_core::grid::modes::Selecting;
use rig::*;
use serde_json::json;

const ALT: Modifiers = Modifiers { alt: true, ..NONE };
const BOTH: Modifiers = Modifiers {
    ctrl: true,
    shift: true,
    ..NONE
};

/// Five rows of three columns, each holding its row's number, with B2 selected.
fn data() -> Rig {
    let mut rig = Rig::new(Book::new());
    for row in 1..=5 {
        for col in ["A", "B", "C"] {
            rig.set(&format!("{col}{row}"), &row.to_string());
        }
    }
    select(&mut rig, "B2");
    rig
}

fn select(rig: &mut Rig, range: &str) {
    rig.run("selection.set", json!({"range": range}));
    rig.frame();
}

fn draft(rig: &Rig) -> String {
    let book = rig.book.borrow();
    let draft = book.draft.as_ref().expect("an open editor");
    draft.borrow().text.clone()
}

fn dialog(rig: &mut Rig) -> String {
    rig.frame();
    match &rig.book.borrow().dialog {
        Some(cellwell_core::dialogs::Dialog::Form(open)) => open.form.title.to_string(),
        _ => String::new(),
    }
}

fn areas(rig: &Rig) -> Vec<String> {
    let selection = rig.book.borrow().selection();
    selection.ranges.iter().map(|r| r.a1()).collect()
}

#[test]
fn f8_extends_until_it_is_pressed_again() {
    let mut rig = data();
    rig.key(Key::F(8), NONE);
    rig.key(Key::ArrowDown, NONE);
    assert_eq!(rig.selected(), "B2:B3");
    let (x, y) = at(3.0, 3.0);
    rig.click(x, y, NONE);
    assert_eq!(rig.selected(), "B2:D4");
    rig.key(Key::F(8), NONE);
    rig.key(Key::ArrowDown, NONE);
    assert!(!rig.selected().contains(':'), "{}", rig.selected());
}

#[test]
fn escape_and_typing_end_extending() {
    let mut rig = data();
    rig.key(Key::F(8), NONE);
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.book.borrow().selecting, Selecting::Plain);
    rig.key(Key::F(8), NONE);
    rig.type_text("7");
    assert_eq!(rig.book.borrow().selecting, Selecting::Plain);
}

#[test]
fn shift_f8_adds_areas_from_the_keyboard() {
    let mut rig = data();
    rig.key(Key::F(8), SHIFT);
    rig.key(Key::ArrowDown, NONE);
    rig.key(Key::ArrowDown, NONE);
    assert_eq!(areas(&rig), ["B2", "B4"], "moving on adds nothing between");
    rig.key(Key::ArrowRight, SHIFT);
    assert_eq!(areas(&rig), ["B2", "B4:C4"]);
    rig.key(Key::ArrowDown, NONE);
    assert_eq!(areas(&rig).len(), 3, "{:?}", areas(&rig));
}

#[test]
fn ctrl_click_takes_a_selected_cell_out() {
    let mut rig = data();
    let (x, y) = at(3.0, 3.0);
    rig.click(x, y, CTRL);
    assert_eq!(areas(&rig), ["B2", "D4"]);
    rig.click(x, y, CTRL);
    assert_eq!(areas(&rig), ["B2"]);

    // Out of the middle of an area, the rest stays.
    select(&mut rig, "B2:D4");
    let (x, y) = at(2.0, 2.0);
    rig.click(x, y, CTRL);
    let selection = rig.book.borrow().selection();
    let cell = |a1: &str| gridcraft_engine::core::CellRef::parse(a1).unwrap();
    assert!(!selection.contains(cell("C3")));
    for stays in ["B2", "C2", "D2", "B3", "D3", "B4", "C4", "D4"] {
        assert!(selection.contains(cell(stays)), "{stays}");
    }
}

#[test]
fn enter_after_tabs_starts_the_next_row() {
    let mut rig = data();
    select(&mut rig, "A2");
    for text in ["5", "6"] {
        rig.type_text(text);
        rig.key(Key::Tab, NONE);
    }
    rig.type_text("7");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.selected(), "A3");

    // Going elsewhere in between ends the run.
    select(&mut rig, "A2");
    rig.key(Key::Tab, NONE);
    rig.key(Key::ArrowRight, NONE);
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.selected(), "C3");
}

#[test]
fn enter_leaves_a_merged_cell() {
    let mut rig = Rig::new(Book::new());
    rig.run("home.mergeCells", json!({"range": "B2:C5"}));
    select(&mut rig, "B2");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.selected(), "B6");
}

#[test]
fn alt_and_page_down_go_a_screen_across() {
    let mut rig = data();
    rig.key(Key::PageDown, ALT);
    let there = rig.selected();
    assert!(there.ends_with('2') && there != "B2", "{there}");
    rig.key(Key::PageUp, ALT);
    assert_eq!(rig.selected(), "B2");
}

#[test]
fn the_cell_above_is_copied_down() {
    let mut rig = data();
    rig.set("D1", "=A1+1");
    select(&mut rig, "D2");
    rig.key(Key::Char('\''), CTRL);
    assert_eq!(draft(&rig), "=A1+1", "the formula as it stands");
    rig.key(Key::Escape, NONE);
    rig.key(Key::Char('"'), BOTH);
    assert_eq!(draft(&rig), "2", "what it comes to");
}

#[test]
fn autosum_shows_its_guess_first() {
    let mut rig = data();
    select(&mut rig, "B6");
    rig.key(Key::Char('='), ALT);
    rig.frame();
    assert_eq!(draft(&rig), "=SUM(B1:B5)");
    assert_eq!(rig.text("B6"), "", "nothing is entered yet");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("B6"), "15");
}

#[test]
fn the_names_of_arguments_can_be_typed_over() {
    let mut rig = data();
    rig.type_text("=IF(");
    rig.key(Key::Char('a'), BOTH);
    assert_eq!(
        draft(&rig),
        "=IF(logical_test,value_if_true,value_if_false)"
    );
    rig.type_text("A1");
    assert_eq!(draft(&rig), "=IF(A1,value_if_true,value_if_false)");
}

#[test]
fn f4_and_redo_do_the_last_thing_again() {
    let mut rig = data();
    rig.key(Key::Char('5'), CTRL);
    assert!(rig.style("B2").font.strike);
    select(&mut rig, "C3");
    rig.key(Key::F(4), NONE);
    assert!(rig.style("C3").font.strike);
    select(&mut rig, "C4");
    rig.key(Key::Char('y'), CTRL);
    assert!(rig.style("C4").font.strike);

    // With something to redo, redo does that.
    rig.key(Key::Char('z'), CTRL);
    assert!(!rig.style("C4").font.strike);
    select(&mut rig, "A5");
    rig.key(Key::Char('y'), CTRL);
    assert!(rig.style("C4").font.strike && !rig.style("A5").font.strike);
}

#[test]
fn plus_and_minus_ask_about_cells_and_not_about_rows() {
    let mut rig = data();
    rig.key(Key::Char('-'), CTRL);
    assert_eq!(dialog(&mut rig), "Delete");
    let mut rig = data();
    rig.key(Key::Char('+'), BOTH);
    assert_eq!(dialog(&mut rig), "Insert");

    let mut rig = data();
    rig.key(Key::Char(' '), SHIFT);
    rig.key(Key::Char('-'), CTRL);
    assert_eq!(dialog(&mut rig), "");
    assert_eq!(rig.text("B2"), "3", "the row is gone");
    select(&mut rig, "B2");
    rig.key(Key::Char(' '), CTRL);
    rig.key(Key::Char('+'), BOTH);
    assert_eq!((rig.text("B2"), rig.text("C2")), ("".into(), "3".into()));
}

#[test]
fn the_date_and_the_time_are_typed_in() {
    let mut rig = data();
    select(&mut rig, "E1");
    rig.key(Key::Char(';'), CTRL);
    rig.key(Key::Enter, NONE);
    rig.key(Key::Char(':'), BOTH);
    rig.key(Key::Enter, NONE);
    for cell in ["E1", "E2"] {
        let at = gridcraft_engine::core::CellRef::parse(cell).unwrap();
        let number = rig.book.borrow().sheet().unwrap().value(at).is_number();
        assert!(number, "{cell} holds {:?}", rig.text(cell));
    }
}

#[test]
fn quick_analysis_and_the_cell_menu_open_from_the_keyboard() {
    let mut rig = data();
    select(&mut rig, "A1:C5");
    rig.key(Key::Char('q'), CTRL);
    assert!(rig.grid().menu_is_open());
    rig.key(Key::Escape, NONE);
    assert!(!rig.grid().menu_is_open());
    rig.key(Key::F(10), SHIFT);
    assert!(rig.grid().menu_is_open());
    // The first row is Cut, as after a right click.
    rig.key(Key::ArrowDown, NONE);
    rig.key(Key::Enter, NONE);
    rig.frame();
    let cut = rig.book.borrow().session.clipboard.as_ref().map(|c| c.cut);
    assert_eq!(cut, Some(true));
}

#[test]
fn ctrl_dragging_the_border_copies() {
    let mut rig = data();
    let to = at(4.0, 1.0);
    // The top edge of B2, which `at` gives the middle of.
    let (x, y) = at(1.0, 1.0);
    let edge = y - rig.row_height(1) / 2.0;
    rig.drag_with((x, edge), to, CTRL);
    assert_eq!((rig.text("B2"), rig.text("E2")), ("2".into(), "2".into()));
}

#[test]
fn copying_onto_data_asks_first_and_keeps_the_clipboard() {
    let mut rig = data();
    rig.run("edit.copy", json!({"range": "A5"}));
    let (x, y) = at(1.0, 1.0);
    rig.drag_with((x, y - rig.row_height(1) / 2.0), at(2.0, 3.0), CTRL);
    assert_eq!(rig.text("C4"), "4", "not replaced yet");
    press_button(&mut rig, "Replace");
    assert_eq!((rig.text("B2"), rig.text("C4")), ("2".into(), "2".into()));
    rig.run("edit.paste", json!({"at": "F1"}));
    assert_eq!(rig.text("F1"), "5");
    rig.key(Key::Char('z'), CTRL);
    rig.key(Key::Char('z'), CTRL);
    assert_eq!(rig.text("C4"), "4", "one step back");
}

#[test]
fn symbols_typed_with_altgr_are_text() {
    let mut rig = data();
    let altgr = Modifiers {
        ctrl: true,
        alt: true,
        ..NONE
    };
    rig.key(Key::Char('@'), altgr);
    rig.key(Key::Char('['), altgr);
    assert_eq!(draft(&rig), "@[");
}

#[test]
fn ctrl_alt_plus_and_minus_zoom() {
    let mut rig = data();
    let both = Modifiers {
        ctrl: true,
        alt: true,
        ..NONE
    };
    let zoom = |rig: &Rig| rig.book.borrow().sheet().unwrap().zoom;
    rig.key(Key::Char('='), both);
    assert_eq!(zoom(&rig), 110);
    rig.key(Key::Char('-'), both);
    rig.key(Key::Char('-'), both);
    assert_eq!(zoom(&rig), 90);
}

/// The engine's clock is UTC. The date typed for a person is the one where they are.
#[test]
fn the_date_is_the_one_here() {
    let day = |minutes: fn() -> i32| {
        let mut rig = Rig::new(Book::new());
        rig.book.borrow_mut().local_minutes = minutes;
        rig.key(Key::Char(';'), CTRL);
        rig.key(Key::Enter, NONE);
        let book = rig.book.borrow();
        let first = gridcraft_engine::core::CellRef::new(0, 0);
        match book.sheet().unwrap().value(first) {
            gridcraft_engine::core::Value::Number(n) => n,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(day(|| 2 * 1440) - day(|| -1440), 3.0);
}

#[test]
fn more_whole_columns_leave_the_rows_where_they_are() {
    let mut rig = data();
    rig.grid().scroll_by(0.0, 100.0);
    select(&mut rig, "B:B");
    for _ in 0..20 {
        rig.key(Key::ArrowRight, SHIFT);
    }
    let (across, down) = rig.grid().scroll();
    assert!(across > 0.0, "the new column is in view");
    assert_eq!(down, 100.0);
    select(&mut rig, "3:3");
    rig.key(Key::ArrowDown, SHIFT);
    assert_eq!(rig.grid().scroll().0, across);
}

#[test]
fn f6_goes_to_the_name_box_and_the_tools_and_back() {
    let mut rig = Rig::new(Book::new());
    let focused = |rig: &mut Rig| {
        rig.frame();
        let mut tree = agg_gui::AccessTree::new();
        let focus = tree.update(&rig.app, "Cellwell").focus;
        tree.node(focus)
            .unwrap()
            .node
            .name
            .clone()
            .unwrap_or_default()
    };
    assert_eq!(focused(&mut rig), "A1");
    rig.key(Key::F(6), NONE);
    assert_eq!(focused(&mut rig), "Name Box");
    // The tools are before it, each with a wrapper that agg-gui 0.10 stops at as well.
    let mut tools = Vec::new();
    for _ in 0..80 {
        rig.key(Key::Tab, SHIFT);
        tools.push(focused(&mut rig));
        if tools.last().unwrap() == "Bold" {
            break;
        }
    }
    assert_eq!(tools.last().unwrap(), "Bold", "{tools:?}");
    rig.key(Key::Enter, NONE);
    rig.frame();
    assert!(rig.style("A1").font.bold);
    assert_eq!(focused(&mut rig), "A1", "a tool gives the keyboard back");
    rig.key(Key::F(6), NONE);
    rig.key(Key::Tab, SHIFT);
    rig.key(Key::Escape, NONE);
    assert_eq!(focused(&mut rig), "A1");
}
