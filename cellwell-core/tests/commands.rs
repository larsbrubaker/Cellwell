//! Commands reached the way a person reaches them: from the menus, the keyboard and dialogs,
//! and what the app asks before it saves or closes.

mod rig;

use std::path::PathBuf;

use agg_gui::{Key, Modifiers};
use cellwell_core::Book;
use cellwell_core::commands::{Invoke, Reach, reach};
use cellwell_core::dialogs::Dialog;
use cellwell_core::files::FileAsk;
use rig::*;
use serde_json::json;

const CTRL_SHIFT: Modifiers = Modifiers {
    shift: true,
    ..CTRL
};

fn pick(rig: &mut Rig, id: &str) {
    rig.book.borrow_mut().queue(Invoke::plain(id));
    rig.frame();
    rig.frame();
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cellwell-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    dir
}

fn press_button(rig: &mut Rig, label: &str) {
    rig.frame();
    let found = button(rig, label).unwrap_or_else(|| panic!("no button {label:?}"));
    let (x, y) = (found.x + found.width / 2.0, found.y + found.height / 2.0);
    rig.click(x, y - MENU, NONE);
    rig.frame();
}

fn message(rig: &Rig) -> Option<String> {
    rig.book.borrow().message.clone()
}

#[test]
fn a_menu_row_runs_its_command_on_the_selection() {
    let mut rig = Rig::new(Book::new());
    rig.type_text("hello");
    rig.key(Key::Enter, NONE);
    rig.key(Key::ArrowUp, NONE);

    // Open Home, and find Bold through its submenu by keyboard-free means: the row's action.
    let title = named(&mut rig, "Home Menu").expect("a Home menu");
    rig.click(title.x + 5.0, title.y + 5.0 - MENU, NONE);
    assert!(agg_gui::widget::active_modal_path(rig.app.root()).is_some());
    rig.key(Key::Escape, NONE);

    pick(&mut rig, "home.bold");
    assert!(rig.style("A1").font.bold);
}

#[test]
fn shortcuts_format_cells_and_reach_past_an_open_editor() {
    let mut rig = Rig::new(Book::new());
    rig.type_text("5");
    // Still typing: Ctrl+B enters the 5 first, then makes the cell bold.
    rig.key(Key::Char('b'), CTRL);
    assert!(!rig.grid().is_editing());
    assert_eq!(rig.text("A1"), "5");
    assert!(rig.style("A1").font.bold);
    rig.key(Key::Char('%'), CTRL_SHIFT);
    assert_eq!(rig.text("A1"), "500%");
    rig.key(Key::Char('z'), CTRL);
    assert_eq!(rig.text("A1"), "5");
}

#[test]
fn a_refused_formula_stops_the_command_that_would_have_followed() {
    let mut rig = Rig::new(Book::new());
    rig.type_text("=1+");
    rig.key(Key::Char('b'), CTRL);
    assert!(rig.grid().is_editing());
    assert!(message(&rig).is_some());
    assert!(!rig.style("A1").font.bold);
}

#[test]
fn a_dialog_takes_the_keyboard_and_sends_what_was_typed() {
    let mut rig = Rig::new(Book::new());
    pick(&mut rig, "home.columnWidth");
    // The field opens with the present width selected, so typing replaces it.
    rig.type_text("120");
    rig.key(Key::Enter, NONE);
    assert!(rig.book.borrow().dialog.is_none(), "{:?}", message(&rig));
    let width = rig.book.borrow().sheet().expect("a sheet").col_width(0);
    assert_eq!(width, 120.0);
    // The keyboard is back in the grid.
    rig.type_text("7");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.text("A1"), "7");
}

#[test]
fn a_refused_dialog_stays_open_and_says_why() {
    let mut rig = Rig::new(Book::new());
    pick(&mut rig, "home.columnWidth");
    rig.type_text("wide");
    rig.key(Key::Enter, NONE);
    assert!(matches!(rig.book.borrow().dialog, Some(Dialog::Form(_))));
    rig.key(Key::Escape, NONE);
    assert!(rig.book.borrow().dialog.is_none());
}

#[test]
fn format_cells_changes_only_what_was_changed() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    rig.set("A2", "2");
    rig.run("home.italic", json!({"range": "A2"}));
    rig.run("selection.set", json!({"range": "A1:A2"}));
    pick(&mut rig, "home.formatCells");
    // It is on the third of the six tabs.
    let tabs = named(&mut rig, "TabView").expect("the tabs");
    press_at(&mut rig, tabs.x + tabs.width * 2.5 / 6.0, tabs.y + 16.0);
    let bold = named(&mut rig, "Bold").expect("a Bold box");
    rig.click(bold.x + 8.0, bold.y + bold.height / 2.0 - MENU, NONE);
    press_button(&mut rig, "OK");
    assert!(rig.book.borrow().dialog.is_none(), "{:?}", message(&rig));
    assert!(rig.style("A1").font.bold && rig.style("A2").font.bold);
    assert!(!rig.style("A1").font.italic && rig.style("A2").font.italic);
}

#[test]
fn find_moves_to_the_cell_and_stays_open() {
    let mut rig = Rig::new(Book::new());
    rig.set("C300", "needle");
    rig.key(Key::Char('f'), CTRL);
    rig.frame();
    rig.type_text("needle");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.selected(), "C300");
    assert!(rig.book.borrow().dialog.is_some());
    assert!(rig.grid().scroll().1 > 1000.0, "the cell is scrolled to");
}

/// What the engine asks of an interface is never dropped without a word.
#[test]
fn a_dialog_that_is_missing_is_said_to_be() {
    let mut rig = Rig::new(Book::new());
    rig.run("data.solver", json!({}));
    let said = message(&rig).unwrap_or_default();
    assert!(said.contains("solver"), "{said:?}");
}

#[test]
fn saving_asks_where_then_writes_without_asking_again() {
    let dir = temp("save");
    let path = dir.join("new.xlsx");
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "kept");
    pick(&mut rig, "file.save");
    let ask = rig.book.borrow_mut().file_ask.take().expect("a question");
    assert!(matches!(&ask, FileAsk::Save { name, .. } if name.ends_with(".xlsx")));
    rig.book.borrow_mut().file_picked(ask, Some(&path));
    assert!(path.exists(), "{:?}", message(&rig));
    assert!(!rig.dirty());

    rig.set("A2", "more");
    pick(&mut rig, "file.save");
    assert!(!rig.dirty(), "its own file is written without asking");
    let mut again = Book::new();
    assert!(again.open(&path));
    let cell = gridcraft_engine::core::CellRef::new(1, 0);
    assert_eq!(again.cell_text(cell), "more");
    std::fs::remove_dir_all(dir).expect("the folder is ours");
}

/// Another program's file is not replaced before the person is told what that risks.
#[test]
fn a_file_from_elsewhere_is_not_replaced_without_asking() {
    let dir = temp("replace");
    let path = dir.join("theirs.xlsx");
    let mut maker = Book::sample("budget").expect("a sample");
    maker.write(&path.to_string_lossy(), cellwell_core::files::Then::Nothing);
    let original = std::fs::read(&path).expect("written");

    let mut book = Book::new();
    assert!(book.open(&path));
    assert_eq!(
        book.session.documents().len(),
        1,
        "the unused Book1 is gone"
    );
    let mut rig = Rig::new(book);
    rig.set("A1", "changed");
    pick(&mut rig, "file.save");
    assert!(matches!(
        rig.book.borrow().dialog,
        Some(Dialog::Replace { .. })
    ));
    assert_eq!(std::fs::read(&path).expect("there"), original);

    press_button(&mut rig, "Save Anyway");
    assert_ne!(std::fs::read(&path).expect("there"), original);
    assert!(!rig.dirty());
    std::fs::remove_dir_all(dir).expect("the folder is ours");
}

#[test]
fn a_save_that_fails_says_so_and_stays_unsaved() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    let dir = temp("gone");
    let nowhere = dir.join("missing").join("x.xlsx");
    pick(&mut rig, "file.save");
    let ask = rig.book.borrow_mut().file_ask.take().expect("a question");
    rig.book.borrow_mut().file_picked(ask, Some(&nowhere));
    assert!(matches!(
        rig.book.borrow().dialog,
        Some(Dialog::Notice { .. })
    ));
    assert!(rig.dirty());
    std::fs::remove_dir(dir).expect("the folder is ours");
}

#[test]
fn closing_asks_about_unsaved_changes() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    pick(&mut rig, "file.close");
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.text("A1"), "1", "cancelled");

    pick(&mut rig, "file.close");
    press_button(&mut rig, "Don't Save");
    assert_eq!(rig.text("A1"), "", "a new workbook takes its place");
}

#[test]
fn leaving_asks_about_every_unsaved_workbook() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    rig.run("file.new", json!({}));
    rig.set("A1", "2");
    assert!(!rig.book.borrow_mut().ask_to_quit());
    press_button(&mut rig, "Don't Save");
    assert!(!rig.book.borrow().quit, "one is left");
    press_button(&mut rig, "Don't Save");
    assert!(rig.book.borrow().quit);
}

/// Every command said to run by itself does, on some sheet: one that wanted parameters would
/// only ever refuse. What it needs to be true of the workbook is another matter.
#[test]
fn commands_that_run_alone_need_no_parameters() {
    for spec in gridcraft_engine::command_specs() {
        let given = match reach(spec.id) {
            Some(Reach::Run | Reach::Show(_)) => vec![json!({})],
            Some(Reach::Choices(choices)) => choices
                .iter()
                .map(|(label, p)| {
                    serde_json::from_str(p).unwrap_or_else(|e| panic!("{} {label}: {e}", spec.id))
                })
                .collect(),
            _ => continue,
        };
        // These ask for a file, or are about the selected object; `files` and `objects` try them.
        if ["file.", "object.", "arrange."]
            .iter()
            .any(|f| spec.id.starts_with(f))
        {
            continue;
        }
        for params in given {
            let mut book = Book::sample("sales").expect("a sample");
            let result = book.session.execute(spec.id, params.clone());
            if let Err(gridcraft_engine::EngineError::BadParams { msg, .. }) = result {
                let wants = ["missing", "invalid", "unknown", "expected"];
                assert!(
                    !wants.iter().any(|w| msg.contains(w)),
                    "{} {params}: {msg}",
                    spec.id
                );
            }
        }
    }
}
