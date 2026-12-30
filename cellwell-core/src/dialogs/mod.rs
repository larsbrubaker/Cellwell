//! The dialogs over the window. [`Book::dialog`] says which one is open; [`layer`] shows it as
//! an agg-gui `ModalSheet`, built again whenever another takes its place.
//!
//! - `areas`: where the fields of a PivotTable are, to drag them.
//! - `arguments`: the arguments of one function.
//! - [`form`]: the dialogs described as data in `commands`.
//! - [`color_field`]: its control for a colour.
//! - [`filter`]: the panel of a filter button, and the list of a cell.
//! - [`popover`]: what those are on.
//! - [`search_list`]: what those are made of.
//! - [`functions`]: Insert Function.
//! - [`gallery`]: the styles, as pictures.
//! - [`manager`]: the lists of names and of formatting rules.
//! - `steps`: the steps of a macro.
//! - [`places`]: the list of what was found.

mod areas;
mod arguments;
mod color_field;
pub mod filter;
pub mod form;
pub mod functions;
pub mod gallery;
pub(crate) mod lists;
pub mod manager;
mod places;
mod popover;
mod search_list;
mod steps;
pub(crate) mod tab;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{
    Button, DrawCtx, Event, EventResult, FlexColumn, FlexRow, Font, HAnchor, Insets, Label,
    ModalSheet, Point, Rect, ScrollView, Size, VAnchor, Widget, Window,
};
use serde_json::Value as Json;

use crate::book::SharedBook;
use crate::commands::Invoke;
use crate::files::{FileAsk, Then};
use crate::fonts::FontBook;

pub use filter::{OpenFilter, OpenList};
pub use form::OpenForm;
pub use functions::OpenFunctions;
pub use gallery::OpenGallery;
pub use manager::OpenManager;

const TITLE_SIZE: f64 = 16.0;
const TEXT_SIZE: f64 = 13.0;
const WIDTH: f64 = 460.0;

/// The dialog that is open.
pub enum Dialog {
    /// Something to read.
    Notice {
        title: String,
        text: String,
    },
    SaveChanges {
        title: String,
        then: Then,
    },
    /// Asks before `path` is written over, saying what that may lose.
    Replace {
        text: String,
        path: String,
        then: Then,
    },
    /// Workbooks a crash left copies of, by name and file, are offered.
    Recover(Vec<(String, std::path::PathBuf)>),
    /// The engine asks before it goes on; `then` runs on a yes.
    Confirm {
        text: String,
        yes: &'static str,
        then: Invoke,
    },
    Form(OpenForm),
    Functions(OpenFunctions),
    Manager(OpenManager),
    Gallery(OpenGallery),
    Filter(OpenFilter),
    List(OpenList),
    /// Any colour, for a command that takes one.
    Color {
        command: String,
        from: agg_gui::Color,
    },
}

/// The layer above the app that shows the open dialog. With none open it is not there at all:
/// the pointer goes to the app underneath.
pub struct Layer {
    bounds: Rect,
    /// The sheet, while a dialog is open.
    children: Vec<Box<dyn Widget>>,
    book: SharedBook,
    fonts: Arc<FontBook>,
    /// The open one is a window beside the grid, not a sheet over the app.
    floats: bool,
    /// The dialog the sheet was built for.
    version: u64,
}

pub fn layer(book: &SharedBook, fonts: Arc<FontBook>) -> Box<dyn Widget> {
    Box::new(Layer {
        bounds: Rect::default(),
        children: Vec::new(),
        book: Rc::clone(book),
        fonts,
        floats: false,
        version: 0,
    })
}

impl Widget for Layer {
    fn type_name(&self) -> &'static str {
        "DialogLayer"
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
    fn children_mut(&mut self) -> &mut Vec<Box<dyn Widget>> {
        &mut self.children
    }
    fn hit_test(&self, pos: Point) -> bool {
        self.children.iter().any(|child| {
            let b = child.bounds();
            !self.floats || child.hit_test(Point::new(pos.x - b.x, pos.y - b.y))
        })
    }

    fn layout(&mut self, available: Size) -> Size {
        let version = self.book.borrow().dialog_version;
        if version != self.version {
            self.version = version;
            self.floats = self.book.borrow().floating().is_some();
            self.children = if self.floats {
                floating(&self.book, &self.fonts.ui(), available)
            } else {
                sheet(&self.book, &self.fonts)
            }
            .into_iter()
            .collect();
        }
        if self.floats {
            // A window keeps its own place.
            for child in &mut self.children {
                child.layout(available);
            }
            return available;
        }
        for child in &mut self.children {
            child.layout(available);
            child.set_bounds(Rect::new(0.0, 0.0, available.width, available.height));
        }
        available
    }

    fn paint(&mut self, _ctx: &mut dyn DrawCtx) {}

    fn on_event(&mut self, _event: &Event) -> EventResult {
        EventResult::Ignored
    }
}

/// A form in a window of its own at the right, so that the cells it is about can be seen and
/// picked while it is open.
fn floating(book: &SharedBook, font: &Arc<Font>, room: Size) -> Option<Box<dyn Widget>> {
    let borrowed = book.borrow();
    let open = borrowed.floating()?;
    let (content, size) = form::content(book, font, open);
    let below = crate::toolbar::HEIGHT + 2.0 * crate::strips::HEIGHT + 30.0;
    let bounds = Rect::new(
        (room.width - size.width - 28.0).max(0.0),
        (room.height - size.height - below).max(0.0),
        size.width.min(room.width),
        size.height.min(room.height),
    );
    let cancel = Rc::clone(book);
    Some(Box::new(
        Window::new(open.form.title, Arc::clone(font), content)
            .with_bounds(bounds)
            .with_maximizable(false)
            .with_keeps_focus_on_press(true)
            .with_live_content(true)
            .on_close(move |_| cancel.borrow_mut().close_dialog()),
    ))
}

fn sheet(book: &SharedBook, fonts: &Arc<FontBook>) -> Option<Box<dyn Widget>> {
    let font = &fonts.ui();
    let borrowed = book.borrow();
    let hanging = match &borrowed.dialog {
        Some(Dialog::Filter(open)) => Some(filter::filter(book, font, open)),
        Some(Dialog::List(open)) => Some(filter::list(book, font, open)),
        _ => None,
    };
    if let Some((content, anchor, size)) = hanging {
        let panel = popover::Popover::new(content, anchor, size, Rc::clone(book));
        return Some(Box::new(panel));
    }
    let (content, size) = match &borrowed.dialog {
        None | Some(Dialog::Filter(_) | Dialog::List(_)) => return None,
        Some(Dialog::Notice { title, text }) => notice(book, font, title, text),
        Some(Dialog::SaveChanges { title, then }) => save_changes(book, font, title, *then),
        Some(Dialog::Recover(copies)) => recover(book, font, copies),
        Some(Dialog::Replace { text, path, then }) => replace(book, font, text, path, *then),
        Some(Dialog::Confirm { text, yes, then }) => confirm(book, font, text, yes, then),
        Some(Dialog::Form(open)) => form::content(book, font, open),
        Some(Dialog::Manager(open)) => manager::content(book, font, open),
        Some(Dialog::Functions(open)) => functions::content(book, font, open),
        Some(Dialog::Gallery(open)) => gallery::content(book, fonts, open),
        Some(Dialog::Color { command, from }) => color(book, font, command, *from),
    };
    let cancel = Rc::clone(book);
    Some(Box::new(
        ModalSheet::new(Rc::new(Cell::new(true)), Box::new(tab::Tabs::new(content)))
            .with_panel_size(size)
            .with_drag_strip(44.0)
            .with_cancel_action(move || cancel.borrow_mut().close_dialog()),
    ))
}

/// The title, what is under it, and the buttons along the bottom.
pub(crate) fn frame(
    font: &Arc<Font>,
    title: &str,
    body: Box<dyn Widget>,
    buttons: Vec<Button>,
) -> Box<dyn Widget> {
    let mut row = FlexRow::new()
        .with_gap(8.0)
        .with_h_anchor(HAnchor::STRETCH)
        .add_flex(Box::new(FlexRow::new()), 1.0);
    for button in buttons {
        row = row.add(Box::new(button));
    }
    // A window has its title in its bar.
    let title: Box<dyn Widget> = if title.is_empty() {
        Box::new(FlexRow::new())
    } else {
        Box::new(
            Label::new(title, Arc::clone(font))
                .with_font_size(TITLE_SIZE)
                .with_strong(true),
        )
    };
    Box::new(
        FlexColumn::new()
            .with_gap(12.0)
            .with_inner_padding(Insets::all(20.0))
            .with_h_anchor(HAnchor::STRETCH)
            .with_v_anchor(VAnchor::STRETCH)
            .add(title)
            .add_flex(body, 1.0)
            .add(Box::new(row)),
    )
}

/// Text that wraps, and scrolls when there is a lot of it.
fn reading(font: &Arc<Font>, text: &str) -> Box<dyn Widget> {
    Box::new(ScrollView::new(Box::new(
        Label::new(text, Arc::clone(font))
            .with_font_size(TEXT_SIZE)
            .with_wrap(true),
    )))
}

/// Room for `text` at the dialogs' width.
fn reading_size(text: &str) -> Size {
    let lines: usize = text.lines().map(|l| l.chars().count() / 62 + 1).sum();
    Size::new(WIDTH, (130.0 + lines as f64 * 18.0).clamp(160.0, 520.0))
}

/// The button Enter presses.
pub(crate) fn main_button(font: &Arc<Font>, label: &str, run: impl FnMut() + 'static) -> Button {
    Button::new(label, Arc::clone(font))
        .with_default_action()
        .on_click(run)
}

/// Any other button.
pub(crate) fn plain_button(font: &Arc<Font>, label: &str, run: impl FnMut() + 'static) -> Button {
    Button::new(label, Arc::clone(font))
        .with_subtle()
        .with_active_fn(|| false)
        .on_click(run)
}

pub(crate) fn cancel_button(book: &SharedBook, font: &Arc<Font>, label: &str) -> Button {
    let book = Rc::clone(book);
    plain_button(font, label, move || book.borrow_mut().close_dialog()).with_cancel_action()
}

fn notice(book: &SharedBook, font: &Arc<Font>, title: &str, text: &str) -> (Box<dyn Widget>, Size) {
    let close = Rc::clone(book);
    let ok = main_button(font, "OK", move || close.borrow_mut().close_dialog());
    (
        frame(font, title, reading(font, text), vec![ok]),
        reading_size(text),
    )
}

fn save_changes(
    book: &SharedBook,
    font: &Arc<Font>,
    title: &str,
    then: Then,
) -> (Box<dyn Widget>, Size) {
    let text = "Your changes will be lost if you don't save them.";
    let (save, discard) = (Rc::clone(book), Rc::clone(book));
    let buttons = vec![
        main_button(font, "Save", move || {
            let mut book = save.borrow_mut();
            book.close_dialog();
            book.save(then);
        }),
        plain_button(font, "Don't Save", move || {
            discard.borrow_mut().discard(then)
        }),
        cancel_button(book, font, "Cancel"),
    ];
    (
        frame(
            font,
            &format!("Save changes to {title}?"),
            reading(font, text),
            buttons,
        ),
        reading_size(text),
    )
}

fn recover(
    book: &SharedBook,
    font: &Arc<Font>,
    copies: &[(String, std::path::PathBuf)],
) -> (Box<dyn Widget>, Size) {
    let names: Vec<&str> = copies.iter().map(|(name, _)| name.as_str()).collect();
    let text = format!(
        "Cellwell stopped without saving these. The copies can be a few seconds older than what \
         was on the screen.\n\n{}",
        names.join("\n")
    );
    let (open, drop) = (Rc::clone(book), Rc::clone(book));
    let copies = copies.to_vec();
    let buttons = vec![
        main_button(font, "Open Them", move || {
            let mut book = open.borrow_mut();
            book.close_dialog();
            let mut all = true;
            for (name, path) in &copies {
                all &= book.open_copy(name, path);
            }
            // One that did not open is kept, to try again.
            book.recovered = all.then_some(true);
        }),
        plain_button(font, "Delete the Copies", move || {
            let mut book = drop.borrow_mut();
            book.close_dialog();
            book.recovered = Some(false);
        }),
        cancel_button(book, font, "Not Now"),
    ];
    (
        frame(
            font,
            "Recover unsaved workbooks?",
            reading(font, &text),
            buttons,
        ),
        reading_size(&text),
    )
}

fn replace(
    book: &SharedBook,
    font: &Arc<Font>,
    text: &str,
    path: &str,
    then: Then,
) -> (Box<dyn Widget>, Size) {
    let name = std::path::Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
    let (copy, over) = (Rc::clone(book), Rc::clone(book));
    let path = path.to_string();
    let suggested = name.clone();
    let buttons = vec![
        main_button(font, "Save a Copy…", move || {
            let mut book = copy.borrow_mut();
            book.close_dialog();
            let stem = std::path::Path::new(&suggested)
                .file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            book.file_ask = Some(FileAsk::Save {
                name: format!("{stem} copy.xlsx"),
                then,
            });
        }),
        plain_button(font, "Save Anyway", move || {
            let mut book = over.borrow_mut();
            book.close_dialog();
            book.write(&path, then);
        }),
        cancel_button(book, font, "Cancel"),
    ];
    (
        frame(font, &format!("Save {name}?"), reading(font, text), buttons),
        reading_size(text),
    )
}

fn confirm(
    book: &SharedBook,
    font: &Arc<Font>,
    text: &str,
    yes: &str,
    then: &Invoke,
) -> (Box<dyn Widget>, Size) {
    let (go, then) = (Rc::clone(book), then.clone());
    let buttons = vec![
        main_button(font, yes, move || {
            let mut book = go.borrow_mut();
            book.close_dialog();
            book.queue(then.clone());
        }),
        cancel_button(book, font, "Cancel"),
    ];
    (
        frame(font, "Cellwell", reading(font, text), buttons),
        reading_size(text),
    )
}

fn color(
    book: &SharedBook,
    font: &Arc<Font>,
    command: &str,
    from: agg_gui::Color,
) -> (Box<dyn Widget>, Size) {
    let (cancel, pick) = (Rc::clone(book), Rc::clone(book));
    let title = crate::commands::label(command);
    let command = command.to_string();
    let picker = agg_gui::ColorWheelPicker::new(from, Arc::clone(font))
        .with_font_size(TEXT_SIZE)
        .with_show_alpha(false)
        .on_cancel(move || cancel.borrow_mut().close_dialog())
        .on_select(move |color| {
            let mut book = pick.borrow_mut();
            book.close_dialog();
            if let Some(c) = color {
                let part = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                let hex = format!("#{:02X}{:02X}{:02X}", part(c.r), part(c.g), part(c.b));
                if let Some(color) = gridcraft_engine::model::Color::from_hex(&hex) {
                    crate::palette::remember(color);
                }
                let params = serde_json::json!({"color": hex});
                book.queue(Invoke::new(command.clone(), params));
            }
        });
    (
        frame(font, title, Box::new(picker), Vec::new()),
        Size::new(320.0, 480.0),
    )
}

/// `camelCase` or `snake_case` as words.
fn words(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else if c == '_' {
            out.push(' ');
        } else if c.is_uppercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// A command's result as lines a person can read.
pub(crate) fn describe(json: &Json) -> String {
    fn value(json: &Json) -> String {
        match json {
            Json::Null => "none".into(),
            Json::Bool(on) => if *on { "yes" } else { "no" }.into(),
            Json::String(text) => text.clone(),
            Json::Array(items) if items.is_empty() => "none".into(),
            Json::Array(items) => items.iter().map(value).collect::<Vec<_>>().join(", "),
            Json::Object(map) => map
                .iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| format!("{}: {}", words(k), value(v)))
                .collect::<Vec<_>>()
                .join("; "),
            other => other.to_string(),
        }
    }
    let lines: Vec<String> = match json {
        Json::Array(items) => items.iter().map(value).collect(),
        Json::Object(map) => map
            .iter()
            .flat_map(|(key, v)| match v {
                // A list of things reads better one to a line.
                Json::Array(items) if items.iter().any(Json::is_object) => {
                    let mut lines = vec![format!("{}:", words(key))];
                    lines.extend(items.iter().map(|i| format!("    {}", value(i))));
                    lines
                }
                Json::Object(inside) => {
                    let mut lines = vec![format!("{}:", words(key))];
                    lines.extend(
                        inside
                            .iter()
                            .map(|(k, v)| format!("    {}: {}", words(k), value(v))),
                    );
                    lines
                }
                _ => vec![format!("{}: {}", words(key), value(v))],
            })
            .collect(),
        other => vec![value(other)],
    };
    if lines.is_empty() {
        "Nothing was found.".into()
    } else {
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::describe;

    #[test]
    fn results_read_as_lines() {
        let found = json!({"sheetCount": 2, "issues": [{"cell": "A1", "ok": false}]});
        assert_eq!(
            describe(&found),
            "Issues:\n    Cell: A1; Ok: no\nSheet count: 2"
        );
        assert_eq!(
            describe(&json!({"sheet": {"cellsWithData": 67}})),
            "Sheet:\n    Cells with data: 67"
        );
        assert_eq!(describe(&json!([])), "Nothing was found.");
    }
}
