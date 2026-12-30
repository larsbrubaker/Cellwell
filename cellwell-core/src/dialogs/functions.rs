//! Insert Function: every function, searched by name and description.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{
    AccessExt, FlexColumn, Font, HAnchor, Key, Label, Rebuilder, Size, SizedBox, Table,
    TableColumn, TableKeyboard, TableRows, TextField, Widget,
};

use super::form::FIRST_FIELD;
use super::{TEXT_SIZE, cancel_button, frame, main_button, plain_button};
use crate::book::SharedBook;
use crate::formula::{Function, functions};
use crate::strips::{DIM, TEXT};

const ROW: f64 = 24.0;

/// Stands for the functions used last, among the kinds of function.
pub const RECENT: &str = "Recently Used";

/// What is searched for, and which of the functions found is picked.
#[derive(Clone, Default)]
pub struct OpenFunctions {
    pub search: Rc<RefCell<String>>,
    /// Only this kind of function; every kind when empty.
    pub category: &'static str,
    /// The names entered last, for the kind [`RECENT`].
    pub recent: Rc<Vec<String>>,
    picked: Rc<Cell<usize>>,
    /// Asks the list to scroll to the picked one.
    reveal: Rc<Cell<bool>>,
}

/// The functions that match: names that start with the text, then names that hold it, then
/// descriptions with every word of it.
pub fn search(text: &str) -> Vec<&'static Function> {
    let text = text.trim().trim_start_matches('=').to_uppercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    let rank = |f: &Function| {
        if f.name.starts_with(&text) {
            Some(0)
        } else if f.name.contains(&text) {
            Some(1)
        } else {
            let about = format!("{} {}", f.category, f.description).to_uppercase();
            words.iter().all(|w| about.contains(w)).then_some(2)
        }
    };
    let mut found: Vec<_> = functions()
        .iter()
        .filter_map(|f| rank(f).map(|r| (r, f)))
        .collect();
    found.sort_by(|(a, f), (b, g)| a.cmp(b).then_with(|| f.name.cmp(&g.name)));
    found.into_iter().map(|(_, f)| f).collect()
}

impl OpenFunctions {
    /// One kind of function; `recent` names those entered last.
    pub fn of(category: &'static str, recent: Vec<String>) -> Self {
        Self {
            category,
            recent: Rc::new(recent),
            ..Self::default()
        }
    }

    fn found(&self) -> Vec<&'static Function> {
        let mut found = search(&self.search.borrow());
        if self.category == RECENT {
            let place = |f: &Function| self.recent.iter().position(|r| *r == f.name);
            found.retain(|f| place(f).is_some());
            found.sort_by_key(|f| place(f));
        } else if !self.category.is_empty() {
            found.retain(|f| f.category == self.category);
        }
        found
    }

    pub fn picked(&self) -> Option<&'static Function> {
        self.found().get(self.picked.get()).copied()
    }

    fn pick(&self, row: usize) {
        self.picked.set(row);
        self.reveal.set(true);
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    /// Asks for the picked function's arguments.
    fn ask(&self, book: &SharedBook) {
        if let Some(function) = self.picked() {
            book.borrow_mut().begin_arguments(&function.name);
        }
    }

    fn accept(&self, book: &SharedBook) {
        if let Some(function) = self.picked() {
            book.borrow_mut().insert_function(&function.name);
        }
    }
}

pub(super) fn content(
    book: &SharedBook,
    font: &Arc<Font>,
    open: &OpenFunctions,
) -> (Box<dyn Widget>, Size) {
    let (changed, arrows) = (open.clone(), open.clone());
    let (enter, to) = (open.clone(), Rc::clone(book));
    let field = TextField::new(Arc::clone(font))
        .with_font_size(TEXT_SIZE)
        .with_text_cell(Rc::clone(&open.search))
        .with_placeholder("Search by name or by what it does")
        .with_autocorrect(false)
        .with_focus_id(FIRST_FIELD)
        .on_change(move |_| changed.pick(0))
        .on_enter(move |_| enter.accept(&to))
        // The list follows the arrows while the search is typed.
        .with_key_intercept(move |key, _| {
            let (row, last) = (arrows.picked.get(), arrows.found().len().saturating_sub(1));
            match key {
                Key::ArrowDown => arrows.pick((row + 1).min(last)),
                Key::ArrowUp => arrows.pick(row.saturating_sub(1)),
                _ => return false,
            }
            true
        })
        .with_h_anchor(HAnchor::STRETCH);
    agg_gui::focus::request_focus(FIRST_FIELD);

    let (rows, shown, painted) = (open.clone(), open.clone(), open.clone());
    let (clicked, current, moved) = (open.clone(), open.clone(), open.clone());
    let (activated, to) = (open.clone(), Rc::clone(book));
    let (double, into) = (open.clone(), Rc::clone(book));
    let said = open.clone();
    let table = Table::builder()
        .columns(vec![TableColumn::exact(150.0), TableColumn::remainder()])
        .header_height(0.0)
        .rows_provider(Box::new(move || TableRows::Homogeneous {
            count: rows.found().len(),
            height: ROW,
        }))
        .selection_pred(Box::new(move |row| shown.picked.get() == row))
        .sense_click(true)
        .on_row_click(Box::new(move |row, _| {
            clicked.pick(row);
            if agg_gui::event::current_click_count() == 2 {
                double.accept(&into);
            }
        }))
        .keyboard(
            TableKeyboard::new(
                move || Some(current.picked.get()),
                move |to| moved.pick(to.row),
            )
            .reveal_cell(Rc::clone(&open.reveal))
            .on_activate(move |_| activated.accept(&to)),
        )
        .cell_painter(Box::new(move |cell, ctx| {
            let found = painted.found();
            let Some(function) = found.get(cell.row) else {
                return;
            };
            let (text, color) = match cell.col {
                0 => (&function.name, TEXT.now()),
                _ => (&function.description, DIM.now()),
            };
            ctx.set_font(Arc::clone(cell.font));
            ctx.set_font_size(TEXT_SIZE);
            ctx.set_fill_color(color);
            let (x, y) = (cell.rect.x + 8.0, cell.rect.y + 7.5);
            let text =
                agg_gui::widgets::table_clip_text_to_width(&*ctx, text, cell.rect.width - 12.0);
            ctx.fill_text(&text, x, y);
        }))
        .cell_text(move |row, col| {
            let found = said.found();
            let part =
                |f: &&crate::formula::Function| [&f.name, &f.description][col.min(1)].clone();
            found.get(row).map(part).unwrap_or_default()
        })
        .build(Arc::clone(font))
        .with_access_name("Functions");

    // What the picked one takes and does.
    let (version, about) = (open.clone(), open.clone());
    let about_font = Arc::clone(font);
    let about = Rebuilder::new(
        move || {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hash = DefaultHasher::new();
            version.picked().map(|f| &f.name).hash(&mut hash);
            hash.finish()
        },
        move || {
            let line = |text: &str, strong| {
                Box::new(
                    Label::new(text, Arc::clone(&about_font))
                        .with_font_size(TEXT_SIZE)
                        .with_strong(strong)
                        .with_wrap(true),
                )
            };
            let (signature, description) =
                about.picked().map_or(("No function matches.", ""), |f| {
                    (f.signature.as_str(), f.description.as_str())
                });
            Box::new(
                FlexColumn::new()
                    .with_gap(4.0)
                    .with_h_anchor(HAnchor::STRETCH)
                    .add(line(signature, true))
                    .add(line(description, false)),
            )
        },
    )
    .with_h_anchor(HAnchor::STRETCH);

    let body = FlexColumn::new()
        .with_gap(8.0)
        .with_h_anchor(HAnchor::STRETCH)
        .add(Box::new(
            field.with_name("Search").with_access_name("Search"),
        ))
        .add_flex(Box::new(table), 1.0)
        .add(Box::new(SizedBox::fixed(0.0, 2.0)))
        .add(Box::new(about));
    let (insert, to) = (open.clone(), Rc::clone(book));
    let (asks, about_it) = (open.clone(), Rc::clone(book));
    let title = match open.category {
        "" => "Insert Function".into(),
        category => format!("Insert Function: {category}"),
    };
    let buttons = vec![
        main_button(font, "Insert", move || insert.accept(&to)),
        plain_button(font, "Fill In Arguments…", move || asks.ask(&about_it)),
        cancel_button(book, font, "Cancel"),
    ];
    (
        frame(font, &title, Box::new(body), buttons),
        Size::new(560.0, 520.0),
    )
}

#[cfg(test)]
mod tests {
    use super::search;

    #[test]
    fn a_search_finds_names_first_and_then_meanings() {
        assert_eq!(search("sum")[0].name, "SUM");
        assert!(search("average").iter().any(|f| f.name == "AVERAGEIFS"));
        assert!(!search("loan payment").is_empty() || !search("payment").is_empty());
        assert!(search("qqqq").is_empty());
        assert_eq!(search("").len(), crate::formula::functions().len());
    }
}
