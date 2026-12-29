//! Grouped rows and columns, and the buttons beside the headers that open and close them.

mod rig;

use cellwell_core::Book;
use rig::*;
use serde_json::json;

/// Rows 2 to 4 grouped with their total in row 5, and in them rows 2 and 3.
fn grouped() -> Rig {
    let mut rig = Rig::new(Book::new());
    for row in 1..7 {
        rig.set(&format!("A{row}"), &row.to_string());
    }
    rig.run("data.group", json!({"rows": "2:4"}));
    rig.run("data.group", json!({"rows": "2:3"}));
    rig.frame();
    rig
}

fn hidden(rig: &Rig) -> Vec<u32> {
    let book = rig.book.borrow();
    let sheet = book.sheet().expect("a sheet");
    (0..10)
        .filter(|r| sheet.is_row_hidden(*r))
        .map(|r| r + 1)
        .collect()
}

/// Two levels and one more: the gutter is 53 wide. A level's buttons are 15 apart.
const LEVELS: [f64; 3] = [11.5, 26.5, 41.5];

#[test]
fn a_groups_button_hides_and_shows_its_rows() {
    let mut rig = grouped();
    let row = |line: f64| at(0.0, line).1;
    // The inner group's button is at row 4, the outer one's at row 5.
    rig.click(LEVELS[1], row(3.0), NONE);
    assert_eq!(hidden(&rig), [2, 3]);
    // The two rows are gone, so row 5 is where row 3 was.
    rig.click(LEVELS[0], row(2.0), NONE);
    assert_eq!(hidden(&rig), [2, 3, 4]);
    rig.click(LEVELS[0], row(1.0), NONE);
    // The inner group was closed by itself, and stays so.
    assert_eq!(hidden(&rig), [2, 3]);
}

#[test]
fn the_numbered_buttons_show_that_many_levels() {
    let mut rig = grouped();
    let y = 50.0 - 11.0;
    rig.click(LEVELS[0], y, NONE);
    assert_eq!(hidden(&rig), [2, 3, 4]);
    rig.click(LEVELS[1], y, NONE);
    assert_eq!(hidden(&rig), [2, 3]);
    rig.click(LEVELS[2], y, NONE);
    assert!(hidden(&rig).is_empty());
}

#[test]
fn the_gutter_selects_nothing_and_the_cells_have_moved_over() {
    let mut rig = grouped();
    let selected = |rig: &Rig| rig.book.borrow().selection().active.a1();
    let before = selected(&rig);
    let (x, y) = at(1.0, 7.0);
    rig.click(20.0, y, NONE);
    assert_eq!(selected(&rig), before);
    rig.click(x + 53.0, y, NONE);
    assert_eq!(selected(&rig), "B8");
}

#[test]
fn columns_have_theirs_above_the_letters() {
    let mut rig = Rig::new(Book::new());
    rig.run("data.group", json!({"cols": "B:C"}));
    rig.frame();
    // One level and one more: 38 high. Its button is above column D.
    rig.click(at(3.0, 0.0).0, 28.0 + LEVELS[0], NONE);
    let hidden: Vec<bool> = {
        let book = rig.book.borrow();
        let sheet = book.sheet().expect("a sheet");
        (0..5).map(|c| sheet.col_width(c) == 0.0).collect()
    };
    assert_eq!(hidden, [false, true, true, false, false]);
}

#[test]
fn without_headings_the_cells_reach_the_edge() {
    let mut rig = Rig::new(Book::new());
    rig.run("view.headings", json!({"on": false}));
    rig.frame();
    rig.click(10.0, 28.0 + 25.0, NONE);
    assert_eq!(rig.book.borrow().selection().active.a1(), "A2");
}
