//! Where a PivotTable's fields are: four boxes under its field list. A field is dragged from the
//! list to a box, from box to box, up or down in its own, or out of them all to take it away.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::cursor::{CursorIcon, set_cursor_icon};
use agg_gui::{
    DrawCtx, Event, EventResult, Font, Key, Modifiers, MouseButton, Point, Rect, Size, Widget,
};
use serde_json::json;

use super::TEXT_SIZE;
use super::manager::{HEADER, OpenManager, ROW, same};
use crate::Book;
use crate::book::SharedBook;
use crate::strips::{DIM, FIELD, RULE, STRIP, TEXT};

/// What the engine calls each area, and what it is called here.
const AREAS: [(&str, &str); 4] = [
    ("filters", "Filters"),
    ("columns", "Columns"),
    ("rows", "Rows"),
    ("values", "Values"),
];
/// The engine's name of the heading that tells several values apart, which has a place of its own.
const SUMS: &str = "Σ Values";

const HEIGHT: f64 = 128.0;
const GAP: f64 = 8.0;
const TITLE: f64 = 22.0;
const CHIP: f64 = 20.0;
/// How far the pointer goes before a press is a drag.
const DRAG: f64 = 4.0;

/// The names in an area, in their order.
fn names(book: &Book, area: usize) -> Vec<String> {
    let Some(pivot) = book.pivot() else {
        return Vec::new();
    };
    let axis = |fields: &[gridcraft_engine::model::PivotField], sums: bool| {
        let mut names: Vec<_> = fields.iter().map(|f| f.source_col.clone()).collect();
        if sums && pivot.values.len() > 1 {
            let at = pivot.values_position.unwrap_or(names.len());
            names.insert(at.min(names.len()), SUMS.to_string());
        }
        names
    };
    match AREAS[area].0 {
        "filters" => pivot.filters.iter().map(|f| f.source_col.clone()).collect(),
        "columns" => axis(&pivot.columns, !pivot.values_on_rows),
        "rows" => axis(&pivot.rows, pivot.values_on_rows),
        _ => pivot.values.iter().map(|v| v.name.clone()).collect(),
    }
}

impl OpenManager {
    /// Puts the picked field in an area. It leaves the one it was in, unless it is summed up
    /// there or will be here: a field can be both a heading and a value.
    pub(super) fn put(&self, book: &mut Book, area: &str) {
        if let Some(field) = self.field(book) {
            self.place(book, &field, None, area, None);
        }
    }

    /// Moves a field to an area, before the one now at `gap` or else to the end. `from` is the
    /// area it is taken out of; a field of the list leaves only an area it cannot stay in.
    fn place(&self, book: &mut Book, name: &str, from: Option<&str>, to: &str, gap: Option<usize>) {
        let Some(id) = book.pivot().map(|p| p.id) else {
            return;
        };
        let has = |area: usize| names(book, area).iter().any(|n| same(n, name));
        let from = from.or_else(|| {
            let mut heads = (0..3).filter(|area| to != "values" && has(*area));
            heads.next().map(|area| AREAS[area].0)
        });
        if from == Some(to) && gap.is_none() {
            return;
        }
        let there = AREAS.iter().position(|a| a.0 == to);
        let there = there.map_or_else(Vec::new, |area| names(book, area));
        let mut params = json!({"pivot": id, "field": name});
        if let Some(gap) = gap {
            // Among the others: it is taken out before it is put in, and the heading of the
            // values is not counted.
            let before = there.iter().take(gap);
            let others = before.filter(|n| *n != SUMS && !(from == Some(to) && same(n, name)));
            params["position"] = json!(others.count());
        }
        let done = match from {
            Some(from) => {
                params["from"] = json!(from);
                params["to"] = json!(to);
                book.ask("pivot.moveField", params)
            }
            None => {
                params["area"] = json!(to);
                book.ask("pivot.addField", params)
            }
        };
        self.say(done.err().unwrap_or_default());
        self.read(book);
    }

    fn take_away(&self, book: &mut Book, name: &str, area: &str) {
        let Some(id) = book.pivot().map(|p| p.id) else {
            return;
        };
        if name == SUMS {
            return self.say("This heading goes when only one value is left.");
        }
        let params = json!({"pivot": id, "field": name, "area": area});
        let done = book.ask("pivot.removeField", params);
        self.say(done.err().unwrap_or_default());
        self.read(book);
    }
}

/// A field under the pointer while the button is down.
struct Held {
    name: String,
    /// The area it was taken from; none for one of the list.
    from: Option<usize>,
    start: Point,
    at: Point,
    moving: bool,
}

/// The field list with the areas under it.
pub(super) struct Areas {
    bounds: Rect,
    /// The list alone.
    children: Vec<Box<dyn Widget>>,
    book: SharedBook,
    open: OpenManager,
    font: Arc<Font>,
    /// How far the list is scrolled.
    offset: Rc<Cell<f64>>,
    held: Option<Held>,
    /// How many names of each area are above its box.
    above: [usize; 4],
}

impl Areas {
    pub fn new(
        list: Box<dyn Widget>,
        book: &SharedBook,
        open: &OpenManager,
        font: &Arc<Font>,
        offset: Rc<Cell<f64>>,
    ) -> Self {
        Self {
            bounds: Rect::default(),
            children: vec![list],
            book: Rc::clone(book),
            open: open.clone(),
            font: Arc::clone(font),
            offset,
            held: None,
            above: [0; 4],
        }
    }

    fn area_rect(&self, area: usize) -> Rect {
        let width = (self.bounds.width - 3.0 * GAP) / 4.0;
        Rect::new(area as f64 * (width + GAP), 0.0, width, HEIGHT)
    }

    fn area_at(&self, pos: Point) -> Option<usize> {
        (0..4).find(|area| self.area_rect(*area).contains(pos))
    }

    fn room() -> usize {
        ((HEIGHT - TITLE) / CHIP) as usize
    }

    /// How many names are above `pos` in an area, a half counting as one when `round`.
    fn index(&self, area: usize, pos: Point, round: bool) -> usize {
        let down = (HEIGHT - TITLE - pos.y) / CHIP + if round { 0.5 } else { 0.0 };
        self.above[area] + down.max(0.0) as usize
    }

    /// The field at `pos`, and the area it is in unless it is in the list.
    fn field_at(&self, pos: Point) -> Option<(String, Option<usize>)> {
        let book = self.book.borrow();
        if let Some(area) = self.area_at(pos) {
            if pos.y > HEIGHT - TITLE {
                return None;
            }
            let name = names(&book, area)
                .get(self.index(area, pos, false))?
                .clone();
            return Some((name, Some(area)));
        }
        let list = self.children[0].bounds();
        let down = list.y + list.height - HEADER - pos.y;
        if !list.contains(pos) || down < 0.0 {
            return None;
        }
        let row = ((down + self.offset.get()) / ROW) as usize;
        Some((book.pivot_fields.get(row)?.clone(), None))
    }

    /// Picks the field of the list that a name in an area stands for.
    fn pick(&self, name: &str, area: usize) {
        let book = self.book.borrow();
        let source = if AREAS[area].0 == "values" {
            let values = book.pivot().map_or(&[][..], |p| &p.values);
            let value = values.iter().find(|v| v.name == name);
            value.map_or(name, |v| v.source_col.as_str())
        } else {
            name
        };
        let row = book.pivot_fields.iter().position(|f| same(f, source));
        if let Some(row) = row {
            self.open.pick(row);
        }
    }

    fn drop_at(&mut self, held: &Held) {
        let mut book = self.book.borrow_mut();
        let from = held.from.map(|area| AREAS[area].0);
        match self.area_at(held.at) {
            Some(area) => {
                let gap = Some(self.index(area, held.at, true));
                self.open
                    .place(&mut book, &held.name, from, AREAS[area].0, gap);
            }
            None => {
                if let Some(from) = from {
                    self.open.take_away(&mut book, &held.name, from);
                }
            }
        }
    }

    fn chip(&self, ctx: &mut dyn DrawCtx, name: &str, rect: Rect) {
        ctx.set_fill_color(STRIP.now());
        ctx.begin_path();
        ctx.rounded_rect(rect.x, rect.y, rect.width, rect.height, 3.0);
        ctx.fill();
        ctx.set_fill_color(TEXT.now());
        let room = rect.width - 12.0;
        let text = agg_gui::widgets::table_clip_text_to_width(&*ctx, name, room);
        ctx.fill_text(&text, rect.x + 6.0, rect.y + 5.0);
    }
}

impl Widget for Areas {
    fn type_name(&self) -> &'static str {
        "Areas"
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
    fn children_mut(&mut self) -> &mut Vec<Box<dyn Widget>> {
        &mut self.children
    }

    fn layout(&mut self, available: Size) -> Size {
        let list = Size::new(
            available.width,
            (available.height - HEIGHT - GAP).max(HEADER + ROW),
        );
        self.children[0].layout(list);
        self.children[0].set_bounds(Rect::new(0.0, HEIGHT + GAP, list.width, list.height));
        available
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let book = Rc::clone(&self.book);
        let book = book.borrow();
        ctx.set_font(Arc::clone(&self.font));
        ctx.set_font_size(TEXT_SIZE);
        let target = self.held.as_ref().filter(|h| h.moving);
        let target = target.and_then(|h| Some((self.area_at(h.at)?, h.at)));
        for (area, (_, title)) in AREAS.iter().enumerate() {
            let rect = self.area_rect(area);
            let names = names(&book, area);
            self.above[area] = self.above[area].min(names.len().saturating_sub(Self::room()));
            let over = target.filter(|t| t.0 == area);
            ctx.set_fill_color(FIELD.now());
            ctx.begin_path();
            ctx.rounded_rect(rect.x + 0.5, 0.5, rect.width - 1.0, HEIGHT - 1.0, 4.0);
            ctx.fill();
            let line = match over {
                Some(_) => agg_gui::current_visuals().accent,
                None => RULE.now(),
            };
            ctx.set_stroke_color(line);
            ctx.set_line_width(1.0);
            ctx.begin_path();
            ctx.rounded_rect(rect.x + 0.5, 0.5, rect.width - 1.0, HEIGHT - 1.0, 4.0);
            ctx.stroke();
            ctx.set_fill_color(DIM.now());
            ctx.fill_text(title, rect.x + 8.0, HEIGHT - TITLE + 6.0);
            if names.len() > Self::room() {
                // There is more than the box shows.
                let shown = self.above[area] + Self::room();
                let text = format!("{shown} of {}", names.len());
                let width = ctx.measure_text(&text).map_or(40.0, |m| m.width);
                ctx.fill_text(
                    &text,
                    rect.x + rect.width - width - 8.0,
                    HEIGHT - TITLE + 6.0,
                );
            }
            let shown = names.iter().skip(self.above[area]).take(Self::room());
            for (i, name) in shown.enumerate() {
                let y = HEIGHT - TITLE - (i + 1) as f64 * CHIP;
                self.chip(
                    ctx,
                    name,
                    Rect::new(rect.x + 4.0, y + 1.0, rect.width - 8.0, CHIP - 2.0),
                );
            }
            if let Some((_, at)) = over {
                let gap = self.index(area, at, true).min(names.len()) - self.above[area];
                let y = HEIGHT - TITLE - gap.min(Self::room()) as f64 * CHIP;
                ctx.set_fill_color(line);
                ctx.begin_path();
                ctx.rect(rect.x + 4.0, y - 1.0, rect.width - 8.0, 2.0);
                ctx.fill();
            }
        }
    }

    fn paint_overlay(&mut self, ctx: &mut dyn DrawCtx) {
        if let Some(held) = self.held.as_ref().filter(|h| h.moving) {
            ctx.set_font(Arc::clone(&self.font));
            ctx.set_font_size(TEXT_SIZE);
            let width = self.area_rect(0).width - 8.0;
            let rect = Rect::new(held.at.x + 8.0, held.at.y - CHIP, width, CHIP - 2.0);
            self.chip(ctx, &held.name, rect);
            // Told from the names it is over.
            ctx.set_stroke_color(DIM.now());
            ctx.set_line_width(1.0);
            ctx.begin_path();
            ctx.rounded_rect(rect.x, rect.y, rect.width, rect.height, 3.0);
            ctx.stroke();
        }
    }

    /// Sees a press on the list before the list does, and takes over once it is a drag.
    fn preview_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::MouseDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                self.held = self.field_at(*pos).map(|(name, from)| Held {
                    name,
                    from,
                    start: *pos,
                    at: *pos,
                    moving: false,
                });
                EventResult::Ignored
            }
            Event::MouseMove { pos } => {
                let Some(held) = &mut self.held else {
                    return EventResult::Ignored;
                };
                held.at = *pos;
                let (dx, dy) = (pos.x - held.start.x, pos.y - held.start.y);
                held.moving |= dx.hypot(dy) > DRAG;
                if !held.moving {
                    return EventResult::Ignored;
                }
                set_cursor_icon(CursorIcon::Grabbing);
                agg_gui::animation::request_draw();
                EventResult::Consumed
            }
            Event::MouseUp {
                pos,
                button: MouseButton::Left,
                ..
            } => match self.held.take() {
                Some(mut held) if held.moving => {
                    held.at = *pos;
                    self.drop_at(&held);
                    EventResult::Consumed
                }
                _ => EventResult::Ignored,
            },
            _ => EventResult::Ignored,
        }
    }

    /// Escape puts a field that is being dragged back, before it closes the dialog.
    fn on_unconsumed_key(&mut self, key: &Key, _: Modifiers) -> EventResult {
        if *key != Key::Escape || self.held.as_ref().is_none_or(|h| !h.moving) {
            return EventResult::Ignored;
        }
        self.held = None;
        agg_gui::animation::request_draw();
        EventResult::Consumed
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        // What is not the list's: the areas themselves get no preview.
        match event {
            Event::MouseWheel { pos, delta_y, .. } => {
                let Some(area) = self.area_at(*pos) else {
                    return EventResult::Ignored;
                };
                let above = self.above[area];
                self.above[area] = if *delta_y > 0.0 {
                    above.saturating_sub(1)
                } else {
                    above + 1
                };
                agg_gui::animation::request_draw();
                EventResult::Consumed
            }
            Event::MouseDown { pos, .. } => {
                if self.area_at(*pos).is_none() {
                    // From the list, which let it through: the drag is to be followed.
                    return EventResult::Consumed;
                }
                let _ = self.preview_event(event);
                if let Some(Held {
                    name,
                    from: Some(area),
                    ..
                }) = &self.held
                {
                    self.pick(name, *area);
                    if agg_gui::event::current_click_count() == 2 {
                        self.held = None;
                        self.open.edit(&mut self.book.borrow_mut());
                    }
                }
                EventResult::Consumed
            }
            _ => self.preview_event(event),
        }
    }
}
