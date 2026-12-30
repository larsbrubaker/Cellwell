//! The page layout view: cells on the pages they are printed on, with the margins between them.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::dialogs::Dialog;
use rig::*;
use serde_json::json;

const DESK: [u8; 3] = [0xd5, 0xd9, 0xe0];
const WHITE: [u8; 3] = [255; 3];

fn pixel(rig: &Rig, (x, y): (f64, f64)) -> [u8; 3] {
    let i = ((y + MENU) as usize * SIZE.width as usize + x as usize) * 4;
    let pixels = rig.pixels.pixels_flipped();
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

/// Two columns of numbers, longer than a page, on small pages with margins of half an inch.
fn paged() -> Rig {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "first");
    rig.set("B30", "last");
    let margins = json!({"left": 0.5, "right": 0.5, "top": 0.5, "bottom": 0.5});
    let setup = json!({"paper": "A5", "orientation": "landscape", "margins": margins});
    rig.run("pageLayout.pageSetup", setup);
    rig.run("view.pageLayout", json!({}));
    rig.frame();
    rig
}

/// Where the first rows and columns are in the grid.
struct Spans {
    rows: Vec<(f64, f64)>,
    cols: Vec<(f64, f64)>,
    header_w: f64,
    header_h: f64,
    height: f64,
}

impl Spans {
    fn row_span(&self, row: usize) -> (f64, f64) {
        self.rows[row]
    }
    fn col_span(&self, col: usize) -> (f64, f64) {
        self.cols[col]
    }
}

fn view(rig: &mut Rig) -> Spans {
    let view = rig.grid().view().expect("a view");
    Spans {
        rows: (0..250).map(|r| view.row_span(r)).collect(),
        cols: (0..10).map(|c| view.col_span(c)).collect(),
        header_w: view.header_w,
        header_h: view.header_h,
        height: view.height,
    }
}

/// The middle of a cell in the grid's own coordinates, as the rig counts them.
fn middle(rig: &mut Rig, row: usize, col: usize) -> (f64, f64) {
    let view = view(rig);
    let (left, right) = view.col_span(col);
    let (top, bottom) = view.row_span(row);
    // The formula bar is over the grid.
    ((left + right) / 2.0, (top + bottom) / 2.0 + 28.0)
}

#[test]
fn cells_lie_on_paper_with_the_margins_around_them() {
    let mut rig = paged();
    let half_inch = 48.0;
    let view = view(&mut rig);
    let (header_w, header_h) = (view.header_w, view.header_h);
    let (left, top) = (view.col_span(0).0, view.row_span(0).0);
    assert_eq!(
        (left - header_w, top - header_h),
        (16.0 + half_inch, 16.0 + half_inch)
    );
    // A5 is 5.83 inches tall lying down: 463 pixels of cells hold 23 rows.
    let (end, next) = (view.row_span(22).1, view.row_span(23).0);
    assert!(next - end > 2.0 * half_inch + 16.0, "{end} to {next}");
    assert_eq!(
        view.row_span(21).1,
        view.row_span(22).0,
        "rows of a page meet"
    );

    let (x, y) = (left, top + 28.0);
    assert_eq!(pixel(&rig, (x - half_inch - 8.0, y)), DESK);
    assert_eq!(pixel(&rig, (x - half_inch + 8.0, y - 20.0)), WHITE);
    // The gridlines begin at the page's first row.
    let gridline = |y: f64| pixel(&rig, (x + 63.0, y + 28.0)) != WHITE;
    assert!(gridline(top + 105.0) && !gridline(top - 10.0));
}

#[test]
fn cells_are_picked_and_moved_between_over_the_space() {
    let mut rig = paged();
    let (x, y) = middle(&mut rig, 5, 1);
    rig.click(x, y, NONE);
    assert_eq!(rig.selected(), "B6");
    rig.run("selection.set", json!({"range": "A23"}));
    rig.key(Key::ArrowDown, NONE);
    assert_eq!(rig.selected(), "A24", "on the next page");
    let view = view(&mut rig);
    let (top, bottom) = view.row_span(23);
    assert!(
        top >= view.header_h && bottom <= view.height,
        "it was scrolled to"
    );
    rig.type_text("more");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A24"), "more");
}

#[test]
fn a_press_in_the_margin_opens_the_headers() {
    let mut rig = paged();
    rig.run("pageLayout.headerFooter", json!({"header": "&CReport"}));
    let view = view(&mut rig);
    let (x, y) = (view.col_span(1).0, view.row_span(0).0 + 28.0 - 24.0);
    rig.click(x, y, NONE);
    rig.frame();
    let book = rig.book.borrow();
    let Some(Dialog::Form(open)) = &book.dialog else {
        panic!("a dialog, not {:?}", book.message);
    };
    assert_eq!(open.form.title, "Header & Footer");
}

#[test]
fn headers_are_drawn_on_the_pages_that_are_printed() {
    let ink = |rig: &mut Rig, row: usize| {
        let view = view(rig);
        let (y, x) = (view.row_span(row).0 + 28.0, view.header_w);
        let (from, to) = (y as usize - 40, y as usize - 4);
        let pixels = rig.pixels.pixels_flipped();
        let dark = |x: usize, y: usize| {
            let i = ((y + MENU as usize) * SIZE.width as usize + x) * 4;
            pixels[i..i + 3].iter().all(|c| *c < 110)
        };
        let all = (from..to).flat_map(|y| (x as usize..800).map(move |x| (x, y)));
        all.filter(|(x, y)| dark(*x, *y)).count()
    };
    let mut rig = paged();
    assert_eq!(ink(&mut rig, 0), 0);
    rig.run(
        "pageLayout.headerFooter",
        json!({"header": "&CPage &P of &N"}),
    );
    assert!(ink(&mut rig, 0) > 20);
    // The empty page after the last has none.
    rig.run("selection.set", json!({"range": "A47"}));
    rig.key(Key::ArrowDown, NONE);
    rig.frame();
    assert!(view(&mut rig).row_span(46).0 > 100.0);
    assert_eq!(ink(&mut rig, 46), 0);
}

/// Only the pages, one empty one, and used cells that are not printed can be reached.
#[test]
fn a_print_area_leaves_the_other_cells_beside_the_paper() {
    let mut rig = paged();
    rig.set("A3", "in");
    rig.run(
        "pageLayout.printArea",
        json!({"set": true, "range": "A3:B10"}),
    );
    rig.frame();
    let view = view(&mut rig);
    let (above, below) = (view.row_span(1).1, view.row_span(2).0);
    assert!(below - above >= 16.0 + 48.0);
    let left = view.col_span(0).0;
    let loose = (
        left + 40.0,
        (view.row_span(0).0 + view.row_span(0).1) / 2.0 + 28.0,
    );
    let printed = (
        left + 40.0,
        (view.row_span(4).0 + view.row_span(4).1) / 2.0 + 28.0,
    );
    let nothing = view.row_span(200);
    assert_eq!(
        nothing.0, nothing.1,
        "rows that are neither used nor printed"
    );
    assert_ne!(pixel(&rig, loose), WHITE);
    assert_eq!(pixel(&rig, printed), WHITE);
}

#[test]
fn rows_printed_on_every_page_are_drawn_over_each() {
    let mut rig = paged();
    rig.run(
        "home.fillColor",
        json!({"range": "A1:B1", "color": "#C80000"}),
    );
    rig.run("pageLayout.printTitles", json!({"rows": "1:1"}));
    rig.run("selection.set", json!({"range": "A24"}));
    rig.key(Key::ArrowDown, NONE);
    rig.frame();
    let view = view(&mut rig);
    // The next page starts a row earlier, as the repeated one takes its place.
    let first = (20..30).find(|r| view.row_span(r + 1).0 - view.row_span(*r).1 > 50.0);
    let first = first.expect("the end of the page") + 1;
    let (x, y) = (view.col_span(0).0 + 40.0, view.row_span(first).0 + 28.0);
    assert_eq!(pixel(&rig, (x, y - 10.0)), [200, 0, 0]);
    assert_eq!(pixel(&rig, (x, y - 30.0)), WHITE, "and the margin over it");
}

#[test]
fn the_normal_view_comes_back_as_it_was() {
    let mut rig = paged();
    rig.run("view.normal", json!({}));
    rig.frame();
    let (x, y) = at(1.0, 4.0);
    rig.click(x, y, NONE);
    assert_eq!(rig.selected(), "B5");
    assert_eq!(
        view(&mut rig).row_span(4).1 - view(&mut rig).row_span(0).0,
        100.0
    );
}

#[test]
fn the_rulers_measure_from_the_margins_which_can_be_dragged() {
    let mut rig = paged();
    let there = view(&mut rig);
    let margin = |rig: &Rig, side: usize| rig.book.borrow().sheet().unwrap().print.margins[side];
    let inch = {
        // The page's rows start half an inch down it.
        let (first, _) = there.row_span(0);
        assert!(first > there.header_h);
        96.0
    };
    let y = 28.0 + 9.0;
    let left = there.col_span(0).0;
    rig.drag((left, y), (left + inch / 2.0, y));
    assert!((margin(&rig, 0) - 1.0).abs() < 0.02, "{}", margin(&rig, 0));
    let moved = view(&mut rig);
    assert!((moved.col_span(0).0 - left - inch / 2.0).abs() < 2.0);

    let top = moved.row_span(0).0;
    rig.drag((9.0, 28.0 + top), (9.0, 28.0 + top + inch / 4.0));
    assert!((margin(&rig, 2) - 0.75).abs() < 0.02, "{}", margin(&rig, 2));
    rig.key(Key::Char('z'), CTRL);
    assert!((margin(&rig, 2) - 0.5).abs() < 0.001, "one step");
}

#[test]
fn the_rulers_can_be_put_away() {
    let mut rig = paged();
    let with = view(&mut rig);
    let picked = rig.selected();
    // A press on one selects nothing.
    rig.click(300.0, 28.0 + 9.0, NONE);
    assert_eq!(rig.selected(), picked);
    rig.run("view.ruler", json!({"on": false}));
    rig.frame();
    let without = view(&mut rig);
    assert!(without.header_h < with.header_h && without.header_w < with.header_w);
    rig.click(300.0, 28.0 + 9.0, NONE);
    assert_ne!(rig.selected(), picked, "a column's header is there now");
    rig.run("view.ruler", json!({"on": true}));
    rig.run("view.normal", json!({}));
    rig.frame();
    assert_eq!(view(&mut rig).header_h, without.header_h, "only on pages");
}
