//! The places a search found, under its fields. Clicking one goes there.

use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{
    AccessExt, FlexColumn, Font, HAnchor, Label, Rebuilder, Table, TableColumn, TableKeyboard,
    TableRows, VAnchor, Widget,
};

use super::{OpenForm, TEXT_SIZE};
use crate::book::SharedBook;
use crate::strips::{DIM, TEXT};

pub(super) fn list(book: &SharedBook, font: &Arc<Font>, open: &OpenForm) -> Box<dyn Widget> {
    let (say, label_font) = (Rc::clone(&open.found), Arc::clone(font));
    let version = Rc::clone(&open.found);
    let say = Rebuilder::new(
        move || {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hash = DefaultHasher::new();
            version.borrow().say.hash(&mut hash);
            hash.finish()
        },
        move || {
            Box::new(
                Label::new(say.borrow().say.clone(), Arc::clone(&label_font))
                    .with_font_size(TEXT_SIZE),
            )
        },
    );
    let (count, painted) = (Rc::clone(&open.found), Rc::clone(&open.found));
    let (shown, current) = (Rc::clone(&open.place), Rc::clone(&open.place));
    let (clicked, moved) = (open.clone(), open.clone());
    let (to, onto) = (Rc::clone(book), Rc::clone(book));
    let said = Rc::clone(&open.found);
    let table = Table::builder()
        .columns(vec![TableColumn::exact(130.0), TableColumn::remainder()])
        .header_height(0.0)
        .rows_provider(Box::new(move || TableRows::Homogeneous {
            count: count.borrow().places.len(),
            height: 22.0,
        }))
        .selection_pred(Box::new(move |row| shown.get() == row))
        .sense_click(true)
        .on_row_click(Box::new(move |row, _| clicked.visit(&to, row)))
        .keyboard(
            TableKeyboard::new(
                move || Some(current.get()),
                move |to| moved.visit(&onto, to.row),
            )
            .reveal_cell(Rc::clone(&open.reveal)),
        )
        .cell_painter(Box::new(move |cell, ctx| {
            let found = painted.borrow();
            let Some((place, text)) = found.places.get(cell.row) else {
                return;
            };
            let (text, color) = match cell.col {
                0 => (place, TEXT.now()),
                _ => (text, DIM.now()),
            };
            ctx.set_font(Arc::clone(cell.font));
            ctx.set_font_size(TEXT_SIZE);
            ctx.set_fill_color(color);
            let text =
                agg_gui::widgets::table_clip_text_to_width(&*ctx, text, cell.rect.width - 12.0);
            ctx.fill_text(&text, cell.rect.x + 8.0, cell.rect.y + 6.0);
        }))
        .cell_text(move |row, col| {
            let found = said.borrow();
            let place = found.places.get(row);
            place.map_or_else(String::new, |(at, text)| {
                if col == 0 { at.clone() } else { text.clone() }
            })
        })
        .build(Arc::clone(font))
        .with_access_name("Found cells");
    Box::new(
        FlexColumn::new()
            .with_gap(4.0)
            .with_h_anchor(HAnchor::STRETCH)
            .with_v_anchor(VAnchor::STRETCH)
            .add(Box::new(say))
            .add_flex(Box::new(table), 1.0),
    )
}
