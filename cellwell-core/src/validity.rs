//! What data validation asks of an entry. The engine knows the rules and leaves it to the
//! interface to ask: whether to refuse, warn or only tell; the circles around values that break
//! a rule; and the message a cell shows while it is selected.

use agg_gui::DrawCtx;
use gridcraft_engine::calc;
use gridcraft_engine::cmd::data::check_validation;
use gridcraft_engine::core::{CellRef, Value};
use gridcraft_engine::display;
use gridcraft_engine::model::ErrorStyle;
use serde_json::json;

use crate::Book;
use crate::book::SheetKey;
use crate::dialogs::Dialog;
use crate::formula::is_formula;
use crate::geometry::{View, block, pos};

const RED: agg_gui::Color = agg_gui::Color::from_rgb8(0xd1, 0x34, 0x38);

/// What a rule says against an entry.
pub(crate) struct Objection {
    pub style: ErrorStyle,
    pub text: String,
}

/// The cells of a sheet with values their rules do not allow.
pub struct Circles {
    doc: u64,
    sheet: u64,
    pub cells: Vec<CellRef>,
}

fn joined(title: &str, text: &str) -> String {
    match (title.trim(), text.trim()) {
        ("", text) => text.into(),
        (title, "") => title.into(),
        (title, text) => format!("{title}: {text}"),
    }
}

impl Book {
    /// Why the rule of a cell is against `text` being entered in it.
    pub(crate) fn objection(&self, sheet: usize, cell: CellRef, text: &str) -> Option<Objection> {
        let wb = self.workbook()?;
        let ruled =
            |v: &gridcraft_engine::model::Validation| v.ranges.iter().any(|r| r.contains(cell));
        if !wb.sheet(sheet)?.validations.iter().any(ruled) {
            return None;
        }
        // A rule is about what a formula comes to.
        let result = is_formula(text).then(|| match calc::evaluate(wb, sheet, cell, text) {
            Value::Number(n) => n.to_string(),
            Value::Text(text) => text.to_string(),
            other => display::format(&other, "General", wb).text,
        });
        let typed = result.unwrap_or_else(|| self.as_typed(sheet, cell, text));
        let (rule, why) = check_validation(wb, sheet, cell, &typed)?;
        Some(Objection {
            style: rule.error_style,
            text: joined(&rule.error_title, &why),
        })
    }

    /// The title and text the active cell's rule shows while it is selected.
    pub(crate) fn prompt(&self) -> Option<(CellRef, String, String)> {
        let cell = self.selection().active;
        let rules = &self.sheet()?.validations;
        let rule = rules
            .iter()
            .find(|v| v.ranges.iter().any(|r| r.contains(cell)))?;
        let (title, text) = (rule.input_title.trim(), rule.input_message.trim());
        let says = rule.show_input && !(title.is_empty() && text.is_empty());
        says.then(|| (cell, title.to_string(), text.to_string()))
    }

    /// Circles the values that break a rule, or takes the circles away.
    pub(crate) fn circle_invalid(&mut self) {
        if self.circled().is_some_and(|c| !c.is_empty()) {
            self.circles = None;
            return;
        }
        self.find_invalid();
        if self.circled().is_some_and(|c| c.is_empty()) {
            self.circles = None;
            self.show(Dialog::Notice {
                title: "Circle Invalid Data".into(),
                text: "Every value on this sheet is one its rule allows.".into(),
            });
        }
    }

    fn find_invalid(&mut self) {
        let Some((doc, sheet)) = self.doc().zip(self.sheet()) else {
            return;
        };
        let (doc, sheet) = (doc.uid, sheet.uid.get());
        match self.session.execute("data.circleInvalid", json!({})) {
            Ok(found) => {
                let cells = found["invalid"].as_array().into_iter().flatten();
                self.circles = Some(Circles {
                    doc,
                    sheet,
                    cells: cells.filter_map(|c| CellRef::parse(c.as_str()?)).collect(),
                });
            }
            Err(e) => self.message = Some(e.to_string()),
        }
    }

    /// The circled cells of the sheet that is shown.
    pub fn circled(&self) -> Option<&[CellRef]> {
        let circles = self.circles.as_ref()?;
        let here = self.doc()?.uid == circles.doc && self.sheet()?.uid.get() == circles.sheet;
        here.then_some(circles.cells.as_slice())
    }

    /// A circle goes when its value is put right.
    pub(crate) fn note_values(&mut self, before: SheetKey) {
        if before != self.key() && self.circled().is_some() {
            self.find_invalid();
        }
    }
}

/// The circles, over the cells.
pub(crate) fn paint(ctx: &mut dyn DrawCtx, view: &View<'_>, book: &Book) {
    let (Some(cells), Some(sheet)) = (book.circled(), book.sheet()) else {
        return;
    };
    ctx.set_stroke_color(RED);
    ctx.set_line_width(1.5);
    for cell in cells {
        let whole = sheet.merge_at(*cell);
        let a = whole.map_or_else(|| view.cell(pos(*cell)), |m| view.range(block(m)));
        let off = a.right < 0.0 || a.bottom < 0.0 || a.left > view.width || a.top > view.height;
        if a.is_empty() || off {
            continue;
        }
        let (x, y) = ((a.left + a.right) / 2.0, (a.top + a.bottom) / 2.0);
        let (rx, ry) = (a.width() / 2.0 + 2.0, a.height() / 2.0 + 1.0);
        let turn = std::f64::consts::TAU;
        ctx.begin_path();
        ctx.ellipse(x, view.height - y, rx, ry, 0.0, 0.0, turn, false);
        ctx.stroke();
    }
}
