//! The open workbook: GridCraft's `Session` plus what the interface shares between widgets (the
//! message line and the text being typed). Edits go through engine commands, so undo,
//! recalculation and sheet protection are the engine's.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use gridcraft_engine::core::{CellRef, RangeRef, Value};
use gridcraft_engine::model::{Sheet, Workbook};
use gridcraft_engine::{DocState, Selection, Session, display};
use serde_json::{Value as Json, json};

pub type SharedBook = Rc<RefCell<Book>>;

/// Identifies what the grid shows: it changes with every edit, and on a switch of workbook or
/// sheet. Anything derived from cells is cached under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SheetKey {
    pub doc: u64,
    pub revision: u64,
    pub sheet: usize,
}

pub struct Book {
    pub session: Session,
    /// What the last refused command said, until the next one succeeds.
    pub message: Option<String>,
    /// The text of the open cell editor, which the formula strip shows as it is typed.
    pub draft: Option<Rc<RefCell<agg_gui::TextEditState>>>,
}

impl Default for Book {
    fn default() -> Self {
        Self::new()
    }
}

impl Book {
    /// An empty workbook.
    pub fn new() -> Self {
        let mut session = Session::new();
        session.new_workbook();
        Self {
            session,
            message: None,
            draft: None,
        }
    }

    /// One of the engine's built-in samples: `sales`, `budget` or `grades`.
    pub fn sample(name: &str) -> Option<Self> {
        let workbook = gridcraft_engine::sample::build(name)?;
        let mut book = Self::new();
        book.session.close_document(0);
        book.session.add_document(DocState::new(
            workbook,
            None,
            gridcraft_engine::sample::title(name),
            gridcraft_engine::Trust::Local,
        ));
        Some(book)
    }

    /// A made-up sheet of `rows` rows by 20 columns of text, numbers and dates, for measuring.
    pub fn large(rows: u32) -> Self {
        let mut workbook = Workbook::new();
        if let Some(sheet) = workbook.sheet_mut(0) {
            for row in 0..rows.min(gridcraft_engine::core::MAX_ROWS) {
                for col in 0..20 {
                    let value = match col % 4 {
                        0 => Value::Text(format!("Item {}", (row * 7 + col) % 9973).into()),
                        1 => Value::Number(f64::from(row * 31 + col) / 8.0),
                        2 => Value::Number(f64::from(row % 1000)),
                        _ => Value::Text(
                            ["North", "South", "East", "West"][(row % 4) as usize].into(),
                        ),
                    };
                    sheet.set_value(CellRef::new(row, col), value);
                }
            }
        }
        let mut book = Self::new();
        book.session.close_document(0);
        book.session.add_document(DocState::new(
            workbook,
            None,
            format!("{rows} rows"),
            gridcraft_engine::Trust::Local,
        ));
        book
    }

    /// Opens a workbook file and shows it. On failure the current one stays, and
    /// [`message`](Self::message) says why.
    pub fn open(&mut self, path: &Path) -> bool {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        self.run("file.open", json!({"path": path.to_string_lossy()}))
            .is_some()
    }

    /// Runs an engine command, keeping a refusal as the message to show.
    pub fn run(&mut self, id: &str, params: Json) -> Option<Json> {
        match self.session.run(id, params) {
            Ok(result) => {
                self.message = None;
                Some(result)
            }
            Err(message) => {
                self.message = Some(message);
                None
            }
        }
    }

    pub fn doc(&self) -> Option<&DocState> {
        self.session.active()
    }

    pub fn workbook(&self) -> Option<&Workbook> {
        self.doc().map(|d| &*d.wb)
    }

    pub fn sheet(&self) -> Option<&Sheet> {
        self.workbook().and_then(Workbook::active)
    }

    pub fn key(&self) -> SheetKey {
        self.doc().map_or_else(SheetKey::default, |d| SheetKey {
            doc: d.uid,
            revision: d.revision,
            sheet: d.sheet_index(),
        })
    }

    pub fn selection(&self) -> Selection {
        self.doc().map(|d| d.selection.clone()).unwrap_or_default()
    }

    /// Replaces the selection, growing it over any merged cell it cuts.
    pub fn select(&mut self, mut selection: Selection) {
        if let Some(d) = self.session.active_mut() {
            if let Some(sheet) = d.wb.active() {
                selection.expand_merges(sheet);
            }
            d.selection = selection;
        }
    }

    /// The text an editor opens with: the formula, or the value as it would be typed.
    pub fn edit_text(&self, cell: CellRef) -> String {
        match (self.workbook(), self.sheet()) {
            (Some(wb), Some(sheet)) if !display::formula_hidden(wb, sheet, cell) => {
                display::edit_text(wb, sheet, cell)
            }
            _ => String::new(),
        }
    }

    /// The text a cell shows.
    pub fn cell_text(&self, cell: CellRef) -> String {
        match (self.workbook(), self.sheet()) {
            (Some(wb), Some(sheet)) => display::cell_text(wb, sheet, cell),
            _ => String::new(),
        }
    }

    /// Enters `input` in a cell as typed. The sheet is named because an editor left open can be
    /// committed after another sheet was picked.
    pub fn enter(&mut self, sheet: usize, cell: CellRef, input: &str) -> bool {
        self.run(
            "cell.set",
            json!({"cell": cell.a1(), "sheet": sheet, "input": input}),
        )
        .is_some()
    }

    /// Selects one range with its first cell active.
    pub fn select_range(&mut self, range: RangeRef) {
        self.select(Selection::range(range));
    }
}
