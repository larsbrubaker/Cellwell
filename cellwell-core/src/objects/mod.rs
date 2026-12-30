//! Charts, pictures and shapes: what floats over the cells. The engine keeps them, places them
//! and works out what a chart looks like; this draws them and lets the pointer take hold of them.
//!
//! - this file: where they are on screen, and the one that is selected.
//! - [`prims`]: draws what the engine made of a chart.
//! - [`paint`]: draws the objects themselves.
//! - [`picture`]: copies a picture of one.
//! - [`equation`]: draws equations.
//! - [`widgets`]: slicers, buttons, sliders and spin buttons, which a press works.
//! - [`hand`]: selecting, moving and resizing them.

mod equation;
pub(crate) mod hand;
pub(crate) mod icons;
pub(crate) mod ink;
pub(crate) mod paint;
pub(crate) mod picture;
mod prims;
pub(crate) mod widgets;

use agg_gui::grid::{Area, LineSizes, Pane};
use gridcraft_engine::model::{Anchor, ObjKind, ObjRef, ShapeKind, Sheet, ShowObjects, Workbook};
use serde_json::{Value as Json, json};

use crate::Book;
use crate::geometry::View;

/// A sheet's own coordinates on screen: where its first corner would be, the top left one, or
/// the top right one where the columns run from right to left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Origin {
    x: f64,
    y: f64,
    zoom: f64,
    mirrored: bool,
}

impl Origin {
    /// Of one part of the grid: the frozen ones do not scroll.
    pub fn of(view: &View<'_>, pane: &Pane) -> Self {
        let (row, col) = (pane.rows.start, pane.cols.start);
        let turn = |x: f64| if view.mirrored { -x } else { x };
        Self {
            x: crate::geometry::col_ends(view, col).0 - turn(view.cols.start(col) * view.zoom),
            y: view.row_span(row).0 - view.rows.start(row) * view.zoom,
            zoom: view.zoom,
            mirrored: view.mirrored,
        }
    }

    /// Where an object is on screen.
    pub fn area(&self, view: &View<'_>, anchor: &Anchor) -> Area {
        let left = view.cols.start(anchor.cell.col as usize) + f64::from(anchor.dx);
        let top = view.rows.start(anchor.cell.row as usize) + f64::from(anchor.dy);
        let top = (self.y + top * self.zoom).round();
        let size = |s: f32| f64::from(s.max(0.0)) * self.zoom;
        let left = if self.mirrored {
            (self.x - left * self.zoom).round() - size(anchor.width)
        } else {
            (self.x + left * self.zoom).round()
        };
        Area::new(
            left,
            top,
            left + size(anchor.width),
            top + size(anchor.height),
        )
    }

    /// How far along the columns something on screen begins, in the sheet's units.
    fn begins_at(&self, left: f64, right: f64) -> f64 {
        if self.mirrored {
            (self.x - right) / self.zoom
        } else {
            (left - self.x) / self.zoom
        }
    }

    /// The other way: the parameters that put an object at a place on screen.
    fn place(&self, view: &View<'_>, area: Area) -> Json {
        let mut params = place_at(
            view,
            self.begins_at(area.left, area.right),
            (area.top - self.y) / self.zoom,
        );
        params["width"] = json!(tenths(area.width() / self.zoom));
        params["height"] = json!(tenths(area.height() / self.zoom));
        params
    }
}

/// Tenths of a unit are finer than anyone can point.
fn tenths(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// The parameters that put an object's corner at a place on the sheet.
fn place_at(view: &View<'_>, x: f64, y: f64) -> Json {
    let (x, y) = (x.max(0.0), y.max(0.0));
    let col = view.cols.at(x).unwrap_or(0);
    let row = view.rows.at(y).unwrap_or(0);
    let cell = crate::geometry::cell_ref(agg_gui::grid::CellPos::new(row, col));
    json!({
        "at": cell.a1(),
        "dx": tenths(x - view.cols.start(col)),
        "dy": tenths(y - view.rows.start(row)),
    })
}

/// A sheet's background is kept among its pictures, under this description.
pub(crate) fn is_background(image: &gridcraft_engine::model::Image) -> bool {
    image.alt == "Sheet background"
}

/// The objects of a sheet, those behind first.
pub(crate) fn all(wb: &Workbook, sheet: &Sheet) -> Vec<(ObjRef, Anchor)> {
    // View > Show Objects.
    if wb.show_objects == ShowObjects::None {
        return Vec::new();
    }
    let images = sheet
        .images
        .iter()
        .filter(|o| !is_background(o))
        .map(|o| (ObjRef::new(ObjKind::Image, o.id), o.anchor));
    let shapes = sheet.shapes.iter().map(|o| {
        // Kept among the shapes, but a kind of its own to the commands.
        let kind = match o.kind {
            ShapeKind::Equation => ObjKind::Equation,
            _ => ObjKind::Shape,
        };
        (ObjRef::new(kind, o.id), o.anchor)
    });
    let charts = sheet
        .charts
        .iter()
        .map(|o| (ObjRef::new(ObjKind::Chart, o.id), o.anchor));
    images
        .chain(shapes)
        .chain(charts)
        .chain(widgets::all(sheet))
        .collect()
}

impl Book {
    /// The selected chart, picture or shape, while it is on the sheet shown.
    pub fn object(&self) -> Option<ObjRef> {
        let hidden = |wb: &Workbook| wb.show_objects == ShowObjects::None;
        if self.workbook().is_some_and(hidden) {
            return None;
        }
        self.object.filter(|o| {
            let there = self.sheet().map(|s| s.has_object(*o));
            there == Some(true)
        })
    }

    /// The selected objects: the one in hand first, then those taken with it.
    pub fn objects(&self) -> Vec<ObjRef> {
        let Some(first) = self.object() else {
            return Vec::new();
        };
        let there = |o: &&ObjRef| self.sheet().is_some_and(|s| s.has_object(**o));
        let others = self.others.iter().filter(there).copied();
        std::iter::once(first).chain(others).collect()
    }

    /// Adds an object to those selected, or lets go of it.
    pub fn add_object(&mut self, object: ObjRef) {
        let mut all = self.objects();
        match all.iter().position(|o| *o == object) {
            Some(at) => {
                all.remove(at);
            }
            None => all.insert(0, object),
        }
        let mut all = all.into_iter();
        self.object = all.next();
        self.others = all.collect();
        agg_gui::animation::request_draw();
    }

    pub fn select_object(&mut self, object: Option<ObjRef>) {
        if !self.others.is_empty() {
            self.others.clear();
            agg_gui::animation::request_draw();
        }
        if self.object != object {
            self.object = object;
            agg_gui::animation::request_draw();
        }
    }

    /// The selected chart, or the only one on the sheet.
    pub(crate) fn chart(&self) -> Option<u32> {
        match self.object() {
            Some(o) if o.kind == ObjKind::Chart => Some(o.id),
            Some(_) => None,
            None => match self.sheet()?.charts.as_slice() {
                [only] => Some(only.id),
                _ => None,
            },
        }
    }

    /// Whether the selected object is WordArt.
    pub(crate) fn in_word_art(&self) -> bool {
        let shape = self.object().filter(|o| o.kind == ObjKind::Shape);
        shape.zip(self.sheet()).is_some_and(|(o, sheet)| {
            let kind = sheet.shapes.iter().find(|s| s.id == o.id).map(|s| s.kind);
            kind == Some(gridcraft_engine::model::ShapeKind::WordArt)
        })
    }

    /// Fills in which object a command is about. Commands about charts and objects name theirs.
    pub(crate) fn about_object(&self, id: &str, params: &mut Json) {
        if !params.is_object() {
            *params = json!({});
        }
        if id == "arrange.align" && params.get("ids").is_none() {
            let all = self.objects();
            if let Some(first) = all.first() {
                let same = all.iter().filter(|o| o.kind == first.kind);
                let ids: Vec<u32> = same.map(|o| o.id).collect();
                params["kind"] = json!(first.kind.name());
                params["ids"] = json!(ids);
            }
            return;
        }
        let shape = matches!(id, "chart.shapeFill" | "chart.shapeOutline");
        if let Some(o) = self.object()
            && let own = match o.kind {
                ObjKind::Control => "control.",
                ObjKind::Equation => "equation.",
                _ => "object.",
            }
            && (id.starts_with("object.")
                || id.starts_with(own)
                || id.starts_with("arrange.")
                || matches!(id, "shape.setText" | "wordArt.set")
                || shape && o.kind != ObjKind::Chart)
        {
            if params.get("id").is_none() && params.get("ids").is_none() {
                params["kind"] = json!(o.kind.name());
                params["id"] = json!(o.id);
            }
        } else if let Some(o) = self.object()
            && o.kind == ObjKind::Slicer
            && id.starts_with("slicer.")
            && params.get("slicer").is_none()
        {
            params["slicer"] = json!(o.id);
        } else if (id.starts_with("pivot.") || id == "insert.pivotChart")
            && params.get("pivot").is_none()
            && id != "pivot.showDetails"
            && let Some(pivot) = self.pivot()
        {
            params["pivot"] = json!(pivot.id);
        } else if id.starts_with("chart.")
            && params.get("chart").is_none()
            && let Some(chart) = self.chart()
        {
            params["chart"] = json!(chart);
        }
    }

    /// Selects what a command has just put on the sheet, going by the id it answered with.
    pub(crate) fn select_made(&mut self, made: &Json) {
        let kinds = [
            ("chart", ObjKind::Chart),
            ("image", ObjKind::Image),
            ("picture", ObjKind::Image),
            ("shape", ObjKind::Shape),
            ("equation", ObjKind::Equation),
            ("slicer", ObjKind::Slicer),
            ("control", ObjKind::Control),
        ];
        let object = kinds.into_iter().find_map(|(key, kind)| {
            let id = u32::try_from(made[key].as_u64()?).ok()?;
            Some(ObjRef::new(kind, id))
        });
        if let Some(object) = object {
            self.select_object(Some(object));
        }
    }

    /// Whether the selected object has text to edit.
    pub(crate) fn object_text(&self) -> Option<String> {
        let o = self.object().filter(|o| o.kind == ObjKind::Shape)?;
        let shape = self.sheet()?.shapes.iter().find(|s| s.id == o.id)?;
        (shape.kind == ShapeKind::TextBox).then(|| shape.text.clone())
    }
}
