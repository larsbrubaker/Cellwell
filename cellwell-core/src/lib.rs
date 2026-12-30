//! # cellwell-core
//!
//! A spreadsheet drawn with agg-gui over GridCraft's engine. The engine owns everything about
//! the workbook (cells, formulas, recalculation, files, undo, selection); this crate owns how it
//! looks and how the pointer and keyboard reach it.
//!
//! - [`book`]: the open workbook and the few engine calls the interface makes.
//! - [`formula`]: what a formula being typed means so far.
//! - [`geometry`]: a sheet's rows and columns for `agg_gui::grid`, which places them on screen.
//! - [`look`]: a cell resolved for painting (text, font, colours, borders), and its cache.
//! - [`fonts`]: the faces cells are drawn with.
//! - [`grid`]: the grid widget.
//! - [`commands`]: how each engine command is reached, and the keys, menus and dialogs that do it.
//! - [`files`]: when opening, saving and closing ask first.
//! - [`menus`], [`dialogs`]: the menu bar and the dialogs over the window.
//! - [`toolbar`]: the formatting tools under the menus.
//! - [`bar`]: the formula bar above the grid.
//! - [`tabs`]: the sheet tabs, sums and zoom below it.

mod areas;
mod as_written;
pub mod bar;
mod bar_rows;
pub mod book;
mod calculated;
mod clipboard;
pub mod commands;
mod complete;
mod context;
pub mod dialogs;
mod extending;
pub mod files;
mod filtered;
pub mod fonts;
pub mod formula;
pub mod geometry;
pub mod grid;
pub mod hatch;
mod history;
mod look;
pub mod menus;
pub mod objects;
mod offer;
mod palette;
mod pivot;
mod plain_text;
mod runs;
pub mod settings;
mod sorting;
mod splitting;
mod strips;
pub mod tabs;
pub mod toolbar;
pub mod trace;
mod typed;
mod validity;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{App, FlexColumn, Stack};

pub use book::{Book, SharedBook};
pub use fonts::FontBook;
pub use grid::Grid;

/// The region that writes numbers and dates as a system set to this language does (`de-DE`).
pub fn region(tag: &str) -> &'static gridcraft_engine::core::Region {
    gridcraft_engine::core::region::lookup(tag)
}

/// Builds the whole interface over `book`, with the keyboard in the grid.
pub fn build_app(book: SharedBook, fonts: Arc<FontBook>) -> App {
    // agg-gui starts out dark; this sets it either way.
    book.borrow().apply_appearance();
    let measure = Arc::clone(&fonts);
    book.borrow_mut().session.text_width = Some(Arc::new(move |text, font, _exact| {
        measure.width(text, font) as f32
    }));

    let root = FlexColumn::new()
        .with_gap(0.0)
        .add(Box::new(menus::bar(&book, fonts.ui())))
        .add(Box::new(toolbar::Toolbar::new(Rc::clone(&book), &fonts)))
        .add(Box::new(bar::FormulaStrip::new(
            Rc::clone(&book),
            fonts.ui(),
        )))
        .add_flex(
            Box::new(Grid::new(Rc::clone(&book), Arc::clone(&fonts))),
            1.0,
        )
        .add(Box::new(tabs::TabStrip::new(Rc::clone(&book), fonts.ui())));
    let root = Stack::new()
        .add(Box::new(dialogs::tab::Behind::new(
            Box::new(root),
            Rc::clone(&book),
        )))
        .add(dialogs::layer(&book, Arc::clone(&fonts)));
    agg_gui::focus::request_focus(grid::GRID_FOCUS);
    App::new(Box::new(root))
}

/// Wraps a book for sharing between the widgets.
pub fn share(book: Book) -> SharedBook {
    Rc::new(RefCell::new(book))
}
