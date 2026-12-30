//! A macro's steps: read, put in another order, changed, turned off, and run one at a time with
//! the sheet to look at in between. The engine keeps the macro and does the running.

use gridcraft_engine::{EngineError, find_command};
use serde_json::{Value as Json, json};

use super::Dialog;
use super::lists::{Entry, Listing, ask};
use super::manager::{OpenManager, Style, Things};
use crate::Book;
use crate::commands::{Invoke, forms_lists as forms};

pub(super) const STEPS: Listing = Listing {
    style: Style {
        title: "Steps",
        headers: ["Step", "With", "Now"],
        first: 230.0,
        last: 70.0,
    },
    // The macro's name is needed too, so `read_steps` reads these.
    command: "macro.get",
    entry: |_| Entry {
        row: Default::default(),
        key: Json::Null,
    },
    buttons: &[
        ("Change...", change),
        ("Up", |open, book, key| shift(open, book, key, true)),
        ("Down", |open, book, key| shift(open, book, key, false)),
        ("On or Off", |open, book, key| {
            edit(open, book, key, |steps, at| {
                let on = steps[at]["enabled"].as_bool().unwrap_or(true);
                steps[at]["enabled"] = json!(!on);
            });
        }),
        ("Delete", |open, book, key| {
            edit(open, book, key, |steps, at| {
                steps.remove(at);
            });
        }),
        ("Check", check),
        ("Run One", |open, book, _| go_on(open, book, "step")),
        ("Run the Rest", |open, book, _| {
            go_on(open, book, "continue")
        }),
    ],
    open: change,
};

/// The list of steps with a prefix of its own number, and that of the lists inside it.
fn walk(steps: &Json, pointer: &str, number: &str, depth: usize, out: &mut Vec<Entry>) {
    for (i, step) in steps.as_array().into_iter().flatten().enumerate() {
        let here = format!("{number}{}", i + 1);
        let words = |key: &str| step[key].as_str().unwrap_or_default().to_string();
        let (what, with) = match step["type"].as_str() {
            Some("repeat") => {
                let of = if step["of"] == "columns" {
                    "column"
                } else {
                    "row"
                };
                (format!("For each {of}"), words("over"))
            }
            Some("if") => {
                let value = &step["value"];
                let value = value.as_str().map_or(value.to_string(), str::to_string);
                (
                    "If".into(),
                    format!("{} {} {value}", words("cell"), words("op")),
                )
            }
            Some("stop") => ("Stop".into(), words("message")),
            _ => {
                let id = words("id");
                let title = find_command(&id).map_or(id.as_str(), |c| c.label);
                let title = title.trim_end_matches('…').to_string();
                (title, told(&step["params"]))
            }
        };
        let off = step["enabled"] == false;
        out.push(Entry {
            row: [
                format!("{}{here}. {what}", "    ".repeat(depth)),
                with,
                if off { "Off".into() } else { String::new() },
            ],
            key: json!({"list": pointer, "at": i, "number": here}),
        });
        for (part, number) in [
            ("body", format!("{here}.")),
            ("then", format!("{here}.then.")),
            ("else", format!("{here}.else.")),
        ] {
            let pointer = format!("{pointer}/{i}/{part}");
            walk(&step[part], &pointer, &number, depth + 1, out);
        }
    }
}

/// Parameters as a person would read them out.
fn told(params: &Json) -> String {
    let Some(params) = params.as_object() else {
        return String::new();
    };
    let one = |(key, value): (&String, &Json)| match value {
        Json::String(text) => format!("{key} {text}"),
        other => format!("{key} {other}"),
    };
    params.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// Changes the steps and saves the macro.
fn edit(
    open: &OpenManager,
    book: &mut Book,
    key: &Json,
    change: impl FnOnce(&mut Vec<Json>, usize),
) {
    let done = book.edit_step(key, change);
    open.say(done.err().unwrap_or_default());
    book.read_list(Things::Steps);
    open.read(book);
}

fn change(open: &OpenManager, book: &mut Book, key: &Json) {
    let Some(step) = book.step(key) else { return };
    let form = match step["type"].as_str() {
        Some("repeat" | "if" | "stop") => {
            return open.say(
                "Only the steps that run a command can be changed. This one can be moved, turned \
                 off or deleted.",
            );
        }
        _ => &forms::CHANGE_STEP,
    };
    let params = json!({
        "step": key,
        "id": step["id"],
        "params": step["params"].to_string(),
        "breakpoint": step["breakpoint"],
        "note": step["note"],
    });
    ask(open, book, form, params);
}

fn shift(open: &OpenManager, book: &mut Book, key: &Json, up: bool) {
    let mut to = None;
    edit(open, book, key, |steps, at| {
        let other = if up { at.checked_sub(1) } else { Some(at + 1) };
        if let Some(other) = other.filter(|i| *i < steps.len()) {
            steps.swap(at, other);
            to = Some(other);
        }
    });
    let Some(to) = to else { return };
    let moved = book
        .listed
        .iter()
        .position(|e| e.key["list"] == key["list"] && e.key["at"].as_u64() == Some(to as u64));
    if let Some(row) = moved {
        open.pick(row);
    }
}

/// Runs the macro on a copy, to say what would come of it.
fn check(open: &OpenManager, book: &mut Book, _: &Json) {
    let name = book.steps_of.clone().unwrap_or_default();
    let found = match book.ask("macro.check", json!({"name": name})) {
        Err(why) => return open.say(why),
        Ok(found) => found,
    };
    let list = |value: &Json| -> Vec<String> {
        let all = value.as_array().into_iter().flatten();
        all.filter_map(Json::as_str).map(str::to_string).collect()
    };
    let (errors, asks) = (list(&found["errors"]), list(&found["needsApproval"]));
    if !errors.is_empty() {
        return open.say(errors.join(" "));
    }
    if !asks.is_empty() {
        return open.tell(format!("It will ask first: it {}.", asks.join(" and ")));
    }
    let foot = &found["footprint"];
    let mut changes: Vec<String> = Vec::new();
    for sheet in foot["sheets"].as_array().into_iter().flatten() {
        let name = gridcraft_engine::core::quote_sheet(sheet["sheet"].as_str().unwrap_or(""));
        let cells = list(&sheet["cells"]);
        if !cells.is_empty() {
            changes.push(format!("{name}!{}", cells.join(", ")));
        }
    }
    for (key, what) in [
        ("sheetsAdded", "the workbook, adding"),
        ("sheetsRemoved", "the workbook, deleting"),
    ] {
        let sheets = list(&foot[key]);
        changes.extend(sheets.iter().map(|s| format!("{what} {s}")));
    }
    let count = |key: &str| foot[key].as_u64().unwrap_or(0);
    let objects = count("objectsAdded") + count("objectsChanged") + count("objectsRemoved");
    if objects > 0 {
        changes.push(format!("{objects} of the objects on the sheets"));
    }
    let mut said = match changes.as_slice() {
        [] => "It would run, and change no cells.".to_string(),
        changes => format!("It would run, and change {}.", changes.join("; ")),
    };
    match found["conflicts"].as_u64() {
        None | Some(0) => {}
        Some(1) => said += " One cell there has something in it.",
        Some(n) => said += &format!(" {n} cells there have something in them."),
    }
    open.tell(said);
}

/// Runs the next step, or all that are left, starting the macro if it is not under way.
fn go_on(open: &OpenManager, book: &mut Book, action: &str) {
    let name = book.steps_of.clone().unwrap_or_default();
    if book.stepping().is_none() {
        let start = json!({"action": "start", "name": name});
        match book.session.execute("macro.debug", start.clone()) {
            Err(EngineError::Approve(text)) => {
                let mut then = start;
                then["approve"] = json!(true);
                book.show(Dialog::Confirm {
                    text,
                    yes: "Run",
                    then: Invoke::new("macro.debug", then),
                });
                book.under = Some(open.clone());
                return;
            }
            Err(why) => return open.say(why.to_string()),
            Ok(_) => {}
        }
    }
    let (went_wrong, said) = match book.ask("macro.debug", json!({"action": action})) {
        Err(why) => (true, why),
        Ok(state) => {
            let more = ["error", "message"].map(|k| state[k].as_str().unwrap_or_default());
            let more = more.join(" ");
            match state["state"].as_str() {
                Some("finished") => (
                    false,
                    format!("It is done. One Undo takes all of it back. {more}"),
                ),
                Some("paused") => (false, more),
                other => (other == Some("failed"), format!("It stopped. {more}")),
            }
        }
    };
    if went_wrong {
        open.say(said.trim());
    } else {
        open.tell(said.trim());
    }
    book.read_list(Things::Steps);
    open.read(book);
    if let Some(next) = book.stepping() {
        let row = |e: &Entry| e.key["number"].as_str() == Some(next.as_str());
        if let Some(row) = book.listed.iter().position(row) {
            open.pick(row);
        }
    }
}

impl Book {
    /// The number of the step that is next, of a macro that is being run one step at a time.
    pub(crate) fn stepping(&mut self) -> Option<String> {
        let state = json!({"action": "state"});
        let state = self.session.execute("macro.debug", state).ok()?;
        state["current"]["step"].as_str().map(str::to_string)
    }

    /// Ends a macro that is part of the way through, and takes back what it did.
    pub(crate) fn stop_stepping(&mut self) {
        if self.steps_of.take().is_some() && self.stepping().is_some() {
            self.run("macro.debug", json!({"action": "stop"}));
            self.message =
                Some("The macro was stopped part of the way through, and undone.".into());
        }
    }

    fn open_macro(&mut self) -> Result<Json, String> {
        let name = self.steps_of.clone().unwrap_or_default();
        let read = self.session.execute("macro.get", json!({"name": name}));
        read.map_err(|e| e.to_string())
    }

    /// The rows of the list: the steps, and which one is next.
    pub(super) fn read_steps(&mut self) {
        let mut rows = Vec::new();
        match self.open_macro() {
            Ok(open) => walk(&open["steps"], "/steps", "", 0, &mut rows),
            Err(why) => self.message = Some(why),
        }
        if let Some(next) = self.stepping() {
            for entry in &mut rows {
                if entry.key["number"].as_str() == Some(next.as_str()) {
                    entry.row[2] = "Next".into();
                }
            }
        }
        self.listed = rows;
    }

    fn step(&mut self, key: &Json) -> Option<Json> {
        let steps = self.open_macro().ok()?;
        let list = steps.pointer(key["list"].as_str()?)?;
        list.get(usize::try_from(key["at"].as_u64()?).ok()?)
            .cloned()
    }

    /// Changes the list a step is in and saves the macro.
    pub(crate) fn edit_step(
        &mut self,
        key: &Json,
        change: impl FnOnce(&mut Vec<Json>, usize),
    ) -> Result<(), String> {
        let mut open = self.open_macro()?;
        let list = key["list"].as_str().and_then(|p| open.pointer_mut(p));
        let list = list.and_then(Json::as_array_mut);
        let at = key["at"].as_u64().and_then(|at| usize::try_from(at).ok());
        let (Some(list), Some(at)) = (list, at) else {
            return Ok(());
        };
        if at < list.len() {
            change(list, at);
            self.ask("macro.save", json!({"macro": open, "replace": true}))?;
        }
        Ok(())
    }
}
