//! Copying and pasting through the system's clipboard as well as the engine's, and which cells
//! are shown as copied.
//!
//! They are outlined until something is changed or Escape is pressed. As long as they are, Enter
//! pastes them.

use gridcraft_engine::core::RangeRef;
use gridcraft_engine::core::parse::canonical_typed_input;
use serde_json::{Value as Json, json};

use crate::book::{Book, SheetKey};

impl Book {
    /// Runs the commands that use the clipboard; `false` for any other.
    pub(crate) fn clipboard_command(&mut self, id: &str, params: &Json) -> bool {
        // The engine copies only cells, and those behind a chart are not what is meant.
        let object = self.object().filter(|_| params["range"].is_null());
        match id {
            "edit.copy" if object.is_some() => {
                // The grid draws it, and lets go of the cells copied before.
                self.picturing.set(object);
                self.copying = false;
                self.message = Some("Copied as a picture.".into());
                agg_gui::animation::request_draw();
            }
            "edit.cut" if object.is_some() => {
                self.message = Some("A chart, picture or shape can be copied, not cut.".into());
            }
            "edit.copy" | "edit.cut" | "edit.copyMarkdown" => {
                let mut params = params.clone();
                if id != "edit.copyMarkdown" && !params.is_string() {
                    if !params.is_object() {
                        params = json!({});
                    }
                    params["html"] = json!(true);
                }
                let copied = self.run(id, params);
                if let Some(text) = copied.as_ref().and_then(|r| r["text"].as_str()) {
                    match copied.as_ref().and_then(|r| r["html"].as_str()) {
                        // Other programs get the cells with their looks.
                        Some(html) => agg_gui::clipboard::set_rich_text(text, html),
                        None => agg_gui::clipboard::set_text(text),
                    }
                    self.copied_text = text.to_string();
                }
            }
            "edit.paste" => {
                let mut params = params.clone();
                if !params.is_object() {
                    params = json!({});
                }
                let text = agg_gui::clipboard::get_text().filter(|t| !t.is_empty());
                if text.is_none() && self.paste_picture() {
                    return true;
                }
                if let Some(text) = text {
                    if let Some(html) = agg_gui::clipboard::get_html() {
                        params["html"] = json!(html);
                    }
                    params["text"] = json!(self.as_pasted(text));
                }
                let own = params["text"]
                    .as_str()
                    .is_none_or(|t| t.trim_end() == self.copied_text.trim_end());
                let text = params["text"].as_str().map(str::to_string);
                if self.run(id, params).is_some() {
                    if own {
                        self.note_pasted();
                    } else if let Some(text) = text {
                        self.tell_of_codes(&text);
                    }
                }
            }
            // Only the values: of what another program copied that is its text.
            "edit.pasteSpecial" if *params == json!({"what": "values"}) => {
                let text = agg_gui::clipboard::get_text().filter(|t| !t.is_empty());
                let foreign = text.filter(|t| {
                    self.session.clipboard.is_none() || t.trim_end() != self.copied_text.trim_end()
                });
                let Some(text) = foreign else {
                    return false;
                };
                let text = self.as_pasted(text);
                self.run("edit.paste", json!({"text": text}));
            }
            _ => return false,
        }
        true
    }

    /// Puts a picture another program copied over the cells, selected.
    fn paste_picture(&mut self) -> bool {
        let Some(image) = agg_gui::clipboard::get_image_rgba() else {
            return false;
        };
        let (rgba, width, height) = (image.rgba(), image.width(), image.height());
        let Ok(png) = agg_gui::screenshot::encode_png_rgba(rgba, width, height) else {
            return false;
        };
        let picture = json!({"base64": gridcraft_engine::io::base64_encode(&png)});
        if let Some(made) = self.run("insert.picture", picture) {
            self.select_made(&made);
        }
        true
    }

    /// Text from elsewhere as the engine reads it, which is the American way in every region.
    fn as_pasted(&self, text: String) -> String {
        let foreign = text.trim_end() != self.copied_text.trim_end() && !text.contains('"');
        let Some(wb) = self
            .workbook()
            .filter(|wb| foreign && wb.region.tag != "en-US")
        else {
            return text;
        };
        let entry = |t: &str| {
            let (t, end) = t.strip_suffix('\r').map_or((t, ""), |t| (t, "\r"));
            let read = canonical_typed_input(t, wb.date_system, wb.region);
            read.unwrap_or_else(|| t.to_string()) + end
        };
        let row = |row: &str| row.split('\t').map(entry).collect::<Vec<_>>().join("\t");
        text.split('\n').map(row).collect::<Vec<_>>().join("\n")
    }

    /// Keeps track of what is shown until something changes, after a command that found things as
    /// `before`.
    pub(crate) fn note_change(&mut self, id: &str, before: SheetKey) {
        self.note_values(before);
        self.trim_undo();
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
