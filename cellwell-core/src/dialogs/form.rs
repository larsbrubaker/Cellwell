//! Draws a dialog described as data ([`Form`]): a label and a control for each field. OK sends
//! the command; when the engine refuses it the dialog stays open and says why.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{
    AccessExt, Checkbox, ComboBox, DrawCtx, Event, EventResult, FlexColumn, FlexRow, Font, HAnchor,
    Insets, Label, Rebuilder, Rect, ScrollView, Size, SizedBox, TabView, TextField, VAnchor,
    Widget,
};
use gridcraft_engine::model::{Color, Theme};
use serde_json::Value as Json;

use super::color_field::ColorField;
use super::{TEXT_SIZE, cancel_button, frame, main_button, places, plain_button};
use crate::book::SharedBook;
use crate::commands::forms::{Entry, Find};
use crate::commands::{Field, Form, Found, Kind};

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
    Color(Rc<Cell<Color>>),
    Given(Json),
    Nothing,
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
    /// The tab in front.
    page: Rc<Cell<usize>>,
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
                Entry::Color(color) => Slot::Color(Rc::new(Cell::new(*color))),
                Entry::Given(value) => Slot::Given(value.clone()),
                Entry::Nothing => Slot::Nothing,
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
            page: Rc::default(),
            target: Rc::new(Cell::new(form.fields.iter().position(Field::takes_cells))),
            before: Rc::default(),
        }
    }

    /// Why the last OK was refused; empty when it was not.
    pub fn refusal(&self) -> String {
        self.error.borrow().clone()
    }

    /// The parameters it would send now, or what is wrong with a field.
    pub fn params(&self) -> Result<Json, String> {
        self.form.params(&self.entries(), &self.initial)
    }

    /// Whether a field is there, with what is picked in the others.
    fn is_there(&self, index: usize) -> bool {
        self.form.is_there(index, |i| match &self.slots[i] {
            Slot::Pick(picked) => Some(picked.get()),
            _ => None,
        })
    }

    fn entries(&self) -> Vec<Entry> {
        self.slots
            .iter()
            .map(|slot| match slot {
                Slot::Text(text) => Entry::Text(text.borrow().clone()),
                Slot::Check(on) => Entry::Check(on.get()),
                Slot::Pick(i) => Entry::Pick(i.get()),
                Slot::Color(color) => Entry::Color(color.get()),
                Slot::Given(value) => Entry::Given(value.clone()),
                Slot::Nothing => Entry::Nothing,
            })
            .collect()
    }

    /// Puts an address in the field that takes cells. `there` is its sheet, said when the cells
    /// are `elsewhere` or the field takes ranges from several.
    pub fn put_cells(&self, address: &str, there: &str, elsewhere: bool, begins: bool) {
        // The field that had the keyboard last can be gone, with another choice made.
        let usable = |i: &usize| self.form.fields[*i].takes_cells() && self.is_there(*i);
        let last = self.target.get().filter(usable);
        let Some(index) = last.or_else(|| (0..self.slots.len()).find(usable)) else {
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
        let params = match self.params() {
            Ok(params) => params,
            Err(why) => return self.refuse(why),
        };
        let version = book.dialog_version;
        // What was picked is in the fields; the command is about what was selected before.
        let home = book.home.is_some();
        book.go_home();
        let done = match self.form.run {
            Some(run) => run(&mut book, params),
            None => book.ask(self.form.command, params),
        };
        match done {
            Err(why) => {
                if home {
                    book.home = Some((book.key(), book.selection()));
                }
                self.refuse(why);
            }
            Ok(result) => {
                if self.form.command.starts_with("insert.") {
                    book.select_made(&result);
                }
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

/// `accept` and `cancel` are what Enter and Escape do: a text field takes those keys before the
/// dialog's buttons can.
fn control(
    font: &Arc<Font>,
    field: &Field,
    slot: &Slot,
    theme: &Theme,
    first: bool,
    (mut accept, cancel): (impl FnMut() + 'static, impl Fn() + 'static),
) -> Box<dyn Widget> {
    let (kind, label) = (field.kind, field.label);
    match (kind, slot) {
        (Kind::Color(none), Slot::Color(color)) => {
            let color = Rc::clone(color);
            Box::new(ColorField::new(
                label,
                none,
                color,
                theme.clone(),
                Arc::clone(font),
            ))
        }
        (_, Slot::Text(text)) => {
            let (typed, picks) = (Rc::clone(text), field.takes_cells());
            let mut field = TextField::new(Arc::clone(font))
                .with_font_size(TEXT_SIZE)
                .with_text_cell(Rc::clone(text))
                .with_autocorrect(false)
                .with_select_all_on_focus(true)
                .with_password_mode(matches!(kind, Kind::Password))
                .on_enter(move |_| accept())
                // One press closes the dialog, though the field opens with its text selected,
                // which by itself would only be let go.
                .with_key_intercept(move |key, _| {
                    // From A1 to $A$1 and on, as in a formula.
                    if *key == agg_gui::Key::F(4) && picks {
                        turn_anchors(&mut typed.borrow_mut());
                        agg_gui::animation::request_layout();
                        agg_gui::animation::request_draw();
                        return true;
                    }
                    let cancels = *key == agg_gui::Key::Escape;
                    if cancels {
                        cancel();
                    }
                    cancels
                })
                .with_h_anchor(HAnchor::STRETCH);
            if first {
                field = field.with_focus_id(FIRST_FIELD);
            }
            let field = Box::new(field.with_name(label).with_access_name(label));
            let Kind::Usual(usual) = kind else {
                return field;
            };
            let names = usual.iter().map(|(name, _)| *name).collect();
            let text = Rc::clone(text);
            let list = ComboBox::new(names, 0, Arc::clone(font))
                .with_font_size(TEXT_SIZE)
                .with_no_selection("Choose")
                .with_max_size(Size::new(110.0, f64::MAX))
                .with_min_size(Size::new(110.0, 0.0))
                .with_v_anchor(VAnchor::CENTER)
                .on_change(move |i| {
                    usual[i].1.clone_into(&mut text.borrow_mut());
                    agg_gui::animation::request_layout();
                })
                .with_name(format!("Usual: {label}"))
                .with_access_name(format!("Usual: {label}"));
            Box::new(
                FlexRow::new()
                    .with_gap(6.0)
                    .with_h_anchor(HAnchor::STRETCH)
                    .add_flex(field, 1.0)
                    .add(Box::new(list)),
            )
        }
        (Kind::Choice(options), Slot::Pick(picked)) => {
            let labels = options.iter().map(|(label, _)| *label).collect();
            Box::new(
                ComboBox::new(labels, picked.get(), Arc::clone(font))
                    .with_font_size(TEXT_SIZE)
                    .with_selected_cell(Rc::clone(picked))
                    .with_h_anchor(HAnchor::STRETCH)
                    .with_name(label)
                    .with_access_name(label),
            )
        }
        _ => Box::new(SizedBox::fixed(0.0, 0.0)),
    }
}

/// Gives the last reference in a field its next kind of address.
fn turn_anchors(text: &mut String) {
    let formula = format!("={text}");
    if let Some((at, with)) = crate::formula::cycle_anchors(&formula, formula.len()) {
        text.replace_range(at.start - 1..at.end - 1, &with);
    }
}

/// A field's name with its control beside it.
fn row(font: &Arc<Font>, field: &Field, control: Box<dyn Widget>) -> Box<dyn Widget> {
    Box::new(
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
            .add_flex(control, 1.0),
    )
}

/// Text that follows what is in the other fields.
fn worked_out(
    book: &SharedBook,
    font: &Arc<Font>,
    open: &OpenForm,
    shown: fn(&crate::Book, &Json) -> String,
) -> Box<dyn Widget> {
    let (version, open, book) = (open.clone(), open.clone(), Rc::clone(book));
    let font = Arc::clone(font);
    Box::new(
        Rebuilder::new(
            move || {
                use std::hash::{DefaultHasher, Hash, Hasher};
                let mut hash = DefaultHasher::new();
                format!("{:?}", version.entries()).hash(&mut hash);
                version.target.get().hash(&mut hash);
                hash.finish()
            },
            move || {
                let params = open.params();
                let text = params.map(|mut p| {
                    // What is shown can be about the field being filled in.
                    if let Some(p) = p.as_object_mut() {
                        p.insert("focus".into(), open.target.get().into());
                    }
                    shown(&book.borrow(), &p)
                });
                Box::new(
                    Label::new(text.unwrap_or_default(), Arc::clone(&font))
                        .with_font_size(TEXT_SIZE)
                        .with_wrap(true),
                )
            },
        )
        .with_h_anchor(HAnchor::STRETCH),
    )
}

/// Adds the rows of some of the form's fields. The first text field takes the keyboard.
fn rows_for(
    book: &SharedBook,
    font: &Arc<Font>,
    open: &OpenForm,
    theme: &Theme,
    fields: std::ops::Range<usize>,
    mut rows: FlexColumn,
    first: &mut bool,
) -> FlexColumn {
    let form = open.form;
    for index in fields {
        let (field, slot) = (&form.fields[index], &open.slots[index]);
        let sometimes = |row: Box<dyn Widget>| -> Box<dyn Widget> {
            if field.when.is_none() {
                return row;
            }
            Box::new(Sometimes {
                bounds: Rect::default(),
                children: vec![row],
                open: open.clone(),
                index,
            })
        };
        if matches!(field.kind, Kind::Given) {
            continue;
        }
        if let Slot::Check(on) = slot {
            rows = rows.add(sometimes(Box::new(
                Checkbox::new(field.label, Arc::clone(font), on.get())
                    .with_font_size(TEXT_SIZE)
                    .with_state_cell(Rc::clone(on))
                    .with_name(field.label)
                    .with_access_name(field.label),
            )));
            continue;
        }
        if let Kind::Shown(shown) = field.kind {
            let shown = worked_out(book, font, open, shown);
            rows = rows.add(sometimes(row(font, field, shown)));
            continue;
        }
        let takes_keys = *first && matches!(slot, Slot::Text(_));
        *first &= !takes_keys;
        let (enter, to) = (open.clone(), Rc::clone(book));
        let enter = move || enter.accept(&to);
        let closes = Rc::clone(book);
        let cancel = move || closes.borrow_mut().close_dialog();
        let watch = Watch {
            bounds: Rect::default(),
            children: vec![control(
                font,
                field,
                slot,
                theme,
                takes_keys,
                (enter, cancel),
            )],
            index: field.takes_cells().then_some(index),
            target: Rc::clone(&open.target),
        };
        rows = rows.add(sometimes(row(font, field, Box::new(watch))));
    }
    rows
}

/// The dialog's widgets, and the room they take.
pub(super) fn content(
    book: &SharedBook,
    font: &Arc<Font>,
    open: &OpenForm,
) -> (Box<dyn Widget>, Size) {
    let form = open.form;
    // On tabs, the tallest one's.
    let most = form.pages.iter().map(|p| p.1).max();
    let tabs = if most.is_some() { 44.0 } else { 0.0 };
    let mut height = most.unwrap_or_else(|| form.most_fields()) as f64 * ROW + 150.0 + tabs;
    let theme = book
        .try_borrow()
        .ok()
        .and_then(|b| Some(b.workbook()?.theme.clone()));
    let theme = theme.unwrap_or_default();
    let mut first = true;
    let mut fields: Box<dyn Widget> = if form.pages.is_empty() {
        let mut rows = FlexColumn::new()
            .with_gap(8.0)
            .with_h_anchor(HAnchor::STRETCH);
        if !form.note.is_empty() {
            rows = rows.add(Box::new(
                Label::new(form.note, Arc::clone(font))
                    .with_font_size(TEXT_SIZE)
                    .with_dim(true)
                    .with_wrap(true),
            ));
            height += 18.0 * (form.note.len() / 62 + 1) as f64;
        }
        let all = 0..form.fields.len();
        Box::new(rows_for(book, font, open, &theme, all, rows, &mut first))
    } else {
        let mut view = TabView::new(Arc::clone(font))
            .with_font_size(TEXT_SIZE)
            .with_tab_bar_height(32.0)
            .with_active_tab_cell(Rc::clone(&open.page));
        let mut from = 0;
        for (name, count) in form.pages {
            let rows = FlexColumn::new()
                .with_gap(8.0)
                .with_inner_padding(Insets::from_sides(0.0, 0.0, 12.0, 0.0))
                .with_h_anchor(HAnchor::STRETCH);
            let some = from..from + count;
            let rows = rows_for(book, font, open, &theme, some, rows, &mut first);
            view = view.add_tab(*name, Box::new(ScrollView::new(Box::new(rows))));
            from += count;
        }
        Box::new(view)
    };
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
                    .with_color(crate::strips::ERROR.now())
                    .with_wrap(true),
            )
        },
    )
    .with_h_anchor(HAnchor::STRETCH);

    let mut body = FlexColumn::new()
        .with_gap(6.0)
        .with_h_anchor(HAnchor::STRETCH);
    if form.more.is_empty() {
        if form.pages.is_empty() {
            fields = Box::new(ScrollView::new(fields));
        }
        body = body.add_flex(fields, 1.0);
    } else {
        body = body
            .add(fields)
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

/// A row that is only there for some of another field's choices.
struct Sometimes {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    open: OpenForm,
    index: usize,
}

impl Widget for Sometimes {
    fn type_name(&self) -> &'static str {
        "Sometimes"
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
    fn h_anchor(&self) -> HAnchor {
        HAnchor::STRETCH
    }
    fn is_visible(&self) -> bool {
        self.open.is_there(self.index)
    }
    fn layout(&mut self, available: Size) -> Size {
        if !self.is_visible() {
            return Size::new(0.0, 0.0);
        }
        let size = self.children[0].layout(available);
        self.children[0].set_bounds(Rect::new(0.0, 0.0, size.width, size.height));
        size
    }
    fn paint(&mut self, _ctx: &mut dyn DrawCtx) {}
    fn on_event(&mut self, _event: &Event) -> EventResult {
        EventResult::Ignored
    }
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
            agg_gui::animation::request_layout();
        }
        EventResult::Ignored
    }
    fn on_event(&mut self, _event: &Event) -> EventResult {
        EventResult::Ignored
    }
}
