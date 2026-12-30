//! Copying and pasting through the system's clipboard as well as the engine's, and which cells
//! are shown as copied.
//!
//! They are outlined until something is changed or Escape is pressed. As long as they are, Enter
//! pastes them.

use gridcraft_engine::core::RangeRef;
use serde_json::{Value as Json, json};

use crate::book::{Book, SheetKey};

impl Book {
    /// Runs the commands that use the clipboard; `false` for any other.
    pub(crate) fn clipboard_command(&mut self, id: &str, params: &Json) -> bool {
        match id {
            "edit.copy" | "edit.cut" | "edit.copyMarkdown" => {
                let copied = self.run(id, params.clone());
                if let Some(text) = copied.as_ref().and_then(|r| r["text"].as_str()) {
                    agg_gui::clipboard::set_text(text);
                }
            }
            "edit.paste" => {
                let mut params = params.clone();
                if let Some(text) = agg_gui::clipboard::get_text() {
                    params["text"] = json!(text);
                }
                self.run(id, params);
            }
            _ => return false,
        }
        true
    }

    /// Keeps track of what is shown until something changes, after a command that found things as
    /// `before`.
    pub(crate) fn note_change(&mut self, id: &str, before: SheetKey) {
        self.note_values(before);
        let now = self.key();
        if matches!(id, "edit.copy" | "edit.cut") {
            self.copying = true;
        } else if !id.starts_with("edit.paste")
            && before.doc == now.doc
            && before.revision != now.revision
        {
            self.copying = false;
        }
    }

    /// Whether cells are outlined as copied, on this sheet or another.
    pub(crate) fn is_copying(&self) -> bool {
        self.copying && self.session.clipboard.is_some()
    }

    /// The copied cells of the sheet that is shown.
    pub(crate) fn copied(&self) -> Vec<RangeRef> {
        let clip = self.session.clipboard.as_ref();
        let Some((clip, doc)) = clip.zip(self.doc()).filter(|_| self.copying) else {
            return Vec::new();
        };
        if clip.doc_uid != doc.uid || clip.live_sheet(&doc.wb) != Some(self.key().sheet) {
            return Vec::new();
        }
        if clip.areas.is_empty() {
            vec![clip.selected]
        } else {
            clip.areas.clone()
        }
    }
}
