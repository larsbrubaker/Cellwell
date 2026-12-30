//! The menus a right click opens, and what is in each.

use std::sync::Arc;

use agg_gui::widget::current_viewport;
use agg_gui::widgets::menu::{MenuEntry, MenuItem, MenuResponse, MenuWidth};
use agg_gui::{AccessAction, AccessNode, DrawCtx, Event, EventResult, Font, Point, PopupMenu};

use gridcraft_engine::core::{MAX_COLS, MAX_ROWS, RangeRef};

use crate::book::{Book, SharedBook};
use crate::commands::Invoke;
use crate::menus::row;

/// Where the menu of [`ANALYSIS`] goes.
const QUICK: &str = "Quick Analysis";

/// What Quick Analysis offers for the selected cells.
pub(crate) const ANALYSIS: &[&str] = &[
    "home.conditionalFormat",
    "insert.chart",
    "analysis.addTotal",
    "analysis.addSparklines",
    "insert.table",
    "insert.pivotTable",
];

/// A line between groups of commands.
const LINE: &str = "";

pub(crate) const CELLS: &[&str] = &[
    "edit.cut",
    "edit.copy",
    "edit.paste",
    "edit.pasteSpecial",
    LINE,
    "home.insertCopiedCells",
    "home.insertCells",
    "home.deleteCells",
    "edit.clearContents",
    LINE,
    "data.sortAscending",
    "data.sortDescending",
    "data.filter",
    QUICK,
    LINE,
    "review.newComment",
    "review.newNote",
    "home.formatCells",
    "insert.link",
    "formulas.defineName",
];

pub(crate) const ROWS: &[&str] = &[
    "edit.cut",
    "edit.copy",
    "edit.paste",
    LINE,
    "home.insertRows",
    "home.deleteRows",
    "edit.clearContents",
    LINE,
    "home.rowHeight",
    "home.autofitRowHeight",
    "home.hideRows",
    "home.unhideRows",
    LINE,
    "home.formatCells",
];

pub(crate) const COLS: &[&str] = &[
    "edit.cut",
    "edit.copy",
    "edit.paste",
    LINE,
    "home.insertColumns",
    "home.deleteColumns",
    "edit.clearContents",
    LINE,
    "home.columnWidth",
    "home.autofitColumnWidth",
    "home.hideColumns",
    "home.unhideColumns",
    LINE,
    "home.formatCells",
];

pub(crate) const CHART: &[&str] = &[
    "chart.set",
    "chart.selectData",
    "chart.changeType",
    "chart.addElement",
    "chart.changeColors",
    LINE,
    "chart.switchRowColumn",
    "chart.move",
    LINE,
    "arrange.bringForward",
    "arrange.sendBackward",
    "object.setAnchorMode",
    LINE,
    "object.delete",
];

pub(crate) const PICTURE: &[&str] = &[
    "arrange.bringForward",
    "arrange.sendBackward",
    "object.setAnchorMode",
    LINE,
    "object.delete",
];

pub(crate) const SHAPE: &[&str] = &[
    "shape.setText",
    "chart.shapeFill",
    "chart.shapeOutline",
    "arrange.rotate",
    LINE,
    "arrange.bringForward",
    "arrange.sendBackward",
    "object.setAnchorMode",
    LINE,
    "object.delete",
];

pub(crate) const SLICER: &[&str] = &[
    "slicer.clear",
    "object.setAnchorMode",
    LINE,
    "object.delete",
];

pub(crate) const CONTROL: &[&str] = &[
    "control.format",
    "control.assign",
    "object.setAnchorMode",
    LINE,
    "object.delete",
];

pub(crate) const EQUATION: &[&str] = &[
    "equation.edit",
    "arrange.bringForward",
    "arrange.sendBackward",
    "object.setAnchorMode",
    LINE,
    "object.delete",
];

pub(crate) const SHEETS: &[&str] = &[
    "home.insertSheet",
    "home.deleteSheet",
    "sheet.rename",
    "sheet.move",
    LINE,
    "sheet.tabColor",
    "review.protectSheet",
    LINE,
    "sheet.hide",
    "sheet.unhide",
];

/// What else there is to do with the active cell, going by what is on it.
pub(crate) fn about_cell(book: &Book) -> Vec<&'static str> {
    let cell = book.selection().active;
    let (Some(wb), Some(sheet)) = (book.workbook(), book.sheet()) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    if let Some(comment) = sheet.comments.get(&cell) {
        ids.push(LINE);
        if comment.threaded {
            ids.extend(["review.replyComment", "review.resolveComment"]);
        } else {
            ids.push("review.showNote");
        }
        ids.push("review.deleteComment");
    }
    if book.in_pivot() {
        ids.extend([
            LINE,
            "pivot.fieldList",
            "pivot.refresh",
            "pivot.showDetails",
            "pivot.sort",
            "pivot.filter",
            "pivot.valueSettings",
        ]);
    }
    if gridcraft_engine::links::cell_link(wb, book.key().sheet, cell).is_some() {
        ids.extend([LINE, "link.open", "edit.clearHyperlinks"]);
    }
    ids
}

pub(crate) fn entries(book: &Book, ids: &[&'static str]) -> Vec<MenuEntry> {
    ids.iter()
        .filter_map(|id| match *id {
            LINE => Some(MenuEntry::Separator),
            QUICK => Some(MenuItem::submenu(QUICK, entries(book, ANALYSIS)).into()),
            id => row(book, id),
        })
        .collect()
}

const TEXT_SIZE: f64 = 13.0;

/// The menu for selected cells: whole rows and columns have their own.
pub(crate) fn of_cells(now: RangeRef) -> &'static [&'static str] {
    if now.height() == MAX_ROWS && now.width() < MAX_COLS {
        COLS
    } else if now.width() == MAX_COLS && now.height() < MAX_ROWS {
        ROWS
    } else {
        CELLS
    }
}

/// A menu's commands, with those that are about what the active cell holds.
pub(crate) fn with_cell(book: &Book, ids: &[&'static str]) -> Vec<&'static str> {
    let mut all = ids.to_vec();
    if ids == CELLS {
        all.extend(about_cell(book));
    }
    all
}

/// An open menu, held by the widget that was clicked. That widget passes its events here while
/// the menu is open, and draws it over everything else.
pub(crate) struct ContextMenu {
    menu: PopupMenu,
    book: SharedBook,
    font: Arc<Font>,
}

impl ContextMenu {
    pub fn new(book: SharedBook, font: Arc<Font>) -> Self {
        let mut menu = PopupMenu::new(Vec::new()).with_width(MenuWidth::FitContent);
        menu.set_measure_font(Arc::clone(&font), TEXT_SIZE);
        Self { menu, book, font }
    }

    /// Opens at `pos`, in the coordinates of the widget that holds it.
    pub fn open(&mut self, ids: &[&'static str], pos: Point) {
        let entries = entries(&self.book.borrow(), ids);
        self.open_with(entries, pos);
    }

    /// Opens with these rows, whose actions are [`Invoke::to_action`].
    pub fn open_with(&mut self, entries: Vec<MenuEntry>, pos: Point) {
        self.menu.replace_items(entries);
        self.menu.open_at_local(pos);
        agg_gui::animation::request_draw();
    }

    pub fn is_open(&self) -> bool {
        self.menu.is_open()
    }

    /// Adds the open menu to what its holder tells a screen reader.
    pub fn tell(&self, node: AccessNode) -> AccessNode {
        match self.menu.access_menu(None, current_viewport()) {
            Some(menu) => node
                .with_virtual_child(menu)
                .with_active_child(self.menu.access_active_part()),
            None => node,
        }
    }

    /// Does what a screen reader asks of the menu; `None` when it is not about the menu.
    pub fn asked(&mut self, action: &AccessAction, part: Option<u64>) -> Option<bool> {
        if !self.menu.is_open() {
            return None;
        }
        let view = current_viewport();
        let response = self.menu.perform_access_action(action, part, view)?;
        self.answer(response);
        Some(true)
    }

    /// Runs what was chosen. Says whether something was.
    fn answer(&mut self, response: MenuResponse) -> bool {
        let MenuResponse::Action(action) = response else {
            return false;
        };
        self.menu.close();
        self.book.borrow_mut().queue(Invoke::from_action(&action));
        agg_gui::animation::request_draw();
        true
    }

    /// Passes on an event that belongs to the menu; `None` when it does not.
    pub fn event(&mut self, event: &Event) -> Option<EventResult> {
        // The release of the press that opened or closed it.
        if matches!(event, Event::MouseUp { .. }) && self.menu.take_suppress_mouse_up() {
            return Some(EventResult::Consumed);
        }
        if !self.menu.is_open() {
            return None;
        }
        let (result, response) = self.menu.handle_local_event(event, current_viewport());
        if self.answer(response) {
            return Some(EventResult::Consumed);
        }
        Some(result)
    }

    /// Called from the holder's `paint`, which knows where it is in the window.
    pub fn sync(&mut self, ctx: &dyn DrawCtx) {
        self.menu.sync_root_origin(ctx);
    }

    /// Called from the holder's `paint_global_overlay`.
    pub fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        if self.menu.is_open() {
            self.menu
                .paint_local(ctx, Arc::clone(&self.font), TEXT_SIZE, current_viewport());
        }
    }
}
