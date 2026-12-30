//! The toolbar: the formatting people reach for all the time, one press away, showing how the
//! active cell is formatted. Everything in it is in the menus too, so a window too narrow for all
//! of it loses nothing.
//!
//! - this file: what is in it ([`TOOLS`]), and the widget that places it.
//! - [`icons`]: the pictures.

mod icons;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::widgets::{ButtonTheme, ComboBoxStyle};
use agg_gui::{
    AccessAction, AccessExt, AccessNode, AccessRole, Button, Color, ComboBox, DrawCtx, Event,
    EventResult, Font, Key, MouseButton, Point, Rect, Size, Tooltip, Widget,
};
use gridcraft_engine::cmd::format::format_code_for;
use gridcraft_engine::model::{HAlign, Style, Theme, Underline, VAlign};
use serde_json::json;

use crate::book::SharedBook;
use crate::commands::{Invoke, Reach, reach};
use crate::context::{self, ContextMenu};
use crate::dialogs::Dialog;
use crate::fonts::FontBook;
use crate::grid::{ACCENT, GRID_FOCUS};
use crate::palette::{self, Answer, Palette, Picked};
use crate::strips::{DIM, RULE, STRIP, TEXT, fill, is_dark};
use icons::{Icon, Pen};

pub const HEIGHT: f64 = 36.0;
const BUTTON: f64 = 26.0;
/// The room a button takes for the arrow that says it opens something.
const ARROW: f64 = 11.0;
const GAP: f64 = 2.0;
const GROUP: f64 = 11.0;

/// What a press on a tool does.
#[derive(Clone, Copy)]
enum Act {
    /// Runs a command, with these parameters as JSON.
    Do(&'static str, &'static str),
    /// Opens a menu of these commands. One that has choices of its own shows them at once.
    Menu(&'static [&'static str]),
    /// Opens the palette for a command that takes a colour.
    Colors(&'static str),
}

struct Tool {
    name: &'static str,
    icon: Icon,
    act: Act,
    /// Whether the active cell has it already.
    on: Option<fn(&Now) -> bool>,
}

enum Item {
    Tool(Tool),
    /// A list to pick from: its name, width and kind.
    List(&'static str, f64, List),
    /// A line between groups.
    Line,
}

#[derive(Clone, Copy, PartialEq)]
enum List {
    Font,
    Size,
    Number,
}

const fn tool(name: &'static str, icon: Icon, act: Act, on: Option<fn(&Now) -> bool>) -> Item {
    Item::Tool(Tool {
        name,
        icon,
        act,
        on,
    })
}

const fn run(name: &'static str, icon: Icon, id: &'static str) -> Item {
    tool(name, icon, Act::Do(id, "{}"), None)
}

const TOOLS: &[Item] = &[
    run("Undo", Icon::Undo, "edit.undo"),
    run("Redo", Icon::Redo, "edit.redo"),
    Item::Line,
    run("Paste", Icon::Paste, "edit.paste"),
    run("Cut", Icon::Cut, "edit.cut"),
    run("Copy", Icon::Copy, "edit.copy"),
    tool(
        "Format Painter",
        Icon::Painter,
        Act::Do("edit.formatPainter", "{}"),
        Some(|n| n.painting),
    ),
    Item::Line,
    Item::List("Number Format", 104.0, List::Number),
    run(
        "Accounting Number Format",
        Icon::Currency,
        "home.accounting",
    ),
    run("Percent Style", Icon::Percent, "home.percent"),
    run(
        "Decrease Decimal",
        Icon::FewerDecimals,
        "home.decreaseDecimal",
    ),
    run(
        "Increase Decimal",
        Icon::MoreDecimals,
        "home.increaseDecimal",
    ),
    Item::Line,
    Item::List("Font", 126.0, List::Font),
    Item::List("Font Size", 56.0, List::Size),
    run("Increase Font Size", Icon::Bigger, "home.increaseFontSize"),
    run("Decrease Font Size", Icon::Smaller, "home.decreaseFontSize"),
    Item::Line,
    tool(
        "Bold",
        Icon::Bold,
        Act::Do("home.bold", "{}"),
        Some(|n| n.style.font.bold),
    ),
    tool(
        "Italic",
        Icon::Italic,
        Act::Do("home.italic", "{}"),
        Some(|n| n.style.font.italic),
    ),
    tool(
        "Underline",
        Icon::Underline,
        Act::Do("home.underline", "{}"),
        Some(|n| n.style.font.underline != Underline::None),
    ),
    tool(
        "Strikethrough",
        Icon::Strike,
        Act::Do("home.strikethrough", "{}"),
        Some(|n| n.style.font.strike),
    ),
    tool(
        "Font Color",
        Icon::TextColor,
        Act::Colors("home.fontColor"),
        None,
    ),
    tool(
        "Fill Color",
        Icon::FillColor,
        Act::Colors("home.fillColor"),
        None,
    ),
    tool("Borders", Icon::Borders, Act::Menu(&["home.borders"]), None),
    Item::Line,
    tool(
        "Align Left",
        Icon::Left,
        Act::Do("home.alignLeft", "{}"),
        Some(|n| n.style.align.h == HAlign::Left),
    ),
    tool(
        "Center",
        Icon::Center,
        Act::Do("home.alignCenter", "{}"),
        Some(|n| n.style.align.h == HAlign::Center),
    ),
    tool(
        "Align Right",
        Icon::Right,
        Act::Do("home.alignRight", "{}"),
        Some(|n| n.style.align.h == HAlign::Right),
    ),
    tool(
        "Top Align",
        Icon::Top,
        Act::Do("home.alignTop", "{}"),
        Some(|n| n.style.align.v == VAlign::Top),
    ),
    tool(
        "Middle Align",
        Icon::Middle,
        Act::Do("home.alignMiddle", "{}"),
        Some(|n| n.style.align.v == VAlign::Center),
    ),
    tool(
        "Bottom Align",
        Icon::Bottom,
        Act::Do("home.alignBottom", "{}"),
        Some(|n| n.style.align.v == VAlign::Bottom),
    ),
    tool(
        "Wrap Text",
        Icon::Wrap,
        Act::Do("home.wrapText", "{}"),
        Some(|n| n.style.align.wrap),
    ),
    tool(
        "Merge Cells",
        Icon::Merge,
        Act::Menu(&[
            "home.mergeCenter",
            "home.mergeAcross",
            "home.mergeCells",
            "home.unmergeCells",
        ]),
        Some(|n| n.merged),
    ),
    Item::Line,
    tool(
        "AutoSum",
        Icon::Sum,
        Act::Do("formulas.autoSum", r#"{"function":"SUM"}"#),
        None,
    ),
    tool(
        "Sort and Filter",
        Icon::Sort,
        Act::Menu(&[
            "data.sortAscending",
            "data.sortDescending",
            "data.sort",
            "",
            "data.filter",
            "data.clearFilter",
        ]),
        None,
    ),
    tool(
        "Conditional Formatting",
        Icon::Rules,
        Act::Menu(&[
            "home.conditionalFormat",
            "",
            "home.clearRules",
            "home.manageRules",
        ]),
        None,
    ),
    run("Find", Icon::Find, "edit.find"),
];

const SIZES: [&str; 14] = [
    "8", "9", "10", "11", "12", "14", "16", "18", "20", "24", "28", "36", "48", "72",
];

const FORMATS: [&str; 11] = [
    "General",
    "Number",
    "Currency",
    "Accounting",
    "Short Date",
    "Long Date",
    "Time",
    "Percentage",
    "Fraction",
    "Scientific",
    "Text",
];

/// How the active cell is formatted, and what else the tools show.
#[derive(Clone, Default, PartialEq)]
struct Now {
    style: Style,
    theme: Theme,
    merged: bool,
    painting: bool,
}

impl Now {
    fn of(book: &SharedBook) -> Self {
        let book = book.borrow();
        let Some((wb, sheet)) = book.workbook().zip(book.sheet()) else {
            return Self::default();
        };
        let cell = book.selection().active;
        Self {
            style: wb.styles.get(sheet.style_id(cell)).clone(),
            theme: wb.theme.clone(),
            merged: sheet.merge_at(cell).is_some(),
            painting: book.painting,
        }
    }

    /// The colour under a colour button.
    fn swatch(&self, icon: Icon) -> Option<Color> {
        let color = match icon {
            Icon::TextColor => self.style.font.color,
            Icon::FillColor => self.style.fill.fg,
            _ => return None,
        };
        palette::on_screen(color, &self.theme)
    }

    /// What a list shows as picked.
    fn picked(&self, list: List) -> String {
        match list {
            List::Font => self.style.font.name.clone(),
            List::Size => self.style.font.size.to_string(),
            List::Number => {
                let code = self.style.num_fmt.as_str();
                let known = FORMATS.iter().find(|f| format_code_for(f) == code);
                known.map_or("Custom", |f| f).to_string()
            }
        }
    }
}

/// What a combo box shows, which the toolbar keeps in step with the active cell.
struct Listed {
    list: List,
    base: Vec<String>,
    options: Rc<RefCell<Vec<String>>>,
    picked: Rc<Cell<usize>>,
}

impl Listed {
    /// Something the list does not have is shown at its top.
    fn show(&self, now: &Now) {
        let want = now.picked(self.list);
        let same = |o: &String| o.eq_ignore_ascii_case(&want);
        let at = self.base.iter().position(same);
        let mut options = self.base.clone();
        if at.is_none() {
            options.insert(0, want);
        }
        if *self.options.borrow() != options {
            *self.options.borrow_mut() = options;
        }
        self.picked.set(at.unwrap_or(0));
    }
}

pub struct Toolbar {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    book: SharedBook,
    font: Arc<Font>,
    now: Rc<RefCell<Now>>,
    lists: Vec<Listed>,
    /// The tool that was pressed and opens something, by its place in [`TOOLS`].
    pressed: Rc<Cell<Option<usize>>>,
    /// Where the lines between the groups are.
    lines: Vec<f64>,
    menu: ContextMenu,
    /// Whether the tools were made for a dark interface.
    dark: bool,
    fonts: Arc<FontBook>,
    /// The open palette, and the command its colour is for.
    palette: Option<(&'static str, Palette)>,
}

impl Toolbar {
    pub fn new(book: SharedBook, fonts: &Arc<FontBook>) -> Self {
        let now = Rc::new(RefCell::new(Now::of(&book)));
        let pressed = Rc::new(Cell::new(None));
        let mut lists = Vec::new();
        let mut children = Vec::new();
        for (i, item) in TOOLS.iter().enumerate() {
            let (name, widget): (_, Box<dyn Widget>) = match item {
                Item::Line => continue,
                Item::Tool(tool) => (tool.name, button(tool, i, &book, fonts, &now, &pressed)),
                Item::List(name, width, list) => {
                    let base = match list {
                        List::Font => fonts.names(),
                        List::Size => SIZES.map(String::from).to_vec(),
                        List::Number => FORMATS.map(String::from).to_vec(),
                    };
                    let listed = Listed {
                        list: *list,
                        options: Rc::new(RefCell::new(base.clone())),
                        base,
                        picked: Rc::default(),
                    };
                    let combo = combo(&listed, *width, &book, fonts);
                    lists.push(listed);
                    (
                        *name,
                        Box::new(combo.with_name(*name).with_access_name(*name)),
                    )
                }
            };
            children.push(Box::new(Tooltip::new(widget, name, fonts.ui())) as Box<dyn Widget>);
        }
        Self {
            bounds: Rect::default(),
            children,
            menu: ContextMenu::new(Rc::clone(&book), fonts.ui()),
            book,
            font: fonts.ui(),
            now,
            lists,
            pressed,
            lines: Vec::new(),
            palette: None,
            dark: is_dark(),
            fonts: Arc::clone(fonts),
        }
    }

    /// Brings what the tools show up to the active cell.
    fn sync(&mut self) {
        let now = Now::of(&self.book);
        if now != *self.now.borrow() {
            *self.now.borrow_mut() = now;
        }
        for list in &self.lists {
            list.show(&self.now.borrow());
        }
    }

    /// Opens what the pressed tool opens, below it.
    fn open(&mut self) {
        let Some(index) = self.pressed.take() else {
            return;
        };
        let place = TOOLS[..index]
            .iter()
            .filter(|t| !matches!(t, Item::Line))
            .count();
        let (Item::Tool(tool), Some(child)) = (&TOOLS[index], self.children.get(place)) else {
            return;
        };
        let at = Point::new(child.bounds().x, child.bounds().y - 1.0);
        match tool.act {
            Act::Do(..) => {}
            Act::Menu(ids) => {
                let mut rows = Vec::new();
                for id in ids {
                    let mut entries = context::entries(&self.book.borrow(), &[*id]);
                    if let Some(Reach::Choices(_)) = reach(id)
                        && let Some(agg_gui::MenuEntry::Item(item)) = entries.first_mut()
                    {
                        entries = std::mem::take(&mut item.submenu);
                    }
                    rows.extend(entries);
                }
                self.menu.open_with(rows, at);
            }
            Act::Colors(command) => {
                let none = if command == "home.fontColor" {
                    "Automatic"
                } else {
                    "No Fill"
                };
                let palette = Palette::new(none, true, at, &self.now.borrow().theme);
                self.palette = Some((command, palette));
            }
        }
        agg_gui::animation::request_draw();
    }

    fn palette_event(&mut self, event: &Event) -> Option<EventResult> {
        let (_, palette) = self.palette.as_mut()?;
        let answer = palette.event(event);
        self.answer(answer);
        Some(EventResult::Consumed)
    }

    /// Does what was picked in the open palette.
    fn answer(&mut self, answer: Answer) {
        let Some((command, _)) = &self.palette else {
            return;
        };
        match answer {
            Answer::Stays => {}
            Answer::Closes => self.palette = None,
            Answer::Picks(picked) => {
                let command = *command;
                self.palette = None;
                match picked {
                    // It is worked out before it is picked.
                    Picked::Typed => {}
                    Picked::Color(color) => {
                        palette::remember(color);
                        let none = if command == "home.fontColor" {
                            "auto"
                        } else {
                            "none"
                        };
                        let color = palette::as_param(color, none);
                        let invoke = Invoke::new(command, json!({"color": color}));
                        self.book.borrow_mut().queue(invoke);
                    }
                    Picked::More => {
                        let icon = if command == "home.fontColor" {
                            Icon::TextColor
                        } else {
                            Icon::FillColor
                        };
                        let from = self.now.borrow().swatch(icon).unwrap_or(ACCENT);
                        self.book.borrow_mut().show(Dialog::Color {
                            command: command.into(),
                            from,
                        });
                    }
                }
            }
        }
        agg_gui::animation::request_draw();
    }
}

fn button(
    tool: &'static Tool,
    index: usize,
    book: &SharedBook,
    fonts: &Arc<FontBook>,
    now: &Rc<RefCell<Now>>,
    pressed: &Rc<Cell<Option<usize>>>,
) -> Box<dyn Widget> {
    let opens = !matches!(tool.act, Act::Do(..));
    let (regular, bold, italic) = (
        fonts.ui(),
        Arc::clone(fonts.face("", true, false)),
        Arc::clone(fonts.face("times new roman", false, true)),
    );
    let shown = Rc::clone(now);
    let icon = tool.icon;
    let mut button = Button::new("", fonts.ui())
        .with_compact()
        .with_ghost()
        .with_theme(ButtonTheme {
            background: ACCENT.with_alpha(0.18),
            background_hovered: ACCENT.with_alpha(0.26),
            background_pressed: ACCENT.with_alpha(0.32),
            label_color: TEXT.now(),
            border_radius: 4.0,
            ..ButtonTheme::default()
        })
        .with_focus_on_click(false)
        .with_min_size(Size::new(
            if opens { BUTTON + ARROW } else { BUTTON },
            BUTTON,
        ))
        .with_icon_painter(move |ctx, size, color| {
            ctx.save();
            ctx.translate(3.0, (size.height - 20.0) / 2.0);
            let swatch = shown.borrow().swatch(icon);
            Pen {
                ctx,
                regular: &regular,
                bold: &bold,
                italic: &italic,
                color,
            }
            .draw(icon, swatch);
            if opens {
                let x = BUTTON + ARROW / 2.0 - 5.5;
                ctx.set_line_width(1.2);
                ctx.set_stroke_color(DIM.now());
                ctx.begin_path();
                ctx.move_to(x - 3.0, 11.5);
                ctx.line_to(x, 8.5);
                ctx.line_to(x + 3.0, 11.5);
                ctx.stroke();
            }
            ctx.restore();
        });
    let on = Rc::clone(now);
    let is_on = tool.on;
    button = button.with_active_fn(move || is_on.is_some_and(|f| f(&on.borrow())));
    let able = Rc::clone(book);
    let act = tool.act;
    button = button.with_enabled_fn(move || match act {
        Act::Do(id, _) => gridcraft_engine::find_command(id)
            .is_none_or(|spec| (spec.enabled)(&able.borrow().session).is_ok()),
        _ => true,
    });
    let (book, pressed) = (Rc::clone(book), Rc::clone(pressed));
    button = button.on_click(move || {
        match act {
            Act::Do(id, params) => {
                let params = serde_json::from_str(params).unwrap_or(json!({}));
                book.borrow_mut().queue(Invoke::new(id, params));
            }
            _ => pressed.set(Some(index)),
        }
        agg_gui::focus::request_focus(GRID_FOCUS);
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    });
    Box::new(button.with_name(tool.name).with_access_name(tool.name))
}

fn combo(listed: &Listed, width: f64, book: &SharedBook, fonts: &Arc<FontBook>) -> ComboBox {
    let options = Rc::clone(&listed.options);
    let (book, list) = (Rc::clone(book), listed.list);
    ComboBox::new(listed.base.clone(), 0, fonts.ui())
        .with_font_size(12.5)
        .with_options_cell(Rc::clone(&listed.options))
        .with_selected_cell(Rc::clone(&listed.picked))
        .with_min_size(Size::new(width, BUTTON))
        .with_max_size(Size::new(width, BUTTON))
        .with_style(ComboBoxStyle {
            height: Some(BUTTON),
            ..ComboBoxStyle::default()
        })
        .on_change(move |picked| {
            let Some(text) = options.borrow().get(picked).cloned() else {
                return;
            };
            let invoke = match list {
                List::Font => Invoke::new("home.fontName", json!({"name": text})),
                List::Size => {
                    let size: f64 = text.parse().unwrap_or(11.0);
                    Invoke::new("home.fontSize", json!({"size": size}))
                }
                List::Number if text == "Custom" => return,
                List::Number => Invoke::new("home.numberFormat", json!({"format": text})),
            };
            book.borrow_mut().queue(invoke);
            agg_gui::focus::request_focus(GRID_FOCUS);
        })
}

impl Widget for Toolbar {
    fn type_name(&self) -> &'static str {
        "Toolbar"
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
    /// A press between the tools changes nothing.
    fn keeps_focus_on_press(&self) -> bool {
        true
    }

    fn layout(&mut self, available: Size) -> Size {
        if self.dark != is_dark() {
            // The buttons keep the colours they were made with.
            let bounds = self.bounds;
            *self = Self::new(Rc::clone(&self.book), &Arc::clone(&self.fonts));
            self.bounds = bounds;
        }
        self.sync();
        self.lines.clear();
        let mut x = 6.0;
        let mut children = self.children.iter_mut();
        for item in TOOLS {
            let width = match item {
                Item::Line => {
                    self.lines.push(x + GROUP / 2.0 - GAP / 2.0);
                    x += GROUP - GAP;
                    continue;
                }
                Item::Tool(tool) if matches!(tool.act, Act::Do(..)) => BUTTON,
                Item::Tool(_) => BUTTON + ARROW,
                Item::List(_, width, _) => *width,
            };
            let Some(child) = children.next() else { break };
            // What does not fit is left out whole.
            if x + width > available.width {
                child.set_bounds(Rect::default());
                x = f64::INFINITY;
                continue;
            }
            child.layout(Size::new(width, BUTTON));
            child.set_bounds(Rect::new(x, (HEIGHT - BUTTON) / 2.0, width, BUTTON));
            x += width + GAP;
        }
        self.lines.retain(|l| l.is_finite());
        self.open();
        Size::new(available.width, HEIGHT)
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        // The selection can have moved without a layout.
        self.sync();
        self.menu.sync(ctx);
        fill(
            ctx,
            STRIP.now(),
            0.0,
            0.0,
            self.bounds.width,
            self.bounds.height,
        );
        for x in &self.lines {
            fill(ctx, RULE.now(), x.round(), 8.0, 1.0, HEIGHT - 16.0);
        }
        fill(ctx, RULE.now(), 0.0, 0.0, self.bounds.width, 1.0);
    }

    fn paint_global_overlay(&mut self, ctx: &mut dyn DrawCtx) {
        if let Some((_, palette)) = &mut self.palette {
            palette.paint(ctx, &self.font);
        }
        self.menu.paint(ctx);
    }

    fn has_active_modal(&self) -> bool {
        self.menu.is_open() || self.palette.is_some()
    }

    fn access_node(&self) -> Option<AccessNode> {
        let node = AccessNode::new(AccessRole::Group).with_name("Formatting");
        Some(match &self.palette {
            Some((_, palette)) => palette.tell(node),
            None => self.menu.tell(node),
        })
    }

    fn perform_access_action(&mut self, action: &AccessAction, part: Option<u64>) -> bool {
        if let Some((_, palette)) = &mut self.palette {
            let answer = palette.asked(action, part);
            let done = answer.is_some();
            self.answer(answer.unwrap_or(Answer::Stays));
            return done;
        }
        self.menu.asked(action, part).unwrap_or(false)
    }

    fn hit_test_global_overlay(&self, _pos: Point) -> bool {
        self.has_active_modal()
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if let Some(result) = self.menu.event(event) {
            return result;
        }
        if let Some(result) = self.palette_event(event) {
            return result;
        }
        match event {
            Event::MouseDown {
                button: MouseButton::Left,
                ..
            } => EventResult::Consumed,
            // Back to the sheet, when no tool has a use for it.
            Event::KeyDown {
                key: Key::Escape | Key::F(6),
                ..
            } => {
                agg_gui::focus::request_focus(GRID_FOCUS);
                agg_gui::animation::request_draw();
                EventResult::Consumed
            }
            _ => EventResult::Ignored,
        }
    }
}
