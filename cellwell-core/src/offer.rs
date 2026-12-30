//! The button that stays after cells were filled or pasted, to have had it done another way.

use agg_gui::widgets::menu::{MenuEntry, MenuItem};
use gridcraft_engine::core::RangeRef;
use gridcraft_engine::fill::starts_with_date;
use serde_json::{Value as Json, json};

use crate::Book;
use crate::book::SheetKey;
use crate::commands::Invoke;

/// Undoes the last step and runs another command in its place.
pub(crate) const INSTEAD: &str = "app.instead";

#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    Fill { source: RangeRef },
    Paste,
}

/// What was just done to some cells. It holds until anything else changes.
#[derive(Clone, Copy, Debug)]
pub struct Offer {
    key: SheetKey,
    how: How,
    cells: RangeRef,
}

/// A row that runs a command, in place of the last one if asked.
pub(crate) fn row(label: &str, instead: bool, id: &str, params: Json) -> MenuEntry {
    let invoke = if instead {
        Invoke::new(INSTEAD, json!({"id": id, "params": params}))
    } else {
        Invoke::new(id, params)
    };
    MenuItem::action(label, invoke.to_action()).into()
}

impl Book {
    /// Fills `target` from the cells of `source` in it.
    pub(crate) fn fill(&mut self, source: RangeRef, target: RangeRef, mode: Option<&str>) {
        let mut params = json!({"source": source.a1(), "target": target.a1()});
        if let Some(mode) = mode {
            params["mode"] = json!(mode);
        }
        if self.run("edit.autoFill", params).is_some() {
            if crate::filtered::hides(self.sheet(), target) {
                // It copied to the rows shown, and there is no other way.
                return;
            }
            self.offer = Some(Offer {
                key: self.key(),
                how: How::Fill { source },
                cells: target,
            });
        }
    }

    /// Notes that the engine's own copy was pasted where the selection is now.
    pub(crate) fn note_pasted(&mut self) {
        if self.session.clipboard.as_ref().is_some_and(|c| !c.cut) {
            self.offer = Some(Offer {
                key: self.key(),
                how: How::Paste,
                cells: self.selection().current(),
            });
        }
    }

    /// The cells of the offer that stands, if there is one on this sheet.
    pub fn offered(&self) -> Option<RangeRef> {
        let offer = self.offer.filter(|o| o.key == self.key())?;
        Some(offer.cells)
    }

    /// The other ways it could be done.
    pub(crate) fn other_ways(&self) -> Vec<MenuEntry> {
        let Some(offer) = self.offer.filter(|o| o.key == self.key()) else {
            return Vec::new();
        };
        match offer.how {
            How::Fill { source } => self.ways_to_fill(source, offer.cells, true),
            How::Paste => {
                let at = offer.cells.start.a1();
                let way = |label: &str, mut params: Json| {
                    params["at"] = json!(at);
                    row(label, true, "edit.pasteSpecial", params)
                };
                vec![
                    way("Everything", json!({"what": "all"})),
                    way("Formulas", json!({"what": "formulas"})),
                    way("Values", json!({"what": "values"})),
                    way(
                        "Values and Number Formats",
                        json!({"what": "valuesAndNumberFormats"}),
                    ),
                    way("Formatting", json!({"what": "formats"})),
                    way("All but Borders", json!({"what": "allExceptBorders"})),
                    MenuEntry::Separator,
                    way("Rows as Columns", json!({"transpose": true})),
                    way("Linked", json!({"link": true})),
                ]
            }
        }
    }

    /// The ways to fill cells, those for dates only when there is one to go on from.
    pub(crate) fn ways_to_fill(
        &self,
        source: RangeRef,
        target: RangeRef,
        instead: bool,
    ) -> Vec<MenuEntry> {
        let row = |label: &str, mode: &str| {
            let params = json!({"source": source.a1(), "target": target.a1(), "mode": mode});
            row(label, instead, "edit.autoFill", params)
        };
        if crate::filtered::hides(self.sheet(), target) {
            return vec![row("Copy Cells", "copy")];
        }
        let mut rows = vec![
            row("Copy Cells", "copy"),
            row("Fill Series", "extend"),
            row("Fill Formatting Only", "formats"),
            row("Fill Without Formatting", "values"),
        ];
        let number = |cell| self.sheet().is_some_and(|s| s.value(cell).is_number());
        let dates = self
            .workbook()
            .is_some_and(|wb| starts_with_date(wb, self.key().sheet, source));
        if dates {
            rows.push(MenuEntry::Separator);
            rows.push(row("Fill Days", "days"));
            rows.push(row("Fill Weekdays", "weekdays"));
            rows.push(row("Fill Months", "months"));
            rows.push(row("Fill Years", "years"));
        }
        if !source.is_single() && number(source.start) && number(source.end) {
            rows.push(MenuEntry::Separator);
            rows.push(row("Linear Trend", "linearTrend"));
            rows.push(row("Growth Trend", "growthTrend"));
        }
        rows
    }

    /// Does the offered thing another way.
    pub(crate) fn do_instead(&mut self, params: &Json) {
        let Some(offer) = self.offer.filter(|o| o.key == self.key()) else {
            return;
        };
        let id = params["id"].as_str().unwrap_or_default();
        if self.run("edit.undo", json!({})).is_none() {
            return;
        }
        if self.run(id, params["params"].clone()).is_none() {
            // Refused: it stays as it was done before.
            let why = self.message.take();
            self.run("edit.redo", json!({}));
            self.message = why;
        }
        let cells = match offer.how {
            How::Fill { .. } => offer.cells,
            How::Paste => self.selection().current(),
        };
        self.offer = Some(Offer {
            key: self.key(),
            cells,
            ..offer
        });
    }
}
