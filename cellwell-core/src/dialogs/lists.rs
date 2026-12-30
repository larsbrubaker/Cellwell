//! What the engine keeps lists of, shown in the list dialog: open workbooks, macros, watched
//! cells, custom views, the ranges a protected sheet lets people edit, the sheet's objects, and
//! suggested PivotTables. The engine is asked for the rows; the buttons under them run commands.

use gridcraft_engine::model::{ObjKind, ObjRef};
use serde_json::{Value as Json, json};

use super::Dialog;
use super::manager::{OpenManager, Style, Things};
use crate::Book;
use crate::commands::{Form, Invoke, forms_lists as forms};

/// One row: what it says, and what the engine calls it.
#[derive(Clone, Debug)]
pub struct Entry {
    pub row: [String; 3],
    pub key: Json,
}

/// What a button does with the picked row; `Null` when the list is empty.
pub(super) type Act = fn(&OpenManager, &mut Book, &Json);

/// A kind of list the engine keeps.
pub(super) struct Listing {
    pub style: Style,
    /// The command that gives the rows, and what is taken of each.
    pub command: &'static str,
    pub entry: fn(&Json) -> Entry,
    /// The buttons over the list.
    pub buttons: &'static [(&'static str, Act)],
    /// What a double click or Enter does.
    pub open: Act,
}

fn text(value: &Json) -> String {
    match value {
        Json::Null => String::new(),
        Json::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Runs a command about the picked row and reads the list again.
fn change(open: &OpenManager, book: &mut Book, key: &Json, id: &str, params: Json) {
    if key.is_null() {
        return;
    }
    let done = book.ask(id, params);
    open.say(done.err().unwrap_or_default());
    book.read_list(open.things);
    open.read(book);
}

/// Closes the list, then runs a command as if it had been picked from a menu.
fn leave(book: &mut Book, key: &Json, id: &str, params: Json) {
    if key.is_null() {
        return;
    }
    book.close_dialog();
    book.queue(Invoke::new(id, params));
}

pub(super) fn ask(open: &OpenManager, book: &mut Book, form: &'static Form, mut given: Json) {
    let initial = (form.initial)(book);
    if let (Some(all), Json::Object(more)) = (given.as_object_mut(), initial) {
        for (name, value) in more {
            all.entry(name).or_insert(value);
        }
    }
    open.open(book, form, &given);
}

const BOOKS: Listing = Listing {
    style: Style {
        title: "Open Workbooks",
        headers: ["Workbook", "Changes", "Window"],
        first: 340.0,
        last: 110.0,
    },
    command: "window.list",
    entry: |w| Entry {
        row: [
            text(&w["title"]),
            if w["dirty"] == true { "Not saved" } else { "" }.into(),
            match (w["active"] == true, w["hidden"] == true) {
                (true, _) => "Shown now",
                (_, true) => "Hidden",
                _ => "",
            }
            .into(),
        ],
        key: w["window"].clone(),
    },
    buttons: &[
        ("Show", show_book),
        ("Close", |_, book, key| {
            leave(book, key, "view.switchWindows", json!({"window": key}));
            // It asks about unsaved changes itself.
            book.queue(Invoke::new("window.close", json!({})));
        }),
    ],
    open: show_book,
};

fn show_book(_: &OpenManager, book: &mut Book, key: &Json) {
    leave(book, key, "view.switchWindows", json!({"window": key}));
}

const MACROS: Listing = Listing {
    style: Style {
        title: "Macros",
        headers: ["Name", "What it does", "Keys"],
        first: 190.0,
        last: 110.0,
    },
    command: "macro.list",
    entry: |m| Entry {
        row: [
            text(&m["name"]),
            text(&m["description"]),
            text(&m["shortcut"]),
        ],
        key: m["name"].clone(),
    },
    buttons: &[
        ("Run", run_macro),
        ("Steps...", |_, book, key| {
            if let Some(name) = key.as_str() {
                book.steps_of = Some(name.to_string());
                book.show(Dialog::Manager(OpenManager::new(Things::Steps)));
            }
        }),
        ("Record...", |_, book, _| {
            book.close_dialog();
            book.queue(Invoke::new("macro.record", json!({})));
        }),
        ("Rename...", |open, book, key| {
            if !key.is_null() {
                ask(
                    open,
                    book,
                    &forms::RENAME_MACRO,
                    json!({"name": key, "to": key}),
                );
            }
        }),
        ("Delete", |open, book, key| {
            change(open, book, key, "macro.delete", json!({"name": key}));
        }),
    ],
    open: run_macro,
};

fn run_macro(_: &OpenManager, book: &mut Book, key: &Json) {
    leave(book, key, "macro.run", json!({"name": key}));
}

const MISSPELLED: Listing = Listing {
    style: Style {
        title: "Spelling",
        headers: ["Not in the dictionary", "Perhaps", "Cell"],
        first: 190.0,
        last: 80.0,
    },
    command: "review.spelling",
    entry: |i| {
        let perhaps = i["suggestions"].as_array().into_iter().flatten();
        let perhaps: Vec<&str> = perhaps.filter_map(Json::as_str).take(4).collect();
        Entry {
            row: [text(&i["word"]), perhaps.join(", "), text(&i["cell"])],
            key: i.clone(),
        }
    },
    buttons: &[
        ("Change...", change_word),
        ("Add to Dictionary", |open, book, key| {
            let params = json!({"word": key["word"]});
            change(open, book, key, "review.addToDictionary", params);
        }),
        ("Go To", |_, book, key| {
            leave(book, key, "edit.goTo", json!({"reference": key["cell"]}));
            book.reveal = true;
        }),
    ],
    open: change_word,
};

fn change_word(open: &OpenManager, book: &mut Book, key: &Json) {
    if key.is_null() {
        return;
    }
    let to = match &key["suggestions"][0] {
        Json::Null => &key["word"],
        first => first,
    };
    let given = json!({"cell": key["cell"], "word": key["word"], "to": to});
    ask(open, book, &forms::CHANGE_WORD, given);
}

const SCRIPTS: Listing = Listing {
    style: Style {
        title: "Scripts",
        headers: ["Name", "Steps", "May run"],
        first: 260.0,
        last: 110.0,
    },
    command: "automate.allScripts",
    entry: |s| Entry {
        row: [
            text(&s["name"]),
            text(&s["steps"]),
            match (s["kind"] == "vba", s["trusted"] == true) {
                (true, _) => "Never here",
                (_, true) => "Yes",
                _ => "Not trusted",
            }
            .into(),
        ],
        key: s["name"].clone(),
    },
    buttons: &[
        ("Run", run_script),
        ("Trust This Workbook", |open, book, key| {
            change(open, book, key, "automate.trustScripts", json!({}));
        }),
        ("Delete", |open, book, key| {
            change(
                open,
                book,
                key,
                "automate.deleteScript",
                json!({"name": key}),
            );
        }),
    ],
    open: run_script,
};

fn run_script(_: &OpenManager, book: &mut Book, key: &Json) {
    leave(book, key, "automate.runScript", json!({"name": key}));
}

const WATCHES: Listing = Listing {
    style: Style {
        title: "Watched Cells",
        headers: ["Cell", "Formula", "Value"],
        first: 150.0,
        last: 150.0,
    },
    command: "formulas.watchWindow",
    entry: |w| Entry {
        row: [text(&w["cell"]), text(&w["formula"]), text(&w["value"])],
        key: w["cell"].clone(),
    },
    buttons: &[
        ("Watch This Cell", |open, book, _| {
            let Some(cell) = book.sheet().map(|s| {
                let name = gridcraft_engine::core::quote_sheet(&s.name);
                format!("{name}!{}", book.selection().active.a1())
            }) else {
                return;
            };
            let params = json!({"add": cell});
            change(open, book, &json!(cell), "formulas.watchWindow", params);
        }),
        ("Go To", go_to_watched),
        ("Stop Watching", |open, book, key| {
            change(
                open,
                book,
                key,
                "formulas.watchWindow",
                json!({"remove": key}),
            );
        }),
    ],
    open: go_to_watched,
};

fn go_to_watched(_: &OpenManager, book: &mut Book, key: &Json) {
    leave(book, key, "edit.goTo", json!({"reference": key}));
    book.reveal = true;
}

const VIEWS: Listing = Listing {
    style: Style {
        title: "Custom Views",
        headers: ["Name", "Selection", "Zoom"],
        first: 260.0,
        last: 110.0,
    },
    command: "view.customViews",
    entry: |v| Entry {
        row: [
            text(&v["name"]),
            text(&v["selection"]),
            v["zoom"]
                .as_u64()
                .map_or_else(String::new, |z| format!("{z}%")),
        ],
        key: v["name"].clone(),
    },
    buttons: &[
        ("Save This View...", |open, book, _| {
            ask(open, book, &forms::SAVE_VIEW, json!({}));
        }),
        ("Show", show_view),
        ("Delete", |open, book, key| {
            change(open, book, key, "view.customViews", json!({"delete": key}));
        }),
    ],
    open: show_view,
};

fn show_view(_: &OpenManager, book: &mut Book, key: &Json) {
    leave(book, key, "view.customViews", json!({"show": key}));
    book.reveal = true;
}

const EDIT_RANGES: Listing = Listing {
    style: Style {
        title: "Ranges People May Edit",
        headers: ["Title", "Cells", "Password"],
        first: 190.0,
        last: 110.0,
    },
    command: "review.allowEditRanges",
    entry: |r| Entry {
        row: [
            text(&r["title"]),
            text(&r["range"]),
            match (r["password"] == true, r["unlocked"] == true) {
                (false, _) => "None",
                (true, false) => "Needed",
                (true, true) => "Given",
            }
            .into(),
        ],
        key: r.clone(),
    },
    buttons: &[
        ("New...", |open, book, _| {
            ask(open, book, &forms::NEW_RANGE, json!({}))
        }),
        ("Edit...", edit_range),
        ("Unlock...", |open, book, key| {
            if !key.is_null() {
                ask(
                    open,
                    book,
                    &forms::UNLOCK_RANGE,
                    json!({"title": key["title"]}),
                );
            }
        }),
        ("Delete", |open, book, key| {
            let params = json!({"action": "delete", "title": key["title"]});
            change(open, book, key, "review.allowEditRanges", params);
        }),
    ],
    open: edit_range,
};

fn edit_range(open: &OpenManager, book: &mut Book, key: &Json) {
    if key.is_null() {
        return;
    }
    let given = json!({"title": key["title"], "newTitle": key["title"], "range": key["range"]});
    ask(open, book, &forms::CHANGE_RANGE, given);
}

const OBJECTS: Listing = Listing {
    style: Style {
        title: "Objects on This Sheet",
        headers: ["Name", "Title", "At"],
        first: 220.0,
        last: 90.0,
    },
    command: "arrange.selectionPane",
    entry: |o| Entry {
        row: [text(&o["name"]), text(&o["title"]), text(&o["at"])],
        key: json!({"kind": o["kind"], "id": o["id"]}),
    },
    buttons: &[
        ("Select", select_object),
        ("Forward", |open, book, key| {
            change(open, book, key, "arrange.bringForward", key.clone());
        }),
        ("Backward", |open, book, key| {
            change(open, book, key, "arrange.sendBackward", key.clone());
        }),
        ("Delete", |open, book, key| {
            change(open, book, key, "object.delete", key.clone());
        }),
    ],
    open: select_object,
};

fn select_object(_: &OpenManager, book: &mut Book, key: &Json) {
    let kind = match key["kind"].as_str() {
        Some("chart") => ObjKind::Chart,
        Some("image") => ObjKind::Image,
        Some("shape") => ObjKind::Shape,
        Some("equation") => ObjKind::Equation,
        Some("slicer") => ObjKind::Slicer,
        Some("control") => ObjKind::Control,
        _ => return,
    };
    let id = key["id"].as_u64().and_then(|id| u32::try_from(id).ok());
    if let Some(id) = id {
        book.close_dialog();
        book.select_object(Some(ObjRef::new(kind, id)));
    }
}

const SUGGESTIONS: Listing = Listing {
    style: Style {
        title: "Recommended PivotTables",
        headers: ["PivotTable", "Rows", "Values"],
        first: 260.0,
        last: 170.0,
    },
    command: "insert.recommendedPivotTables",
    entry: |s| {
        let names = |v: &Json| {
            let all = v.as_array().into_iter().flatten();
            let all: Vec<String> = all
                .map(|f| text(if f.is_object() { &f["field"] } else { f }))
                .collect();
            all.join(", ")
        };
        Entry {
            row: [text(&s["title"]), names(&s["rows"]), names(&s["values"])],
            key: s["index"].clone(),
        }
    },
    buttons: &[("Create", create_suggested)],
    open: create_suggested,
};

fn create_suggested(_: &OpenManager, book: &mut Book, key: &Json) {
    leave(
        book,
        key,
        "insert.recommendedPivotTables",
        json!({"apply": key}),
    );
}

impl Things {
    /// The list the engine keeps of these; `None` for those read from the workbook itself.
    pub(super) fn listing(self) -> Option<&'static Listing> {
        Some(match self {
            Things::Books => &BOOKS,
            Things::Macros => &MACROS,
            Things::Steps => &super::steps::STEPS,
            Things::Misspelled => &MISSPELLED,
            Things::Scripts => &SCRIPTS,
            Things::Watches => &WATCHES,
            Things::Views => &VIEWS,
            Things::EditRanges => &EDIT_RANGES,
            Things::Objects => &OBJECTS,
            Things::Suggestions => &SUGGESTIONS,
            Things::Names | Things::Rules | Things::Comments | Things::Fields => return None,
        })
    }
}

impl Book {
    /// Asks the engine for the rows of a list, which the dialog then shows.
    pub(crate) fn read_list(&mut self, things: Things) {
        if things == Things::Fields {
            return self.read_pivot_fields();
        }
        if things == Things::Steps {
            return self.read_steps();
        }
        let Some(listing) = things.listing() else {
            return;
        };
        let read = self.session.execute(listing.command, json!({}));
        self.listed = match read {
            Ok(Json::Array(rows)) => rows.iter().map(listing.entry).collect(),
            Ok(Json::Object(mut found)) if found.contains_key("suggestions") => {
                let rows = found.remove("suggestions").unwrap_or_default();
                let rows = rows.as_array().into_iter().flatten();
                rows.map(listing.entry).collect()
            }
            Ok(Json::Object(mut found)) if found.contains_key("issues") => {
                let rows = found.remove("issues").unwrap_or_default();
                let rows = rows.as_array().into_iter().flatten();
                rows.map(listing.entry).collect()
            }
            // The views are kept by name.
            Ok(Json::Object(rows)) => rows
                .into_iter()
                .map(|(name, mut row)| {
                    row["name"] = json!(name);
                    (listing.entry)(&row)
                })
                .collect(),
            Ok(_) => Vec::new(),
            Err(why) => {
                self.message = Some(why.to_string());
                Vec::new()
            }
        };
    }
}
