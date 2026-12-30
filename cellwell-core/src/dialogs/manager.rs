//! The workbook's names, or the sheet's formatting rules, in a list with buttons to add, change
//! and remove them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{
    Button, FlexColumn, FlexRow, Font, HAnchor, Label, Rebuilder, Size, Table, TableColumn,
    TableKeyboard, TableRows, Widget,
};
use serde_json::{Value as Json, json};

use super::{Dialog, OpenForm, TEXT_SIZE, cancel_button, frame, main_button, plain_button};
use crate::Book;
use crate::book::SharedBook;
use crate::commands::{Form, Reach, forms_rules, reach};
use crate::strips::{DIM, ERROR, TEXT};

/// What is listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Things {
    Names,
    Rules,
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
}

impl OpenManager {
    pub fn new(things: Things) -> Self {
        Self {
            things,
            rows: Rc::default(),
            picked: Rc::default(),
            reveal: Rc::default(),
            error: Rc::default(),
        }
    }

    /// Reads the list again.
    fn read(&self, book: &Book) {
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
        };
        *self.rows.borrow_mut() = rows;
        let last = self.rows.borrow().len().saturating_sub(1);
        self.picked.set(self.picked.get().min(last));
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    fn pick(&self, row: usize) {
        self.picked.set(row);
        self.reveal.set(true);
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    fn say(&self, why: impl Into<String>) {
        *self.error.borrow_mut() = why.into();
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    /// Opens a dialog that comes back here.
    fn open(&self, book: &mut Book, form: &'static Form, params: &Json) {
        book.show(Dialog::Form(OpenForm::new(form, params)));
        book.under = Some(self.clone());
    }

    fn add(&self, book: &mut Book) {
        let form = match self.things {
            Things::Rules => Some(&forms_rules::NEW),
            Things::Names => form_of("formulas.defineName"),
        };
        if let Some(form) = form {
            let params = (form.initial)(book);
            self.open(book, form, &params);
        }
    }

    fn edit(&self, book: &mut Book) {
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
        };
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

pub(super) fn content(
    book: &SharedBook,
    font: &Arc<Font>,
    open: &OpenManager,
) -> (Box<dyn Widget>, Size) {
    if let Ok(book) = book.try_borrow() {
        open.read(&book);
    }
    let rules = open.things == Things::Rules;
    let (count, painted) = (Rc::clone(&open.rows), Rc::clone(&open.rows));
    let (shown, current) = (Rc::clone(&open.picked), Rc::clone(&open.picked));
    let (clicked, moved) = (open.clone(), open.clone());
    let (double, entered) = (open.clone(), open.clone());
    let (to, into) = (Rc::clone(book), Rc::clone(book));
    let headers = if rules {
        ["Rule", "Cells", ""]
    } else {
        ["Name", "Refers to", "In"]
    };
    let header_font = Arc::clone(font);
    let table = Table::builder()
        .columns(vec![
            TableColumn::exact(if rules { 270.0 } else { 170.0 }),
            TableColumn::remainder(),
            TableColumn::exact(90.0),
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
        .build(Arc::clone(font));

    let press = |label: &str, act: fn(&OpenManager, &mut Book)| -> Button {
        let (open, to) = (open.clone(), Rc::clone(book));
        plain_button(font, label, move || act(&open, &mut to.borrow_mut()))
    };
    let mut tools = FlexRow::new()
        .with_gap(6.0)
        .with_h_anchor(HAnchor::STRETCH)
        .add(Box::new(press("New...", OpenManager::add)))
        .add(Box::new(press("Edit...", OpenManager::edit)))
        .add(Box::new(press("Delete", OpenManager::delete)));
    if rules {
        tools = tools
            .add(Box::new(press("Move Up", |o, b| o.shift(b, true))))
            .add(Box::new(press("Move Down", |o, b| o.shift(b, false))));
    }

    let (error, said) = (Rc::clone(&open.error), Rc::clone(&open.error));
    let error_font = Arc::clone(font);
    let error = Rebuilder::new(
        move || {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hash = DefaultHasher::new();
            error.borrow().hash(&mut hash);
            hash.finish()
        },
        move || {
            Box::new(
                Label::new(said.borrow().clone(), Arc::clone(&error_font))
                    .with_font_size(TEXT_SIZE)
                    .with_color(ERROR.now())
                    .with_wrap(true),
            )
        },
    )
    .with_h_anchor(HAnchor::STRETCH);

    let body = FlexColumn::new()
        .with_gap(8.0)
        .with_h_anchor(HAnchor::STRETCH)
        .add(Box::new(tools))
        .add_flex(Box::new(table.with_name("List")), 1.0)
        .add(Box::new(error));
    let mut buttons = Vec::new();
    if rules {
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
    let title = if rules { "Formatting Rules" } else { "Names" };
    (
        frame(font, title, Box::new(body), buttons),
        Size::new(620.0, 420.0),
    )
}
