//! # cellwell-core
//!
//! A spreadsheet drawn with agg-gui over GridCraft's engine. The engine owns everything about
//! the workbook (cells, formulas, recalculation, files, undo, selection); this crate owns how it
//! looks and how the pointer and keyboard reach it.
//!
//! - [`book`]: the open workbook and the few engine calls the interface makes.
//! - [`geometry`]: a sheet's rows and columns for `agg_gui::grid`, which places them on screen.
//! - [`look`]: a cell resolved for painting (text, font, colours, borders), and its cache.
//! - [`fonts`]: the faces cells are drawn with.
//! - [`grid`]: the grid widget.
//! - [`strips`]: the formula strip above the grid and the sheet tabs below it.

pub mod book;
pub mod fonts;
pub mod geometry;
pub mod grid;
pub mod look;
pub mod strips;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{App, FlexColumn, Visuals};

pub use book::{Book, SharedBook};
pub use fonts::FontBook;
pub use grid::Grid;

/// Builds the whole interface over `book`, with the keyboard in the grid.
pub fn build_app(book: SharedBook, fonts: Arc<FontBook>) -> App {
    // A sheet is black on white unless the workbook says otherwise.
    agg_gui::set_visuals(Visuals::light());
    let measure = Arc::clone(&fonts);
    book.borrow_mut().session.text_width = Some(Arc::new(move |text, font, _exact| {
        measure.width(text, font) as f32
    }));

    let root = FlexColumn::new()
        .with_gap(0.0)
        .add(Box::new(strips::FormulaStrip::new(
            Rc::clone(&book),
            fonts.ui(),
        )))
        .add_flex(
            Box::new(Grid::new(Rc::clone(&book), Arc::clone(&fonts))),
            1.0,
        )
        .add(Box::new(strips::TabStrip::new(book, fonts.ui())));
    agg_gui::focus::request_focus(grid::GRID_FOCUS);
    App::new(Box::new(root))
}

/// Wraps a book for sharing between the widgets.
pub fn share(book: Book) -> SharedBook {
    Rc::new(RefCell::new(book))
}
