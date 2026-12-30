//! The styles of cells, tables and PivotTables as pictures. The engine says how each looks, so
//! a style added there turns up here.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::{
    AccessAction, AccessActionKind, AccessNode, AccessPosition, AccessRole, AccessVirtualChild,
    Color, DrawCtx, Event, EventResult, Font, HAnchor, Key, Label, MouseButton, Point, Rebuilder,
    Rect, ScrollView, Size, Widget,
};
use gridcraft_engine::cmd::format::{CELL_STYLE_NAMES, builtin_cell_style};
use gridcraft_engine::core::CellRef;
use gridcraft_engine::model::{BorderLine, Color as CellColor, PatternType, Style, Workbook};
use gridcraft_engine::tables::{self, TableParts};
use serde_json::{Value as Json, json};

use super::form::FIRST_FIELD;
use super::{Dialog, TEXT_SIZE, cancel_button, frame};
use crate::Book;
use crate::book::SharedBook;
use crate::commands::Invoke;
use crate::fonts::FontBook;
use crate::grid::ACCENT;
use crate::look::color;
use crate::strips::{RULE, TEXT};

const GAP: f64 = 8.0;
const HEADING: f64 = 26.0;
/// Room for the scroll bar.
const SIDE: f64 = 14.0;

/// Whose styles are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Styles {
    Cells,
    Tables,
    Pivots,
}

impl Styles {
    /// The parameter the commands take a style's name in.
    fn key(self) -> &'static str {
        match self {
            Self::Cells => "name",
            Self::Tables | Self::Pivots => "style",
        }
    }

    /// How many stand in a row. The accents go round in rows of these.
    fn across(self) -> usize {
        match self {
            Self::Cells => 6,
            Self::Tables | Self::Pivots => 7,
        }
    }

    fn tile(self) -> Size {
        match self {
            Self::Cells => Size::new(100.0, 28.0),
            Self::Tables | Self::Pivots => Size::new(72.0, 52.0),
        }
    }
}

/// A cell of a picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Mini {
    fill: Option<Color>,
    ink: Option<Color>,
    bold: bool,
    /// Left, right, top, bottom.
    borders: [Option<Color>; 4],
}

impl Mini {
    fn of(style: &Style, wb: &Workbook) -> Self {
        let edge = |line: BorderLine| {
            (!line.is_none()).then(|| color(line.color, wb).unwrap_or(Color::black()))
        };
        let b = &style.borders;
        let filled = style.fill.pattern != PatternType::None;
        Self {
            fill: filled.then(|| color(style.fill.fg, wb)).flatten(),
            ink: color(style.font.color, wb),
            bold: style.font.bold,
            borders: [edge(b.left), edge(b.right), edge(b.top), edge(b.bottom)],
        }
    }
}

struct Tile {
    /// What the command calls it.
    name: String,
    /// What a person calls it.
    label: String,
    /// Rows of cells; a cell style has one.
    cells: Vec<Vec<Mini>>,
    /// A cell style's own font.
    font: Option<(bool, bool)>,
    place: Rect,
}

/// The gallery that is open.
#[derive(Clone)]
pub struct OpenGallery {
    command: String,
    styles: Styles,
    /// The style that is on now.
    current: Option<String>,
}

impl Book {
    pub(crate) fn open_gallery(&mut self, command: &str, styles: Styles) {
        let cell = self.selection().active;
        let current = match styles {
            Styles::Cells => None,
            Styles::Tables => self
                .sheet()
                .and_then(|s| s.table_at(cell))
                .map(|t| t.style.clone()),
            Styles::Pivots => self.pivot().map(|p| p.style.clone()),
        };
        self.show(Dialog::Gallery(OpenGallery {
            command: command.into(),
            styles,
            current,
        }));
    }
}

/// `TableStyleMedium2` as "Medium 2", and the kind before the number.
fn spoken(name: &str) -> (String, &'static str) {
    let rest = name
        .strip_prefix("TableStyle")
        .or_else(|| name.strip_prefix("PivotStyle"))
        .unwrap_or(name);
    for kind in ["Light", "Medium", "Dark"] {
        if let Some(number) = rest.strip_prefix(kind) {
            return (format!("{kind} {number}"), kind);
        }
    }
    (rest.into(), "Other")
}

fn table_tile(name: &str, wb: &Workbook) -> Vec<Vec<Mini>> {
    let look = tables::look(name);
    let parts = TableParts {
        header_row: true,
        totals_row: false,
        banded_rows: true,
        banded_cols: false,
        first_col: false,
        last_col: false,
    };
    let (rows, cols) = (5, 4);
    let mini = |row, col| {
        let cell = tables::cell_look(&look, parts, row, col, rows, cols);
        let edge = |line: BorderLine| (!line.is_none()).then(|| color(line.color, wb)).flatten();
        let b = cell.borders;
        Mini {
            fill: cell.fill.and_then(|c: CellColor| color(c, wb)),
            ink: color(cell.font, wb),
            bold: cell.bold,
            borders: [edge(b.left), edge(b.right), edge(b.top), edge(b.bottom)],
        }
    };
    (0..rows)
        .map(|row| (0..cols).map(|col| mini(row, col)).collect())
        .collect()
}

/// Pictures of PivotTable styles, taken from a small one that wears each in turn: how a style
/// colours a report is the engine's own business.
fn pivot_tiles(wb: &Workbook) -> Vec<(String, Vec<Vec<Mini>>)> {
    let mut book = Book::new();
    for (cell, input) in [
        ("A1", "Kind"),
        ("B1", "Year"),
        ("C1", "Sum"),
        ("A2", "a"),
        ("B2", "x"),
        ("C2", "1"),
        ("A3", "b"),
        ("B3", "y"),
        ("C3", "2"),
    ] {
        book.run("cell.set", json!({"cell": cell, "input": input}));
    }
    let made = book.run(
        "insert.pivotTable",
        json!({"source": "A1:C3", "destination": "E1", "rows": ["Kind"], "columns": ["Year"],
               "values": ["Sum"]}),
    );
    if made.is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (kind, count) in [("Light", 28), ("Medium", 28), ("Dark", 28)] {
        for number in 1..=count {
            let name = format!("PivotStyle{kind}{number}");
            // Refused, it would still wear the one before.
            if book.run("pivot.style", json!({"style": name})).is_none() {
                continue;
            }
            let (Some(scratch), Some(sheet)) = (book.workbook(), book.sheet()) else {
                continue;
            };
            let range = sheet.pivots.first().and_then(|p| p.last_range);
            let Some(range) = range else { continue };
            let cell = |row, col| {
                let style = scratch.styles.get(sheet.style_id(CellRef::new(row, col)));
                // The colours of the theme are those of the workbook on screen.
                Mini::of(style, wb)
            };
            let cells = (range.start.row..=range.end.row)
                .map(|row| {
                    (range.start.col..=range.end.col)
                        .map(|col| cell(row, col))
                        .collect()
                })
                .collect();
            out.push((name, cells));
        }
    }
    out
}

/// Where a cell style belongs, by its name.
fn cell_group(name: &str) -> &'static str {
    match name {
        "Normal" | "Bad" | "Good" | "Neutral" => "Good, Bad and Neutral",
        "Title" | "Total" => "Titles and Headings",
        _ if name.starts_with("Heading") => "Titles and Headings",
        _ if name.contains("Accent") => "Themed",
        _ if ["Comma", "Currency", "Percent"]
            .iter()
            .any(|f| name.starts_with(f)) =>
        {
            "Number Format"
        }
        _ => "Data and Model",
    }
}

/// The tiles under their headings, in the order they are shown.
fn tiles(styles: Styles, wb: &Workbook, current: Option<&str>) -> Vec<(&'static str, Vec<Tile>)> {
    let mut groups: Vec<(&'static str, Vec<Tile>)> = Vec::new();
    let mut add = |group: &'static str, tile: Tile| match groups.iter_mut().find(|g| g.0 == group) {
        Some((_, tiles)) => tiles.push(tile),
        None => groups.push((group, vec![tile])),
    };
    let picture = |name: String, cells| {
        let (label, kind) = spoken(&name);
        let tile = Tile {
            name,
            label,
            cells,
            font: None,
            place: Rect::default(),
        };
        (kind, tile)
    };
    match styles {
        Styles::Tables => {
            for name in tables::gallery() {
                let cells = table_tile(&name, wb);
                let (kind, tile) = picture(name, cells);
                add(kind, tile);
            }
        }
        Styles::Pivots => {
            // The engine draws many of a kind alike. Each look is offered once, by the name that
            // is on if it is one of those.
            let mut looks: Vec<(String, Vec<Vec<Mini>>)> = Vec::new();
            for (name, cells) in pivot_tiles(wb) {
                let kind = spoken(&name).1;
                let same = |l: &&mut (String, _)| spoken(&l.0).1 == kind && l.1 == cells;
                match looks.iter_mut().find(same) {
                    Some(look) if current == Some(&name) => look.0 = name,
                    Some(_) => {}
                    None => looks.push((name, cells)),
                }
            }
            for (name, cells) in looks {
                let (kind, tile) = picture(name, cells);
                add(kind, tile);
            }
        }
        Styles::Cells => {
            let own = wb.cell_styles.iter();
            // The workbook's own take the place of the engine's of the same name.
            let has = |name: &str| own.clone().any(|(n, _)| n.eq_ignore_ascii_case(name));
            let built_in = |name: &&'static str| {
                let style = builtin_cell_style(name, &wb.theme)?;
                Some(((*name).to_string(), style, cell_group(name)))
            };
            let mine = own.clone().map(|(name, style)| {
                let known = CELL_STYLE_NAMES
                    .iter()
                    .find(|n| n.eq_ignore_ascii_case(name));
                let group = known.map_or("Custom", |n| cell_group(n));
                (name.clone(), style.clone(), group)
            });
            let rest = CELL_STYLE_NAMES.iter().filter(|n| !has(n));
            let mut all: Vec<_> = mine.chain(rest.filter_map(built_in)).collect();
            let order = [
                "Custom",
                "Good, Bad and Neutral",
                "Data and Model",
                "Titles and Headings",
                "Themed",
                "Number Format",
            ];
            all.sort_by_key(|(_, _, group)| order.iter().position(|o| o == group));
            for (name, style, group) in all {
                let tile = Tile {
                    label: name.clone(),
                    name,
                    cells: vec![vec![Mini::of(&style, wb)]],
                    font: Some((style.font.bold, style.font.italic)),
                    place: Rect::default(),
                };
                add(group, tile);
            }
        }
    }
    groups
}

/// The pictures. The one the keyboard or the pointer is on is `at`.
struct Gallery {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    tiles: Vec<Tile>,
    /// What is written over each group, and where.
    headings: Vec<(&'static str, f64)>,
    size: Size,
    at: Rc<Cell<Option<usize>>>,
    current: Option<usize>,
    pressed: Option<usize>,
    offset: Rc<Cell<f64>>,
    viewport: Rc<Cell<Rect>>,
    font: Arc<Font>,
    fonts: Arc<FontBook>,
    take: Box<dyn Fn(&str)>,
}

/// Puts the tiles in their places, `y` down from the top, and says how tall it all is.
fn arrange(
    styles: Styles,
    groups: Vec<(&'static str, Vec<Tile>)>,
) -> (Vec<Tile>, Vec<(&'static str, f64)>, Size) {
    let (across, size) = (styles.across(), styles.tile());
    let (mut out, mut headings, mut y) = (Vec::new(), Vec::new(), 0.0);
    for (heading, tiles) in groups {
        headings.push((heading, y));
        y += HEADING;
        let rows = tiles.len().div_ceil(across);
        for (i, mut tile) in tiles.into_iter().enumerate() {
            let (col, row) = ((i % across) as f64, (i / across) as f64);
            tile.place = Rect::new(
                2.0 + col * (size.width + GAP),
                y + row * (size.height + GAP),
                size.width,
                size.height,
            );
            out.push(tile);
        }
        y += rows as f64 * (size.height + GAP) + 6.0;
    }
    let width = 4.0 + across as f64 * (size.width + GAP) - GAP;
    (out, headings, Size::new(width, y))
}

impl Gallery {
    fn tile_at(&self, pos: Point) -> Option<usize> {
        let y = self.bounds.height - pos.y;
        let inside = |t: &Tile| t.place.contains(Point::new(pos.x, y));
        self.tiles.iter().position(inside)
    }

    fn point(&mut self, to: Option<usize>) {
        if self.at.replace(to) != to {
            agg_gui::animation::request_layout();
            agg_gui::animation::request_draw();
        }
    }

    /// Moves to the tile nearest to this one in the next row that way.
    fn step_rows(&self, from: usize, down: bool) -> usize {
        let here = self.tiles[from].place;
        let row = |t: &Tile| t.place.y;
        let there = self.tiles.iter().map(row).filter(|y| {
            if down {
                *y > here.y + 1.0
            } else {
                *y < here.y - 1.0
            }
        });
        let next = if down {
            there.reduce(f64::min)
        } else {
            there.reduce(f64::max)
        };
        let Some(y) = next else { return from };
        let in_row = self
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.place.y == y);
        let off = |t: &Tile| (t.place.x - here.x).abs();
        in_row
            .min_by(|a, b| off(a.1).total_cmp(&off(b.1)))
            .map_or(from, |(i, _)| i)
    }

    fn go(&mut self, to: usize) {
        self.point(Some(to));
        let (place, view) = (self.tiles[to].place, self.viewport.get().height);
        // The first row comes with its heading.
        let top = if place.y <= HEADING {
            0.0
        } else {
            place.y - 4.0
        };
        let bottom = place.y + place.height + 4.0;
        let offset = self.offset.get().max(bottom - view).min(top).max(0.0);
        self.offset.set(offset);
    }

    fn key(&mut self, key: &Key) -> bool {
        let last = self.tiles.len().saturating_sub(1);
        let Some(at) = self
            .at
            .get()
            .or(self.current)
            .or(Some(0))
            .filter(|a| *a <= last)
        else {
            return false;
        };
        // The first key shows where the keyboard is.
        let fresh = self.at.get().is_none();
        let to = match key {
            Key::Enter | Key::Char(' ') if !fresh => {
                (self.take)(&self.tiles[at].name);
                return true;
            }
            _ if fresh && matches!(key, Key::ArrowLeft | Key::ArrowRight) => at,
            _ if fresh && matches!(key, Key::ArrowUp | Key::ArrowDown) => at,
            Key::ArrowLeft => at.saturating_sub(1),
            Key::ArrowRight => (at + 1).min(last),
            Key::ArrowUp => self.step_rows(at, false),
            Key::ArrowDown => self.step_rows(at, true),
            Key::Home => 0,
            Key::End => last,
            _ => return false,
        };
        self.go(to);
        true
    }

    fn paint_tile(&self, ctx: &mut dyn DrawCtx, tile: &Tile) {
        let p = tile.place;
        let up = self.bounds.height;
        let mut fill = |x: f64, y: f64, w: f64, h: f64, color: Color| {
            ctx.set_fill_color(color);
            ctx.begin_path();
            ctx.rect(x, up - y - h, w, h);
            ctx.fill();
        };
        // The sheet is paper, also where the interface is dark.
        fill(p.x, p.y, p.width, p.height, Color::white());
        let inset = if tile.font.is_some() { 1.0 } else { 6.0 };
        let (rows, cols) = (tile.cells.len(), tile.cells.first().map_or(0, Vec::len));
        let across =
            |i: usize| (p.x + inset + (p.width - 2.0 * inset) * i as f64 / cols as f64).round();
        let down =
            |i: usize| (p.y + inset + (p.height - 2.0 * inset) * i as f64 / rows as f64).round();
        for (r, row) in tile.cells.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let (x0, x1, y0, y1) = (across(c), across(c + 1), down(r), down(r + 1));
                if let Some(color) = cell.fill {
                    fill(x0, y0, x1 - x0, y1 - y0, color);
                }
                if tile.font.is_none() {
                    // A dash stands for what is written there.
                    let thick = if cell.bold { 2.0 } else { 1.0 };
                    let ink = cell.ink.unwrap_or(Color::black()).with_alpha(0.8);
                    let middle = ((y0 + y1) / 2.0 - thick / 2.0).round();
                    fill(x0 + 3.0, middle, (x1 - x0 - 6.0).max(1.0), thick, ink);
                }
            }
        }
        // Over the fills, which would cover those of the cells before.
        for (r, row) in tile.cells.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let (x0, x1, y0, y1) = (across(c), across(c + 1), down(r), down(r + 1));
                let [left, right, top, bottom] = cell.borders;
                for (color, (x, y, w, h)) in [
                    (left, (x0, y0, 1.0, y1 - y0)),
                    (right, (x1 - 1.0, y0, 1.0, y1 - y0)),
                    (top, (x0, y0, x1 - x0, 1.0)),
                    (bottom, (x0, y1 - 1.0, x1 - x0, 1.0)),
                ] {
                    if let Some(color) = color {
                        fill(x, y, w, h, color);
                    }
                }
            }
        }
        if let (Some((bold, italic)), Some(cell)) = (tile.font, tile.cells[0].first()) {
            ctx.set_font(Arc::clone(self.fonts.face("", bold, italic)));
            ctx.set_font_size(12.0);
            ctx.set_fill_color(cell.ink.unwrap_or(Color::black()));
            let room = p.width - 12.0;
            let text = agg_gui::widgets::table_clip_text_to_width(&*ctx, &tile.label, room);
            ctx.fill_text(&text, p.x + 6.0, up - p.y - p.height / 2.0 - 4.0);
        }
    }
}

impl Widget for Gallery {
    fn type_name(&self) -> &'static str {
        "StyleGallery"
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
    fn is_focusable(&self) -> bool {
        true
    }
    fn focus_id(&self) -> Option<agg_gui::focus::FocusId> {
        Some(FIRST_FIELD)
    }
    fn access_node(&self) -> Option<AccessNode> {
        let mut node = AccessNode::new(AccessRole::ListBox).with_name("Styles");
        let count = self.tiles.len();
        for (i, tile) in self.tiles.iter().enumerate() {
            let p = tile.place;
            let at = Rect::new(p.x, self.bounds.height - p.y - p.height, p.width, p.height);
            let told = AccessNode::new(AccessRole::ListBoxOption)
                .with_name(tile.label.as_str())
                .with_selected(self.current == Some(i))
                .with_position(AccessPosition::new(i, count))
                .with_action(AccessActionKind::Click)
                .with_action(AccessActionKind::ScrollIntoView);
            node = node.with_virtual_child(AccessVirtualChild::new(i as u64, at, told));
        }
        let active = self.at.get().or(self.current).map(|i| i as u64);
        Some(node.with_active_child(active))
    }
    fn perform_access_action(&mut self, action: &AccessAction, part: Option<u64>) -> bool {
        let Some(at) = part.map(|p| p as usize).filter(|p| *p < self.tiles.len()) else {
            return false;
        };
        match action {
            AccessAction::Click => (self.take)(&self.tiles[at].name),
            AccessAction::ScrollIntoView => self.go(at),
            _ => return false,
        }
        true
    }

    fn layout(&mut self, _available: Size) -> Size {
        self.size
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let up = self.bounds.height;
        for (heading, y) in &self.headings {
            ctx.set_font(Arc::clone(&self.font));
            ctx.set_font_size(12.0);
            ctx.set_fill_color(TEXT.now());
            ctx.fill_text(heading, 2.0, up - y - 17.0);
        }
        for (i, tile) in self.tiles.iter().enumerate() {
            self.paint_tile(ctx, tile);
            let (pointed, on) = (self.at.get() == Some(i), self.current == Some(i));
            let (color, width) = match (pointed, on) {
                (true, _) => (ACCENT, 2.0),
                (_, true) => (TEXT.now(), 2.0),
                _ => (RULE.now(), 1.0),
            };
            let p = tile.place;
            let half = width / 2.0;
            ctx.set_stroke_color(color);
            ctx.set_line_width(width);
            ctx.begin_path();
            ctx.rect(
                p.x + half - width + 1.0,
                up - p.y - p.height + half - width + 1.0,
                p.width + width - 2.0,
                p.height + width - 2.0,
            );
            ctx.stroke();
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::MouseMove { pos } => {
                let to = self.tile_at(*pos);
                self.point(to);
                EventResult::Ignored
            }
            Event::MouseDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                self.pressed = self.tile_at(*pos);
                self.point(self.pressed);
                EventResult::Consumed
            }
            Event::MouseUp {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                let pressed = self.pressed.take();
                if let Some(at) = self.tile_at(*pos).filter(|at| pressed == Some(*at)) {
                    (self.take)(&self.tiles[at].name);
                }
                EventResult::Consumed
            }
            Event::KeyDown { key, modifiers } if !modifiers.ctrl && !modifiers.meta => {
                if self.key(key) {
                    EventResult::Consumed
                } else {
                    EventResult::Ignored
                }
            }
            _ => EventResult::Ignored,
        }
    }
}

pub(super) fn content(
    book: &SharedBook,
    fonts: &Arc<FontBook>,
    open: &OpenGallery,
) -> (Box<dyn Widget>, Size) {
    let font = &fonts.ui();
    let borrowed = book.borrow();
    let groups = borrowed.workbook().map_or_else(Vec::new, |wb| {
        tiles(open.styles, wb, open.current.as_deref())
    });
    let (tiles, headings, size) = arrange(open.styles, groups);
    let named = |t: &Tile| Some(&t.name) == open.current.as_ref();
    let current = tiles.iter().position(named);
    let labels: Vec<String> = tiles.iter().map(|t| t.label.clone()).collect();
    // Opens with the one that is on in view.
    let start = current.map_or(0.0, |i| (tiles[i].place.y - 200.0).max(0.0));
    let (at, offset) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(start)));
    let viewport = Rc::new(Cell::new(Rect::default()));
    let (pick, command, key) = (Rc::clone(book), open.command.clone(), open.styles.key());
    let gallery = Gallery {
        bounds: Rect::default(),
        children: Vec::new(),
        tiles,
        headings,
        size,
        at: Rc::clone(&at),
        current,
        pressed: None,
        offset: Rc::clone(&offset),
        viewport: Rc::clone(&viewport),
        font: Arc::clone(font),
        fonts: Arc::clone(fonts),
        take: Box::new(move |name| {
            let mut book = pick.borrow_mut();
            book.close_dialog();
            let params = Json::Object([(key.to_string(), json!(name))].into_iter().collect());
            book.queue(Invoke::new(command.clone(), params));
        }),
    };
    agg_gui::focus::request_focus(FIRST_FIELD);
    let scroll = ScrollView::new(Box::new(gallery))
        .with_offset_cell(offset)
        .with_viewport_cell(viewport);
    // The name of the one that is pointed at, or on.
    let (watched, face) = (Rc::clone(&at), Arc::clone(font));
    let caption = Rebuilder::new(
        move || watched.get().map_or(0, |i| i as u64 + 1),
        move || {
            let text = at.get().or(current).and_then(|i| labels.get(i));
            let text = text.map_or("", String::as_str);
            Box::new(Label::new(text, Arc::clone(&face)).with_font_size(TEXT_SIZE))
        },
    )
    .with_h_anchor(HAnchor::STRETCH);
    let body = agg_gui::FlexColumn::new()
        .with_gap(8.0)
        .with_h_anchor(HAnchor::STRETCH)
        .with_v_anchor(agg_gui::VAnchor::STRETCH)
        .add_flex(Box::new(scroll), 1.0)
        .add(Box::new(caption));
    let cancel = cancel_button(book, font, "Cancel");
    let title = crate::commands::label(&open.command);
    (
        frame(font, title, Box::new(body), vec![cancel]),
        Size::new(size.width + SIDE + 40.0, (size.height + 170.0).min(560.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(styles: Styles, book: &Book) -> Vec<Tile> {
        let groups = tiles(styles, book.workbook().expect("a workbook"), None);
        groups.into_iter().flat_map(|g| g.1).collect()
    }

    #[test]
    fn the_engine_takes_every_style_that_is_offered() {
        let mut book = Book::new();
        for tile in all(Styles::Cells, &book) {
            let took = book.run("home.cellStyle", json!({"range": "A1", "name": tile.name}));
            assert!(took.is_some(), "{}: {:?}", tile.name, book.message);
        }
        assert_eq!(all(Styles::Cells, &book).len(), CELL_STYLE_NAMES.len());
    }

    /// The pictures of the PivotTable styles come from a report made for them.
    #[test]
    fn pivot_styles_have_their_own_colours() {
        let book = Book::new();
        let tiles = all(Styles::Pivots, &book);
        assert_eq!(pivot_tiles(book.workbook().expect("a workbook")).len(), 84);
        assert_eq!(tiles.len(), 21, "each look once");
        let wb = book.workbook().expect("a workbook");
        let on = super::tiles(Styles::Pivots, wb, Some("PivotStyleDark20"));
        let dark: Vec<&str> = on[2].1.iter().map(|t| t.label.as_str()).collect();
        let all = [
            "Dark 1", "Dark 2", "Dark 3", "Dark 4", "Dark 5", "Dark 20", "Dark 7",
        ];
        assert_eq!(dark, all, "the one that is on, in its place");
        let head = |label: &str| {
            let tile = tiles.iter().find(|t| t.label == label).expect(label);
            assert!(tile.cells.len() > 3 && tile.cells[0].len() > 2);
            tile.cells[0][0].fill
        };
        assert!(head("Medium 2").is_some());
        assert_ne!(head("Medium 2"), head("Medium 3"));
        assert_ne!(head("Medium 2"), head("Light 2"));
    }

    #[test]
    fn a_style_of_the_workbooks_own_comes_first() {
        let mut book = Book::new();
        let made = book.run("home.newCellStyle", json!({"name": "House", "cell": "A1"}));
        assert!(made.is_some(), "{:?}", book.message);
        assert_eq!(all(Styles::Cells, &book)[0].name, "House");
    }
}
