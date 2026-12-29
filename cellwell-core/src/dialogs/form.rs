//! Draws a dialog described as data ([`Form`]): a label and a control for each field. OK sends
//! the command; when the engine refuses it the dialog stays open and says why.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{
    Checkbox, ComboBox, DrawCtx, Event, EventResult, FlexColumn, FlexRow, Font, HAnchor, Label,
    Rebuilder, Rect, ScrollView, Size, SizedBox, TextField, VAnchor, Widget,
};
use serde_json::Value as Json;

use super::{TEXT_SIZE, cancel_button, frame, main_button, places, plain_button};
use crate::book::SharedBook;
use crate::commands::forms::{Entry, Find};
use crate::commands::{Field, Form, Found, Invoke, Kind};

/// The first field takes the keyboard when the dialog opens.
pub const FIRST_FIELD: agg_gui::focus::FocusId = 0x666f_726d;

const LABEL_WIDTH: f64 = 190.0;
const ROW: f64 = 38.0;

/// What one field holds, shared with its control.
#[derive(Clone)]
enum Slot {
    Text(Rc<RefCell<String>>),
    Check(Rc<Cell<bool>>),
    Pick(Rc<Cell<usize>>),
}

/// A dialog and what has been typed in it.
#[derive(Clone)]
pub struct OpenForm {
    pub form: &'static Form,
    initial: Vec<Entry>,
    slots: Vec<Slot>,
    /// Why the last OK was refused.
    error: Rc<RefCell<String>>,
    /// What the last search came to.
    pub(super) found: Rc<RefCell<Found>>,
    /// Which place in it was picked, and whether the list has to scroll to it.
    pub(super) place: Rc<Cell<usize>>,
    pub(super) reveal: Rc<Cell<bool>>,
    /// The field that cells picked on the grid go into: the last one that had the keyboard.
    target: Rc<Cell<Option<usize>>>,
    /// What it held before the range being picked was added.
    before: Rc<RefCell<String>>,
}

impl OpenForm {
    pub fn new(form: &'static Form, params: &Json) -> Self {
        let initial = form.entries(params);
        let slots = initial
            .iter()
            .map(|entry| match entry {
                Entry::Text(text) => Slot::Text(Rc::new(RefCell::new(text.clone()))),
                Entry::Check(on) => Slot::Check(Rc::new(Cell::new(*on))),
                Entry::Pick(i) => Slot::Pick(Rc::new(Cell::new(*i))),
            })
            .collect();
        Self {
            form,
            initial,
            slots,
            error: Rc::default(),
            found: Rc::default(),
            place: Rc::default(),
            reveal: Rc::default(),
            target: Rc::new(Cell::new(form.fields.iter().position(Field::takes_cells))),
            before: Rc::default(),
        }
    }

    fn entries(&self) -> Vec<Entry> {
        self.slots
            .iter()
            .map(|slot| match slot {
                Slot::Text(text) => Entry::Text(text.borrow().clone()),
                Slot::Check(on) => Entry::Check(on.get()),
                Slot::Pick(i) => Entry::Pick(i.get()),
            })
            .collect()
    }

    /// Puts an address in the field that takes cells. `there` is its sheet, said when the cells
    /// are `elsewhere` or the field takes ranges from several.
    pub fn put_cells(&self, address: &str, there: &str, elsewhere: bool, begins: bool) {
        let Some(index) = self.target.get() else {
            return;
        };
        let (field, Slot::Text(text)) = (&self.form.fields[index], &self.slots[index]) else {
            return;
        };
        let mut text = text.borrow_mut();
        *text = if matches!(field.kind, Kind::Ranges) {
            if begins {
                *self.before.borrow_mut() = match text.trim().trim_end_matches(',') {
                    "" => String::new(),
                    some => format!("{some}, "),
                };
            }
            format!("{}{there}{address}", self.before.borrow())
        } else if elsewhere {
            format!("{there}{address}")
        } else {
            address.into()
        };
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    /// Runs one of the form's other buttons.
    fn act(&self, book: &SharedBook, act: Find) {
        let mut book = book.borrow_mut();
        let found = self
            .form
            .params(&self.entries(), &self.initial)
            .and_then(|params| act(&mut book, &params));
        self.place.set(0);
        self.reveal.set(true);
        match found {
            Ok(found) => {
                self.refuse(String::new());
                *self.found.borrow_mut() = found;
            }
            Err(why) => {
                *self.found.borrow_mut() = Found::default();
                self.refuse(why);
            }
        }
    }

    /// Goes to a place that was found.
    pub(super) fn visit(&self, book: &SharedBook, index: usize) {
        let place = self.found.borrow().places.get(index).cloned();
        let Some((place, _)) = place else { return };
        self.place.set(index);
        self.reveal.set(true);
        let mut book = book.borrow_mut();
        if let Err(why) = book.ask("edit.goTo", serde_json::json!({"reference": place})) {
            self.refuse(why);
        }
        book.reveal = true;
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    /// Sends the command, and closes the dialog when it was accepted.
    pub fn accept(&self, book: &SharedBook) {
        let mut book = book.borrow_mut();
        let params = match self.form.params(&self.entries(), &self.initial) {
            Ok(params) => params,
            Err(why) => return self.refuse(why),
        };
        let version = book.dialog_version;
        // What was picked is in the fields; the command is about what was selected before.
        let home = book.home.is_some();
        book.go_home();
        let Invoke { id, params } = Invoke::new(self.form.command, params);
        match book.run(&id, params) {
            None => {
                let why = book.message.take().unwrap_or_default();
                if home {
                    book.home = Some((book.key(), book.selection()));
                }
                self.refuse(why);
            }
            Some(result) => {
                // Finding nothing is an answer, not an error, so the engine reports it as one.
                if self.form.stays {
                    let missed = result.get("found") == Some(&Json::Bool(false))
                        || result.get("cell").is_some_and(Json::is_null);
                    self.refuse(if missed {
                        "It was not found.".into()
                    } else {
                        String::new()
                    });
                    book.reveal = true;
                } else if book.dialog_version == version {
                    book.close_dialog();
                }
            }
        }
    }

    fn refuse(&self, why: String) {
        *self.error.borrow_mut() = why;
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }
}

/// `accept` is what Enter does: a text field takes that key before the dialog's button can.
fn control(
    font: &Arc<Font>,
    field: &Field,
    slot: &Slot,
    first: bool,
    mut accept: impl FnMut() + 'static,
) -> Box<dyn Widget> {
    let (kind, label) = (field.kind, field.label);
    match (kind, slot) {
        (_, Slot::Text(text)) => {
            let mut field = TextField::new(Arc::clone(font))
                .with_font_size(TEXT_SIZE)
                .with_text_cell(Rc::clone(text))
                .with_autocorrect(false)
                .with_select_all_on_focus(true)
                .with_password_mode(matches!(kind, Kind::Password))
                .on_enter(move |_| accept())
                .with_h_anchor(HAnchor::STRETCH);
            if first {
                field = field.with_focus_id(FIRST_FIELD);
            }
            Box::new(field.with_name(label))
        }
        (Kind::Choice(options), Slot::Pick(picked)) => {
            let labels = options.iter().map(|(label, _)| *label).collect();
            Box::new(
                ComboBox::new(labels, picked.get(), Arc::clone(font))
                    .with_font_size(TEXT_SIZE)
                    .with_selected_cell(Rc::clone(picked))
                    .with_h_anchor(HAnchor::STRETCH)
                    .with_name(label),
            )
        }
        _ => Box::new(SizedBox::fixed(0.0, 0.0)),
    }
}

/// The dialog's widgets, and the room they take.
pub(super) fn content(
    book: &SharedBook,
    font: &Arc<Font>,
    open: &OpenForm,
) -> (Box<dyn Widget>, Size) {
    let form = open.form;
    let mut rows = FlexColumn::new()
        .with_gap(8.0)
        .with_h_anchor(HAnchor::STRETCH);
    let mut height = form.fields.len() as f64 * ROW + 150.0;
    if !form.note.is_empty() {
        rows = rows.add(Box::new(
            Label::new(form.note, Arc::clone(font))
                .with_font_size(TEXT_SIZE)
                .with_dim(true)
                .with_wrap(true),
        ));
        height += 18.0 * (form.note.len() / 62 + 1) as f64;
    }
    let mut first = true;
    for (index, (field, slot)) in form.fields.iter().zip(&open.slots).enumerate() {
        if let Slot::Check(on) = slot {
            rows = rows.add(Box::new(
                Checkbox::new(field.label, Arc::clone(font), on.get())
                    .with_font_size(TEXT_SIZE)
                    .with_state_cell(Rc::clone(on))
                    .with_name(field.label),
            ));
            continue;
        }
        let takes_keys = first && matches!(slot, Slot::Text(_));
        first &= !takes_keys;
        let (enter, to) = (open.clone(), Rc::clone(book));
        let enter = move || enter.accept(&to);
        rows = rows.add(Box::new(
            FlexRow::new()
                .with_gap(8.0)
                .with_h_anchor(HAnchor::STRETCH)
                .add(Box::new(
                    Label::new(field.label, Arc::clone(font))
                        .with_font_size(TEXT_SIZE)
                        .with_min_size(Size::new(LABEL_WIDTH, 0.0))
                        .with_max_size(Size::new(LABEL_WIDTH, f64::MAX))
                        .with_v_anchor(VAnchor::CENTER),
                ))
                .add_flex(
                    Box::new(Watch {
                        bounds: Rect::default(),
                        children: vec![control(font, field, slot, takes_keys, enter)],
                        index: field.takes_cells().then_some(index),
                        target: Rc::clone(&open.target),
                    }),
                    1.0,
                ),
        ));
    }
    if !first {
        agg_gui::focus::request_focus(FIRST_FIELD);
    }

    let (error, shown) = (Rc::clone(&open.error), Rc::clone(&open.error));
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
                Label::new(shown.borrow().clone(), Arc::clone(&error_font))
                    .with_font_size(TEXT_SIZE)
                    .with_color(crate::strips::ERROR)
                    .with_wrap(true),
            )
        },
    )
    .with_h_anchor(HAnchor::STRETCH);

    let mut body = FlexColumn::new()
        .with_gap(6.0)
        .with_h_anchor(HAnchor::STRETCH);
    if form.more.is_empty() {
        body = body.add_flex(Box::new(ScrollView::new(Box::new(rows))), 1.0);
    } else {
        body = body
            .add(Box::new(rows))
            .add_flex(places::list(book, font, open), 1.0);
        height += 110.0;
    }
    let body = body.add(Box::new(error));
    let (accept, to) = (open.clone(), Rc::clone(book));
    let mut buttons = vec![main_button(font, form.ok, move || accept.accept(&to))];
    for (label, act) in form.more {
        let (open, to) = (open.clone(), Rc::clone(book));
        buttons.push(plain_button(font, label, move || open.act(&to, *act)));
    }
    let close = if form.stays { "Close" } else { "Cancel" };
    buttons.push(cancel_button(book, font, close));
    // In a window the title is in its bar.
    let title = if form.floats() { "" } else { form.title };
    let wide = if form.more.len() > 1 {
        540.0
    } else {
        super::WIDTH
    };
    (
        frame(font, title, Box::new(body), buttons),
        Size::new(wide, height.min(620.0)),
    )
}

/// Around a field, noticing that it got the keyboard.
struct Watch {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    /// The field's place in the form, when it takes cells.
    index: Option<usize>,
    target: Rc<Cell<Option<usize>>>,
}

impl Widget for Watch {
    fn type_name(&self) -> &'static str {
        "Watch"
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
    fn layout(&mut self, available: Size) -> Size {
        let size = self.children[0].layout(available);
        self.children[0].set_bounds(Rect::new(0.0, 0.0, size.width, size.height));
        size
    }
    fn paint(&mut self, _ctx: &mut dyn DrawCtx) {}
    fn preview_event(&mut self, event: &Event) -> EventResult {
        if matches!(event, Event::FocusGained) && self.index.is_some() {
            self.target.set(self.index);
        }
        EventResult::Ignored
    }
    fn on_event(&mut self, _event: &Event) -> EventResult {
        EventResult::Ignored
    }
}
