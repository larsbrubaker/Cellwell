//! Dialogs described as data: which fields a command's dialog has, and how what was typed in
//! them becomes the command's parameters. `dialogs::form` draws them.

use gridcraft_engine::model::Color;
use serde_json::{Map, Value as Json};

/// Carries out a form with its parameters: what the engine answered, or why it refused.
pub type Run = fn(&mut Book, Json) -> Result<Json, String>;

use crate::Book;

/// One dialog.
pub struct Form {
    pub title: &'static str,
    /// The command it runs.
    pub command: &'static str,
    /// What the button that runs it says.
    pub ok: &'static str,
    /// A line above the fields, when they need explaining.
    pub note: &'static str,
    pub fields: &'static [Field],
    /// The fields on tabs: each one's name and how many of the fields, in order, are on it.
    pub pages: &'static [(&'static str, usize)],
    /// What the fields hold at first: the parameters as they would be sent.
    pub initial: fn(&Book) -> Json,
    /// A last change to the parameters before they are sent.
    pub finish: fn(Json) -> Json,
    /// Carries it out, when that takes more than running the command.
    pub run: Option<Run>,
    /// Stays open afterwards, for doing it again (Find Next).
    pub stays: bool,
    /// Other things its fields can be used for, each with a button of its own.
    pub more: &'static [(&'static str, Find)],
    /// Sends only the fields that were changed, leaving the rest as they are in each cell.
    pub changed_only: bool,
}

/// A form with nothing special about it; the rest are written as changes to this one.
pub const PLAIN: Form = Form {
    title: "",
    command: "",
    ok: "OK",
    note: "",
    fields: &[],
    pages: &[],
    initial: |_| Json::Null,
    finish: |p| p,
    run: None,
    stays: false,
    more: &[],
    changed_only: false,
};

/// What a button besides OK does with the parameters.
pub type Find = fn(&mut Book, &Json) -> Result<Found, String>;

/// What it came to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub say: String,
    /// Places to go to, and what is there.
    pub places: Vec<(String, String)>,
}

pub struct Field {
    /// Where the value goes in the parameters: `name`, `style.font.bold`, `keys.0.column`.
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Text,
    /// Text that hides what is typed.
    Password,
    Number,
    /// A range on the sheet, as in `A1:C10`.
    Range,
    /// Several ranges separated by commas.
    Ranges,
    /// Several texts separated by commas.
    List,
    Check,
    /// Text with a list of usual ones to choose from: what each is called and its text.
    Usual(&'static [(&'static str, &'static str)]),
    /// A colour, and what having none is called.
    Color(&'static str),
    /// Not for filling in: something worked out from the parameters as they stand.
    Shown(fn(&Book, &Json) -> String),
    /// A label and the value it stands for. An empty value sends nothing.
    Choice(&'static [(&'static str, &'static str)]),
}

pub const fn field(key: &'static str, label: &'static str, kind: Kind) -> Field {
    Field { key, label, kind }
}

/// What a field holds while its dialog is open.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Text(String),
    Check(bool),
    Pick(usize),
    Color(Color),
    Nothing,
}

/// A choice's value: JSON where it reads as JSON, or else the text itself.
fn choice_value(text: &str) -> Json {
    serde_json::from_str(text).unwrap_or_else(|_| Json::String(text.into()))
}

/// The value at a dotted path.
fn at<'a>(json: &'a Json, key: &str) -> Option<&'a Json> {
    key.split('.').try_fold(json, |value, part| match value {
        Json::Array(items) => items.get(part.parse::<usize>().ok()?),
        _ => value.get(part),
    })
}

fn put(json: &mut Json, key: &str, value: Json) {
    let (first, rest) = key.split_once('.').unwrap_or((key, ""));
    let slot = if let Ok(index) = first.parse::<usize>() {
        if !json.is_array() {
            *json = Json::Array(Vec::new());
        }
        let Some(items) = json.as_array_mut() else {
            return;
        };
        while items.len() <= index {
            items.push(Json::Null);
        }
        &mut items[index]
    } else {
        if !json.is_object() {
            *json = Json::Object(Map::new());
        }
        let Some(map) = json.as_object_mut() else {
            return;
        };
        map.entry(first).or_insert(Json::Null)
    };
    if rest.is_empty() {
        *slot = value;
    } else {
        put(slot, rest, value);
    }
}

impl Field {
    /// Whether cells selected on the grid can be put in it.
    pub fn takes_cells(&self) -> bool {
        matches!(self.kind, Kind::Range | Kind::Ranges)
    }
}

impl Form {
    /// Whether cells are picked for one of its fields.
    pub fn takes_cells(&self) -> bool {
        self.fields.iter().any(Field::takes_cells)
    }

    /// Whether it leaves the grid in use, beside it.
    pub fn floats(&self) -> bool {
        self.stays || self.takes_cells()
    }

    /// The fields filled in from parameters, those it says nothing about left empty.
    pub fn entries(&self, params: &Json) -> Vec<Entry> {
        self.fields
            .iter()
            .map(|field| {
                let value = at(params, field.key);
                match field.kind {
                    Kind::Shown(_) => Entry::Nothing,
                    Kind::Color(_) => Entry::Color(
                        value
                            .and_then(|v| serde_json::from_value(v.clone()).ok())
                            .unwrap_or_default(),
                    ),
                    Kind::Check => Entry::Check(value.and_then(Json::as_bool).unwrap_or(false)),
                    Kind::Choice(options) => Entry::Pick(
                        options
                            .iter()
                            .position(|(_, v)| value == Some(&choice_value(v)))
                            .unwrap_or(0),
                    ),
                    _ => Entry::Text(match value {
                        None | Some(Json::Null) => String::new(),
                        Some(Json::String(text)) => text.clone(),
                        Some(Json::Array(items)) => items
                            .iter()
                            .map(|i| i.as_str().map_or_else(|| i.to_string(), str::to_string))
                            .collect::<Vec<_>>()
                            .join(", "),
                        // 11, not 11.0.
                        Some(other) => other
                            .as_f64()
                            .map_or_else(|| other.to_string(), |n| n.to_string()),
                    }),
                }
            })
            .collect()
    }

    /// The parameters the fields stand for, or what is wrong with one of them. `initial` is what
    /// the fields held when the dialog opened.
    pub fn params(&self, entries: &[Entry], initial: &[Entry]) -> Result<Json, String> {
        let mut params = Json::Object(Map::new());
        for ((field, entry), before) in self.fields.iter().zip(entries).zip(initial) {
            if self.changed_only && entry == before {
                continue;
            }
            let value = match (field.kind, entry) {
                (_, Entry::Nothing) => continue,
                (_, Entry::Color(color)) => serde_json::to_value(color).unwrap_or(Json::Null),
                (_, Entry::Check(on)) => Json::Bool(*on),
                (Kind::Choice(options), Entry::Pick(i)) => match options.get(*i) {
                    Some((_, value)) if !value.is_empty() => choice_value(value),
                    _ => continue,
                },
                (Kind::Number, Entry::Text(text)) => {
                    let text = text.trim();
                    if text.is_empty() {
                        continue;
                    }
                    let number = text
                        .parse::<f64>()
                        .ok()
                        .and_then(serde_json::Number::from_f64)
                        .ok_or_else(|| format!("{} needs a number.", field.label))?;
                    // A whole number is sent as one: counts and indexes refuse 2.0.
                    match text.parse::<i64>() {
                        Ok(whole) => whole.into(),
                        Err(_) => Json::Number(number),
                    }
                }
                (Kind::List | Kind::Ranges, Entry::Text(text)) => {
                    let items: Vec<Json> = text
                        .split(',')
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                        .map(|t| Json::String(t.into()))
                        .collect();
                    if items.is_empty() {
                        continue;
                    }
                    Json::Array(items)
                }
                (Kind::Range, Entry::Text(text)) => {
                    let text = text.trim();
                    if text.is_empty() {
                        continue;
                    }
                    Json::String(text.into())
                }
                (_, Entry::Text(text)) => {
                    if text.is_empty() {
                        continue;
                    }
                    Json::String(text.clone())
                }
                _ => continue,
            };
            put(&mut params, field.key, value);
        }
        Ok((self.finish)(params))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const FORM: Form = Form {
        fields: &[
            field("keys.0.column", "Column", Kind::Text),
            field(
                "keys.0.order",
                "Order",
                Kind::Choice(&[("Up", "asc"), ("Down", "desc")]),
            ),
            field("style.font.bold", "Bold", Kind::Check),
            field("count", "Count", Kind::Number),
            field("columns", "Columns", Kind::List),
        ],
        ..PLAIN
    };

    #[test]
    fn fields_become_parameters_and_back() {
        let params = json!({
            "keys": [{"column": "B", "order": "desc"}],
            "style": {"font": {"bold": true}},
            "count": 3,
            "columns": ["A", "C"],
        });
        let entries = FORM.entries(&params);
        assert_eq!(entries[1], Entry::Pick(1));
        assert_eq!(entries[4], Entry::Text("A, C".into()));
        assert_eq!(FORM.params(&entries, &entries), Ok(params));
    }

    #[test]
    fn a_whole_number_shows_no_decimals() {
        let entries = FORM.entries(&json!({"count": 11.0}));
        assert_eq!(entries[3], Entry::Text("11".into()));
    }

    #[test]
    fn an_empty_field_sends_nothing_and_a_bad_number_is_named() {
        let mut entries = FORM.entries(&json!({}));
        let sent = FORM.params(&entries, &entries).expect("valid");
        assert_eq!(sent.get("count"), None);
        entries[3] = Entry::Text("many".into());
        assert_eq!(
            FORM.params(&entries, &entries),
            Err("Count needs a number.".to_string())
        );
    }
}
