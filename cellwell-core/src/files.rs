//! Opening, saving and closing. The engine reads and writes the files; this decides when to ask
//! first: for a file name, about unsaved changes, and before a file made by another program is
//! replaced.
//!
//! The system's file windows belong to the desktop shell. [`Book::file_ask`] says which one is
//! wanted, and the shell answers with [`Book::file_picked`].

use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;

use gridcraft_engine::cmd::file::save_losses;
use serde_json::{Value as Json, json};

use crate::Book;
use crate::commands::forms_lists as lists;
use crate::dialogs::Dialog;
use crate::plain_text::{Form, is_plain, left_out};
use gridcraft_engine::core::Value;
use gridcraft_engine::io;
use gridcraft_engine::model::{Cell, Workbook};

/// The extensions of the copies kept in case of a crash.
pub const COPIES: [&str; 2] = ["xlsx", "json"];

/// A workbook as the bytes of such a copy, and its extension. An Excel file is a fiftieth of the
/// size of one in the engine's own format, which keeps slicers.
pub fn copy_bytes(wb: &Workbook) -> Result<(Vec<u8>, &'static str), String> {
    let slicers = wb.sheets.iter().any(|s| !s.slicers.is_empty());
    let kind = COPIES[usize::from(slicers)];
    let bytes = io::save_bytes(wb, &format!("copy.{kind}")).map_err(|e| e.to_string())?;
    Ok((bytes, kind))
}

/// Leaving the app, as a command of this app's own: a cell that is typed in is entered before a
/// command runs.
const LEAVE: &str = "file.leave";

/// What follows a save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    Nothing,
    /// Close the workbook.
    Close,
    /// Go on leaving the app: the next unsaved workbook, or out.
    Quit,
}

/// A file window the shell is asked to show.
#[derive(Clone, Debug, PartialEq)]
pub enum FileAsk {
    Open,
    /// Where to save the workbook, offering this name.
    Save {
        name: String,
        then: Then,
    },
    /// The file a command brings into the workbook.
    Import {
        command: String,
        /// What the command is given besides the file.
        params: Json,
    },
    /// Where a command writes its copy, offering this name.
    Export {
        command: String,
        name: String,
    },
}

impl FileAsk {
    /// The files an import takes: what they are called, and their extensions.
    pub fn kinds(command: &str) -> (&'static str, &'static [&'static str]) {
        match command {
            "insert.picture" | "pageLayout.background" => ("Pictures", &["png", "jpg", "jpeg"]),
            _ => ("Text files", &["csv", "tsv", "txt", "json"]),
        }
    }
}

/// Says what replacing another program's file risks. GridCraft is young, and what it does not
/// know about a workbook it cannot write back.
const CAUTION: &str = "Cellwell did not make this file. Parts of it that Cellwell does not \
                       support yet could be missing once it is saved. To be safe, save a copy \
                       under another name.";

const SLICERS: &str = "Slicers are not kept in an Excel file. What they filter stays as it is. To \
                       keep them too, save as a GridCraft workbook (.json).";

const CHANGED: &str = "Another program changed this file after it was opened here. Saving puts \
                       your version in the place of that one.";

/// What is known of the files of the open workbooks, by their number.
#[derive(Default)]
pub(crate) struct Kept {
    /// Those whose files may be written over without asking: Cellwell wrote them, or it was agreed.
    may_replace: HashSet<u64>,
    /// What it was said that a file leaves out.
    told_of_losses: HashMap<u64, String>,
    /// Workbooks as they were saved on the way out, in files that do not hold all of them.
    agreed: HashMap<u64, Arc<Workbook>>,
    /// When each file was last changed and how long it was, as it was read or written here.
    stamps: HashMap<u64, Stamp>,
    /// Those that a password opened.
    secret: HashSet<u64>,
}

type Stamp = (std::time::SystemTime, u64);

fn stamp(path: &str) -> Option<Stamp> {
    let file = std::fs::metadata(path).ok()?;
    Some((file.modified().ok()?, file.len()))
}

impl Book {
    /// Opens a workbook file and shows it. On failure the current one stays, and
    /// [`message`](Self::message) says why.
    pub fn open(&mut self, path: &Path) -> bool {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let given = json!({"path": path.to_string_lossy()});
        match self.open_given(given.clone()) {
            Ok(()) => true,
            Err(why) => {
                if !self.ask_to_unlock(&why, given) {
                    self.message = Some(why);
                }
                false
            }
        }
    }

    /// Asks for the password a file needs, when that is why it did not open.
    fn ask_to_unlock(&mut self, why: &str, given: Json) -> bool {
        let form = if why.contains(io::PASSWORD_REQUIRED) {
            &lists::OPEN_PASSWORD
        } else if why.contains(io::MODIFY_PASSWORD_REQUIRED) {
            &lists::MODIFY_PASSWORD
        } else {
            return false;
        };
        self.show(Dialog::Form(crate::dialogs::OpenForm::new(form, &given)));
        true
    }

    /// Opens a file with what a form about its password was given. A file can ask for one to
    /// open it and then for another to change it.
    pub(crate) fn unlock(&mut self, params: Json) -> Result<Json, String> {
        match self.open_given(params.clone()) {
            Err(why) if !self.ask_to_unlock(&why, params) => Err(why),
            _ => Ok(Json::Null),
        }
    }

    /// Remembers the workbook's file as it is now.
    fn note_file(&mut self) -> Option<u64> {
        let doc = self.doc()?;
        let (uid, stamp) = (doc.uid, doc.path.as_deref().and_then(stamp));
        match stamp {
            Some(stamp) => self.kept.stamps.insert(uid, stamp),
            None => self.kept.stamps.remove(&uid),
        };
        Some(uid)
    }

    /// Whether the workbook's file is another one than it was when it was read or written here.
    fn changed_elsewhere(&self, uid: u64, path: &str) -> bool {
        let known = self.kept.stamps.get(&uid);
        known.is_some_and(|known| stamp(path).is_some_and(|now| now != *known))
    }

    /// The workbooks with changes that are in no file, for a copy in case of a crash. None of one
    /// that a password opened: the copy would be there for anyone to read.
    pub fn unsaved(&self) -> impl Iterator<Item = &gridcraft_engine::DocState> {
        let docs = self.session.documents().iter();
        docs.filter(|d| d.is_dirty() && !self.kept.secret.contains(&d.uid))
    }

    /// Offers the copies a crash left, by name and file. The answer is in [`Book::recovered`].
    pub fn offer_copies(&mut self, copies: Vec<(String, std::path::PathBuf)>) {
        self.show(Dialog::Recover(copies));
    }

    /// Opens a copy that a crash left, as a workbook that has not been saved.
    pub(crate) fn open_copy(&mut self, title: &str, path: &Path) -> bool {
        let given = json!({"path": path.to_string_lossy()});
        if let Err(why) = self.open_given(given) {
            self.message = Some(why);
            return false;
        }
        self.recent.retain(|r| Path::new(r) != path);
        if let Ok(doc) = self.session.doc_mut() {
            doc.path = None;
            doc.title = title.to_string();
            // It differs from any file.
            doc.saved = Arc::new((*doc.wb).clone());
        }
        true
    }

    fn open_given(&mut self, params: Json) -> Result<(), String> {
        // A new workbook nobody touched makes way for the file.
        let unused = self
            .doc()
            .filter(|d| d.path.is_none() && !d.is_dirty() && d.undo.is_empty())
            .filter(|d| d.wb.sheets.iter().all(|s| s.used_range().is_none()))
            .map(|d| d.uid);
        let secret = params.get("password").is_some_and(|p| !p.is_null());
        let docs = self.session.documents().iter();
        let before: Vec<u64> = docs.map(|d| d.uid).collect();
        self.ask("file.open", params)?;
        // One that was open already is only shown, and not read again.
        if self.doc().is_some_and(|d| !before.contains(&d.uid))
            && let Some(uid) = self.note_file()
        {
            if secret {
                self.kept.secret.insert(uid);
            }
            self.keep_as_written();
        }
        if let Some(uid) = unused
            && self.doc().is_some_and(|d| d.uid != uid)
            && let Some(index) = self.session.document_index(uid)
        {
            self.session.close_document(index);
        }
        self.note_recent();
        Ok(())
    }

    /// Carries out the commands about files; `false` for any other.
    pub(crate) fn file_command(&mut self, id: &str, params: &Json) -> bool {
        match id {
            "file.open" => self.file_ask = Some(FileAsk::Open),
            "file.save" => self.save(Then::Nothing),
            "file.saveAs" => self.ask_where(Then::Nothing),
            "file.close" => self.close(),
            LEAVE => {
                self.ask_to_quit();
            }
            "insert.picture" | "data.fromTextCsv" | "data.getData" => {
                self.file_ask = Some(FileAsk::Import {
                    command: id.into(),
                    params: params.clone(),
                });
            }
            "file.exportCsv" => self.ask_export(id, "csv"),
            "file.exportHtml" => self.ask_export(id, "html"),
            "file.exportPdf" => self.ask_export(id, "pdf"),
            "file.print" | "file.printPreview" => self.print(),
            _ => return false,
        }
        true
    }

    /// Answers the engine's requests for a file or about unsaved changes; `false` for others.
    pub(crate) fn file_dialog(&mut self, name: &str, _params: &Json) -> bool {
        match name {
            "open" => self.file_ask = Some(FileAsk::Open),
            "saveAs" => self.ask_where(Then::Nothing),
            "saveChanges" => self.ask_to_save(Then::Close),
            _ => return false,
        }
        true
    }

    /// The workbook's name without its extension.
    fn stem(&self) -> String {
        let title = self.doc().map(|d| d.display_title()).unwrap_or_default();
        Path::new(&title)
            .file_stem()
            .map_or_else(|| "Book".into(), |s| s.to_string_lossy().into_owned())
    }

    fn ask_where(&mut self, then: Then) {
        let name = format!("{}.xlsx", self.stem());
        self.file_ask = Some(FileAsk::Save { name, then });
    }

    fn ask_export(&mut self, command: &str, extension: &str) {
        self.file_ask = Some(FileAsk::Export {
            command: command.into(),
            name: format!("{}.{extension}", self.stem()),
        });
    }

    /// Puts the pages in a PDF and has the system's own viewer show it. That is where they are
    /// looked over and printed: it knows the printers, which agg-gui does not.
    fn print(&mut self) {
        if cfg!(target_arch = "wasm32") {
            self.message = Some("Printing needs the desktop version.".into());
            return;
        }
        // A name of its own each time, as the last one can still be open.
        let when = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let name = |n| std::env::temp_dir().join(format!("cellwell-print-{when}-{n}"));
        let mut made = (0..100).map(|n| std::fs::create_dir(name(n)).map(|()| name(n)));
        let folder =
            match made.find(|m| !matches!(m, Err(e) if e.kind() == ErrorKind::AlreadyExists)) {
                Some(Ok(folder)) => folder,
                Some(Err(e)) => {
                    self.message = Some(format!("The pages could not be prepared: {e}"));
                    return;
                }
                None => return,
            };
        let path = folder.join(format!("{}.pdf", self.stem()));
        if self
            .run("file.exportPdf", json!({"path": path.to_string_lossy()}))
            .is_some()
        {
            self.open_files.push(path);
            self.warn_of_misprints();
        }
    }

    /// Says when the PDF just made shows letters as others. The engine writes what its Western
    /// faces lack in a Chinese one that the reader is to have, and does not say so.
    fn warn_of_misprints(&mut self) {
        let Some(sheet) = self.sheet() else { return };
        let wrong = |c: char| match c {
            // Signs, and all letters but the Chinese and Japanese ones and those it has a face
            // or a warning of its own for.
            '\u{2190}'..='\u{2bff}' => true,
            '\u{600}'..='\u{6ff}' | '\u{900}'..='\u{97f}' | '\u{a80}'..='\u{aff}' => false,
            '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' => false,
            c => c > '\u{17f}' && c.is_alphabetic(),
        };
        let text = |cell: &Cell| matches!(&cell.value, Value::Text(t) if t.chars().any(wrong));
        let first = sheet.cells.iter().find(|(_, cell)| text(cell));
        if let Some(at) = first.map(|(at, _)| at) {
            self.message = Some(format!(
                "The PDF may show some letters wrongly, as those in {}: it has only Western, \
                 Chinese and Japanese ones.",
                at.a1()
            ));
        }
    }

    fn ask_to_save(&mut self, then: Then) {
        let title = self.doc().map(|d| d.display_title()).unwrap_or_default();
        self.show(Dialog::SaveChanges { title, then });
    }

    /// Saves to the workbook's own file, asking for one if it has none.
    pub fn save(&mut self, then: Then) {
        let Some((uid, path)) = self.doc().map(|d| (d.uid, d.path.clone())) else {
            return;
        };
        match path {
            None => self.ask_where(then),
            Some(path)
                if (self.kept.may_replace.contains(&uid) || is_plain(&path))
                    && !self.changed_elsewhere(uid, &path)
                    && self.was_told(uid, &path) =>
            {
                self.write(&path, then);
            }
            Some(path) => self.show(Dialog::Replace {
                text: {
                    let warning = self.warning(&path, !self.kept.may_replace.contains(&uid));
                    let changed = self.changed_elsewhere(uid, &path).then_some(CHANGED);
                    let parts = changed.into_iter().chain([warning.as_str()]);
                    parts
                        .filter(|p| !p.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n\n")
                },
                path,
                then,
            }),
        }
    }

    /// What would be lost by writing the workbook to `path`; empty when nothing is known to be.
    fn warning(&self, path: &str, another_program: bool) -> String {
        let plain = self.plain_losses(path);
        if !plain.is_empty() {
            return format!(
                "A text file holds only what the cells of one sheet show. This one leaves out \
                 {plain}. To keep them too, save a copy as an Excel workbook (.xlsx)."
            );
        }
        let losses = save_losses(&self.session, "file.save", &json!({"path": path}));
        let mut parts = losses.messages();
        if self.loses_slicers(path) {
            parts.push(SLICERS.to_string());
        }
        if another_program && !is_plain(path) {
            parts.insert(0, CAUTION.to_string());
        }
        parts.join("\n\n")
    }

    /// Whether nothing is lost by writing to `path`, or it was said already what is.
    fn was_told(&self, uid: u64, path: &str) -> bool {
        let lost = self.lost(path);
        lost.is_empty() || self.kept.told_of_losses.get(&uid) == Some(&lost)
    }

    /// What the engine leaves out of a file without counting it among its losses.
    fn lost(&self, path: &str) -> String {
        if self.loses_slicers(path) {
            return "slicers".into();
        }
        self.plain_losses(path)
    }

    /// What a file of text would leave out of the workbook, in words.
    fn plain_losses(&self, path: &str) -> String {
        let wb = self.workbook().filter(|_| is_plain(path));
        wb.map(left_out).unwrap_or_default()
    }

    /// The engine writes no slicers to an Excel file, and does not count them among its losses.
    fn loses_slicers(&self, path: &str) -> bool {
        let extension = Path::new(path).extension().and_then(|e| e.to_str());
        let excel = extension.is_some_and(|e| e.to_ascii_lowercase().starts_with("xl"));
        excel
            && self
                .doc()
                .is_some_and(|d| d.wb.sheets.iter().any(|s| !s.slicers.is_empty()))
    }

    /// Writes the workbook to `path`, which becomes its file, and goes on to what follows.
    pub fn write(&mut self, path: &str, then: Then) {
        self.store_places();
        let form = Form::of(path);
        if self.run("file.save", json!({"path": path})).is_none() {
            // Said in the way: a failed save must not go unnoticed.
            let text = self.message.clone().unwrap_or_default();
            self.show(Dialog::Notice {
                title: "The workbook was not saved".into(),
                text,
            });
            return;
        }
        if let Some(form) = form {
            // Saved it is in any case.
            let _ = form.give(path);
        }
        if let Some(uid) = self.note_file() {
            self.kept.may_replace.insert(uid);
            let lost = self.lost(path);
            let plain = if is_plain(path) {
                lost.clone()
            } else {
                String::new()
            };
            self.kept.told_of_losses.insert(uid, lost);
            if !plain.is_empty() {
                self.message = Some(format!("Saved, but the file leaves out {plain}."));
            } else if is_plain(path)
                && let Ok(doc) = self.session.doc_mut()
            {
                // The engine counts no text file as all of a workbook, but this one is.
                doc.saved = Arc::clone(&doc.wb);
            }
        }
        self.note_recent();
        self.after_saving(then);
    }

    /// Puts how far each sheet is scrolled in the workbook, which does not count as a change.
    fn store_places(&mut self) {
        let doc = self.key().doc;
        let Some(wb) = self.workbook() else { return };
        let place = |(i, sheet): (usize, &Arc<gridcraft_engine::model::Sheet>)| {
            let top = self.tops.get(&(doc, sheet.uid.get()))?;
            Some((i, *top))
        };
        let tops: Vec<_> = wb.sheets.iter().enumerate().filter_map(place).collect();
        if let Ok(doc) = self.session.doc_mut() {
            doc.store_view(&tops);
        }
    }

    fn after_saving(&mut self, then: Then) {
        match then {
            Then::Nothing => {}
            Then::Close => self.close_now(),
            Then::Quit => {
                // A format that cannot hold the whole workbook leaves it unsaved. What it leaves
                // out was said and agreed to, so it is not asked about again unless it changes.
                if let Some((uid, wb)) = self.doc().map(|d| (d.uid, Arc::clone(&d.wb))) {
                    self.kept.agreed.insert(uid, wb);
                }
                self.ask_to_quit();
            }
        }
    }

    /// Goes on without saving.
    pub fn discard(&mut self, then: Then) {
        self.close_dialog();
        match then {
            Then::Nothing => {}
            Then::Close => self.close_now(),
            Then::Quit => {
                let index = self.session.active_index();
                self.session.close_document(index);
                self.ask_to_quit();
            }
        }
    }

    fn close(&mut self) {
        if self.doc().is_some_and(|d| d.is_dirty()) {
            self.ask_to_save(Then::Close);
        } else {
            self.close_now();
        }
    }

    fn close_now(&mut self) {
        self.run("file.close", json!({"force": true}));
        if self.doc().is_none() {
            self.session.new_workbook();
        }
    }

    /// The window is asked to close. True when it can at once.
    pub fn close_window(&mut self) -> bool {
        if self.draft.is_none() {
            return self.ask_to_quit();
        }
        // What is typed in a cell would be lost, and unknown to be unsaved.
        self.queue(crate::commands::Invoke::plain(LEAVE));
        false
    }

    /// Leaves the app once nothing is unsaved, asking about each workbook that is. True when the
    /// app can go now.
    pub fn ask_to_quit(&mut self) -> bool {
        let agreed = &self.kept.agreed;
        let unsaved = self.session.documents().iter().position(|d| {
            let left = agreed.get(&d.uid).is_some_and(|wb| Arc::ptr_eq(wb, &d.wb));
            d.is_dirty() && !left
        });
        match unsaved {
            Some(index) => {
                self.session.set_active(index);
                self.ask_to_save(Then::Quit);
            }
            None => self.quit = true,
        }
        self.quit
    }

    /// The person answered the file window: with a file, or by cancelling.
    pub fn file_picked(&mut self, ask: FileAsk, path: Option<&Path>) {
        let Some(path) = path else { return };
        let text = path.to_string_lossy().into_owned();
        match ask {
            FileAsk::Open => {
                if !self.open(path) {
                    let text = self.message.clone().unwrap_or_default();
                    self.show(Dialog::Notice {
                        title: "The file was not opened".into(),
                        text,
                    });
                }
            }
            FileAsk::Save { then, .. } => {
                let losses = self.warning(&text, false);
                if losses.is_empty() {
                    self.write(&text, then);
                } else {
                    self.show(Dialog::Replace {
                        text: losses,
                        path: text,
                        then,
                    });
                }
            }
            FileAsk::Import {
                command,
                mut params,
            } => {
                if !params.is_object() {
                    params = json!({});
                }
                params["path"] = json!(text);
                if let Some(made) = self.run(&command, params)
                    && command != "pageLayout.background"
                {
                    self.select_made(&made);
                }
            }
            FileAsk::Export { command, .. } => {
                let made = self.run(&command, json!({"path": text})).is_some();
                if made && command == "file.exportPdf" {
                    self.warn_of_misprints();
                }
            }
        }
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }
}
