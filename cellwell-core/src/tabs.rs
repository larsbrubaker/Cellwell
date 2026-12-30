//! The strip below the grid: the sheet tabs, the sums of the selected cells, and the zoom.
//!
//! A press shows a sheet, a double press renames it, a drag moves it, and a right click opens
//! its menu. Tabs that do not fit are scrolled with the wheel or the arrows before them, and a right
//! click on those lists the sheets; the active one is kept in view.

use std::rc::Rc;
use std::sync::Arc;

use agg_gui::text::measure_advance;
use agg_gui::widgets::menu::{MenuEntry, MenuItem};
use agg_gui::{AccessAction, AccessActionKind, AccessNode, AccessPosition, AccessRole};
use agg_gui::{
    AccessVirtualChild, Color, DrawCtx, Event, EventResult, Font, MouseButton, Point, Rect, Size,
    Widget,
};
use gridcraft_engine::display;
use gridcraft_engine::model::Visibility;
use serde_json::{Value as Json, json};

use crate::book::{SharedBook, SheetKey};
use crate::commands::Invoke;
use crate::context::{self, ContextMenu};
use crate::strips::{BASELINE, DIM, FIELD, FONT_SIZE, RULE, STRIP, TEXT, fill, leaf};

/// Before the first tab.
const MARGIN: f64 = 8.0;
/// Each of the arrows before tabs that do not fit.
const ARROW: f64 = 20.0;
/// The button that adds a sheet.
const ADD: f64 = 28.0;
/// The zoom's minus and plus, and the percentage between them.
const ZOOM_BUTTON: f64 = 24.0;
const ZOOM_TEXT: f64 = 46.0;
/// How far a tab is dragged before it moves.
const DRAG: f64 = 5.0;

struct Tab {
    sheet: usize,
    left: f64,
    right: f64,
    name: String,
    color: Option<Color>,
}

/// A tab being dragged.
struct Lifted {
    sheet: usize,
    from: f64,
    at: f64,
    moving: bool,
}

/// What a press on the strip lands on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    /// An arrow; `true` goes on to the later sheets.
    Arrow(bool),
    Tab(usize),
    Add,
    ZoomOut,
    Zoom,
    ZoomIn,
}

/// The buttons that are always there, in the order they are told of.
const BUTTONS: [Part; 4] = [Part::Add, Part::ZoomOut, Part::Zoom, Part::ZoomIn];

pub struct TabStrip {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    book: SharedBook,
    font: Arc<Font>,
    tabs: Vec<Tab>,
    scroll: f64,
    /// The furthest they scroll, zero when they all fit.
    past: f64,
    /// Where the button for a new sheet is.
    add: f64,
    /// The sheet last scrolled to.
    shown: Option<(u64, usize, usize)>,
    lifted: Option<Lifted>,
    menu: ContextMenu,
    /// The sums shown, for the selection they were added up from: adding up a whole column on
    /// every frame would slow scrolling.
    sums: Option<(SheetKey, String, String)>,
}

impl TabStrip {
    pub fn new(book: SharedBook, font: Arc<Font>) -> Self {
        Self {
            bounds: Rect::default(),
            children: Vec::new(),
            menu: ContextMenu::new(Rc::clone(&book), Arc::clone(&font)),
            book,
            font,
            tabs: Vec::new(),
            scroll: 0.0,
            past: 0.0,
            add: MARGIN,
            shown: None,
            lifted: None,
            sums: None,
        }
    }

    fn sums(&mut self) -> String {
        let book = self.book.borrow();
        let selection = book.selection();
        let recording = book.session.is_recording();
        let stats = book.session.prefs.status_bar;
        let selecting = book.selecting.text();
        let area = format!("{} {recording} {selecting} {stats:?}", selection.a1());
        let key = book.key();
        if let Some((k, a, text)) = &self.sums
            && *k == key
            && *a == area
        {
            return text.clone();
        }
        let text = match book.sheet() {
            Some(sheet) if !selection.is_single_cell() => {
                let s = display::stats(sheet, &selection.ranges);
                let show = |n: f64| {
                    let region = book.session.region();
                    gridcraft_engine::numfmt::format_general_fit_in(n, 11, region)
                        .unwrap_or_default()
                };
                let numbers = s.numeric > 0;
                let parts = [
                    (
                        stats.average && numbers,
                        "Average",
                        s.sum / s.numeric as f64,
                    ),
                    (stats.count && s.count > 1, "Count", s.count as f64),
                    (
                        stats.numerical_count && numbers,
                        "Numbers",
                        s.numeric as f64,
                    ),
                    (stats.minimum && numbers, "Min", s.min),
                    (stats.maximum && numbers, "Max", s.max),
                    (stats.sum && numbers, "Sum", s.sum),
                ];
                let said = parts.iter().filter(|(on, ..)| *on);
                let said: Vec<String> = said
                    .map(|(_, name, n)| format!("{name}: {}", show(*n)))
                    .collect();
                said.join("   ")
            }
            _ => String::new(),
        };
        let text = match book.circular() {
            Some(said) => format!("{said}   {text}"),
            None => text,
        };
        let text = if recording {
            format!("Recording a macro   {text}")
        } else {
            text
        };
        let text = if selecting.is_empty() {
            text
        } else {
            format!("{selecting}   {text}")
        };
        drop(book);
        self.sums = Some((key, area, text.clone()));
        text
    }

    /// Which sums are shown, each a row that turns it on or off.
    fn sums_menu(&self) -> Vec<MenuEntry> {
        let form = &crate::commands::forms_lists::STATUS_BAR;
        let now = (form.initial)(&self.book.borrow());
        let row = |field: &crate::commands::Field| {
            let on = now[field.key].as_bool().unwrap_or(false);
            let act = Invoke::new(form.command, json!({field.key: !on}));
            let item = MenuItem::action(field.label, act.to_action());
            item.checked(on).into()
        };
        form.fields.iter().map(row).collect()
    }

    /// Where the zoom starts.
    fn zoom_left(&self) -> f64 {
        self.bounds.width - 2.0 * ZOOM_BUTTON - ZOOM_TEXT - 4.0
    }

    /// The room for the tabs, the add button at its end included.
    fn room(&mut self) -> f64 {
        let sums = self.sums();
        let wide = if sums.is_empty() {
            0.0
        } else {
            measure_advance(&self.font, &sums, FONT_SIZE) + 24.0
        };
        // The sums give way before the last tab does.
        (self.zoom_left() - wide).max(MARGIN + ADD + 60.0)
    }

    /// Places the tabs, and brings the active one into view when it has changed.
    fn place(&mut self) {
        let room = self.room();
        self.tabs.clear();
        let mut x = MARGIN;
        let mut active = None;
        {
            let book = self.book.borrow();
            let Some(wb) = book.workbook() else { return };
            let tabs = if wb.view.show_sheet_tabs {
                wb.sheets.as_slice()
            } else {
                &[]
            };
            for (sheet, s) in tabs.iter().enumerate() {
                if s.visibility != Visibility::Visible {
                    continue;
                }
                let wide = measure_advance(&self.font, &s.name, FONT_SIZE) + 24.0;
                if sheet == wb.active_sheet() {
                    let doc = book.key().doc;
                    active = Some(((doc, sheet, wb.sheets.len()), x, x + wide));
                }
                self.tabs.push(Tab {
                    sheet,
                    left: x,
                    right: x + wide,
                    name: s.name.to_string(),
                    color: s.tab_color.and_then(|c| crate::look::color(c, wb)),
                });
                x += wide;
            }
        }
        let past = (x + ADD - room).max(0.0);
        // The arrows take their room from the tabs.
        let arrows = if past > 0.0 { 2.0 * ARROW } else { 0.0 };
        let (room, past) = (room - arrows, past + arrows);
        self.past = past;
        if let Some((key, left, right)) = active
            && self.shown != Some(key)
        {
            self.shown = Some(key);
            self.scroll = self.scroll.clamp(
                (right + ADD - room).max(0.0),
                (left - MARGIN).max(0.0).max(right + ADD - room),
            );
        }
        self.scroll = self.scroll.clamp(0.0, past);
        for tab in &mut self.tabs {
            tab.left += arrows - self.scroll;
            tab.right += arrows - self.scroll;
        }
        // It stays in sight when the tabs do not.
        let end = self.tabs.last().map_or(MARGIN, |t| t.right);
        self.add = end.min(self.room() - ADD).max(self.first());
    }

    /// Where the button that adds a sheet starts.
    fn add_left(&self) -> f64 {
        self.add
    }

    /// Where the tabs start showing.
    fn first(&self) -> f64 {
        if self.past > 0.0 {
            MARGIN + 2.0 * ARROW
        } else {
            0.0
        }
    }

    /// Scrolls the next tab that is cut off into view, or with `far` the first or last.
    fn step(&mut self, on: bool, far: bool) {
        let (first, room) = (self.first(), self.room());
        let by = match on {
            _ if far => self.past * if on { 1.0 } else { -1.0 },
            true => {
                let cut = self.tabs.iter().find(|t| t.right > room - ADD + 1.0);
                cut.map_or(self.past, |t| t.right + ADD - room)
            }
            false => {
                let cut = self.tabs.iter().rev().find(|t| t.left < first - 1.0);
                cut.map_or(-self.past, |t| t.left - first)
            }
        };
        self.scroll += by;
        self.place();
    }

    /// Every sheet that is shown, to go to.
    fn list(&self) -> Vec<MenuEntry> {
        let active = self.book.borrow().key().sheet;
        let row = |tab: &Tab| {
            let act = Invoke::new("sheet.activate", json!({"sheet": tab.sheet}));
            let item = MenuItem::action(tab.name.as_str(), act.to_action());
            item.checked(tab.sheet == active).into()
        };
        self.tabs.iter().map(row).collect()
    }

    /// The tabs, the buttons and the sums, for a screen reader.
    fn tell(&self) -> AccessNode {
        let mut node = AccessNode::new(AccessRole::Group).with_name("Sheets");
        let mut list = AccessNode::new(AccessRole::TabList).with_name("Sheets");
        let h = self.bounds.height;
        let active = self.book.borrow().key().sheet;
        let count = self.tabs.len();
        let place = |key: u64, (from, to): (f64, f64), told: AccessNode| {
            let at = Rect::new(from, 0.0, to - from, h);
            AccessVirtualChild::new(key, at, told)
        };
        for (i, tab) in self.tabs.iter().enumerate() {
            let told = AccessNode::new(AccessRole::Tab)
                .with_name(tab.name.as_str())
                .with_selected(tab.sheet == active)
                .with_position(AccessPosition::new(i, count))
                .with_action(AccessActionKind::Click);
            let key = BUTTONS.len() as u64 + tab.sheet as u64;
            list = list.with_virtual_child(place(key, (tab.left, tab.right), told));
        }
        let whole = (MARGIN, self.add_left());
        node = node.with_virtual_child(place(u64::MAX - 1, whole, list));
        let zoom = self.zoom_left();
        let plus = zoom + ZOOM_BUTTON + ZOOM_TEXT;
        let places = [
            (self.add_left(), self.add_left() + ADD),
            (zoom, zoom + ZOOM_BUTTON),
            (zoom + ZOOM_BUTTON, plus),
            (plus, plus + ZOOM_BUTTON),
        ];
        let percent = self.book.borrow().sheet().map_or(100, |s| s.zoom);
        for (i, (part, at)) in BUTTONS.iter().zip(places).enumerate() {
            let name = match part {
                Part::Add => "New sheet".to_string(),
                Part::ZoomOut => "Zoom out".into(),
                Part::ZoomIn => "Zoom in".into(),
                _ => format!("Zoom, {percent}%"),
            };
            let told = AccessNode::new(AccessRole::Button)
                .with_name(name)
                .with_action(AccessActionKind::Click);
            node = node.with_virtual_child(place(i as u64, at, told));
        }
        if let Some((_, _, sums)) = self.sums.as_ref().filter(|s| !s.2.is_empty()) {
            let told = AccessNode::new(AccessRole::Label).with_name(sums.as_str());
            let wide = measure_advance(&self.font, sums, FONT_SIZE);
            node = node.with_virtual_child(place(u64::MAX, (zoom - wide - 12.0, zoom), told));
        }
        self.menu.tell(node)
    }

    fn part(&mut self, x: f64) -> Option<Part> {
        let zoom = self.zoom_left();
        if x >= zoom {
            return Some(if x < zoom + ZOOM_BUTTON {
                Part::ZoomOut
            } else if x < zoom + ZOOM_BUTTON + ZOOM_TEXT {
                Part::Zoom
            } else {
                Part::ZoomIn
            });
        }
        if x >= self.room() {
            return None;
        }
        if x < self.first() {
            let from = x - MARGIN;
            return (from >= 0.0).then_some(Part::Arrow(from >= ARROW));
        }
        let add = self.add_left();
        if (add..add + ADD).contains(&x) {
            return Some(Part::Add);
        }
        self.tabs
            .iter()
            .find(|t| (t.left..t.right).contains(&x))
            .map(|t| Part::Tab(t.sheet))
    }

    fn run(&self, id: &str, params: Json) {
        self.book.borrow_mut().queue(Invoke::new(id, params));
    }

    /// The next step of zoom in tens.
    fn zoom_step(&self, up: bool) {
        let mut book = self.book.borrow_mut();
        book.zoom_step(up);
    }

    fn press(&mut self, pos: Point) -> EventResult {
        let Some(part) = self.part(pos.x) else {
            return EventResult::Ignored;
        };
        self.press_part(part, pos)
    }

    fn press_part(&mut self, part: Part, pos: Point) -> EventResult {
        // Taking the keyboard back to the grid commits an open editor, to its own sheet. A
        // formula stays open over the switch, to point at the other sheet's cells.
        let looking =
            matches!(part, Part::Tab(_) | Part::Arrow(_)) && self.book.borrow().typing_formula();
        if !looking {
            agg_gui::focus::request_focus(crate::grid::GRID_FOCUS);
        }
        match part {
            Part::Arrow(on) => {
                let mods = agg_gui::current_modifiers();
                self.step(on, mods.ctrl || mods.meta);
            }
            Part::Tab(sheet) => {
                self.book
                    .borrow_mut()
                    .run("sheet.activate", json!({"sheet": sheet}));
                if agg_gui::event::current_click_count() == 2 {
                    self.run("sheet.rename", json!({}));
                } else {
                    self.lifted = Some(Lifted {
                        sheet,
                        from: pos.x,
                        at: pos.x,
                        moving: false,
                    });
                }
            }
            Part::Add => {
                let after = self.book.borrow().key().sheet + 1;
                self.run("home.insertSheet", json!({"before": after}));
            }
            Part::ZoomOut => self.zoom_step(false),
            Part::ZoomIn => self.zoom_step(true),
            Part::Zoom => self.run("view.zoom", json!({})),
        }
        agg_gui::animation::request_draw();
        EventResult::Consumed
    }

    /// Which tab a lifted one would come before, as a place in `tabs`.
    fn slot(&self, x: f64) -> usize {
        self.tabs
            .iter()
            .filter(|t| (t.left + t.right) / 2.0 < x)
            .count()
    }

    /// Puts a lifted tab where it was dropped, or a copy of its sheet.
    fn drop_tab(&mut self, copy: bool) {
        let Some(lifted) = self.lifted.take().filter(|l| l.moving) else {
            return;
        };
        agg_gui::animation::request_draw();
        let slot = self.slot(lifted.at);
        // Among all the sheets, hidden ones too: just before the tab there, or after the last.
        let before = match self.tabs.get(slot) {
            Some(tab) => tab.sheet,
            None => self.tabs.last().map_or(0, |t| t.sheet + 1),
        };
        if copy {
            let params = json!({"sheet": lifted.sheet, "to": before, "copy": true});
            return self.run("sheet.move", params);
        }
        // The engine counts places without the sheet that moves.
        let to = before - usize::from(before > lifted.sheet);
        if to != lifted.sheet {
            self.run("sheet.move", json!({"sheet": lifted.sheet, "to": to}));
        }
    }
}

impl Widget for TabStrip {
    leaf!("TabStrip");

    fn access_node(&self) -> Option<AccessNode> {
        Some(self.tell())
    }

    fn perform_access_action(&mut self, action: &AccessAction, part: Option<u64>) -> bool {
        if let Some(done) = self.menu.asked(action, part) {
            return done;
        }
        let Some(key) = part.filter(|_| *action == AccessAction::Click) else {
            return false;
        };
        let part = match BUTTONS.get(key as usize) {
            Some(button) => *button,
            None => {
                let sheet = key as usize - BUTTONS.len();
                if !self.tabs.iter().any(|t| t.sheet == sheet) {
                    return false;
                }
                Part::Tab(sheet)
            }
        };
        let done = self.press_part(part, Point::default()).is_consumed();
        // Pressed, not held.
        self.lifted = None;
        done
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        self.menu.sync(ctx);
        self.place();
        let (w, h) = (self.bounds.width, self.bounds.height);
        let (room, sums, add, zoom_left) =
            (self.room(), self.sums(), self.add_left(), self.zoom_left());
        fill(ctx, STRIP.now(), 0.0, 0.0, w, h);
        fill(ctx, RULE.now(), 0.0, h - 1.0, w, 1.0);
        ctx.set_font(Arc::clone(&self.font));
        ctx.set_font_size(FONT_SIZE);

        let (active, zoom) = {
            let book = self.book.borrow();
            let zoom = book.sheet().map_or(100, |s| s.zoom);
            (book.key().sheet, zoom)
        };
        ctx.save();
        let first = self.first();
        if first > 0.0 {
            for on in [false, true] {
                let more = if on {
                    self.scroll < self.past
                } else {
                    self.scroll > 0.0
                };
                let x = MARGIN + if on { ARROW } else { 0.0 } + ARROW / 2.0;
                let (tip, back) = if on {
                    (x + 2.5, x - 2.5)
                } else {
                    (x - 2.5, x + 2.5)
                };
                ctx.set_fill_color(if more { TEXT.now() } else { RULE.now() });
                ctx.begin_path();
                ctx.move_to(tip, h / 2.0);
                ctx.line_to(back, h / 2.0 + 4.5);
                ctx.line_to(back, h / 2.0 - 4.5);
                ctx.close_path();
                ctx.fill();
            }
        }
        ctx.clip_rect(first, 0.0, (add + 1.0 - first).max(0.0), h);
        for tab in &self.tabs {
            let (x, wide) = (tab.left, tab.right - tab.left);
            let on = tab.sheet == active;
            if on {
                fill(ctx, FIELD.now(), x, 3.0, wide, h - 3.0);
                fill(ctx, crate::grid::ACCENT, x, 3.0, wide, 2.0);
            }
            if let Some(color) = tab.color {
                fill(ctx, color, x + 4.0, 5.0, wide - 8.0, 3.0);
            }
            ctx.set_fill_color(if on { TEXT.now() } else { DIM.now() });
            ctx.fill_text(&tab.name, x + 12.0, BASELINE);
        }
        if let Some(lifted) = self.lifted.as_ref().filter(|l| l.moving) {
            let slot = self.slot(lifted.at);
            let x = self.tabs.get(slot).map_or(add, |t| t.left);
            fill(ctx, TEXT.now(), x - 1.0, 3.0, 2.0, h - 3.0);
        }
        ctx.restore();

        ctx.set_fill_color(DIM.now());
        if add + ADD <= room + 1.0 {
            ctx.fill_text("+", add + 10.0, BASELINE);
        }
        let wide = measure_advance(&self.font, &sums, FONT_SIZE);
        ctx.fill_text(&sums, zoom_left - wide - 12.0, BASELINE);
        // Drawn, since the interface's font has no minus sign.
        fill(ctx, DIM.now(), zoom_left + 8.0, BASELINE + 4.0, 7.0, 1.0);
        let percent = format!("{zoom}%");
        let wide = measure_advance(&self.font, &percent, FONT_SIZE);
        let middle = zoom_left + ZOOM_BUTTON + (ZOOM_TEXT - wide) / 2.0;
        ctx.fill_text(&percent, middle, BASELINE);
        ctx.fill_text("+", zoom_left + ZOOM_BUTTON + ZOOM_TEXT + 8.0, BASELINE);
    }

    fn paint_global_overlay(&mut self, ctx: &mut dyn DrawCtx) {
        self.menu.paint(ctx);
    }

    fn has_active_modal(&self) -> bool {
        self.menu.is_open()
    }

    fn hit_test_global_overlay(&self, _pos: Point) -> bool {
        self.menu.is_open()
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if let Some(result) = self.menu.event(event) {
            return result;
        }
        match event {
            Event::MouseDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                self.place();
                self.press(*pos)
            }
            Event::MouseDown {
                pos,
                button: MouseButton::Right,
                ..
            } => {
                self.place();
                let part = self.part(pos.x);
                if part.is_none() {
                    self.menu.open_with(self.sums_menu(), *pos);
                    return EventResult::Consumed;
                }
                if matches!(part, Some(Part::Arrow(_))) {
                    self.menu.open_with(self.list(), *pos);
                    return EventResult::Consumed;
                }
                let Some(Part::Tab(sheet)) = part else {
                    return EventResult::Ignored;
                };
                agg_gui::focus::request_focus(crate::grid::GRID_FOCUS);
                self.book
                    .borrow_mut()
                    .run("sheet.activate", json!({"sheet": sheet}));
                self.menu.open(context::SHEETS, *pos);
                EventResult::Consumed
            }
            Event::MouseMove { pos } => {
                let Some(lifted) = &mut self.lifted else {
                    return EventResult::Ignored;
                };
                lifted.at = pos.x;
                lifted.moving |= (pos.x - lifted.from).abs() > DRAG;
                agg_gui::animation::request_draw();
                EventResult::Consumed
            }
            Event::MouseUp {
                button: MouseButton::Left,
                modifiers,
                ..
            } => {
                self.drop_tab(modifiers.ctrl || modifiers.alt || modifiers.meta);
                EventResult::Consumed
            }
            Event::MouseCaptureLost => {
                self.lifted = None;
                EventResult::Ignored
            }
            Event::MouseWheel {
                delta_x, delta_y, ..
            } => {
                self.scroll -= (delta_x + delta_y) * agg_gui::wheel::PIXELS_PER_NOTCH;
                self.place();
                agg_gui::animation::request_draw();
                EventResult::Consumed
            }
            _ => EventResult::Ignored,
        }
    }
}
