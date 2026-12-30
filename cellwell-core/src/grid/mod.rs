//! The grid widget: cells, headers, selection, scroll bars and the in-cell editor.
//!
//! - this file: the widget itself, its scroll position and its layout.
//! - [`paint`] does the drawing.
//! - [`input`] handles the pointer and keyboard.
//! - [`hand`]: resizing, filling and moving with the pointer.
//! - [`notes`]: notes, comments and links.
//! - [`paper`]: the page layout view.
//! - [`pages`]: page breaks, and [`breaks`]: moving them.
//! - [`freeze`]: moving the lines that end the frozen rows and columns.
//! - [`point`]: writing a formula by pointing at its cells.
//! - [`editor`] handles typing in a cell (an agg-gui `TextArea` placed over it).

mod breaks;
pub(crate) mod buttons;
mod chart_cells;
pub mod checks;
mod editor;
pub(crate) mod flags;
mod freeze;
mod hand;
mod headings;
mod icons;
mod input;
mod keys;
pub mod modes;
mod notes;
pub(crate) mod outline;
mod pages;
mod paint;
pub(crate) mod paper;
mod point;
mod ruler;
mod told;
mod words;

use std::sync::Arc;

use agg_gui::grid::LineSizes;
use agg_gui::text::measure_advance;
use agg_gui::widgets::scrollbar::{
    PreparedScrollbar, ScrollbarAxis, ScrollbarGeometry, ScrollbarOrientation,
    paint_prepared_scrollbar,
};
use agg_gui::{
    Color, DrawCtx, Event, EventResult, Key, Modifiers, Point, Rect, ScrollBarStyle,
    ScrollBarVisibility, Size, Widget,
};

use gridcraft_engine::core::{CellRef, MAX_COLS, MAX_ROWS, RangeRef};
use gridcraft_engine::model::SheetViewMode;

use crate::book::{SharedBook, SheetKey};
use crate::context::ContextMenu;
use crate::fonts::FontBook;
use crate::geometry::{Lines, View, bar_extents, block};
use crate::look::LookCache;

pub const GRID_FOCUS: agg_gui::focus::FocusId = 0x6772_6964;
pub const EDITOR_FOCUS: agg_gui::focus::FocusId = 0x6564_6974;

/// The selection's colour.
pub const ACCENT: Color = Color::from_rgb8(0x1a, 0x73, 0xe8);
pub(crate) const HEADER_FONT_SIZE: f64 = 12.0;
const HEADER_H: f64 = 22.0;
const BAR_ROOM: f64 = 14.0;

/// The zoom and the view a sheet is shown in.
type Shape = (u16, SheetViewMode);

pub struct Grid {
    bounds: Rect,
    /// The editor, while a cell is being edited.
    children: Vec<Box<dyn Widget>>,
    pub(crate) book: SharedBook,
    fonts: Arc<FontBook>,
    /// What the charts and pictures look like.
    drawn: crate::objects::paint::Drawn,
    lines: Option<(SheetKey, Shape, Lines)>,
    looks: LookCache,
    /// Scrolled distance in logical pixels. Kept unrounded, so slow trackpad scrolling adds up;
    /// painting rounds it to device pixels.
    scroll: (f64, f64),
    /// Where each sheet was scrolled to, for coming back to it.
    scrolls: std::collections::HashMap<(u64, u64), (f64, f64)>,
    /// The window and sheet `scroll` is of.
    scrolled: Option<(u64, u64)>,
    v_bar: ScrollbarAxis,
    h_bar: ScrollbarAxis,
    drag: Option<input::Drag>,
    pages: pages::Pages,
    /// The header or footer the pointer is on.
    margin: Option<paper::Margin>,
    /// The stroke being drawn, on screen.
    pub(crate) ink: Vec<Point>,
    /// The rows of tiles scrolled past in each slicer.
    pub(crate) slicer_rows: std::collections::HashMap<u32, usize>,
    /// Where the pointer was last, for the wheel.
    pointer: Point,
    /// The cell under the pointer, when it has a note, a comment or a link.
    hovered: Option<gridcraft_engine::core::CellRef>,
    /// The drag is with the right button, which asks what to do where it ends.
    asks: bool,
    edit: Option<editor::Edit>,
    /// The cell a run of Tabs has come to, and the column it began in.
    tabs: Option<(gridcraft_engine::core::CellRef, u32)>,
    menu: ContextMenu,
    /// Where the grid is in the window.
    origin: Point,
    /// The part of a percent that wheel zooming has still to come to.
    zoom_owed: f64,
}

impl Grid {
    pub fn new(book: SharedBook, fonts: Arc<FontBook>) -> Self {
        let bar = || ScrollbarAxis {
            enabled: true,
            ..ScrollbarAxis::default()
        };
        let menu = ContextMenu::new(std::rc::Rc::clone(&book), fonts.ui());
        Self {
            bounds: Rect::default(),
            children: Vec::new(),
            menu,
            origin: Point::default(),
            zoom_owed: 0.0,
            book,
            fonts,
            lines: None,
            looks: LookCache::default(),
            drawn: crate::objects::paint::Drawn::default(),
            scroll: (0.0, 0.0),
            scrolls: std::collections::HashMap::new(),
            scrolled: None,
            v_bar: bar(),
            h_bar: bar(),
            drag: None,
            pages: pages::Pages::default(),
            margin: None,
            ink: Vec::new(),
            slicer_rows: std::collections::HashMap::new(),
            pointer: Point::default(),
            hovered: None,
            asks: false,
            edit: None,
            tabs: None,
        }
    }

    /// Brings what is derived from the sheet up to date. Every entry point calls this first.
    pub(crate) fn sync(&mut self) {
        let book = self.book.borrow();
        let Some(sheet) = book.sheet() else { return };
        let key = book.key();
        // Neither of these counts as a change to the workbook.
        let shape = (sheet.zoom, sheet.view);
        let ruler = sheet.view == SheetViewMode::PageLayout && !book.session.hide_ruler;
        if let Some((k, s, lines)) = &mut self.lines
            && *k == key
            && *s == shape
        {
            lines.ruler = ruler;
            return;
        }
        let mut lines = Lines::of(sheet);
        if sheet.view == SheetViewMode::PageLayout
            && let Some(wb) = book.workbook()
            && let Some(paper) = paper::Paper::of(wb, key.sheet, sheet)
        {
            // As the engine names them when it prints.
            let file = book.doc().map_or_else(String::new, |d| d.title.clone());
            let path = book.doc().and_then(|d| d.path.clone()).unwrap_or_default();
            lines.on_paper(paper.named(file, path));
            lines.ruler = ruler;
        }
        // A sheet keeps its place wherever its tab goes.
        let place = (key.window, sheet.uid.get());
        if self.scrolled != Some(place) {
            if let Some(last) = self.scrolled.replace(place) {
                self.scrolls.insert(last, self.scroll);
            }
            let kept = self.scrolls.get(&place).copied();
            // Not shown before: where the file was scrolled to when it was saved.
            self.scroll = kept.unwrap_or_else(|| lines.scroll_to(sheet.view_top_left));
        }
        self.looks.sync(key, lines.zoom);
        self.lines = Some((key, shape, lines));
    }

    /// The geometry of the current frame; `None` without a workbook.
    pub fn view(&self) -> Option<View<'_>> {
        let lines = &self.lines.as_ref()?.2;
        let scale = agg_gui::device_scale::device_scale().max(0.5);
        let snap = |v: f64| (v * scale).round() / scale;
        let scroll = (snap(self.scroll.0), snap(self.scroll.1));
        // As many digits as the lowest visible row needs, three at least.
        let last = lines
            .rows
            .at((scroll.1 + self.bounds.height) / lines.zoom)
            .or_else(|| lines.rows.prev_sized(lines.rows.count() - 1))
            .map_or(1, |row| row + 1);
        let digits = last.to_string().len().max(3);
        let digit = measure_advance(&self.fonts.ui(), "0", HEADER_FONT_SIZE);
        let (width, height) = (self.bounds.width, self.bounds.height);
        let mut view = View::new(&lines.rows, &lines.cols, width, height);
        if lines.headings {
            view.header_w = (digits as f64 * digit + 14.0).ceil();
            view.header_h = HEADER_H;
        }
        view.header_w += lines.outline.gutter(true);
        view.header_h += lines.outline.gutter(false);
        if lines.ruler {
            view.header_w += ruler::RULER;
            view.header_h += ruler::RULER;
        }
        view.frozen_rows = lines.freeze.0 as usize;
        view.frozen_cols = lines.freeze.1 as usize;
        view.scroll = scroll;
        view.zoom = lines.zoom;
        view.scale = scale;
        view.mirrored = lines.mirrored;
        Some(view)
    }

    /// Runs `f` on the current view.
    fn with_view<R>(&mut self, f: impl FnOnce(&View<'_>) -> R) -> Option<R> {
        self.sync();
        self.view().map(|v| f(&v))
    }

    /// Tells the workbook how far the sheet is scrolled, which is saved with it.
    fn note_place(&self) {
        let (Some((.., lines)), Some((_, sheet))) = (&self.lines, self.scrolled) else {
            return;
        };
        let top = lines.scrolled_to(self.scroll);
        let mut book = self.book.borrow_mut();
        let doc = book.key().doc;
        book.tops.insert((doc, sheet), top);
    }

    fn set_scroll(&mut self, to: (f64, f64)) -> bool {
        let Some(max) = self.with_view(|v| v.max_scroll()) else {
            return false;
        };
        let to = (to.0.clamp(0.0, max.0), to.1.clamp(0.0, max.1));
        let moved = to != self.scroll;
        self.scroll = to;
        if moved {
            self.note_place();
            self.place_editor();
            agg_gui::animation::request_draw();
        }
        moved
    }

    /// Where the grid is scrolled to, in logical pixels.
    pub fn scroll(&self) -> (f64, f64) {
        self.scroll
    }

    /// Whether the sheet's columns run from right to left.
    pub(super) fn mirrored(&self) -> bool {
        self.lines.as_ref().is_some_and(|l| l.2.mirrored)
    }

    /// A step to the right as one along the columns.
    pub(super) fn along(&self, dx: f64) -> f64 {
        if self.mirrored() { -dx } else { dx }
    }

    /// How far the sheet is scrolled for a place of the horizontal bar, and the other way round:
    /// on a mirrored sheet the bar starts at its right end.
    pub(super) fn bar_scroll(&self, offset: f64) -> f64 {
        match self.view() {
            Some(view) if view.mirrored => {
                let room = view.scrolled().width().max(0.0);
                (self.h_bar.content - room - offset).max(0.0)
            }
            _ => offset,
        }
    }

    pub fn scroll_by(&mut self, dx: f64, dy: f64) -> bool {
        self.set_scroll((self.scroll.0 + dx, self.scroll.1 + dy))
    }

    /// Scrolls just enough to show the end of the selection that moves.
    fn reveal_selection(&mut self) {
        let selection = self.book.borrow().selection();
        let (was, range) = (self.scroll, selection.current());
        self.reveal(selection.moving_end());
        // Whole columns reach the last row and whole rows the last column, which nobody means
        // to look at: only the other way is followed.
        let mut to = self.scroll;
        if range.is_full_cols() {
            to.1 = was.1;
        }
        if range.is_full_rows() {
            to.0 = was.0;
        }
        self.set_scroll(to);
    }

    /// Scrolls just enough to show a cell.
    fn reveal(&mut self, cell: gridcraft_engine::core::CellRef) {
        let range = self
            .book
            .borrow()
            .sheet()
            .and_then(|s| s.merge_at(cell))
            .unwrap_or(gridcraft_engine::core::RangeRef::cell(cell));
        self.sync();
        // Clear of the scroll bars, which are drawn over the last row and column.
        let to = self.view().map(|mut v| {
            v.width -= BAR_ROOM;
            v.height -= BAR_ROOM;
            v.scroll_to(block(range))
        });
        if let Some(to) = to {
            self.set_scroll(to);
        }
    }

    /// The scroll bars' style, room and tracks: vertical, then horizontal.
    fn bars(&self) -> Option<[(f64, ScrollbarGeometry); 2]> {
        let view = self.view()?;
        let area = view.scrolled();
        let geometry = |orientation, track_start, track_end, cross_end| ScrollbarGeometry {
            orientation,
            track_start,
            track_end,
            cross_end,
            hit_margin: 4.0,
        };
        Some([
            (
                area.height(),
                geometry(
                    ScrollbarOrientation::Vertical,
                    14.0,
                    view.height - area.top,
                    // Clear of the names of the rows, wherever those are.
                    if view.mirrored {
                        BAR_ROOM - 2.0
                    } else {
                        view.width - 2.0
                    },
                ),
            ),
            (
                area.width(),
                geometry(
                    ScrollbarOrientation::Horizontal,
                    if view.mirrored { BAR_ROOM } else { area.left },
                    if view.mirrored {
                        area.right
                    } else {
                        view.width - BAR_ROOM
                    },
                    2.0,
                ),
            ),
        ])
    }

    /// Gives the bars the current scroll position and extent.
    fn sync_bars(&mut self) {
        // On pages it is the pages the bars go over, and there is an end to them.
        let all = RangeRef::cell(CellRef::new(MAX_ROWS, MAX_COLS));
        let lines = self.lines.as_ref().map(|l| &l.2);
        let used = lines.and_then(|l| if l.paper.is_some() { Some(all) } else { l.used });
        let Some((w, h)) = self.view().map(|v| bar_extents(&v, used)) else {
            return;
        };
        self.h_bar.content = w;
        self.h_bar.offset = self.bar_scroll(self.scroll.0);
        (self.v_bar.offset, self.v_bar.content) = (self.scroll.1, h);
    }

    fn bar_style() -> ScrollBarStyle {
        ScrollBarStyle {
            handle_min_length: 28.0,
            ..agg_gui::current_scroll_style()
        }
    }

    /// Whether the workbook has its scroll bars: vertical, then horizontal.
    fn bars_shown(&self) -> [ScrollBarVisibility; 2] {
        let book = self.book.borrow();
        let show = |on| match on {
            Some(false) => ScrollBarVisibility::AlwaysHidden,
            _ => ScrollBarVisibility::AlwaysVisible,
        };
        let view = book.workbook().map(|wb| &wb.view);
        [
            show(view.map(|v| v.show_vertical_scroll)),
            show(view.map(|v| v.show_horizontal_scroll)),
        ]
    }

    fn paint_bars(&mut self, ctx: &mut dyn DrawCtx) {
        self.sync_bars();
        let Some([(vh, v), (vw, h)]) = self.bars() else {
            return;
        };
        let style = Self::bar_style();
        let [show_v, show_h] = self.bars_shown();
        let bars: [Option<PreparedScrollbar>; 2] = [
            self.v_bar.prepare_paint(vh, style, show_v, v),
            self.h_bar.prepare_paint(vw, style, show_h, h),
        ];
        // The thumbs of a dark interface are light, as is the paper they would lie on.
        if crate::strips::is_dark()
            && let Some(view) = self.view()
        {
            let area = view.scrolled();
            let (w, h) = (view.width - 14.0, view.height - area.top);
            let (upright, from) = if view.mirrored {
                (0.0, 14.0)
            } else {
                (w, area.left)
            };
            let track = crate::strips::STRIP.now();
            crate::strips::fill(ctx, track, upright, 0.0, 14.0, h);
            crate::strips::fill(ctx, track, from, 0.0, area.width() - 14.0, 14.0);
        }
        for bar in bars.into_iter().flatten() {
            paint_prepared_scrollbar(ctx, bar);
        }
    }
}

impl Widget for Grid {
    fn type_name(&self) -> &'static str {
        "Grid"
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
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    /// Not while pointing: the keyboard stays in the editor.
    fn is_focusable(&self) -> bool {
        !self.pointing() && !self.book.borrow().picks()
    }
    fn keeps_focus_on_press(&self) -> bool {
        self.pointing() || self.book.borrow().picks()
    }
    /// So that an input method can begin a composition on a cell.
    fn accepts_text_input(&self) -> bool {
        true
    }
    fn ime_cursor_area(&self) -> Option<Rect> {
        let view = self.view()?;
        let cell = self.book.borrow().selection().active;
        let a = view.range(block(gridcraft_engine::core::RangeRef::cell(cell)));
        Some(Rect::new(
            a.left,
            view.height - a.bottom,
            a.width(),
            a.height(),
        ))
    }
    fn focus_id(&self) -> Option<agg_gui::focus::FocusId> {
        Some(GRID_FOCUS)
    }
    fn access_node(&self) -> Option<agg_gui::AccessNode> {
        Some(self.tell())
    }
    fn perform_access_action(&mut self, action: &agg_gui::AccessAction, part: Option<u64>) -> bool {
        self.do_asked(action, part)
    }

    fn layout(&mut self, available: Size) -> Size {
        self.bounds.width = available.width;
        self.bounds.height = available.height;
        // First, so that the position is this sheet's and not that of the one shown before.
        self.sync();
        // A smaller window or a changed sheet can leave the scroll position past the end.
        self.set_scroll(self.scroll);
        self.run_pending();
        self.place_editor();
        available
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        self.sync();
        self.menu.sync(ctx);
        let at = ctx.root_transform();
        let scale = at.sx.abs().max(f64::EPSILON);
        self.origin = Point::new(at.tx / scale, at.ty / scale);
        self.drag_past_edge();
        self.paint_cells(ctx);
    }

    /// Headers and scroll bars go over the editor, which can be scrolled partly under them.
    fn paint_overlay(&mut self, ctx: &mut dyn DrawCtx) {
        self.paint_headers(ctx);
        self.paint_rulers(ctx);
        self.paint_outline(ctx);
        self.paint_bars(ctx);
        self.paint_hand(ctx);
        self.paint_hint(ctx);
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

    fn preview_event(&mut self, event: &Event) -> EventResult {
        self.preview_editor_event(event)
    }

    /// Shortcuts work wherever the keyboard is, unless something there took the key.
    fn on_unconsumed_key(&mut self, key: &Key, modifiers: Modifiers) -> EventResult {
        self.shortcut(key, modifiers)
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        self.sync();
        self.handle_event(event)
    }
}

/// Turns an event position (Y up) into the geometry's Y-down space.
fn y_down(pos: Point, height: f64) -> Point {
    Point::new(pos.x, height - pos.y)
}
