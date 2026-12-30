//! A list with a search field above it, which the filter panel and a cell's own list are made
//! of. The engine says what a search matches.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{
    AccessExt, Color, DrawCtx, FlexColumn, Font, HAnchor, Key, Table, TableColumn, TableKeyboard,
    TableRows, TextField, VAnchor, Widget,
};
use gridcraft_engine::cmd::data::{search_fold, search_matches, search_term};

use super::TEXT_SIZE;
use super::form::FIRST_FIELD;
use crate::grid::ACCENT;
use crate::strips::{FIELD, RULE, TEXT};

const ROW: f64 = 24.0;

/// The items of a list, each with a tick, what is searched for, and the row that is picked.
#[derive(Clone, Default)]
pub struct SearchList {
    pub items: Rc<RefCell<Vec<(String, bool)>>>,
    pub search: Rc<RefCell<String>>,
    /// The items that match, by index.
    shown: Rc<RefCell<Vec<usize>>>,
    row: Rc<Cell<usize>>,
    /// Asks the list to scroll to the picked row.
    reveal: Rc<Cell<bool>>,
}

impl SearchList {
    pub fn new(items: Vec<(String, bool)>) -> Self {
        let list = Self {
            shown: Rc::new(RefCell::new((0..items.len()).collect())),
            items: Rc::new(RefCell::new(items)),
            ..Self::default()
        };
        list.row.set(usize::MAX);
        list
    }

    pub fn shown(&self) -> Vec<usize> {
        self.shown.borrow().clone()
    }

    /// The item in the picked row.
    pub fn picked(&self) -> Option<usize> {
        self.shown.borrow().get(self.row.get()).copied()
    }

    /// Picks the row of an item.
    pub fn pick_item(&self, item: usize) {
        if let Some(row) = self.shown.borrow().iter().position(|i| *i == item) {
            self.go(row);
        }
    }

    fn go(&self, row: usize) {
        self.row.set(row);
        self.reveal.set(true);
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    fn find(&self) {
        let term = search_term(&self.search.borrow());
        *self.shown.borrow_mut() = self
            .items
            .borrow()
            .iter()
            .enumerate()
            .filter(|(_, (text, _))| search_matches(&search_fold(text), &term))
            .map(|(i, _)| i)
            .collect();
        self.go(0);
    }

    /// Ticks or clears every item shown.
    pub fn tick_shown(&self, on: bool) {
        let mut items = self.items.borrow_mut();
        for i in self.shown.borrow().iter() {
            items[*i].1 = on;
        }
        agg_gui::animation::request_draw();
    }

    /// Whether all of the items shown are ticked, and whether any is.
    pub fn ticked(&self) -> (bool, bool) {
        let (items, shown) = (self.items.borrow(), self.shown.borrow());
        let mut on = shown.iter().map(|i| items[*i].1);
        (on.clone().all(|on| on), on.any(|on| on))
    }

    /// The field and the list. `above` goes between them. `take` is called with an item that was
    /// clicked, or on which Enter or Space was pressed in the list; `enter` with Enter in the
    /// field.
    pub(super) fn content(
        &self,
        font: &Arc<Font>,
        ticks: bool,
        above: Option<Box<dyn Widget>>,
        take: impl Fn(usize) + 'static,
        enter: impl Fn() + 'static,
    ) -> Box<dyn Widget> {
        let (changed, arrows) = (self.clone(), self.clone());
        let field = TextField::new(Arc::clone(font))
            .with_font_size(TEXT_SIZE)
            .with_text_cell(Rc::clone(&self.search))
            .with_placeholder("Search")
            .with_autocorrect(false)
            .with_focus_id(FIRST_FIELD)
            .on_change(move |_| changed.find())
            .on_enter(move |_| enter())
            .with_key_intercept(move |key, _| {
                let last = arrows.shown.borrow().len().saturating_sub(1);
                let row = arrows.row.get();
                match key {
                    Key::ArrowDown => arrows.go(row.checked_add(1).unwrap_or(0).min(last)),
                    Key::ArrowUp => arrows.go(row.min(last + 1).saturating_sub(1)),
                    _ => return false,
                }
                true
            })
            .with_h_anchor(HAnchor::STRETCH)
            .with_name("Search")
            .with_access_name("Search");
        agg_gui::focus::request_focus(FIRST_FIELD);

        let take = Rc::new(take);
        let (count, shown, painted) = (self.clone(), self.clone(), self.clone());
        let (clicked, current, moved, pressed) =
            (self.clone(), self.clone(), self.clone(), self.clone());
        let on_press = Rc::clone(&take);
        let said = self.clone();
        let table = Table::builder()
            .columns(vec![TableColumn::remainder()])
            .header_height(0.0)
            .rows_provider(Box::new(move || TableRows::Homogeneous {
                count: count.shown.borrow().len(),
                height: ROW,
            }))
            .selection_pred(Box::new(move |row| shown.row.get() == row))
            .sense_click(true)
            .on_row_click(Box::new(move |row, _| {
                clicked.go(row);
                if let Some(item) = clicked.picked() {
                    take(item);
                }
            }))
            .keyboard(
                TableKeyboard::new(
                    move || Some(current.row.get()).filter(|r| *r != usize::MAX),
                    move |to| moved.go(to.row),
                )
                .reveal_cell(Rc::clone(&self.reveal))
                .on_activate(move |_| {
                    if let Some(item) = pressed.picked() {
                        on_press(item);
                    }
                }),
            )
            .cell_painter(Box::new(move |cell, ctx| {
                let (items, shown) = (painted.items.borrow(), painted.shown.borrow());
                let Some((text, on)) = shown.get(cell.row).and_then(|i| items.get(*i)) else {
                    return;
                };
                let mut x = cell.rect.x + 8.0;
                if ticks {
                    tick(ctx, x, cell.rect.y + (ROW - 14.0) / 2.0, *on);
                    x += 22.0;
                }
                ctx.set_font(Arc::clone(cell.font));
                ctx.set_font_size(TEXT_SIZE);
                ctx.set_fill_color(TEXT.now());
                let room = cell.rect.x + cell.rect.width - x - 4.0;
                let text = agg_gui::widgets::table_clip_text_to_width(&*ctx, text, room);
                ctx.fill_text(&text, x, cell.rect.y + 7.0);
            }))
            .cell_text(move |row, _| {
                let (items, shown) = (said.items.borrow(), said.shown.borrow());
                let item = shown.get(row).and_then(|i| items.get(*i));
                item.map_or_else(String::new, |(text, on)| match (ticks, on) {
                    (false, _) => text.clone(),
                    (true, true) => format!("{text}, checked"),
                    (true, false) => format!("{text}, not checked"),
                })
            })
            .build(Arc::clone(font))
            .with_access_name("Matches");
        let mut column = FlexColumn::new()
            .with_gap(6.0)
            .with_h_anchor(HAnchor::STRETCH)
            .with_v_anchor(VAnchor::STRETCH)
            .add(Box::new(field));
        if let Some(above) = above {
            column = column.add(above);
        }
        Box::new(column.add_flex(Box::new(table), 1.0))
    }
}

/// A check box, 14 by 14.
fn tick(ctx: &mut dyn DrawCtx, x: f64, y: f64, on: bool) {
    ctx.begin_path();
    ctx.rounded_rect(x + 0.5, y + 0.5, 13.0, 13.0, 3.0);
    ctx.set_fill_color(if on { ACCENT } else { FIELD.now() });
    ctx.set_stroke_color(if on { ACCENT } else { RULE.now() });
    ctx.set_line_width(1.0);
    ctx.fill_and_stroke();
    if on {
        ctx.set_stroke_color(Color::white());
        ctx.set_line_width(1.8);
        ctx.begin_path();
        ctx.move_to(x + 3.2, y + 7.0);
        ctx.line_to(x + 6.0, y + 4.2);
        ctx.line_to(x + 10.8, y + 9.8);
        ctx.stroke();
    }
}
