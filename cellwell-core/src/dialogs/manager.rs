//! The workbook's names or comments, or the sheet's formatting rules, in a list with buttons to add, change
//! and remove them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{
    AccessExt, Button, FlexColumn, FlexRow, Font, HAnchor, Label, Rebuilder, Size, Table,
    TableColumn, TableKeyboard, TableRows, Widget,
};
use serde_json::{Value as Json, json};

use super::{Dialog, OpenForm, TEXT_SIZE, cancel_button, frame, main_button, plain_button};
use crate::Book;
use crate::book::SharedBook;
use crate::commands::{Form, Reach, forms_pivot, forms_rules, reach};
use crate::strips::{DIM, ERROR, TEXT};

/// What is listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Things {
    Names,
    Rules,
    Comments,
    /// The fields of a PivotTable.
    Fields,
    /// The open workbooks.
    Books,
    Macros,
    /// The steps of one macro.
    Steps,
    /// Recorded steps, the engine's older kind of macro.
    Scripts,
    /// Words the spelling dictionary does not have.
    Misspelled,
    /// The cells whose values are watched.
    Watches,
    /// Custom views.
    Views,
    /// What a protected sheet lets people edit.
    EditRanges,
    /// Charts, pictures and the like.
    Objects,
    /// PivotTables the engine recommends.
    Suggestions,
}

/// What a list looks like.
#[derive(Clone, Copy)]
pub(super) struct Style {
    pub title: &'static str,
    pub headers: [&'static str; 3],
    pub first: f64,
    pub last: f64,
}

impl Things {
    fn style(self) -> Style {
        if let Some(listing) = self.listing() {
            return listing.style;
        }
        let (title, headers, first, last) = match self {
            Things::Names => ("Names", ["Name", "Refers to", "In"], 170.0, 90.0),
            Things::Rules => (
                "Formatting Rules",
                ["Rule", "Cells", "After it"],
                270.0,
                90.0,
            ),
            Things::Fields => (
                "PivotTable Fields",
                ["Field", "Where it is", "Summed up as"],
                190.0,
                190.0,
            ),
            _ => ("Comments and Notes", ["Cell", "Says", "By"], 120.0, 130.0),
        };
        Style {
            title,
            headers,
            first,
            last,
        }
    }
}

/// The open list.
#[derive(Clone)]
pub struct OpenManager {
    pub things: Things,
    /// What each row says, one text for a column.
    pub rows: Rc<RefCell<Vec<[String; 3]>>>,
    picked: Rc<Cell<usize>>,
    reveal: Rc<Cell<bool>>,
    /// Why the last button did nothing.
    error: Rc<RefCell<String>>,
    /// What it came to, when that is not a refusal.
    news: Rc<RefCell<String>>,
}

impl OpenManager {
    pub fn new(things: Things) -> Self {
        Self {
            things,
            rows: Rc::default(),
            picked: Rc::default(),
            reveal: Rc::default(),
            error: Rc::default(),
            news: Rc::default(),
        }
    }

    /// Reads the list again.
    pub(super) fn read(&self, book: &Book) {
        let rows = match self.things {
            Things::Names => names(book)
                .into_iter()
                .map(|n| [n.name, n.refers, n.scope])
                .collect(),
            Things::Rules => book.sheet().map_or_else(Vec::new, |sheet| {
                let row = |c: &gridcraft_engine::model::CondFormat| {
                    let cells: Vec<String> = c.ranges.iter().map(|r| r.a1()).collect();
                    let stop = if c.stop_if_true { "then stop" } else { "" };
                    [forms_rules::words(&c.rule), cells.join(", "), stop.into()]
                };
                sheet.cond_formats.iter().map(row).collect()
            }),
            Things::Comments => comments(book).into_iter().map(|c| c.row).collect(),
            Things::Fields => fields(book),
            _ => book.listed.iter().map(|e| e.row.clone()).collect(),
        };
        *self.rows.borrow_mut() = rows;
        let last = self.rows.borrow().len().saturating_sub(1);
        self.picked.set(self.picked.get().min(last));
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    pub(super) fn pick(&self, row: usize) {
        self.picked.set(row);
        self.reveal.set(true);
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    pub(super) fn say(&self, why: impl Into<String>) {
        *self.error.borrow_mut() = why.into();
        self.news.borrow_mut().clear();
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    /// Says how something went, where refusals are said.
    pub(super) fn tell(&self, news: impl Into<String>) {
        self.say("");
        *self.news.borrow_mut() = news.into();
    }

    /// What the engine calls the picked row of a list it keeps.
    fn key(&self, book: &Book) -> Json {
        let entry = book.listed.get(self.picked.get());
        entry.map_or(Json::Null, |e| e.key.clone())
    }

    /// Opens a dialog that comes back here.
    pub(super) fn open(&self, book: &mut Book, form: &'static Form, params: &Json) {
        book.show(Dialog::Form(OpenForm::new(form, params)));
        book.under = Some(self.clone());
    }

    fn add(&self, book: &mut Book) {
        let form = match self.things {
            Things::Rules => Some(&forms_rules::NEW),
            Things::Names => form_of("formulas.defineName"),
            Things::Comments => form_of("review.newComment"),
            Things::Fields => form_of("pivot.calculatedField"),
            _ => None,
        };
        if let Some(form) = form {
            let params = (form.initial)(book);
            self.open(book, form, &params);
        }
    }

    fn edit(&self, book: &mut Book) {
        if let Some(listing) = self.things.listing() {
            let key = self.key(book);
            return (listing.open)(self, book, &key);
        }
        let index = self.picked.get();
        match self.things {
            Things::Rules => {
                let rule = book.sheet().and_then(|s| s.cond_formats.get(index));
                let Some(rule) = rule.map(|c| c.rule.clone()) else {
                    return;
                };
                if !forms_rules::is_whole(&rule) {
                    return self.say(
                        "This rule has settings Cellwell cannot show yet. Changing it here \
                         would lose them.",
                    );
                }
                self.open(book, &forms_rules::EDIT, &forms_rules::params(&rule, index));
            }
            Things::Names => {
                let Some(name) = names(book).into_iter().nth(index) else {
                    return;
                };
                let params = json!({
                    "name": name.name,
                    "refersTo": name.refers,
                    "scope": name.sheet,
                    "comment": name.comment,
                });
                if let Some(form) = form_of("formulas.defineName") {
                    self.open(book, form, &params);
                }
            }
            Things::Comments => self.go(book),
            // Its settings, for a field that is summed up; else what it shows.
            Things::Fields => {
                let Some(field) = self.field(book) else {
                    return;
                };
                let Some(pivot) = book.pivot() else { return };
                let value = pivot
                    .values
                    .iter()
                    .position(|v| same(&v.source_col, &field));
                let (form, params) = match value {
                    Some(at) => (&forms_pivot::VALUE, forms_pivot::value_params(pivot, at)),
                    None => (
                        &forms_pivot::FILTER,
                        forms_pivot::filter_params(book, Some(field)),
                    ),
                };
                self.open(book, form, &params);
            }
            _ => {}
        }
    }

    fn delete(&self, book: &mut Book) {
        let index = self.picked.get();
        if index >= self.rows.borrow().len() {
            return;
        }
        let done = match self.things {
            Things::Rules => book.ask("home.manageRules", json!({"delete": index})),
            Things::Names => {
                let Some(name) = names(book).into_iter().nth(index) else {
                    return;
                };
                let mut params = json!({"name": name.name});
                if let Some(sheet) = name.sheet {
                    params["scope"] = json!(sheet);
                }
                book.ask("formulas.deleteName", params)
            }
            Things::Comments => {
                let Some(comment) = comments(book).into_iter().nth(index) else {
                    return;
                };
                book.ask("review.deleteComment", comment.place())
            }
            Things::Fields => {
                let (Some(field), Some(id)) = (self.field(book), book.pivot().map(|p| p.id)) else {
                    return;
                };
                book.ask("pivot.removeField", json!({"pivot": id, "field": field}))
            }
            _ => return,
        };
        self.say(done.err().unwrap_or_default());
        self.read(book);
    }

    /// The picked field of the PivotTable.
    fn field(&self, book: &Book) -> Option<String> {
        book.pivot_fields.get(self.picked.get()).cloned()
    }

    /// Puts the picked field in an area. It leaves the one it was in, unless it is summed up
    /// there or will be here: a field can be both a heading and a value.
    fn put(&self, book: &mut Book, area: &str) {
        let (Some(field), Some(pivot)) = (self.field(book), book.pivot()) else {
            return;
        };
        let id = pivot.id;
        let mut steps = Vec::new();
        if area != "values" {
            let on = |fields: &[gridcraft_engine::model::PivotField]| {
                fields.iter().any(|f| same(&f.source_col, &field))
            };
            let filters = pivot.filters.iter().any(|f| same(&f.source_col, &field));
            for (name, there) in [
                ("rows", on(&pivot.rows)),
                ("columns", on(&pivot.columns)),
                ("filters", filters),
            ] {
                if there && name == area {
                    return;
                }
                if there {
                    let params = json!({"pivot": id, "field": field, "area": name});
                    steps.push(("pivot.removeField", params));
                }
            }
        }
        let params = json!({"pivot": id, "field": field, "area": area});
        steps.push(("pivot.addField", params));
        let done = book.ask_together("Move Field", &steps);
        self.say(done.err().unwrap_or_default());
        self.read(book);
    }

    /// Moves the picked field before or after the next one in its area.
    fn shift_field(&self, book: &mut Book, up: bool) {
        let (Some(field), Some(pivot)) = (self.field(book), book.pivot()) else {
            return;
        };
        let at = |fields: &[gridcraft_engine::model::PivotField]| {
            fields.iter().position(|f| same(&f.source_col, &field))
        };
        let (area, index, count) = match (at(&pivot.rows), at(&pivot.columns)) {
            (Some(i), _) => ("rows", i, pivot.rows.len()),
            (_, Some(i)) => ("columns", i, pivot.columns.len()),
            _ => return self.say("Only fields in rows and columns have an order."),
        };
        let to = if up {
            index.checked_sub(1)
        } else {
            Some(index + 1)
        };
        let Some(to) = to.filter(|to| *to < count) else {
            return;
        };
        let params = json!({
            "pivot": pivot.id, "field": field, "from": area, "to": area, "position": to,
        });
        let done = book.ask("pivot.moveField", params);
        self.say(done.err().unwrap_or_default());
        self.read(book);
    }

    /// Selects the picked comment's cell.
    fn go(&self, book: &mut Book) {
        if let Some(comment) = comments(book).into_iter().nth(self.picked.get()) {
            book.go_to(&comment.row[0]);
        }
    }

    /// Answers the picked comment, in its own cell.
    fn reply(&self, book: &mut Book) {
        let Some(comment) = comments(book).into_iter().nth(self.picked.get()) else {
            return;
        };
        if !comment.threaded {
            return self.say("Notes have no replies. Convert to Comments in the Review menu.");
        }
        self.go(book);
        if let Some(form) = form_of("review.replyComment") {
            self.open(book, form, &Json::Null);
        }
    }

    /// Marks the picked comment as dealt with, or as open again.
    fn resolve(&self, book: &mut Book) {
        let Some(comment) = comments(book).into_iter().nth(self.picked.get()) else {
            return;
        };
        let mut params = comment.place();
        params["resolved"] = json!(!comment.resolved);
        let done = book.ask("review.resolveComment", params);
        self.say(done.err().unwrap_or_default());
        self.read(book);
    }

    /// Moves the picked rule: the first one that matches wins.
    fn shift(&self, book: &mut Book, up: bool) {
        let (index, last) = (self.picked.get(), self.rows.borrow().len().max(1) - 1);
        let (key, to) = match up {
            true if index > 0 => ("moveUp", index - 1),
            false if index < last => ("moveDown", index + 1),
            _ => return,
        };
        let done = book.ask("home.manageRules", json!({key: index}));
        self.say(done.err().unwrap_or_default());
        self.read(book);
        self.pick(to);
    }

    /// Puts the picked name in the formula being typed.
    fn insert(&self, book: &mut Book) {
        if let Some(name) = names(book).into_iter().nth(self.picked.get()) {
            book.insert_text(&name.name);
        }
    }
}

fn form_of(id: &str) -> Option<&'static Form> {
    match reach(id) {
        Some(Reach::Ask(form)) => Some(form),
        _ => None,
    }
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// The rows of the field list: each column of the source, and what the PivotTable does with it.
fn fields(book: &Book) -> Vec<[String; 3]> {
    let Some(pivot) = book.pivot() else {
        return Vec::new();
    };
    let row = |name: &String| {
        let mut places = Vec::new();
        for (area, fields) in [("Rows", &pivot.rows), ("Columns", &pivot.columns)] {
            if let Some(i) = fields.iter().position(|f| same(&f.source_col, name)) {
                places.push(format!("{area}, {}", i + 1));
            }
        }
        if let Some(f) = pivot.filters.iter().find(|f| same(&f.source_col, name)) {
            places.push(match &f.selected {
                Some(shown) => format!("Filter: {}", shown.join(", ")),
                None => "Filter".into(),
            });
        }
        let sums = pivot.values.iter().filter(|v| same(&v.source_col, name));
        let sums: Vec<&str> = sums.map(|v| v.name.as_str()).collect();
        if !sums.is_empty() {
            places.push("Values".into());
        }
        [name.clone(), places.join("; "), sums.join(", ")]
    };
    book.pivot_fields.iter().map(row).collect()
}

/// A comment or note of the workbook, and its row in the list.
struct Remark {
    sheet: usize,
    cell: String,
    threaded: bool,
    resolved: bool,
    row: [String; 3],
}

impl Remark {
    fn place(&self) -> Json {
        json!({"sheet": self.sheet, "cell": self.cell})
    }
}

fn comments(book: &Book) -> Vec<Remark> {
    let sheets = book.workbook().map_or(&[][..], |wb| &wb.sheets);
    let mut out = Vec::new();
    for (index, sheet) in sheets.iter().enumerate() {
        for (cell, c) in &sheet.comments {
            let mut says = c.text.replace('\n', " ");
            if c.resolved {
                says = format!("Resolved: {says}");
            }
            match c.replies.len() {
                0 => {}
                1 => says += " (1 reply)",
                n => says += &format!(" ({n} replies)"),
            }
            let name = gridcraft_engine::core::quote_sheet(&sheet.name);
            out.push(Remark {
                sheet: index,
                cell: cell.a1(),
                threaded: c.threaded,
                resolved: c.resolved,
                row: [format!("{name}!{}", cell.a1()), says, c.author.clone()],
            });
        }
    }
    out
}

struct Name {
    name: String,
    refers: String,
    /// The sheet it belongs to, as it is read; "Workbook" for all of them.
    scope: String,
    sheet: Option<String>,
    comment: String,
}

fn names(book: &Book) -> Vec<Name> {
    let Some(wb) = book.workbook() else {
        return Vec::new();
    };
    let mut names: Vec<Name> = wb
        .names
        .iter()
        .filter(|n| !n.hidden)
        .map(|n| {
            let sheet = n.scope.and_then(|i| wb.sheet(i)).map(|s| s.name.clone());
            Name {
                name: n.name.clone(),
                refers: format!("={}", n.formula),
                scope: sheet.clone().unwrap_or_else(|| "Workbook".into()),
                sheet,
                comment: n.comment.clone(),
            }
        })
        .collect();
    names.sort_by_key(|n| n.name.to_lowercase());
    names
}

/// What a button over the list does.
type Act = fn(&OpenManager, &mut Book);

/// The buttons of the lists read from the workbook itself.
fn own_tools(things: Things, mut tools: FlexRow, press: &dyn Fn(&str, Act) -> Button) -> FlexRow {
    if things == Things::Fields {
        tools = tools
            .add(Box::new(press("Rows", |o, b| o.put(b, "rows"))))
            .add(Box::new(press("Columns", |o, b| o.put(b, "columns"))))
            .add(Box::new(press("Values", |o, b| o.put(b, "values"))))
            .add(Box::new(press("Filters", |o, b| o.put(b, "filters"))))
            .add(Box::new(press("Up", |o, b| o.shift_field(b, true))))
            .add(Box::new(press("Down", |o, b| o.shift_field(b, false))));
    } else {
        tools = tools.add(Box::new(press("New...", OpenManager::add)));
    }
    if things == Things::Comments {
        tools = tools
            .add(Box::new(press("Reply...", OpenManager::reply)))
            .add(Box::new(press("Resolve", OpenManager::resolve)))
            .add(Box::new(press("Go To", OpenManager::go)));
    } else {
        tools = tools.add(Box::new(press("Edit...", OpenManager::edit)));
    }
    tools = tools.add(Box::new(press(
        if things == Things::Fields {
            "Remove"
        } else {
            "Delete"
        },
        OpenManager::delete,
    )));
    if things == Things::Rules {
        tools = tools
            .add(Box::new(press("Move Up", |o, b| o.shift(b, true))))
            .add(Box::new(press("Move Down", |o, b| o.shift(b, false))));
    }
    tools
}

pub(super) fn content(
    book: &SharedBook,
    font: &Arc<Font>,
    open: &OpenManager,
) -> (Box<dyn Widget>, Size) {
    if let Ok(book) = book.try_borrow() {
        open.read(&book);
    }
    let (count, painted) = (Rc::clone(&open.rows), Rc::clone(&open.rows));
    let (shown, current) = (Rc::clone(&open.picked), Rc::clone(&open.picked));
    let (clicked, moved) = (open.clone(), open.clone());
    let (double, entered) = (open.clone(), open.clone());
    let (to, into) = (Rc::clone(book), Rc::clone(book));
    let Style {
        title,
        headers,
        first,
        last,
    } = open.things.style();
    let header_font = Arc::clone(font);
    let said = Rc::clone(&open.rows);
    let table = Table::builder()
        .columns(vec![
            TableColumn::exact(first),
            TableColumn::remainder(),
            TableColumn::exact(last),
        ])
        .header_height(24.0)
        .header_painter(Box::new(move |cell, ctx| {
            ctx.set_font(Arc::clone(&header_font));
            ctx.set_font_size(TEXT_SIZE);
            ctx.set_fill_color(DIM.now());
            ctx.fill_text(
                headers[cell.col.min(2)],
                cell.rect.x + 8.0,
                cell.rect.y + 7.0,
            );
        }))
        .rows_provider(Box::new(move || TableRows::Homogeneous {
            count: count.borrow().len(),
            height: 24.0,
        }))
        .selection_pred(Box::new(move |row| shown.get() == row))
        .sense_click(true)
        .on_row_click(Box::new(move |row, _| {
            clicked.pick(row);
            if agg_gui::event::current_click_count() == 2 {
                double.edit(&mut to.borrow_mut());
            }
        }))
        .keyboard(
            TableKeyboard::new(move || Some(current.get()), move |to| moved.pick(to.row))
                .reveal_cell(Rc::clone(&open.reveal))
                .on_activate(move |_| entered.edit(&mut into.borrow_mut())),
        )
        .cell_painter(Box::new(move |cell, ctx| {
            let rows = painted.borrow();
            let Some(text) = rows.get(cell.row).and_then(|r| r.get(cell.col)) else {
                return;
            };
            ctx.set_font(Arc::clone(cell.font));
            ctx.set_font_size(TEXT_SIZE);
            ctx.set_fill_color(if cell.col == 0 { TEXT } else { DIM }.now());
            let room = cell.rect.width - 12.0;
            let text = agg_gui::widgets::table_clip_text_to_width(&*ctx, text, room);
            ctx.fill_text(&text, cell.rect.x + 8.0, cell.rect.y + 7.5);
        }))
        .cell_text(move |row, col| {
            let rows = said.borrow();
            let text = rows.get(row).and_then(|r| r.get(col));
            text.map(ToString::to_string).unwrap_or_default()
        })
        .header_text(move |col| headers[col.min(2)].to_string())
        .build(Arc::clone(font));

    let press = |label: &str, act: Act| -> Button {
        let (open, to) = (open.clone(), Rc::clone(book));
        plain_button(font, label, move || act(&open, &mut to.borrow_mut()))
    };
    let mut tools = FlexRow::new().with_gap(6.0).with_h_anchor(HAnchor::STRETCH);
    if let Some(listing) = open.things.listing() {
        for (label, act) in listing.buttons {
            let (open, to) = (open.clone(), Rc::clone(book));
            tools = tools.add(Box::new(plain_button(font, label, move || {
                let mut book = to.borrow_mut();
                let key = open.key(&book);
                act(&open, &mut book, &key);
            })));
        }
    } else {
        tools = own_tools(open.things, tools, &press);
    }

    let (error, said) = (Rc::clone(&open.error), Rc::clone(&open.error));
    let (news, told) = (Rc::clone(&open.news), Rc::clone(&open.news));
    let error_font = Arc::clone(font);
    let error = Rebuilder::new(
        move || {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hash = DefaultHasher::new();
            error.borrow().hash(&mut hash);
            news.borrow().hash(&mut hash);
            hash.finish()
        },
        move || {
            let (said, color) = match said.borrow().as_str() {
                "" => (told.borrow().clone(), TEXT),
                why => (why.to_string(), ERROR),
            };
            Box::new(
                Label::new(said, Arc::clone(&error_font))
                    .with_font_size(TEXT_SIZE)
                    .with_color(color.now())
                    .with_wrap(true),
            )
        },
    )
    .with_h_anchor(HAnchor::STRETCH);

    let body = FlexColumn::new()
        .with_gap(8.0)
        .with_h_anchor(HAnchor::STRETCH)
        .add(Box::new(tools))
        .add_flex(
            Box::new(table.with_name("List").with_access_name("List")),
            1.0,
        )
        .add(Box::new(error));
    let mut buttons = Vec::new();
    if open.things != Things::Names {
        let close = Rc::clone(book);
        buttons.push(main_button(font, "Close", move || {
            close.borrow_mut().close_dialog()
        }));
    } else {
        let (open, to) = (open.clone(), Rc::clone(book));
        buttons.push(main_button(font, "Use in Formula", move || {
            open.insert(&mut to.borrow_mut())
        }));
        buttons.push(cancel_button(book, font, "Close"));
    }
    (
        frame(font, title, Box::new(body), buttons),
        // The steps have the most buttons.
        Size::new(
            if open.things == Things::Steps {
                680.0
            } else {
                620.0
            },
            420.0,
        ),
    )
}
