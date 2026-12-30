//! How a person reaches each engine command.
//!
//! The engine names over 300 commands and says what each does, where it belongs in the menus and
//! what it takes. This module adds the one thing it cannot know: what this interface does to
//! supply those parameters. The menus, the keyboard shortcuts, the dialogs and the coverage
//! report all read [`reach`], so a command added there turns up in all of them.
//!
//! - [`table`]: the commands themselves.
//! - [`forms`]: the dialogs that ask for parameters, as data.
//! - [`shortcuts`]: the key each command answers to.
//! - [`coverage`]: the report of what is reachable and what is not.

pub(crate) mod again;
pub mod coverage;
pub mod forms;
mod forms_analysis;
mod forms_data;
pub mod forms_filter;
mod forms_home;
pub(crate) mod forms_lists;
pub(crate) mod forms_objects;
mod forms_page;
pub(crate) mod forms_pivot;
pub mod forms_rules;
pub mod shortcuts;
mod table;

use serde_json::{Value as Json, json};

pub use forms::{Field, Form, Found, Kind};
pub use table::reach;

/// A command to run, with what it is given.
#[derive(Clone, Debug, PartialEq)]
pub struct Invoke {
    pub id: String,
    pub params: Json,
}

/// Separates a command from its parameters in a menu item's action.
const BETWEEN: char = '\u{1f}';

impl Invoke {
    pub fn new(id: impl Into<String>, params: Json) -> Self {
        Self {
            id: id.into(),
            params,
        }
    }

    /// The command as a person picks it, with nothing given yet.
    pub fn plain(id: impl Into<String>) -> Self {
        Self::new(id, json!({}))
    }

    /// Justify by itself has the engine leave the row one line high and print one line, so it is
    /// asked for with the wrapping it brings.
    pub(crate) fn wrapping(mut self) -> Self {
        if self.id == "home.justify" {
            self.id = "home.formatCells".into();
            self.params["style"] = json!({"align": {"h": "Justify", "wrap": true}});
        }
        self
    }

    /// As one string, for a menu item's action.
    pub fn to_action(&self) -> String {
        format!("{}{BETWEEN}{}", self.id, self.params)
    }

    pub fn from_action(action: &str) -> Self {
        match action.split_once(BETWEEN) {
            Some((id, params)) => Self::new(id, serde_json::from_str(params).unwrap_or(json!({}))),
            None => Self::plain(action),
        }
    }
}

/// What picking a command does.
#[derive(Clone, Copy)]
pub enum Reach {
    /// Runs it on the selection.
    Run,
    /// Offers these choices: a label, and the parameters it stands for as JSON.
    Choices(&'static [(&'static str, &'static str)]),
    /// Asks for its parameters in a dialog.
    Ask(&'static Form),
    /// Opens the list of the workbook's names, or of the sheet's formatting rules.
    Manage(crate::dialogs::manager::Things),
    /// Shows the styles as pictures to pick from.
    Gallery(crate::dialogs::gallery::Styles),
    /// Opens Insert Function on one kind of function; all of them for an empty name.
    Functions(&'static str),
    /// Runs it and shows what it found, under this title.
    Show(&'static str),
    /// Reached by working in the window rather than from a menu; says how.
    Direct(&'static str),
}

/// The command's name in a menu.
pub fn label(id: &str) -> &'static str {
    gridcraft_engine::find_command(id).map_or("", |c| c.label)
}
