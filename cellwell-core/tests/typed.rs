//! Entering in regions that write numbers and dates their own way, and the options of entering.

mod rig;

use agg_gui::Key;
use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use gridcraft_engine::core::{CellRef, Value};
use rig::*;
use serde_json::json;

fn german() -> Rig {
    let mut rig = Rig::new(Book::new());
    rig.run("app.region", json!({"region": "de-DE"}));
    rig
}

fn number(rig: &Rig, cell: &str) -> Option<f64> {
    let book = rig.book.borrow();
    match book.sheet()?.value(CellRef::parse(cell)?) {
        Value::Number(n) => Some(n),
        _ => None,
    }
}

fn enter(rig: &mut Rig, cell: &str, text: &str) {
    rig.run("selection.set", json!({"range": cell}));
    rig.type_text(text);
    rig.key(Key::Enter, NONE);
}

#[test]
fn numbers_are_typed_the_regions_way() {
    let mut rig = german();
    enter(&mut rig, "A1", "1,5");
    assert_eq!(number(&rig, "A1"), Some(1.5));
    enter(&mut rig, "A2", "1.234,5");
    assert_eq!(number(&rig, "A2"), Some(1234.5));
    // The third of April, not the fourth of March.
    enter(&mut rig, "A3", "03.04.2026");
    enter(&mut rig, "B3", "=DATE(2026,4,3)");
    assert_eq!(number(&rig, "A3"), number(&rig, "B3"));
    // Changing what the editor shows keeps its meaning.
    rig.run("selection.set", json!({"range": "A1"}));
    rig.key(Key::F(2), NONE);
    rig.key(Key::Backspace, NONE);
    rig.type_text("6");
    rig.key(Key::Enter, NONE);
    assert_eq!(number(&rig, "A1"), Some(1.6));
    // The same in several cells.
    rig.run("selection.set", json!({"range": "C1:C2"}));
    rig.type_text("2,5");
    rig.key(Key::Enter, CTRL);
    assert_eq!(number(&rig, "C2"), Some(2.5));
}

#[test]
fn a_cell_of_text_keeps_what_is_typed() {
    let mut rig = german();
    rig.run("home.numberFormat", json!({"range": "A1", "format": "@"}));
    enter(&mut rig, "A1", "1,5");
    assert_eq!((number(&rig, "A1"), rig.text("A1")), (None, "1,5".into()));
}

#[test]
fn a_rule_judges_what_was_meant() {
    let mut rig = german();
    let rule = json!({"range": "A1", "type": "decimal", "operator": "between", "formula1": "1", "formula2": "2"});
    rig.run("data.validation", rule);
    enter(&mut rig, "A1", "1,5");
    assert_eq!(number(&rig, "A1"), Some(1.5));
}

#[test]
fn enter_goes_the_way_that_was_picked() {
    let mut rig = Rig::new(Book::new());
    rig.book.borrow_mut().session.prefs.enter_direction = "right".into();
    enter(&mut rig, "B2", "x");
    assert_eq!(rig.selected(), "C2");
    rig.key(Key::Enter, SHIFT);
    assert_eq!(rig.selected(), "B2");
    rig.book.borrow_mut().session.prefs.enter_direction = "none".into();
    enter(&mut rig, "B2", "y");
    assert_eq!((rig.selected(), rig.text("B2")), ("B2".into(), "y".into()));
}

#[test]
fn completing_words_can_be_turned_off() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "North");
    rig.book.borrow_mut().session.prefs.autocomplete = false;
    enter(&mut rig, "A2", "nor");
    assert_eq!(rig.text("A2"), "nor");
}

#[test]
fn the_options_open_with_what_is_set_and_are_kept() {
    let mut rig = Rig::new(Book::new());
    rig.book.borrow_mut().session.prefs.enter_direction = "up".into();
    let options = Invoke::plain(cellwell_core::settings::OPTIONS);
    rig.book.borrow_mut().invoke(options);
    rig.frame();
    press_button(&mut rig, "OK");
    let kept = rig.book.borrow().settings();
    let mut other = Book::new();
    other.restore(&kept);
    assert_eq!(other.session.prefs.enter_direction, "up");
    assert!(other.session.prefs.autocomplete);
}

#[test]
fn a_column_widens_for_a_date_or_an_amount() {
    let mut rig = Rig::new(Book::new());
    for (cell, text) in [
        ("B2", "12/15/2026"),
        ("C2", "$1,234,567.00"),
        ("D2", "=DATE(2026,12,15)"),
    ] {
        enter(&mut rig, cell, text);
        let col = u32::from(cell.as_bytes()[0] - b'A');
        assert!(rig.width(col) > 66.0, "{cell}: {}", rig.width(col));
    }
    // One step takes back both.
    rig.run("edit.undo", json!({}));
    assert_eq!((rig.width(3), rig.text("D2").as_str()), (64.0, ""));
    assert_eq!(rig.text("C2"), "$1,234,567.00");
    // A width somebody chose stays, and text and plain numbers change nothing.
    rig.run("home.columnWidth", json!({"cols": "F:F", "width": 40}));
    for (cell, text) in [("F2", "12/15/2026"), ("G2", "a long line of text")] {
        enter(&mut rig, cell, text);
    }
    enter(&mut rig, "H2", "123456789012");
    assert_eq!([5, 6, 7].map(|c| rig.width(c)), [40.0, 64.0, 64.0]);
}

#[test]
fn a_percentage_is_edited_as_one() {
    for (region, half) in [("en-US", "12.5%"), ("de-DE", "12,5%")] {
        let mut rig = Rig::new(Book::new());
        let region = cellwell_core::region(region);
        rig.book.borrow_mut().session.set_system_region(region);
        rig.set("B2", "1.5");
        rig.set("B3", "0.125");
        rig.set("B4", "0.07");
        rig.run(
            "home.numberFormat",
            json!({"range": "B2:B4", "code": "0.0%"}),
        );
        let bar = |rig: &Rig, cell: &str| {
            let cell = CellRef::parse(cell).unwrap();
            rig.book.borrow().bar_text(cell)
        };
        assert_eq!(bar(&rig, "B2"), "150%");
        assert_eq!(bar(&rig, "B3"), half);
        assert_eq!(bar(&rig, "B4"), "7%");
        // Opened and one digit changed: 150% to 160%.
        rig.run("selection.set", json!({"range": "B2"}));
        rig.key(Key::F(2), NONE);
        for key in [Key::Backspace, Key::Backspace, Key::Backspace] {
            rig.key(key, NONE);
        }
        rig.type_text("60%");
        rig.key(Key::Enter, NONE);
        assert_eq!(number(&rig, "B2"), Some(1.6));
        assert_eq!(rig.style("B2").num_fmt.as_str(), "0.0%");
    }
}

#[test]
fn an_address_becomes_a_link() {
    let mut rig = Rig::new(Book::new());
    let link = |rig: &Rig, cell: &str| {
        let cell = CellRef::parse(cell).unwrap();
        let book = rig.book.borrow();
        let link = book.sheet().unwrap().hyperlinks.get(&cell);
        link.map(|l| l.target.clone()).unwrap_or_default()
    };
    for (text, target) in [
        ("https://example.com/a?b=1", "https://example.com/a?b=1"),
        ("www.example.com", "https://www.example.com"),
        ("some.one+x@example.org", "mailto:some.one+x@example.org"),
        ("www.", ""),
        ("https://", ""),
        ("@name", ""),
        ("a@b", ""),
        ("see https://example.com", ""),
        ("3@4.5", ""),
    ] {
        rig.run("edit.clearAll", json!({"range": "B2"}));
        enter(&mut rig, "B2", text);
        assert_eq!(link(&rig, "B2"), target, "{text}");
        assert_eq!(rig.text("B2"), text);
    }
    // One step takes back the link and leaves the text, and a cell of text gets none.
    rig.run("edit.clearAll", json!({"range": "B2"}));
    enter(&mut rig, "B2", "www.example.com");
    rig.run("edit.undo", json!({}));
    assert_eq!(
        (link(&rig, "B2"), rig.text("B2").as_str()),
        (String::new(), "www.example.com")
    );
    rig.run("home.numberFormat", json!({"range": "C2", "code": "@"}));
    enter(&mut rig, "C2", "www.example.com");
    assert_eq!(link(&rig, "C2"), "");
}

#[test]
fn a_month_and_a_number_with_a_space_between_are_a_date() {
    let typed = |region: &str, text: &str| {
        let mut rig = Rig::new(Book::new());
        let region = cellwell_core::region(region);
        rig.book.borrow_mut().session.set_system_region(region);
        rig.run("app.region", json!({"region": region.tag}));
        rig.run("selection.set", json!({"range": "A1"}));
        rig.type_text(text);
        rig.key(Key::Enter, NONE);
        rig.text("A1")
    };
    for text in ["Dec 15", "15 Dec", "december 15", "15 December"] {
        assert_eq!(typed("en-US", text), "15-Dec", "{text}");
    }
    assert_eq!(typed("en-US", "January 2026"), "Jan-26");
    assert_eq!(typed("en-US", "May 5"), "5-May");
    assert_ne!(typed("de-DE", "15 Dezember"), "15 Dezember");
    // Not a day there is, and not a date.
    for text in [
        "Feb 30", "March 32", "2026 May", "May", "May be", "Room 15", "15 rooms",
    ] {
        assert_eq!(typed("en-US", text), text);
    }
}

#[test]
fn a_formula_that_needs_itself_is_told_of() {
    let mut rig = Rig::new(Book::new());
    for (cell, text, told) in [
        ("A1", "=B1", false),
        ("B1", "=A1+1", true),
        ("C1", "=2", false),
    ] {
        rig.run("selection.set", json!({"range": cell}));
        rig.type_text(text);
        rig.key(Key::Enter, NONE);
        let said = rig.book.borrow().message.clone();
        assert_eq!(
            said.is_some_and(|m| m.contains("its own result")),
            told,
            "{cell}"
        );
    }
}

#[test]
fn long_numbers_keep_their_digits_or_say_that_they_do_not() {
    let mut rig = Rig::new(Book::new());
    for (text, kept) in [
        ("4111111111111111", true),
        ("-9007199254740991", true),
        ("123456789012", true),
        ("10000000000000000000", true),
        ("12345678901234567890", false),
    ] {
        rig.run("selection.set", json!({"range": "A1"}));
        rig.type_text(text);
        rig.key(Key::Enter, NONE);
        let book = rig.book.borrow();
        assert_eq!(book.message.is_none(), kept, "{text}: {:?}", book.message);
        if kept && text.len() < 20 {
            assert_eq!(book.edit_text(CellRef::parse("A1").unwrap()), text);
        }
    }
    rig.run(
        "home.numberFormat",
        json!({"range": "B1", "format": "Text"}),
    );
    for (cell, text) in [
        ("B1", "12345678901234567890"),
        ("B2", "'12345678901234567890"),
    ] {
        rig.run("selection.set", json!({"range": cell}));
        rig.type_text(text);
        rig.key(Key::Enter, NONE);
        assert!(rig.book.borrow().message.is_none());
        assert_eq!(rig.text(cell), "12345678901234567890");
    }
}
