//! The open workbook: GridCraft's `Session` plus what the interface shares between widgets (the
//! message line, the text being typed, the open dialog). Edits go through engine commands, so undo,
//! recalculation and sheet protection are the engine's.
//!
//! [`Book::invoke`] is the one way a person's command reaches the engine: it asks for what the
//! command needs, runs it, and answers whatever the engine asks of an interface.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use gridcraft_engine::core::{CellRef, RangeRef, Value};
use gridcraft_engine::model::{Sheet, Workbook};
use gridcraft_engine::{DocState, EngineError, Selection, Session, UiRequest, display, selection};
use serde_json::{Value as Json, json};

use crate::commands::{Invoke, Reach, again, reach};
use crate::dialogs::{Dialog, OpenForm, OpenFunctions, OpenManager};
use crate::files::FileAsk;
use crate::objects::ink::Edge;

pub type SharedBook = Rc<RefCell<Book>>;

/// Identifies what the grid shows: it changes with every edit, and on a switch of workbook or
/// sheet. Anything derived from cells is cached under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SheetKey {
    pub doc: u64,
    /// The window on the workbook, each of which has a place of its own in the sheet.
    pub window: u64,
    pub revision: u64,
    pub sheet: usize,
}

pub struct Book {
    pub session: Session,
    /// What the last refused command said, until the next one succeeds.
    pub message: Option<String>,
    /// The text of the open cell editor, which the formula strip shows as it is typed.
    pub draft: Option<Rc<RefCell<agg_gui::TextEditState>>>,
    /// Commands picked outside the grid. The grid runs them, after entering what is being typed.
    pub pending: VecDeque<Invoke>,
    /// The engine asked for the active cell to be edited, holding this text or else its own.
    pub edit_request: Option<Option<String>>,
    /// Where the caret goes in that editor; at the end unless said.
    pub edit_caret: Option<usize>,
    /// The formula bar asks for the open editor to be entered (`true`) or given up.
    pub finish_edit: Option<bool>,
    /// What was selected before cells were picked for the open dialog.
    pub(crate) home: Option<(SheetKey, Selection)>,
    /// The next cells selected take the formats that were picked up.
    pub painting: bool,
    /// The active cell was moved from outside the grid, which is to scroll to it.
    pub reveal: bool,
    /// The dialog that is open.
    pub dialog: Option<Dialog>,
    /// Changes whenever `dialog` is replaced, so that its widgets are built again.
    pub dialog_version: u64,
    /// A file the desktop shell is asked to have picked.
    pub file_ask: Option<FileAsk>,
    /// Web addresses the desktop shell is asked to open.
    pub open_urls: Vec<String>,
    /// The columns of the PivotTable whose field list is open.
    pub(crate) pivot_fields: Vec<String>,
    /// The rows of the open list, when the engine keeps it.
    pub(crate) listed: Vec<crate::dialogs::lists::Entry>,
    /// Files the desktop shell is asked to show in the program they are for.
    pub open_files: Vec<std::path::PathBuf>,
    /// The list to go back to when the open dialog closes.
    pub(crate) under: Option<OpenManager>,
    /// The macro whose steps are listed.
    pub(crate) steps_of: Option<String>,
    /// How many minutes the clock here is ahead of UTC, which is what the engine counts in.
    /// The shell knows; without one it is none.
    pub local_minutes: fn() -> i32,
    /// The sheet and cell the open editor is for.
    pub(crate) draft_cell: Option<(usize, CellRef)>,
    /// What was being typed before a dialog about it opened, to go back to.
    pub(crate) resume: Option<String>,
    /// How far each sheet is scrolled, by workbook and sheet: its first cell in view.
    pub(crate) tops: HashMap<(u64, u64), CellRef>,
    /// The cells whose marks were taken off, by workbook and sheet.
    pub(crate) ignored: Vec<(u64, usize, RangeRef)>,
    /// The active cell's row is tinted.
    pub row_light: bool,
    /// The formula bar shows several lines.
    pub tall_bar: bool,
    /// The button that stays after a fill or a paste.
    pub(crate) offer: Option<crate::offer::Offer>,
    /// The circles around values that break a rule.
    pub circles: Option<crate::validity::Circles>,
    /// The arrows of traced formulas.
    pub arrows: Vec<crate::trace::Arrow>,
    /// What moving about does to the selection.
    pub selecting: crate::grid::modes::Selecting,
    /// The cells on the clipboard are shown as copied.
    pub(crate) copying: bool,
    pub(crate) picturing: std::cell::Cell<Option<gridcraft_engine::model::ObjRef>>,
    /// What copying them put on the system's clipboard.
    pub(crate) copied_text: String,
    /// The last change of format or of rows and columns, for doing it again.
    pub(crate) last: Option<Invoke>,
    /// The room the grid has for cells.
    pub(crate) room: (f64, f64),
    /// The chart, picture or shape that is selected, if one is; see [`Book::object`].
    pub(crate) object: Option<gridcraft_engine::model::ObjRef>,
    /// How a drag over cells draws borders, when it does.
    pub(crate) border_tool: Option<Edge>,
    /// Those selected along with it.
    pub(crate) others: Vec<gridcraft_engine::model::ObjRef>,
    /// The person chose to leave, and nothing is left to save.
    pub quit: bool,
    pub(crate) kept: crate::files::Kept,
    /// The answer about the copies a crash left: whether they were opened.
    pub recovered: Option<bool>,
    /// Light, dark, or as the system is.
    pub appearance: agg_gui::ThemePreference,
    /// The files opened or saved lately, the last one first.
    pub recent: Vec<String>,
}

impl Default for Book {
    fn default() -> Self {
        Self::new()
    }
}

impl Book {
    /// An empty workbook.
    pub fn new() -> Self {
        let mut session = Session::new();
        session.new_workbook();
        Self {
            session,
            message: None,
            draft: None,
            selecting: Default::default(),
            last: None,
            copying: false,
            picturing: Default::default(),
            copied_text: String::new(),
            pending: VecDeque::new(),
            edit_request: None,
            edit_caret: None,
            finish_edit: None,
            painting: false,
            home: None,
            reveal: false,
            dialog: None,
            dialog_version: 0,
            under: None,
            steps_of: None,
            object: None,
            others: Vec::new(),
            border_tool: None,
            arrows: Vec::new(),
            circles: None,
            offer: None,
            tall_bar: false,
            local_minutes: || 0,
            draft_cell: None,
            resume: None,
            tops: HashMap::new(),
            ignored: Vec::new(),
            row_light: false,
            room: (800.0, 600.0),
            file_ask: None,
            open_urls: Vec::new(),
            open_files: Vec::new(),
            pivot_fields: Vec::new(),
            listed: Vec::new(),
            quit: false,
            kept: Default::default(),
            recovered: None,
            appearance: agg_gui::ThemePreference::Light,
            recent: Vec::new(),
        }
    }

    /// One of the engine's built-in samples: `sales`, `budget` or `grades`.
    pub fn sample(name: &str) -> Option<Self> {
        let workbook = gridcraft_engine::sample::build(name)?;
        let mut book = Self::new();
        book.session.close_document(0);
        book.session.add_document(DocState::new(
            workbook,
            None,
            gridcraft_engine::sample::title(name),
            gridcraft_engine::Trust::Local,
        ));
        Some(book)
    }

    /// A made-up sheet of `rows` rows by 20 columns of text, numbers and dates, for measuring.
    pub fn large(rows: u32) -> Self {
        let mut workbook = Workbook::new();
        if let Some(sheet) = workbook.sheet_mut(0) {
            for row in 0..rows.min(gridcraft_engine::core::MAX_ROWS) {
                for col in 0..20 {
                    let value = match col % 4 {
                        0 => Value::Text(format!("Item {}", (row * 7 + col) % 9973).into()),
                        1 => Value::Number(f64::from(row * 31 + col) / 8.0),
                        2 => Value::Number(f64::from(row % 1000)),
                        _ => Value::Text(
                            ["North", "South", "East", "West"][(row % 4) as usize].into(),
                        ),
                    };
                    sheet.set_value(CellRef::new(row, col), value);
                }
            }
        }
        let mut book = Self::new();
        book.session.close_document(0);
        book.session.add_document(DocState::new(
            workbook,
            None,
            format!("{rows} rows"),
            gridcraft_engine::Trust::Local,
        ));
        book
    }

    /// Runs an engine command, keeping a refusal as the message to show, and answers what the
    /// engine asks of the interface while it runs.
    pub fn run(&mut self, id: &str, params: Json) -> Option<Json> {
        let again = again::repeats(id).then(|| params.clone());
        let before = self.key();
        let cells = self.object.is_some().then(|| self.selection());
        let result = self.session.run(id, params);
        self.note_change(id, before);
        if cells.is_some_and(|c| id == "selection.set" || c != self.selection()) {
            // It went to cells, so the keyboard is theirs and not the chart's.
            self.select_object(None);
        }
        if let (Some(params), Ok(_)) = (again, &result) {
            self.last = Some(again::on_selection(id, params));
        }
        let result = match result {
            Ok(result) => {
                self.message = None;
                Some(result)
            }
            Err(message) => {
                self.message = Some(message);
                None
            }
        };
        for request in self.session.take_ui_requests() {
            self.answer(request);
        }
        result
    }

    /// Runs a command for a dialog, which shows a refusal itself.
    pub fn ask(&mut self, id: &str, params: Json) -> Result<Json, String> {
        self.run(id, params)
            .ok_or_else(|| self.message.take().unwrap_or_default())
    }

    /// Runs several commands as one step to undo; if one is refused none of them is kept.
    pub fn ask_together(&mut self, label: &str, steps: &[(&str, Json)]) -> Result<Json, String> {
        let before = self.key();
        let result = self.session.grouped(label, |session| {
            let mut last = Json::Null;
            for (id, params) in steps {
                last = session.execute(id, params.clone())?;
            }
            Ok(last)
        });
        self.note_change(steps.first().map_or("", |s| s.0), before);
        for request in self.session.take_ui_requests() {
            self.answer(request);
        }
        result.map_err(|e| e.to_string())
    }

    /// The form that is open beside the grid, leaving it in use.
    pub fn floating(&self) -> Option<&OpenForm> {
        match &self.dialog {
            Some(Dialog::Form(open)) if open.form.floats() => Some(open),
            _ => None,
        }
    }

    /// Whether cells selected on the grid go into a field of the open dialog.
    pub fn picks(&self) -> bool {
        self.floating().is_some_and(|open| open.form.takes_cells())
    }

    /// Puts the selection in the dialog's field. `begins` with the press that starts it.
    pub fn pick(&self, begins: bool) {
        let Some(open) = self.floating() else { return };
        let sheet = self.sheet().map(|s| &s.name);
        let selection = self.selection();
        let range = selection.current();
        // A merged cell is one cell.
        let one = self.sheet().and_then(|s| s.merge_at(range.start)) == Some(range);
        let address = if one { range.start.a1() } else { range.a1() };
        let there = sheet.map_or_else(String::new, |name| {
            gridcraft_engine::core::quote_sheet(name) + "!"
        });
        let elsewhere = self
            .home
            .as_ref()
            .is_some_and(|(key, _)| (key.doc, key.sheet) != (self.key().doc, self.key().sheet));
        open.put_cells(&address, &there, elsewhere, begins);
    }

    /// Selects again what was selected before cells were picked for a dialog.
    pub(crate) fn go_home(&mut self) {
        let Some((key, selection)) = self.home.take() else {
            return;
        };
        if self.key().doc != key.doc {
            return;
        }
        if self.key().sheet != key.sheet {
            let message = self.message.take();
            self.run("sheet.activate", json!({"sheet": key.sheet}));
            self.message = message;
        }
        self.select(selection);
    }

    /// Has the grid run a command at the next layout, once it has entered what is being typed.
    pub fn queue(&mut self, invoke: Invoke) {
        self.pending.push_back(invoke);
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    /// Carries out a command a person picked. One that needs to know more opens its dialog.
    pub fn invoke(&mut self, invoke: Invoke) {
        let Invoke { id, mut params } = invoke.wrapping();
        if let Some(spec) = gridcraft_engine::find_command(&id)
            && let Err(why) = (spec.enabled)(&self.session)
        {
            self.message = Some(why);
            return;
        }
        if self.settings_command(&id, &params)
            || self.file_command(&id, &params)
            || self.clipboard_command(&id, &params)
        {
            return;
        }
        let nothing_given = params.as_object().is_none_or(serde_json::Map::is_empty);
        if id == "formulas.autoSum" && params.get("enter").is_none() {
            // One cell's guess is shown first, to be corrected or entered.
            params["enter"] = json!(false);
        }
        if id == "formulas.insertFunction" && nothing_given && self.edit_arguments() {
            return;
        }
        self.about_object(&id, &mut params);
        match reach(&id) {
            _ if id == "macro.record" && nothing_given && self.session.is_recording() => {
                self.run(&id, json!({"stop": true}));
            }
            Some(Reach::Ask(form)) if nothing_given => {
                let form = match id.as_str() {
                    "control.format" => crate::commands::forms_objects::format_control(self),
                    _ => form,
                };
                self.open_form(form);
            }
            Some(Reach::Manage(things)) if nothing_given => {
                self.show(Dialog::Manager(OpenManager::new(things)));
            }
            Some(Reach::Gallery(styles)) if nothing_given => self.open_gallery(&id, styles),
            Some(Reach::Functions(category)) => {
                let recent = (category == crate::dialogs::functions::RECENT)
                    .then(|| self.run(&id, json!({})))
                    .flatten();
                let names = recent.as_ref().and_then(Json::as_array);
                let name = |n: &Json| n.as_str().or(n["name"].as_str()).map(str::to_string);
                let recent = names.into_iter().flatten().filter_map(name).collect();
                self.show(Dialog::Functions(OpenFunctions::of(category, recent)));
            }
            _ if id == "chart.addElement" && params.get("ask").is_some() => {
                let form = &crate::commands::forms_objects::TRENDLINE;
                self.open_form(form);
            }
            _ if id == "home.conditionalFormat" && params.get("new").is_some() => {
                let form = &crate::commands::forms_rules::NEW;
                self.open_form(form);
            }
            _ if id == "arrange.align"
                && params["ids"].as_array().is_none_or(|ids| ids.len() < 2) =>
            {
                self.message = Some(
                    "Select several objects of one kind first, the second and later with Shift."
                        .into(),
                );
            }
            // A workbook's last window is the workbook itself, which may have to be saved.
            _ if id == "window.close" && self.windows_here() < 2 => {
                self.invoke(Invoke::new("file.close", json!({})));
            }
            _ if id == "view.hideWindow" && self.shown_windows().len() < 2 => {
                self.message = Some("There is no other window to show in its place.".into());
            }
            _ if id == "home.drawBorder" && params.get("pick").is_some() => {
                self.run("draw.lasso", json!({}));
                self.border_tool = params["edge"].as_str().and_then(Edge::of);
            }
            _ if id == "pageLayout.background" && params.get("pick").is_some() => {
                self.file_ask = Some(crate::files::FileAsk::Import {
                    command: id,
                    params: json!({}),
                });
            }
            _ if id == "link.open" => self.open_link(params),
            _ if id == "control.press" => self.press_control(params),
            _ if id.starts_with("formulas.trace") || id == "formulas.removeArrows" => {
                self.trace(&id, params);
            }
            _ if id == "data.circleInvalid" => self.circle_invalid(),
            _ if id == "view.zoomToSelection" => {
                let (w, h) = self.room;
                self.run(&id, json!({"viewWidth": w, "viewHeight": h}));
                self.reveal = true;
            }
            Some(Reach::Show(title)) => {
                if let Some(result) = self.run(&id, params) {
                    self.show(Dialog::Notice {
                        title: title.to_string(),
                        text: crate::dialogs::describe(&result),
                    });
                }
            }
            _ if id == "range.move" => self.move_cells(params),
            _ if id == "edit.formatPainter" && nothing_given => {
                // Picking it again puts it down.
                self.painting = !self.painting && self.run(&id, params).is_some();
            }
            _ => {
                let made = self.run(&id, params);
                if id.starts_with("insert.")
                    && let Some(made) = made
                {
                    self.select_made(&made);
                }
            }
        }
    }

    /// Gives the selection the formats the format painter picked up.
    pub fn paint_formats(&mut self) {
        if std::mem::take(&mut self.painting) {
            let to = self.selection().current().a1();
            self.run("edit.formatPainter", json!({"apply": to}));
        }
    }

    /// Runs what a button on the sheet does. One that came in a file may have to be allowed first.
    fn press_control(&mut self, mut params: Json) {
        match self.session.execute("control.press", params.clone()) {
            Err(EngineError::Approve(text)) => {
                params["approve"] = json!(true);
                self.show(Dialog::Confirm {
                    text,
                    yes: "Run",
                    then: Invoke::new("control.press", params),
                });
            }
            Err(e) => self.message = Some(e.to_string()),
            Ok(_) => self.message = None,
        }
        for request in self.session.take_ui_requests() {
            self.answer(request);
        }
    }

    /// Follows a link. One that leaves the workbook first shows where it really goes, since the
    /// cell's text can say anything.
    fn open_link(&mut self, params: Json) {
        use gridcraft_engine::links::{LinkKind, cell_link, classify};
        if let Some(url) = params["confirmed"].as_str() {
            match self.session.open_confirmed_link(url) {
                Ok(_) => {
                    for request in self.session.take_ui_requests() {
                        self.answer(request);
                    }
                }
                Err(e) => self.message = Some(e.to_string()),
            }
            return;
        }
        let cell = params["cell"].as_str().and_then(CellRef::parse);
        let cell = cell.unwrap_or(self.selection().active);
        let link = self
            .workbook()
            .and_then(|wb| cell_link(wb, self.key().sheet, cell));
        match link.map(|l| classify(&l.target)) {
            Some(LinkKind::External(url)) => self.show(Dialog::Confirm {
                text: format!("Open this address outside Cellwell?\n\n{url}"),
                yes: "Open",
                then: Invoke::new("link.open", json!({"confirmed": url})),
            }),
            _ => {
                if self.run("link.open", json!({"cell": cell.a1()})).is_some() {
                    self.reveal = true;
                }
            }
        }
    }

    pub fn show(&mut self, dialog: Dialog) {
        self.go_home();
        if let Dialog::Manager(open) = &dialog {
            self.read_list(open.things);
        }
        self.dialog = Some(dialog);
        if self.picks() {
            self.home = Some((self.key(), self.selection()));
        }
        self.dialog_version += 1;
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    pub fn close_dialog(&mut self) {
        self.go_home();
        self.dialog = None;
        if let Some(text) = self.resume.take() {
            self.edit_request = Some(Some(text));
        }
        // A list whose entry was being changed comes back.
        if let Some(list) = self.under.take() {
            return self.show(Dialog::Manager(list));
        }
        self.stop_stepping();
        self.dialog_version += 1;
        // A dialog can have been open over a cell being typed in.
        agg_gui::focus::request_focus(match self.draft {
            Some(_) => crate::grid::EDITOR_FOCUS,
            None => crate::grid::GRID_FOCUS,
        });
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    /// Whether the cell editor stays open without the keyboard: the dialog that is open is about
    /// the formula in it.
    pub fn editor_waits(&self) -> bool {
        matches!(self.dialog, Some(Dialog::Functions(_) | Dialog::Manager(_)))
    }

    /// Whether a formula is being typed.
    pub fn typing_formula(&self) -> bool {
        self.draft
            .as_ref()
            .is_some_and(|d| crate::formula::is_formula(&d.borrow().text))
    }

    /// Whether a command is for the formula being typed.
    pub(crate) fn adds_to_formula(&self, id: &str) -> bool {
        self.typing_formula()
            && (id == "formulas.insertFunction"
                || matches!(
                    reach(id),
                    Some(
                        Reach::Functions(_) | Reach::Manage(crate::dialogs::manager::Things::Names)
                    )
                ))
    }

    /// Puts a function in the formula being typed, or starts one with it in the active cell.
    pub fn insert_function(&mut self, name: &str) {
        self.insert_text(&format!("{name}("));
    }

    /// Puts text in the formula being typed, or starts one with it in the active cell.
    pub fn insert_text(&mut self, call: &str) {
        if self.typing_formula()
            && let Some(draft) = &self.draft
        {
            let mut state = draft.borrow_mut();
            let at = state
                .selection_range()
                .unwrap_or((state.cursor, state.cursor));
            state.text.replace_range(at.0..at.1, call);
            let end = at.0 + call.len();
            (state.cursor, state.anchor) = (end, end);
            state.note_text_change();
        } else {
            self.edit_request = Some(Some(format!("={call}")));
        }
        self.close_dialog();
    }

    /// What the Name Box shows: the name of exactly what is selected, or the active cell.
    pub fn place_name(&self) -> String {
        let selection = self.selection();
        let named = || {
            let (wb, sheet) = (self.workbook()?, self.sheet()?);
            let [range] = selection.ranges.as_slice() else {
                return None;
            };
            let prefix = gridcraft_engine::core::quote_sheet(&sheet.name);
            let here = format!("{prefix}!{}", absolute(*range));
            wb.names
                .iter()
                .find(|n| !n.hidden && n.formula.eq_ignore_ascii_case(&here))
                .map(|n| n.name.clone())
        };
        named().unwrap_or_else(|| selection.active.a1())
    }

    /// Goes to what was typed in the Name Box, or names the selection with it. `false` when it
    /// is neither a place nor a name.
    pub fn go_to(&mut self, text: &str) -> bool {
        let text = text.trim();
        if text.is_empty() {
            return true;
        }
        let there = self
            .run("edit.goTo", json!({"reference": text, "record": true}))
            .is_some();
        if there {
            self.reveal = true;
            return true;
        }
        let sheet = self.sheet().map_or_else(String::new, |s| {
            gridcraft_engine::core::quote_sheet(&s.name)
        });
        let refers: Vec<String> = self
            .selection()
            .ranges
            .iter()
            .map(|r| format!("{sheet}!{}", absolute(*r)))
            .collect();
        self.run(
            "formulas.defineName",
            json!({"name": text, "refersTo": format!("={}", refers.join(","))}),
        )
        .is_some()
    }

    /// Does what the engine asks of an interface. What cannot be done is said, never dropped.
    fn answer(&mut self, request: UiRequest) {
        match request {
            UiRequest::Message(text) => self.show(Dialog::Notice {
                title: "Cellwell".into(),
                text,
            }),
            UiRequest::EditCell(text) => {
                self.edit_request = Some(text);
                agg_gui::animation::request_layout();
            }
            UiRequest::InsertName(name) => {
                self.edit_request = Some(Some(format!("={name}")));
                agg_gui::animation::request_layout();
            }
            UiRequest::OpenUrl(url) => self.open_urls.push(url),
            UiRequest::Dialog(name, params) => {
                if self.file_dialog(&name, &params) {
                    return;
                }
                if name == "insertFunction" {
                    return self.show(Dialog::Functions(OpenFunctions::default()));
                }
                if name == "newFormattingRule" {
                    return self
                        .invoke(Invoke::new("home.conditionalFormat", json!({"new": true})));
                }
                let command = match name.as_str() {
                    "sort" => "data.sort",
                    "formatCells" => "home.formatCells",
                    "defineName" => "formulas.defineName",
                    "dataValidation" => "data.validation",
                    "insertLink" => "insert.link",
                    "unhideSheet" => "sheet.unhide",
                    _ => "",
                };
                match reach(command) {
                    Some(Reach::Ask(form)) => {
                        let given = params.as_object().is_some_and(|p| !p.is_empty());
                        let initial = if given { params } else { (form.initial)(self) };
                        self.show(Dialog::Form(OpenForm::new(form, &initial)));
                    }
                    _ => {
                        self.message = Some(format!(
                            "Cellwell does not have the \u{201c}{name}\u{201d} dialog yet."
                        ));
                    }
                }
            }
        }
    }

    /// The block of filled cells around the active one, or the selection when it is larger than
    /// a cell: what a command about "this data" means.
    pub fn region_a1(&self) -> String {
        let chosen = self.selection();
        match self.sheet() {
            Some(sheet) if chosen.is_single_cell() => {
                selection::current_region(sheet, chosen.active).a1()
            }
            _ => chosen.a1(),
        }
    }

    pub fn doc(&self) -> Option<&DocState> {
        self.session.active()
    }

    pub fn workbook(&self) -> Option<&Workbook> {
        self.doc().map(|d| &*d.wb)
    }

    pub fn sheet(&self) -> Option<&Sheet> {
        self.workbook().and_then(Workbook::active)
    }

    pub fn key(&self) -> SheetKey {
        self.doc().map_or_else(SheetKey::default, |d| SheetKey {
            doc: d.uid,
            window: self.session.active_window().unwrap_or_default(),
            revision: d.revision,
            sheet: d.sheet_index(),
        })
    }

    pub fn selection(&self) -> Selection {
        self.doc().map(|d| d.selection.clone()).unwrap_or_default()
    }

    /// Replaces the selection, growing it over any merged cell it cuts.
    pub fn select(&mut self, mut selection: Selection) {
        self.object = None;
        if let Some(d) = self.session.active_mut() {
            if let Some(sheet) = d.wb.active() {
                selection.expand_merges(sheet);
            }
            d.selection = selection;
        }
    }

    /// Opens a form with what it holds at first.
    pub(crate) fn open_form(&mut self, form: &'static crate::commands::forms::Form) {
        let initial = (form.initial)(self);
        self.show(Dialog::Form(OpenForm::new(form, &initial)));
    }

    /// Zooms to the next ten percent.
    pub(crate) fn zoom_step(&mut self, up: bool) {
        let zoom = i64::from(self.sheet().map_or(100, |s| s.zoom));
        let to = if up { zoom / 10 + 1 } else { (zoom - 1) / 10 };
        let percent = (to * 10).clamp(10, 400);
        self.queue(Invoke::new("view.zoom", json!({"percent": percent})));
    }

    /// The text a cell shows.
    pub fn cell_text(&self, cell: CellRef) -> String {
        match (self.workbook(), self.sheet()) {
            (Some(wb), Some(sheet)) => display::cell_text(wb, sheet, cell),
            _ => String::new(),
        }
    }

    /// Selects one range with its first cell active.
    pub fn select_range(&mut self, range: RangeRef) {
        self.select(Selection::range(range));
    }
}

/// A range with its rows and columns fixed: `$A$1:$B$2`, `$A:$B`.
fn absolute(range: RangeRef) -> String {
    let a1 = range.a1();
    let mut out = String::new();
    let mut last = ':';
    for c in a1.chars() {
        let letter = |c: char| c.is_ascii_alphabetic();
        let starts = c != ':' && (last == ':' || letter(last) != letter(c));
        if starts {
            out.push('$');
        }
        out.push(c);
        last = c;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_is_fixed_in_every_part() {
        let fixed = |s: &str| absolute(RangeRef::parse(s).expect("a range"));
        assert_eq!(fixed("A1"), "$A$1");
        assert_eq!(fixed("B2:AC30"), "$B$2:$AC$30");
        assert_eq!(fixed("B:C"), "$B:$C");
        assert_eq!(fixed("2:3"), "$2:$3");
    }
}
