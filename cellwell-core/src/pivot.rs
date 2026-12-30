//! What the workbook's PivotTables, macros and windows are to the interface: which one is meant.

use serde_json::{Value as Json, json};

use crate::Book;
use crate::commands::Invoke;

impl Book {
    /// Runs the macro whose keys these are; `false` when none has them.
    pub(crate) fn macro_key(&mut self, key: &agg_gui::Key, mods: agg_gui::Modifiers) -> bool {
        let agg_gui::Key::Char(letter) = key else {
            return false;
        };
        if !(mods.shift && (mods.ctrl || mods.meta)) || mods.alt {
            return false;
        }
        let letter = letter.to_ascii_uppercase();
        let has = |keys: &str| gridcraft_engine::macros::parse_shortcut(keys) == Some(letter);
        let name = self.workbook().and_then(|wb| {
            let mut all = wb.macros.iter();
            all.find(|m| m.shortcut.as_deref().is_some_and(has))
                .map(|m| m.name.clone())
        });
        let Some(name) = name else { return false };
        self.queue(Invoke::new("macro.run", json!({"name": name})));
        true
    }

    /// The PivotTable the active cell is in, or the only one on the sheet.
    pub(crate) fn pivot(&self) -> Option<&gridcraft_engine::model::PivotTable> {
        let sheet = self.sheet()?;
        let cell = self.selection().active;
        let here = |p: &&gridcraft_engine::model::PivotTable| {
            p.anchor == cell || p.last_range.is_some_and(|r| r.contains(cell))
        };
        sheet
            .pivots
            .iter()
            .find(here)
            .or(match sheet.pivots.as_slice() {
                [only] => Some(only),
                _ => None,
            })
    }

    /// Whether the active cell is in a PivotTable.
    pub(crate) fn in_pivot(&self) -> bool {
        let cell = self.selection().active;
        self.pivot()
            .is_some_and(|p| p.anchor == cell || p.last_range.is_some_and(|r| r.contains(cell)))
    }

    /// Asks the engine which fields the PivotTable's source has.
    pub(crate) fn read_pivot_fields(&mut self) {
        let Some(id) = self.pivot().map(|p| p.id) else {
            self.pivot_fields.clear();
            return;
        };
        let read = self.session.execute("pivot.fields", json!({"pivot": id}));
        let fields = read.ok().and_then(|r| r["fields"].as_array().cloned());
        let name = |f: &Json| f["name"].as_str().map(str::to_string);
        self.pivot_fields = fields.iter().flatten().filter_map(name).collect();
    }

    /// How many windows show this workbook.
    pub(crate) fn windows_here(&self) -> usize {
        let doc = self.key().doc;
        let windows = self.session.windows().iter();
        windows.filter(|w| w.doc_uid == doc).count()
    }

    /// The windows that are not hidden: their ids, titles, and whether each is the one shown.
    pub(crate) fn shown_windows(&self) -> Vec<(u64, String, bool)> {
        let active = self.session.active_window();
        let windows = self.session.windows().iter().filter(|w| !w.hidden);
        windows
            .map(|w| {
                let title = self.session.window_title(w.id).unwrap_or_default();
                (w.id, title, Some(w.id) == active)
            })
            .collect()
    }
}
