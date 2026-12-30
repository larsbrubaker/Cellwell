//! The objects that do something when they are pressed: slicers, which filter a table, and
//! buttons, sliders and spin buttons. A press works them; the header of a slicer moves it, and a
//! control is taken hold of with a right click, or a press with Cmd or Ctrl held.

use std::sync::Arc;

use agg_gui::grid::Area;
use agg_gui::text::measure_advance;
use agg_gui::{Color, DrawCtx, Font, Point};
use gridcraft_engine::cmd::slicer::slicer_items;
use gridcraft_engine::model::{ControlKind, FormControl, ObjKind, ObjRef, Slicer};
use serde_json::json;

use super::hand::Held;
use super::paint::Scene;
use crate::commands::Invoke;
use crate::grid::{ACCENT, Grid};

const FACE: Color = Color::from_rgb8(0xf3, 0xf4, 0xf6);
const EDGE: Color = Color::from_rgb8(0xa8, 0xae, 0xb8);
const INK: Color = Color::from_rgb8(0x20, 0x24, 0x2a);
const FAINT: Color = Color::from_rgb8(0x9a, 0xa2, 0xae);
const PICKED: Color = Color::from_rgb8(0xd6, 0xe4, 0xfb);

/// The parts of a slicer, in its sheet's units.
const HEADER: f64 = 28.0;
const TILE: f64 = 24.0;
const GAP: f64 = 3.0;
const PAD: f64 = 6.0;

/// A press on one of these that is still held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Working {
    Button { id: u32, area: Area, over: bool },
    Slider { id: u32, area: Area, value: u32 },
}

/// What a press on an object does.
pub(crate) enum Press {
    Hold(Held),
    Work(Working),
    Run(Invoke),
    /// Between the parts of a slicer.
    Nothing,
}

fn header(a: Area, zoom: f64) -> Area {
    Area::new(
        a.left,
        a.top,
        a.right,
        (a.top + HEADER * zoom).min(a.bottom),
    )
}

/// The button in the header that takes the filter off.
fn clear(a: Area, zoom: f64) -> Area {
    let h = header(a, zoom);
    Area::new(
        (h.right - HEADER * zoom).max(h.left),
        h.top,
        h.right,
        h.bottom,
    )
}

/// Where the tiles that show are, after `skip` rows scrolled past.
fn tiles(a: Area, zoom: f64, columns: u32, count: usize, skip: usize) -> Vec<(usize, Area)> {
    let columns = columns.clamp(1, 10) as usize;
    let (pad, gap, tall) = (PAD * zoom, GAP * zoom, TILE * zoom);
    let wide = (a.width() - 2.0 * pad - gap * (columns - 1) as f64) / columns as f64;
    if wide <= 0.0 {
        return Vec::new();
    }
    let top = a.top + HEADER * zoom + pad;
    (skip * columns..count)
        .map(|i| {
            let (row, col) = (i / columns - skip, i % columns);
            let left = a.left + pad + col as f64 * (wide + gap);
            let y = top + row as f64 * (tall + gap);
            (i, Area::new(left, y, left + wide, y + tall))
        })
        .take_while(|(_, t)| t.top < a.bottom - pad)
        .collect()
}

/// How many rows of tiles do not fit.
fn hidden_rows(a: Area, zoom: f64, columns: u32, count: usize) -> usize {
    let rows = count.div_ceil(columns.clamp(1, 10) as usize);
    let room = a.height() - (HEADER + 2.0 * PAD) * zoom + GAP * zoom;
    rows.saturating_sub((room / ((TILE + GAP) * zoom)).max(1.0) as usize)
}

/// A slider's thumb, along its length.
fn thumb(control: &FormControl, a: Area, value: u32) -> Area {
    let span = f64::from(control.max.saturating_sub(control.min).max(1));
    let part = f64::from(value.saturating_sub(control.min)) / span;
    let part = part.min(1.0);
    if control.horizontal {
        let side = a.height().min(a.width() / 2.0).clamp(4.0, 18.0);
        let x = a.left + part * (a.width() - side);
        Area::new(x, a.top, x + side, a.bottom)
    } else {
        let side = a.width().min(a.height() / 2.0).clamp(4.0, 18.0);
        let y = a.top + part * (a.height() - side);
        Area::new(a.left, y, a.right, y + side)
    }
}

/// The value a slider has with its thumb at a position.
fn value_at(control: &FormControl, a: Area, pos: Point) -> u32 {
    let t = thumb(control, a, control.min);
    let (at, from, room) = if control.horizontal {
        (pos.x - t.width() / 2.0, a.left, a.width() - t.width())
    } else {
        (pos.y - t.height() / 2.0, a.top, a.height() - t.height())
    };
    let part = ((at - from) / room.max(1.0)).clamp(0.0, 1.0);
    let span = f64::from(control.max.saturating_sub(control.min));
    control.snap(f64::from(control.min) + part * span)
}

impl Grid {
    /// What a press on an object does. `hold` is for taking hold of it, whatever it is.
    pub(crate) fn press_on(&self, held: Held, pos: Point, hold: bool) -> Press {
        let book = self.book.borrow();
        let Some(sheet) = book.sheet() else {
            return Press::Nothing;
        };
        let (id, a) = (held.object.id, held.area());
        let selected = book.object() == Some(held.object);
        match held.object.kind {
            ObjKind::Slicer if !held.is_side() => {
                let zoom = held.zoom();
                let slicer = sheet.slicers.iter().find(|s| s.id == id);
                let (Some(slicer), Some(wb)) = (slicer, book.workbook()) else {
                    return Press::Nothing;
                };
                if clear(a, zoom).contains(pos) && slicer.selected.is_some() {
                    return Press::Run(Invoke::new("slicer.clear", json!({"slicer": id})));
                }
                if header(a, zoom).contains(pos) {
                    return Press::Hold(held);
                }
                let items = slicer_items(wb, book.key().sheet, slicer);
                let skip = self.skipped(id);
                let hit = tiles(a, zoom, slicer.columns, items.len(), skip)
                    .into_iter()
                    .find(|(_, t)| t.contains(pos));
                match hit.and_then(|(i, _)| items.get(i)) {
                    Some((value, _)) => {
                        let params = json!({"slicer": id, "value": value, "multi": hold});
                        Press::Run(Invoke::new("slicer.toggle", params))
                    }
                    None => Press::Nothing,
                }
            }
            ObjKind::Control if !hold && !selected => {
                let Some(control) = sheet.controls.iter().find(|c| c.id == id) else {
                    return Press::Nothing;
                };
                match control.kind {
                    ControlKind::Button => Press::Work(Working::Button {
                        id,
                        area: a,
                        over: true,
                    }),
                    ControlKind::Slider => Press::Work(Working::Slider {
                        id,
                        area: a,
                        value: value_at(control, a, pos),
                    }),
                    ControlKind::Spin => {
                        let up = pos.y < (a.top + a.bottom) / 2.0;
                        let (value, step) = (control.value, control.step.max(1));
                        let value = if up {
                            value.saturating_add(step)
                        } else {
                            value.saturating_sub(step)
                        };
                        let params = json!({"id": id, "value": value});
                        Press::Run(Invoke::new("control.setValue", params))
                    }
                }
            }
            _ => Press::Hold(held),
        }
    }

    /// Follows the pointer with a control that is held down.
    pub(crate) fn work(&self, working: Working, pos: Point) -> Working {
        match working {
            Working::Button { id, area, .. } => Working::Button {
                id,
                area,
                over: area.contains(pos),
            },
            Working::Slider { id, area, value } => {
                let book = self.book.borrow();
                let control = book
                    .sheet()
                    .and_then(|s| s.controls.iter().find(|c| c.id == id));
                Working::Slider {
                    id,
                    area,
                    value: control.map_or(value, |c| value_at(c, area, pos)),
                }
            }
        }
    }

    /// Lets go of a control: a button acts if the pointer is still on it.
    pub(crate) fn finish_work(&mut self, working: Working) {
        let invoke = match working {
            Working::Button { over: false, .. } => return,
            Working::Button { id, .. } => Invoke::new("control.press", json!({"id": id})),
            Working::Slider { id, value, .. } => {
                Invoke::new("control.setValue", json!({"id": id, "value": value}))
            }
        };
        self.book.borrow_mut().queue(invoke);
        self.run_pending();
    }

    fn skipped(&self, slicer: u32) -> usize {
        self.slicer_rows.get(&slicer).copied().unwrap_or(0)
    }

    /// Turns the wheel over a slicer with more values than it has room for.
    pub(crate) fn scroll_slicer(&mut self, pos: Point, notches: f64) -> bool {
        let Some(held) = self
            .object_at(pos)
            .filter(|h| h.object.kind == ObjKind::Slicer)
        else {
            return false;
        };
        let book = self.book.borrow();
        let (Some(wb), Some(sheet)) = (book.workbook(), book.sheet()) else {
            return false;
        };
        let id = held.object.id;
        let Some(slicer) = sheet.slicers.iter().find(|s| s.id == id) else {
            return false;
        };
        let count = slicer_items(wb, book.key().sheet, slicer).len();
        let most = hidden_rows(held.area(), held.zoom(), slicer.columns, count);
        if most == 0 {
            return false;
        }
        let rows = notches.abs().ceil() as usize;
        let now = self.skipped(id).min(most);
        let to = if notches > 0.0 {
            now.saturating_sub(rows)
        } else {
            (now + rows).min(most)
        };
        drop(book);
        self.slicer_rows.insert(id, to);
        agg_gui::animation::request_draw();
        true
    }
}

/// Draws in the coordinates of the screen, Y down.
struct Pen<'a> {
    ctx: &'a mut dyn DrawCtx,
    height: f64,
    font: Arc<Font>,
    size: f64,
}

impl Pen<'_> {
    fn boxed(&mut self, a: Area, radius: f64, fill: Color, edge: Color) {
        self.ctx.begin_path();
        self.ctx.rounded_rect(
            a.left + 0.5,
            self.height - a.bottom + 0.5,
            (a.width() - 1.0).max(0.0),
            (a.height() - 1.0).max(0.0),
            radius,
        );
        self.ctx.set_fill_color(fill);
        self.ctx.fill();
        self.ctx.set_stroke_color(edge);
        self.ctx.set_line_width(1.0);
        self.ctx.stroke();
    }

    /// One line of text in a box, in its middle or from its left.
    fn write(&mut self, a: Area, text: &str, color: Color, centred: bool) {
        self.ctx.set_font(Arc::clone(&self.font));
        self.ctx.set_font_size(self.size);
        self.ctx.set_fill_color(color);
        let room = (a.width() - 8.0).max(0.0);
        let text = agg_gui::widgets::table_clip_text_to_width(&*self.ctx, text, room);
        let wide = measure_advance(&self.font, &text, self.size);
        let x = if centred {
            (a.left + a.right - wide) / 2.0
        } else {
            a.left + 4.0
        };
        let y = (a.top + a.bottom) / 2.0 + self.size * 0.36;
        self.ctx.fill_text(&text, x, self.height - y);
    }

    fn triangle(&mut self, a: Area, up: bool, color: Color) {
        let (x, y) = (
            (a.left + a.right) / 2.0,
            self.height - (a.top + a.bottom) / 2.0,
        );
        let r = (a.width().min(a.height()) * 0.25).max(2.0);
        let tip = if up { r * 0.7 } else { -r * 0.7 };
        self.ctx.set_fill_color(color);
        self.ctx.begin_path();
        self.ctx.move_to(x - r, y - tip);
        self.ctx.line_to(x + r, y - tip);
        self.ctx.line_to(x, y + tip);
        self.ctx.close_path();
        self.ctx.fill();
    }
}

fn pen<'a>(ctx: &'a mut dyn DrawCtx, scene: &Scene<'_>) -> Pen<'a> {
    Pen {
        ctx,
        height: scene.view.height,
        font: scene.fonts.ui(),
        size: 13.0 * scene.view.zoom,
    }
}

pub(super) fn paint_slicer(ctx: &mut dyn DrawCtx, scene: &Scene<'_>, slicer: &Slicer, a: Area) {
    let zoom = scene.view.zoom;
    let mut pen = pen(ctx, scene);
    pen.boxed(a, 4.0 * zoom, Color::white(), EDGE);
    let h = header(a, zoom);
    let c = clear(a, zoom);
    let title = Area::new(h.left + 4.0 * zoom, h.top, c.left, h.bottom);
    pen.write(title, &slicer.caption, INK, false);
    // A cross, dim while there is no filter to take off.
    let (x, y) = (
        (c.left + c.right) / 2.0,
        pen.height - (c.top + c.bottom) / 2.0,
    );
    let r = 4.0 * zoom;
    let on = slicer.selected.is_some();
    pen.ctx.set_stroke_color(if on { INK } else { EDGE });
    pen.ctx.set_line_width(1.5 * zoom);
    pen.ctx.begin_path();
    pen.ctx.move_to(x - r, y - r);
    pen.ctx.line_to(x + r, y + r);
    pen.ctx.move_to(x - r, y + r);
    pen.ctx.line_to(x + r, y - r);
    pen.ctx.stroke();

    let items = slicer_items(scene.wb, scene.key.sheet, slicer);
    let most = hidden_rows(a, zoom, slicer.columns, items.len());
    let skip = scene
        .slicers
        .get(&slicer.id)
        .copied()
        .unwrap_or(0)
        .min(most);
    pen.ctx.save();
    pen.ctx
        .clip_rect(a.left, pen.height - a.bottom + 2.0, a.width(), a.height());
    for (i, tile) in tiles(a, zoom, slicer.columns, items.len(), skip) {
        let (value, on) = &items[i];
        let (fill, ink) = if *on { (PICKED, INK) } else { (FACE, FAINT) };
        pen.boxed(tile, 3.0 * zoom, fill, fill);
        pen.write(tile, value, ink, false);
    }
    pen.ctx.restore();
}

pub(super) fn paint_control(
    ctx: &mut dyn DrawCtx,
    scene: &Scene<'_>,
    control: &FormControl,
    a: Area,
) {
    let zoom = scene.view.zoom;
    let mut pen = pen(ctx, scene);
    match control.kind {
        ControlKind::Button => {
            let down = matches!(scene.working, Some(Working::Button { id, over: true, .. }) if id == control.id);
            pen.boxed(a, 4.0 * zoom, if down { PICKED } else { FACE }, EDGE);
            pen.write(a, &control.text, INK, true);
        }
        ControlKind::Slider => {
            let value = match scene.working {
                Some(Working::Slider { id, value, .. }) if id == control.id => value,
                _ => control.value,
            };
            let mid = |from: f64, to: f64| (from + to) / 2.0;
            let half = 2.0 * zoom;
            let track = if control.horizontal {
                let y = mid(a.top, a.bottom);
                Area::new(a.left, y - half, a.right, y + half)
            } else {
                let x = mid(a.left, a.right);
                Area::new(x - half, a.top, x + half, a.bottom)
            };
            pen.boxed(track, half, FACE, EDGE);
            pen.boxed(thumb(control, a, value), 4.0 * zoom, ACCENT, ACCENT);
        }
        ControlKind::Spin => {
            let y = (a.top + a.bottom) / 2.0;
            for (part, up) in [
                (Area::new(a.left, a.top, a.right, y), true),
                (Area::new(a.left, y, a.right, a.bottom), false),
            ] {
                let end = if up { control.max } else { control.min };
                pen.boxed(part, 2.0, FACE, EDGE);
                pen.triangle(part, up, if control.value == end { EDGE } else { INK });
            }
        }
    }
}

/// The objects this file draws, on top of the others.
pub(super) fn all(
    sheet: &gridcraft_engine::model::Sheet,
) -> Vec<(ObjRef, gridcraft_engine::model::Anchor)> {
    let slicers = sheet
        .slicers
        .iter()
        .map(|o| (ObjRef::new(ObjKind::Slicer, o.id), o.anchor));
    let controls = sheet
        .controls
        .iter()
        .map(|o| (ObjRef::new(ObjKind::Control, o.id), o.anchor));
    slicers.chain(controls).collect()
}
