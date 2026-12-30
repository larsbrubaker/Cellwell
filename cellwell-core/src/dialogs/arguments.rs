//! Function Arguments: a field for each argument of one call in a formula, with what the call
//! comes to. How a call's arguments are laid out on fields and written back is the engine's.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Mutex, OnceLock, PoisonError};

use gridcraft_engine::calc::recalc::evaluate_expr;
use gridcraft_engine::core::{CellRef, Value};
use gridcraft_engine::functions::params::{Params, describe};
use gridcraft_engine::numfmt::format_general_fit_in;
use serde_json::{Value as Json, json};

use super::{Dialog, OpenForm};
use crate::Book;
use crate::commands::forms::{Field, Form, Kind, PLAIN, field};
use crate::formula::{self, Call};

/// The fewest fields a function that takes any number of arguments has.
const FEWEST: usize = 5;

/// A form for a function with this many arguments. Forms are kept for good, one for each function
/// and length that was asked for, since the fields of one last as long as the app.
fn form(name: &str, count: usize) -> Option<&'static Form> {
    type Forms = HashMap<(String, usize), &'static Form>;
    static FORMS: OnceLock<Mutex<Forms>> = OnceLock::new();
    let function = formula::function(name)?;
    let forms = FORMS.get_or_init(Mutex::default);
    let mut forms = forms.lock().unwrap_or_else(PoisonError::into_inner);
    let made = forms
        .entry((name.to_uppercase(), count))
        .or_insert_with(|| {
            let keep = |text: String| -> &'static str { Box::leak(text.into_boxed_str()) };
            let params = Params::parse(&function.signature).fields(count);
            let mut fields: Vec<Field> = params
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let label = if p.optional {
                        format!("[{}]", p.name)
                    } else {
                        p.name.clone()
                    };
                    field(keep(format!("args.{i}")), keep(label), Kind::Range)
                })
                .collect();
            fields.push(field("about", "", Kind::Shown(about)));
            fields.push(field("result", "Result", Kind::Shown(result)));
            for key in ["name", "given", "before", "after", "cell"] {
                fields.push(field(key, "", Kind::Given));
            }
            Box::leak(Box::new(Form {
                title: keep(format!("{} Arguments", function.name)),
                note: keep(function.description.clone()),
                fields: Box::leak(fields.into_boxed_slice()),
                initial: |_| Json::Null,
                run: Some(enter),
                ..PLAIN
            }))
        });
    Some(made)
}

fn text<'a>(params: &'a Json, key: &str) -> &'a str {
    params[key].as_str().unwrap_or_default()
}

/// The call as the fields have it.
fn call(params: &Json) -> String {
    let name = text(params, "name");
    let given = params["given"].as_u64().unwrap_or(0) as usize;
    let signature = formula::function(name).map_or("", |f| &f.signature);
    let fields = params["args"].as_array().map_or(0, Vec::len);
    let count = fields.max(given);
    let one = |i: usize| params["args"][i].as_str().unwrap_or_default().to_string();
    let values: Vec<String> = (0..count).map(one).collect();
    let written = Params::parse(signature).written_keeping(&values, given);
    format!("{name}({})", written.join(","))
}

/// What the argument being filled in is.
fn about(_: &Book, params: &Json) -> String {
    let (name, at) = (text(params, "name"), params["focus"].as_u64().unwrap_or(0));
    let at = at as usize;
    let Some(function) = formula::function(name) else {
        return String::new();
    };
    let fields = Params::parse(&function.signature).fields(at + 1);
    let about = fields.get(at).and_then(|p| describe(name, p.base()));
    about.unwrap_or_default().to_string()
}

fn result(book: &Book, params: &Json) -> String {
    let (Some(wb), Some(cell)) = (book.workbook(), CellRef::parse(text(params, "cell"))) else {
        return String::new();
    };
    let Ok(read) = gridcraft_engine::formula::parse(&call(params)) else {
        return String::new();
    };
    let shown = |value: &Value| match value {
        Value::Empty => "0".into(),
        Value::Number(n) => {
            format_general_fit_in(*n, 11, book.session.region()).unwrap_or_else(|| n.to_string())
        }
        Value::Text(text) => format!("\"{text}\""),
        Value::Bool(on) => if *on { "TRUE" } else { "FALSE" }.into(),
        Value::Error(why) => why.as_str().to_string(),
        Value::Array(_) => "Several cells".into(),
    };
    shown(&evaluate_expr(wb, book.key().sheet, cell, &read))
}

/// Enters the formula with the call as it was filled in.
fn enter(book: &mut Book, params: Json) -> Result<Json, String> {
    let (before, after) = (text(&params, "before"), text(&params, "after"));
    let input = format!("{before}{}{after}", call(&params));
    let entered = book.ask(
        "cell.set",
        json!({"cell": text(&params, "cell"), "input": input}),
    )?;
    book.resume = None;
    Ok(entered)
}

impl Book {
    /// Opens the fields for the call the caret is in, or the first one of the active cell's
    /// formula. Says whether there is one.
    pub(crate) fn edit_arguments(&mut self) -> bool {
        let active = self.selection().active;
        let (text, caret, cell) = match (&self.draft, self.draft_cell) {
            (Some(draft), Some((sheet, cell))) => {
                let state = draft.borrow();
                // Pointed at from another sheet: the fields would be about that one.
                if sheet != self.key().sheet {
                    return false;
                }
                (state.text.clone(), Some(state.cursor), cell)
            }
            _ => (self.edit_text(active), None, active),
        };
        let Some(call) = formula::call_to_edit(&text, caret) else {
            return false;
        };
        let typed = self.draft.is_some();
        self.fill_in(&text, &call, cell);
        if typed {
            // Typed on where it was if the fields are given up.
            self.resume = Some(text);
            self.finish_edit = Some(false);
        }
        true
    }

    /// Opens the fields of a function that is to be put where the caret is.
    pub(crate) fn begin_arguments(&mut self, name: &str) {
        let had = self.typing_formula().then(|| {
            let draft = self.draft.as_ref().map(|d| d.borrow().clone());
            draft.unwrap_or_default()
        });
        self.insert_function(name);
        if had.is_none() {
            // Not begun yet: the grid opens the editor with this at the next layout.
            let typed = self.edit_request.take().flatten().unwrap_or_default();
            let cell = self.selection().active;
            if let Some(call) = formula::call_to_edit(&typed, Some(typed.len())) {
                self.fill_in(&typed, &call, cell);
            } else {
                self.edit_request = Some(Some(typed));
            }
            return;
        }
        self.edit_arguments();
        if let Some(had) = had {
            self.resume = Some(had.text);
        }
    }

    fn fill_in(&mut self, text: &str, call: &Call, cell: CellRef) {
        let Some(function) = formula::function(&call.name) else {
            return;
        };
        let params = Params::parse(&function.signature);
        let mut values = call.arguments.clone();
        params.arrange(&mut values);
        let some = if params.repeat.is_some() {
            values.len().max(FEWEST)
        } else {
            values.len()
        };
        let count = params.fields(some).len();
        let Some(form) = form(&call.name, count) else {
            return;
        };
        let Range { start, end } = call.at.clone();
        let given = json!({
            "args": values,
            "name": function.name,
            "given": call.arguments.len(),
            "before": text[..start],
            "after": text[end..],
            "cell": cell.a1(),
        });
        self.show(Dialog::Form(OpenForm::new(form, &given)));
    }
}
