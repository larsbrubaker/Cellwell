//! What is kept from one run to the next: light or dark, the files opened lately, and the engine's
//! own preferences. The desktop shell keeps them in a file, as the text [`Book::settings`] gives
//! and [`Book::restore`] takes.

use std::path::Path;

use agg_gui::{ThemePreference, Visuals};
use serde_json::{Value as Json, json};

use crate::Book;

/// Cellwell's own commands, which are no business of the engine's.
pub const APPEARANCE: &str = "app.appearance";
/// Makes the formula bar several lines tall, or one again.
pub const TALL_BAR: &str = "app.tallFormulaBar";
/// Tints the active cell's row, or stops.
pub const ROW_LIGHT: &str = "app.highlightRow";
pub const OPTIONS: &str = "app.options";
pub const OPEN_RECENT: &str = "app.openRecent";
pub const CLEAR_RECENT: &str = "app.clearRecent";

/// How many files are remembered.
const MOST: usize = 10;

impl Book {
    /// Carries out the commands about settings; `false` for any other.
    pub(crate) fn settings_command(&mut self, id: &str, params: &Json) -> bool {
        match id {
            APPEARANCE => {
                if let Some(to) = params["to"].as_str().and_then(ThemePreference::from_key) {
                    self.appearance = to;
                    self.apply_appearance();
                }
            }
            OPEN_RECENT => {
                let path = params["path"].as_str().unwrap_or_default();
                if !self.open(Path::new(path)) && !Path::new(path).exists() {
                    self.recent.retain(|p| p != path);
                }
            }
            OPTIONS => self.open_form(&crate::commands::forms_lists::OPTIONS),
            crate::offer::INSTEAD => self.do_instead(params),
            TALL_BAR => {
                self.tall_bar = !self.tall_bar;
                agg_gui::animation::request_layout();
                agg_gui::animation::request_draw();
            }
            ROW_LIGHT => {
                self.row_light = !self.row_light;
                agg_gui::animation::request_draw();
            }
            crate::grid::flags::IGNORE => self.ignore_doubts(),
            CLEAR_RECENT => self.recent.clear(),
            _ => return false,
        }
        true
    }

    /// Puts the active workbook's file first among the recent ones.
    pub fn note_recent(&mut self) {
        let Some(path) = self.doc().and_then(|d| d.path.clone()) else {
            return;
        };
        self.recent.retain(|p| *p != path);
        self.recent.insert(0, path);
        self.recent.truncate(MOST);
    }

    /// Draws the interface light or dark as asked. The shell calls it now and then, since the
    /// system can change its mind.
    pub fn apply_appearance(&self) {
        let dark = self.appearance.resolve() == ThemePreference::Dark;
        if dark != agg_gui::current_visuals().is_dark() {
            agg_gui::set_visuals(if dark {
                Visuals::dark()
            } else {
                Visuals::light()
            });
            agg_gui::animation::request_layout();
            agg_gui::animation::request_draw();
        }
    }

    /// The settings as text to keep.
    pub fn settings(&self) -> String {
        let all = json!({
            "appearance": self.appearance.key(),
            "recent": self.recent,
            "tallBar": self.tall_bar,
            "rowLight": self.row_light,
            "engine": self.session.prefs,
        });
        serde_json::to_string_pretty(&all).unwrap_or_default()
    }

    /// Takes up settings that were kept. A part that cannot be read stays as it is, so that a
    /// damaged file or a newer version's costs no more than that part.
    pub fn restore(&mut self, text: &str) {
        let all: Json = serde_json::from_str(text).unwrap_or_default();
        if let Some(to) = all["appearance"]
            .as_str()
            .and_then(ThemePreference::from_key)
        {
            self.appearance = to;
        }
        self.tall_bar = all["tallBar"] == true;
        self.row_light = all["rowLight"] == true;
        if let Some(recent) = all["recent"].as_array() {
            let paths = recent.iter().filter_map(|p| p.as_str().map(String::from));
            self.recent = paths.take(MOST).collect();
        }
        if all["engine"].is_object()
            && let Ok(prefs) = serde_json::from_value(all["engine"].clone())
        {
            self.session.prefs = prefs;
            self.session.apply_region();
        }
    }
}
