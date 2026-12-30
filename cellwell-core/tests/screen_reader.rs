//! What a screen reader is told, and what it can do.

mod rig;

use agg_gui::{AccessAction, AccessRole, AccessSnapshotNode, AccessTree, Key};
use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use rig::*;
use serde_json::json;

struct Reader(AccessTree);

impl Reader {
    fn new(rig: &mut Rig) -> Self {
        let mut reader = Self(AccessTree::new());
        reader.listen(rig);
        reader
    }

    /// What it hears now: the name of what has the keyboard.
    fn listen(&mut self, rig: &mut Rig) -> String {
        rig.frame();
        let focus = self.0.update(&rig.app, "Cellwell").focus;
        let node = self.0.node(focus).expect("the focus is told of");
        node.node.name.clone().unwrap_or_default()
    }

    fn all(&self) -> Vec<AccessSnapshotNode> {
        self.0.full().expect("told").nodes
    }

    fn names(&self) -> Vec<String> {
        self.all().into_iter().filter_map(|n| n.node.name).collect()
    }

    fn click(&mut self, rig: &mut Rig, name: &str) {
        let node = self
            .all()
            .into_iter()
            .find(|n| n.node.name.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("no {name} among {:?}", self.names()));
        let done = self.0.perform(&mut rig.app, node.id, &AccessAction::Click);
        assert!(done, "{name} is pressed");
        rig.frame();
        self.listen(rig);
    }
}

#[test]
fn the_arrows_read_the_sheet_cell_by_cell() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "12.5");
    rig.set("B1", "=A1*2");
    rig.run("review.newNote", json!({"cell": "A2", "text": "Look"}));
    rig.run("home.mergeCells", json!({"range": "B2:C3"}));
    rig.run("selection.set", json!({"range": "A1"}));
    let mut reader = Reader::new(&mut rig);
    let mut heard = vec![reader.listen(&mut rig)];
    for key in [Key::ArrowRight, Key::ArrowDown, Key::ArrowLeft] {
        rig.key(key, NONE);
        heard.push(reader.listen(&mut rig));
    }
    assert_eq!(
        heard,
        [
            "12.5, A1",
            "25, B1, has a formula",
            "B2 to C3",
            "A2, has a note"
        ]
    );
    rig.key(Key::F(2), NONE);
    assert_eq!(reader.listen(&mut rig), "Editing A2");
}

#[test]
fn cells_tabs_and_menus_are_pressed() {
    let mut rig = Rig::new(Book::new());
    rig.set("C3", "here");
    rig.run("home.insertSheet", json!({"before": 1}));
    rig.run("sheet.activate", json!({"sheet": 0}));
    let mut reader = Reader::new(&mut rig);
    reader.click(&mut rig, "here, C3");
    assert_eq!(rig.selected(), "C3");
    reader.click(&mut rig, "Bold");
    assert!(rig.style("C3").font.bold);
    reader.click(&mut rig, "Sheet2");
    assert_eq!(rig.book.borrow().key().sheet, 1);
    reader.click(&mut rig, "Zoom in");
    assert_eq!(rig.book.borrow().sheet().unwrap().zoom, 110);
    // The menu of a cell, from the keyboard.
    reader.click(&mut rig, "Sheet1");
    rig.key(Key::F(10), SHIFT);
    reader.listen(&mut rig);
    let role = |r: &Reader| {
        r.all()
            .iter()
            .filter(|n| n.node.role == AccessRole::MenuItem)
            .count()
    };
    assert!(role(&reader) > 12, "the menu bar's and the open menu's");
    reader.click(&mut rig, "Clear Contents");
    assert_eq!(rig.text("C3"), "");
}

#[test]
fn a_chart_is_told_of_by_its_title() {
    let mut rig = Rig::new(Book::new());
    rig.set("A1", "1");
    rig.set("A2", "2");
    let chart = json!({"type": "column", "range": "A1:A2", "at": "C2", "title": "Sales"});
    rig.run("insert.chart", chart);
    rig.run("selection.set", json!({"range": "A1"}));
    let mut reader = Reader::new(&mut rig);
    reader.click(&mut rig, "Sales, Chart");
    assert!(rig.book.borrow().object().is_some());
    assert_eq!(reader.listen(&mut rig), "Sales, Chart");
}

/// The controls with nothing to call them by, which a screen reader reads as "button".
fn nameless(reader: &Reader) -> Vec<String> {
    let mut all = reader.all();
    all.retain(|n| {
        let holds = match n.node.role {
            AccessRole::MenuBar
            | AccessRole::Menu
            | AccessRole::TabList
            | AccessRole::Group
            | AccessRole::Dialog => true,

            AccessRole::Unknown => !n.children.is_empty(),
            _ => false,
        };
        n.node.name.is_none() && n.bounds.width > 0.0 && !holds
    });
    let place = |n: &AccessSnapshotNode| format!("{:?} at {:?}", n.node.role, n.bounds);
    all.iter().map(place).collect()
}

#[test]
fn every_control_has_a_name() {
    let mut rig = Rig::new(Book::new());
    for (cell, text) in [("A1", "Name"), ("A2", "ann"), ("B1", "Age"), ("B2", "3")] {
        rig.set(cell, text);
    }
    let mut reader = Reader::new(&mut rig);
    assert_eq!(nameless(&reader), [""; 0], "the window");
    let (mut opened, mut bad) = (0, Vec::new());
    let all = rig.book.borrow().session.commands();
    for spec in all {
        rig.book.borrow_mut().close_dialog();
        rig.run("selection.set", json!({"range": "A1:B2"}));
        rig.frame();
        let reached = cellwell_core::commands::reach(spec.id);
        use cellwell_core::commands::Reach;
        if !matches!(
            reached,
            Some(Reach::Ask(_) | Reach::Manage(_) | Reach::Gallery(_))
        ) {
            continue;
        }
        rig.book
            .borrow_mut()
            .invoke(Invoke::new(spec.id, json!({})));
        rig.frame();
        reader.listen(&mut rig);
        if rig.book.borrow().dialog.is_some() {
            opened += 1;
            let said = nameless(&reader);
            bad.extend(said.into_iter().map(|s| format!("{}: {s}", spec.id)));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(opened > 60, "{opened} dialogs");
}

#[test]
fn colours_and_styles_have_names() {
    let mut rig = Rig::new(Book::new());
    let mut reader = Reader::new(&mut rig);
    reader.click(&mut rig, "Fill Color");
    reader.click(&mut rig, "Accent 1, 80% lighter");
    let fill = rig.style("A1").fill.fg;
    assert_eq!(fill, gridcraft_engine::model::Color::Theme(4, 800));
    pick(&mut rig, "home.cellStyle", json!({}));
    reader.listen(&mut rig);
    reader.click(&mut rig, "Good");
    assert_ne!(rig.style("A1").fill.fg, fill);
    assert!(rig.book.borrow().dialog.is_none());
}

#[test]
fn the_sheet_is_a_table_with_letters_over_it() {
    let mut rig = Rig::new(Book::new());
    rig.set("B2", "x");
    rig.set("C2", "y");
    let reader = Reader::new(&mut rig);
    let all = reader.all();
    let node = |id| all.iter().find(|n| n.id == id).unwrap();
    let table = all
        .iter()
        .find(|n| n.node.role == AccessRole::Table)
        .unwrap();
    let said = |n: &AccessSnapshotNode| n.node.name.clone().unwrap_or_default();
    let rows: Vec<_> = table.children.iter().map(|id| said(node(*id))).collect();
    assert_eq!(
        rows,
        ["Columns", "Row 1", "Row 2"],
        "row 1 has the active cell"
    );
    let cells = |i: usize| -> Vec<_> {
        let row = node(table.children[i]);
        row.children.iter().map(|id| said(node(*id))).collect()
    };
    assert_eq!(cells(0)[..3], ["A", "B", "C"]);
    assert_eq!(cells(2), ["x, B2", "y, C2"]);
    let tabs = all.iter().filter(|n| n.node.role == AccessRole::Tab);
    assert_eq!(tabs.count(), 1);
}
