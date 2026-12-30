//! Which cells a formula uses and which use it, as arrows over the sheet. The engine follows the
//! formulas; the arrows are only a view of what it answered and are not part of the workbook.

use agg_gui::DrawCtx;
use gridcraft_engine::core::{CellRef, RangeRef};
use serde_json::{Value as Json, json};

use crate::Book;
use crate::geometry::{View, block, pos};

/// An arrow from cells used to the cell using them.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrow {
    /// The workbook it is in.
    pub doc: u64,
    pub from: (String, RangeRef),
    pub to: (String, CellRef),
    /// It carries an error.
    pub error: bool,
}

impl Book {
    /// Names a cell whose formula comes back to itself, or says that another sheet has one.
    pub fn circular(&self) -> Option<String> {
        let all = &self.doc()?.calc.circular;
        let here = all.iter().find(|(sheet, _)| *sheet == self.key().sheet);
        match here {
            Some((_, cell)) => Some(format!("Circular reference: {}", cell.a1())),
            None => (!all.is_empty()).then(|| "Circular references on another sheet".into()),
        }
    }

    /// Traces one more step from the active cell, or takes the arrows away.
    pub(crate) fn trace(&mut self, id: &str, params: Json) {
        if id == "formulas.removeArrows" {
            self.arrows.clear();
            return;
        }
        let Some(found) = self.run(id, params) else {
            return;
        };
        let (doc, here) = (self.key().doc, self.selection().active);
        let Some(sheet) = self.sheet().map(|s| s.name.clone()) else {
            return;
        };
        let place = |json: &Json| {
            let name = json["sheet"].as_str().unwrap_or(&sheet).to_string();
            let cells = json["range"].as_str().or(json["cell"].as_str())?;
            Some((name, RangeRef::parse(cells)?))
        };
        let mut new: Vec<Arrow> = Vec::new();
        let mut add = |from: Option<(String, RangeRef)>, to: Option<(String, CellRef)>, error| {
            if let (Some(from), Some(to)) = (from, to) {
                new.push(Arrow {
                    doc,
                    from,
                    to,
                    error,
                });
            }
        };
        let list = |json: &Json| json.as_array().cloned().unwrap_or_default();
        let to_here = || Some((sheet.clone(), here));
        match id {
            "formulas.tracePrecedents" => {
                for one in list(&found) {
                    add(place(&one), to_here(), false);
                }
            }
            "formulas.traceDependents" => {
                for one in list(&found) {
                    let to = place(&one).map(|(sheet, range)| (sheet, range.start));
                    add(
                        Some((
                            sheet.clone(),
                            RangeRef {
                                start: here,
                                end: here,
                            },
                        )),
                        to,
                        false,
                    );
                }
            }
            _ => {
                for one in list(&found["arrows"]) {
                    let to = place(&one["to"]).map(|(sheet, range)| (sheet, range.start));
                    add(place(&one["from"]), to, one["kind"] == json!("error"));
                }
            }
        }
        new.retain(|a| !self.arrows.contains(a));
        if new.is_empty() {
            self.message = Some(
                match id {
                    "formulas.tracePrecedents" => "The active cell uses no other cells.",
                    "formulas.traceDependents" => "No formula uses the active cell.",
                    _ if found["error"].is_null() => "The active cell does not show an error.",
                    _ => "The error starts in the active cell.",
                }
                .into(),
            );
        }
        self.arrows.extend(new);
    }
}

const BLUE: agg_gui::Color = agg_gui::Color::rgb(0.12, 0.44, 0.84);
const RED: agg_gui::Color = agg_gui::Color::rgb(0.82, 0.16, 0.16);

/// Draws the arrows of the sheet shown. `y` turns the view's Y over.
pub fn paint(ctx: &mut dyn DrawCtx, view: &View<'_>, book: &Book) {
    let (doc, Some(sheet)) = (book.key().doc, book.sheet()) else {
        return;
    };
    let y = |y: f64| view.height - y;
    for arrow in book.arrows.iter().filter(|a| a.doc == doc) {
        let (from_here, to_here) = (arrow.from.0 == sheet.name, arrow.to.0 == sheet.name);
        if !from_here && !to_here {
            continue;
        }
        let middle = |cell: CellRef| {
            let a = view.cell(pos(cell));
            let across = (a.width() / 2.0).min(20.0);
            (a.left + across, (a.top + a.bottom) / 2.0)
        };
        let color = if arrow.error { RED } else { BLUE };
        ctx.set_stroke_color(color);
        ctx.set_fill_color(color);
        ctx.set_line_width(1.5);
        // One end on another sheet: a short arrow from or to a little sheet.
        let from = if from_here {
            middle(arrow.from.1.start)
        } else {
            let to = middle(arrow.to.1);
            (to.0 - 34.0, to.1 - 30.0)
        };
        let to = if to_here {
            middle(arrow.to.1)
        } else {
            (from.0 + 34.0, from.1 + 30.0)
        };
        if from_here && !arrow.from.1.is_single() {
            let a = view.range(block(arrow.from.1));
            ctx.begin_path();
            ctx.rect(a.left, y(a.bottom), a.width(), a.height());
            ctx.stroke();
        }
        ctx.begin_path();
        ctx.move_to(from.0, y(from.1));
        ctx.line_to(to.0, y(to.1));
        ctx.stroke();
        let elsewhere = |ctx: &mut dyn DrawCtx, at: (f64, f64)| {
            ctx.begin_path();
            ctx.rect(at.0 - 6.0, y(at.1) - 5.0, 12.0, 10.0);
            ctx.stroke();
        };
        if from_here {
            ctx.begin_path();
            ctx.circle(from.0, y(from.1), 3.0);
            ctx.fill();
        } else {
            elsewhere(ctx, from);
        }
        if !to_here {
            elsewhere(ctx, to);
        }
        let long = (to.0 - from.0).hypot(to.1 - from.1);
        if long > 1.0 {
            let (dx, dy) = ((to.0 - from.0) / long, (to.1 - from.1) / long);
            let back = |side: f64| (to.0 - 9.0 * dx - side * dy, to.1 - 9.0 * dy + side * dx);
            let (a, b) = (back(4.0), back(-4.0));
            ctx.begin_path();
            ctx.move_to(to.0, y(to.1));
            ctx.line_to(a.0, y(a.1));
            ctx.line_to(b.0, y(b.1));
            ctx.close_path();
            ctx.fill();
        }
    }
}
