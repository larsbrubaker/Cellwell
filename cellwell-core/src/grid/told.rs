//! What the grid tells a screen reader, and what one can ask of it.
//!
//! A sheet has more cells than anyone can be told of, so the ones told are those in view that
//! hold something, and the active cell, which is where the keyboard is: the arrows read the
//! sheet cell by cell. They are told as a table, in rows under the letters of the columns. What a cell says begins with what it shows, then its address, then what
//! the eye sees of it and the ear would miss. Charts and the other objects come after the cells.
//!
//! The parts are known by keys that say which cell of which sheet they are, or which object.

use agg_gui::grid::Area;
use agg_gui::{
    AccessAction, AccessActionKind, AccessNode, AccessPosition, AccessRole, AccessVirtualChild,
    Rect,
};
use gridcraft_engine::Selection;
use gridcraft_engine::core::{CellRef, MAX_COLS, MAX_ROWS, RangeRef};
use gridcraft_engine::model::{ObjKind, ObjRef, Sheet};

use super::Grid;
use crate::Book;
use crate::geometry::{View, block};

/// Part of a key: what follows is an object and not a cell.
const OBJECT: u64 = 1 << 62;
/// What follows is a row's number, a column's, or which of the parts below.
const ROW: u64 = 1 << 61;
const COLUMN: u64 = 1 << 60;
const WHOLE: u64 = 1 << 59;
const TABLE: u64 = WHOLE | 1;
const LETTERS: u64 = WHOLE | 2;
const OBJECTS: u64 = WHOLE | 3;
/// The bits that hold a sheet's number, and where they begin.
const SHEET_BITS: u64 = 0xF_FFFF;
const SHEET_AT: u32 = 40;
/// The columns of a sheet, as a power of two.
const COL_BITS: u32 = 14;

enum Part {
    Cell(CellRef),
    Object(ObjRef),
}

fn sheet_key(sheet: &Sheet) -> u64 {
    (sheet.uid.get() & SHEET_BITS) << SHEET_AT
}

fn cell_key(sheet: &Sheet, cell: CellRef) -> u64 {
    sheet_key(sheet) | u64::from(cell.row) << COL_BITS | u64::from(cell.col)
}

fn object_key(sheet: &Sheet, object: ObjRef) -> u64 {
    let kind = ObjKind::ALL.iter().position(|k| *k == object.kind);
    OBJECT | sheet_key(sheet) | (kind.unwrap_or(0) as u64) << 32 | u64::from(object.id)
}

/// The part of this sheet with this key; one of another sheet is none.
fn part(sheet: &Sheet, key: u64) -> Option<Part> {
    if key & (SHEET_BITS << SHEET_AT) != sheet_key(sheet) {
        return None;
    }
    // Rows and headers are heard, not acted on.
    if key & (ROW | COLUMN | WHOLE) != 0 {
        return None;
    }
    let rest = key & ((1 << SHEET_AT) - 1);
    if key & OBJECT == 0 {
        let col = rest & ((1 << COL_BITS) - 1);
        let cell = CellRef::new((rest >> COL_BITS) as u32, col as u32);
        return Some(Part::Cell(cell));
    }
    let kind = *ObjKind::ALL.get((rest >> 32) as usize)?;
    let object = ObjRef::new(kind, rest as u32);
    sheet.has_object(object).then_some(Part::Object(object))
}

/// What a cell says: "12.50, B5, has a formula".
pub(crate) fn cell_says(book: &Book, sheet: &Sheet, cell: CellRef) -> String {
    let mut said = Vec::new();
    let shown = book.cell_text(cell);
    if !shown.trim().is_empty() {
        said.push(shown);
    }
    said.push(match sheet.merge_at(cell) {
        Some(m) => format!("{} to {}", m.start.a1(), m.end.a1()),
        None => cell.a1(),
    });
    if formula_in(sheet, cell) {
        said.push("has a formula".into());
    }
    if let Some(comment) = sheet.comments.get(&cell) {
        let kind = if comment.threaded {
            "a comment"
        } else {
            "a note"
        };
        said.push(format!("has {kind}"));
    }
    said.join(", ")
}

fn formula_in(sheet: &Sheet, cell: CellRef) -> bool {
    sheet.cells.get(cell).is_some_and(|c| c.formula.is_some())
}

/// What an object says: its kind, and its title, text or description.
fn object_says(sheet: &Sheet, object: ObjRef) -> String {
    let id = object.id;
    let (kind, called) = match object.kind {
        ObjKind::Chart => {
            let chart = sheet.charts.iter().find(|c| c.id == id);
            ("Chart", chart.and_then(|c| c.title.clone()))
        }
        ObjKind::Image => {
            let image = sheet.images.iter().find(|i| i.id == id);
            ("Picture", image.map(|i| i.alt.clone()))
        }
        ObjKind::Slicer => {
            let slicer = sheet.slicers.iter().find(|s| s.id == id);
            ("Slicer", slicer.map(|s| s.caption.clone()))
        }
        ObjKind::Control => {
            let control = sheet.controls.iter().find(|c| c.id == id);
            ("Control", control.map(|c| c.text.clone()))
        }
        ObjKind::Shape | ObjKind::Equation => {
            let shape = sheet.shapes.iter().find(|s| s.id == id);
            let kind = match object.kind {
                ObjKind::Equation => "Equation",
                _ => "Shape",
            };
            (kind, shape.map(|s| s.text.clone()))
        }
    };
    match called.filter(|c| !c.trim().is_empty()) {
        Some(called) => format!("{called}, {kind}"),
        None => kind.to_string(),
    }
}

/// An area of the grid's, which counts down, as a widget's, which counts up.
fn placed(view: &View<'_>, a: Area) -> Rect {
    Rect::new(a.left, view.height - a.bottom, a.width(), a.height())
}

impl Grid {
    pub(super) fn tell(&self) -> AccessNode {
        let mut node = AccessNode::new(AccessRole::Group);
        let book = self.book.borrow();
        let (Some(view), Some((wb, sheet))) = (self.view(), book.workbook().zip(book.sheet()))
        else {
            return self.menu.tell(node);
        };
        let selection = book.selection();
        let mut table = AccessNode::new(AccessRole::Table).with_name(sheet.name.to_string());
        if !selection.is_single_cell() {
            table = table.with_description(format!("{} selected", selection.a1()));
        }

        // The letters over the columns in view.
        let mut letters = AccessNode::new(AccessRole::Row).with_name("Columns");
        let top = view.height - view.header_h;
        let mut told_cols = std::collections::BTreeSet::new();
        for pane in view.panes() {
            for (col, left, right) in view.col_spans(pane.cols.clone()) {
                if right <= left || !told_cols.insert(col) {
                    continue;
                }
                let told = AccessNode::new(AccessRole::ColumnHeader)
                    .with_name(crate::geometry::col_name(col as u32))
                    .with_position(AccessPosition::new(col, MAX_COLS as usize));
                let at = Rect::new(left, top, right - left, view.header_h);
                let key = COLUMN | sheet_key(sheet) | col as u64;
                letters = letters.with_virtual_child(AccessVirtualChild::new(key, at, told));
            }
        }
        let at = Rect::new(0.0, top, view.width, view.header_h);
        table = table.with_virtual_child(AccessVirtualChild::new(LETTERS, at, letters));

        let mut cells: Vec<CellRef> = Vec::new();
        for pane in view.panes() {
            for row in pane.rows.clone() {
                for col in pane.cols.clone() {
                    let cell = CellRef::new(row as u32, col as u32);
                    // Another cell's text, or a line that is hidden.
                    let hidden = view.range(block(RangeRef::cell(cell))).is_empty();
                    let merged = sheet.merge_at(cell).is_some_and(|m| m.start != cell);
                    if !hidden && !merged && !super::paint::is_blank(sheet, cell) {
                        cells.push(cell);
                    }
                }
            }
        }
        if !cells.contains(&selection.active) {
            cells.push(selection.active);
        }
        cells.sort_by_key(|c| (c.row, c.col));
        for cells in cells.chunk_by(|a, b| a.row == b.row) {
            let line = cells[0].row;
            let mut row = AccessNode::new(AccessRole::Row)
                .with_name(format!("Row {}", line + 1))
                .with_position(AccessPosition::new(line as usize, MAX_ROWS as usize));
            for &cell in cells {
                let range = sheet.merge_at(cell).unwrap_or(RangeRef::cell(cell));
                let told = AccessNode::new(AccessRole::Cell)
                    .with_name(cell_says(&book, sheet, cell))
                    .with_position(AccessPosition::new(cell.col as usize, MAX_COLS as usize))
                    .with_selected(selection.ranges.iter().any(|r| r.contains(cell)))
                    .with_action(AccessActionKind::Click)
                    .with_action(AccessActionKind::Focus)
                    .with_action(AccessActionKind::ScrollIntoView);
                let at = placed(&view, view.range(block(range)));
                let key = cell_key(sheet, cell);
                row = row.with_virtual_child(AccessVirtualChild::new(key, at, told));
            }
            let (top, bottom) = view.row_span(line as usize);
            let at = Rect::new(0.0, view.height - bottom, view.width, bottom - top);
            let key = ROW | sheet_key(sheet) | u64::from(line);
            table = table.with_virtual_child(AccessVirtualChild::new(key, at, row));
        }
        let whole = Rect::new(0.0, 0.0, view.width, view.height);
        node = node.with_virtual_child(AccessVirtualChild::new(TABLE, whole, table));

        let mut objects = AccessNode::new(AccessRole::ListBox).with_name("Objects");
        let chosen = book.objects();
        if let Some(pane) = view.panes().last() {
            let origin = crate::objects::Origin::of(&view, pane);
            for (object, anchor) in crate::objects::all(wb, sheet) {
                let told = AccessNode::new(AccessRole::ListBoxOption)
                    .with_name(object_says(sheet, object))
                    .with_selected(chosen.contains(&object))
                    .with_action(AccessActionKind::Click)
                    .with_action(AccessActionKind::Focus);
                let at = placed(&view, origin.area(&view, &anchor));
                let key = object_key(sheet, object);
                objects = objects.with_virtual_child(AccessVirtualChild::new(key, at, told));
            }
        }
        if !objects.virtual_children.is_empty() {
            node = node.with_virtual_child(AccessVirtualChild::new(OBJECTS, whole, objects));
        }
        let active = match book.object() {
            Some(object) => object_key(sheet, object),
            None => cell_key(sheet, selection.active),
        };
        self.menu.tell(node.with_active_child(Some(active)))
    }

    /// Does what is asked as the mouse does it. A cell being typed in is entered first.
    pub(super) fn do_asked(&mut self, action: &AccessAction, key: Option<u64>) -> bool {
        if let Some(done) = self.menu.asked(action, key) {
            self.run_pending();
            return done;
        }
        let found = {
            let book = self.book.borrow();
            book.sheet().zip(key).and_then(|(s, key)| part(s, key))
        };
        match (found, action) {
            (Some(Part::Cell(cell)), AccessAction::ScrollIntoView) => self.reveal(cell),
            (Some(found), AccessAction::Click | AccessAction::Focus) => {
                if !self.commit_edit(super::editor::After::Stay) {
                    return false;
                }
                match found {
                    Part::Cell(cell) => {
                        self.book.borrow_mut().select(Selection::at(cell));
                        self.reveal_selection();
                    }
                    Part::Object(object) => self.book.borrow_mut().select_object(Some(object)),
                }
            }
            _ => return false,
        }
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
        true
    }
}
