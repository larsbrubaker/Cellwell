//! What hangs from a cell: the panel of a column's filter button, and the list of a cell that
//! takes its value from one. The engine lists the choices and carries them out.

use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{
    Button, Checkbox, FlexColumn, FlexRow, Font, HAnchor, Insets, Label, Rect, Size, VAnchor,
    Widget,
};
use gridcraft_engine::EngineError;
use gridcraft_engine::cmd::data::{
    FilterChoice, LIST_SOURCE_BUDGET, filter_choices, filter_choices_params,
    filter_choices_selection, list_search_source,
};
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::model::ValidationKind;
use serde_json::json;

use super::search_list::SearchList;
use super::{Dialog, OpenForm, TEXT_SIZE, cancel_button, main_button, plain_button};
use crate::Book;
use crate::book::SharedBook;
use crate::commands::{Invoke, forms_filter};
use crate::geometry::col_name;

/// The panel of a filter button.
#[derive(Clone)]
pub struct OpenFilter {
    /// The header cell with the button.
    pub header: CellRef,
    /// All of the filtered cells, headers included.
    range: RangeRef,
    name: String,
    filtered: bool,
    choices: Rc<Vec<FilterChoice>>,
    pub list: SearchList,
    pub anchor: Rect,
}

/// The list of a cell whose validation offers one.
#[derive(Clone)]
pub struct OpenList {
    cell: CellRef,
    sheet: usize,
    pub list: SearchList,
    pub anchor: Rect,
}

impl Book {
    /// The choices of the filter button in `header`, whose table may not be filtered yet.
    fn choices(&mut self, header: CellRef) -> Result<(RangeRef, Vec<FilterChoice>), String> {
        let read = |book: &gridcraft_engine::Session| {
            let doc = book.active()?;
            let filter = doc.wb.active()?.autofilter.as_ref()?;
            let here = filter.range.start.row == header.row && filter.range.contains(header);
            Some(if here {
                let choices = filter_choices(&doc.wb, doc.sheet_index(), header.col);
                Ok((filter.range, choices))
            } else {
                Err(format!(
                    "A sheet can filter one table or list at a time. Turn off the filter on {} \
                     first.",
                    filter.range.a1()
                ))
            })
        };
        if let Some(found) = read(&self.session) {
            return found;
        }
        // The engine lists a table's choices only once its filter is on. It is turned on to look
        // and rolled back, so that opening the panel changes nothing.
        let mut found = None;
        let _ = self.session.grouped("Filter", |session| {
            session.execute("selection.set", json!({"range": header.a1()}))?;
            let column = col_name(header.col);
            session.execute("data.filterBy", json!({"column": column, "clear": true}))?;
            found = read(session);
            Err::<(), _>(EngineError::Other("only looking".into()))
        });
        found.unwrap_or_else(|| Err("This column cannot be filtered.".into()))
    }

    /// Opens the panel of the filter button in `header`, hanging from `anchor` in the window.
    pub fn open_filter(&mut self, header: CellRef, anchor: Rect) {
        let (range, choices) = match self.choices(header) {
            Ok(found) => found,
            Err(why) => return self.message = Some(why),
        };
        let items = choices.iter().map(|c| (c.label.clone(), c.checked));
        let name = self.cell_text(header);
        self.show(Dialog::Filter(OpenFilter {
            header,
            range,
            name: if name.is_empty() {
                format!("Column {}", col_name(header.col))
            } else {
                name
            },
            filtered: crate::grid::buttons::is_filtered(self.sheet(), header),
            list: SearchList::new(items.collect()),
            choices: Rc::new(choices),
            anchor,
        }));
    }

    /// The validation that offers a list for a cell.
    pub(crate) fn list_rule(&self, cell: CellRef) -> Option<&gridcraft_engine::model::Validation> {
        self.sheet()?.validations.iter().find(|v| {
            v.kind == ValidationKind::List
                && v.in_cell_dropdown
                && v.ranges.iter().any(|r| r.contains(cell))
        })
    }

    /// Opens the list of a cell that has one.
    pub fn open_list(&mut self, cell: CellRef, anchor: Rect) {
        let (Some(wb), Some(rule)) = (self.workbook(), self.list_rule(cell)) else {
            return;
        };
        let sheet = self.key().sheet;
        let items = list_search_source(wb, sheet, cell, rule, LIST_SOURCE_BUDGET).items;
        let now = self.cell_text(cell);
        let at = items.iter().position(|item| *item == now);
        let list = SearchList::new(items.into_iter().map(|item| (item, false)).collect());
        if let Some(at) = at {
            list.pick_item(at);
        }
        self.show(Dialog::List(OpenList {
            cell,
            sheet,
            list,
            anchor,
        }));
    }
}

impl OpenFilter {
    fn column(&self) -> String {
        col_name(self.header.col)
    }

    /// Runs a filter command on the column. The first one on a table is about the table with the
    /// active cell.
    fn run(&self, book: &mut Book, params: serde_json::Value) {
        book.close_dialog();
        let live = book.sheet().is_some_and(|s| s.autofilter.is_some());
        if !live {
            book.select(gridcraft_engine::Selection::at(self.header));
        }
        book.queue(Invoke::new("data.filterBy", params));
    }

    /// Filters by the ticks. After a search, what it left out is not wanted.
    fn accept(&self, book: &SharedBook) {
        if !self.list.ticked().1 {
            return;
        }
        let shown = self.list.shown();
        let mut edited: Vec<FilterChoice> = self.choices.to_vec();
        for (choice, (_, on)) in edited.iter_mut().zip(self.list.items.borrow().iter()) {
            choice.checked = *on;
        }
        if !self.list.search.borrow().trim().is_empty() {
            for (i, choice) in edited.iter_mut().enumerate() {
                choice.checked &= shown.binary_search(&i).is_ok();
            }
        }
        let mut book = book.borrow_mut();
        let Some(wb) = book.workbook() else { return };
        let live = book.sheet().is_some_and(|s| s.autofilter.is_some());
        let all = if live {
            filter_choices_selection(wb, book.key().sheet, self.header.col, &edited)
        } else {
            edited
        };
        let ticks: Vec<_> = all.iter().map(|c| (c, c.checked)).collect();
        let params = filter_choices_params(&self.column(), &ticks);
        self.run(&mut book, params);
    }

    fn sort(&self, book: &SharedBook, id: &str) {
        let mut book = book.borrow_mut();
        book.close_dialog();
        let params = json!({"range": self.range.a1(), "column": self.column()});
        book.queue(Invoke::new(id, params));
    }

    fn by_condition(&self, book: &SharedBook) {
        let mut book = book.borrow_mut();
        let initial = forms_filter::condition(&book, self.header);
        book.close_dialog();
        let live = book.sheet().is_some_and(|s| s.autofilter.is_some());
        if !live {
            book.select(gridcraft_engine::Selection::at(self.header));
        }
        let form = OpenForm::new(&forms_filter::FILTER, &initial);
        book.show(Dialog::Form(form));
    }
}

/// `content` on a panel, with its buttons below.
fn panel(content: Vec<Box<dyn Widget>>, buttons: Vec<Button>) -> Box<dyn Widget> {
    let mut column = FlexColumn::new()
        .with_gap(8.0)
        .with_inner_padding(Insets::all(10.0))
        .with_h_anchor(HAnchor::STRETCH)
        .with_v_anchor(VAnchor::STRETCH);
    let last = content.len().saturating_sub(1);
    for (i, part) in content.into_iter().enumerate() {
        column = if i == last {
            column.add_flex(part, 1.0)
        } else {
            column.add(part)
        };
    }
    if !buttons.is_empty() {
        let mut row = FlexRow::new()
            .with_gap(8.0)
            .with_h_anchor(HAnchor::STRETCH)
            .add_flex(Box::new(FlexRow::new()), 1.0);
        for button in buttons {
            row = row.add(Box::new(button));
        }
        column = column.add(Box::new(row));
    }
    Box::new(column)
}

pub(super) fn filter(
    book: &SharedBook,
    font: &Arc<Font>,
    open: &OpenFilter,
) -> (Box<dyn Widget>, Rect, Size) {
    let title = Label::new(open.name.clone(), Arc::clone(font))
        .with_font_size(TEXT_SIZE)
        .with_strong(true);
    let sort = |label: &str, id: &'static str| {
        let (open, book) = (open.clone(), Rc::clone(book));
        Box::new(plain_button(font, label, move || open.sort(&book, id)))
    };
    let (by, to) = (open.clone(), Rc::clone(book));
    let condition = plain_button(font, "Condition...", move || by.by_condition(&to));
    let row = FlexRow::new()
        .with_gap(6.0)
        .with_h_anchor(HAnchor::STRETCH)
        .add(sort("Sort A to Z", "data.sortAscending"))
        .add(sort("Sort Z to A", "data.sortDescending"))
        .add(Box::new(condition));

    let (state, some, set) = (open.list.clone(), open.list.clone(), open.list.clone());
    let all = Rc::new(std::cell::Cell::new(state.ticked().0));
    let mirror = Rc::clone(&all);
    let every = Checkbox::new("Select all", Arc::clone(font), all.get())
        .with_font_size(TEXT_SIZE)
        .with_state_cell(all)
        .with_indeterminate_fn(move || {
            // Read on every paint, so that the box follows the ticks below it.
            let (all, any) = some.ticked();
            mirror.set(all);
            any && !all
        })
        .on_change(move |on| set.tick_shown(on));
    let ticks = open.list.clone();
    let (enter, on_enter) = (open.clone(), Rc::clone(book));
    let list = open.list.content(
        font,
        true,
        Some(Box::new(every)),
        move |item| {
            let on = &mut ticks.items.borrow_mut()[item].1;
            *on = !*on;
            agg_gui::animation::request_draw();
        },
        move || enter.accept(&on_enter),
    );

    let (ok, to) = (open.clone(), Rc::clone(book));
    let any = open.list.clone();
    let ok =
        main_button(font, "OK", move || ok.accept(&to)).with_enabled_fn(move || any.ticked().1);
    let mut buttons = vec![ok, cancel_button(book, font, "Cancel")];
    if open.filtered {
        let (clear, to) = (open.clone(), Rc::clone(book));
        buttons.insert(
            0,
            plain_button(font, "Show All", move || {
                let params = json!({"column": clear.column(), "clear": true});
                clear.run(&mut to.borrow_mut(), params);
            }),
        );
    }
    let content: Vec<Box<dyn Widget>> = vec![Box::new(title), Box::new(row), list];
    let rows = open.choices.len().clamp(3, 12) as f64;
    let size = Size::new(310.0, 208.0 + rows * 24.0);
    (panel(content, buttons), open.anchor, size)
}

pub(super) fn list(
    book: &SharedBook,
    font: &Arc<Font>,
    open: &OpenList,
) -> (Box<dyn Widget>, Rect, Size) {
    let take = {
        let (open, book) = (open.clone(), Rc::clone(book));
        move |item: usize| {
            let text = open.list.items.borrow()[item].0.clone();
            let mut book = book.borrow_mut();
            book.close_dialog();
            book.enter(open.sheet, open.cell, &text);
        }
    };
    let (picked, enter) = (open.list.clone(), take.clone());
    let content = open.list.content(font, false, None, take, move || {
        if let Some(item) = picked.picked() {
            enter(item);
        }
    });
    let rows = open.list.items.borrow().len().clamp(2, 10) as f64;
    let size = Size::new(open.anchor.width.clamp(200.0, 420.0), 62.0 + rows * 24.0);
    (panel(vec![content], Vec::new()), open.anchor, size)
}
