//! The colours a colour button offers: the workbook's theme with its lighter and darker shades,
//! the standard ones, none, and any other. Its holder passes events here while it is open, and
//! draws it over everything else.

use std::cell::RefCell;
use std::sync::Arc;

use agg_gui::widget::current_viewport;
use agg_gui::{AccessAction, AccessActionKind, AccessNode, AccessRole, AccessVirtualChild};
use agg_gui::{Color, DrawCtx, Event, Font, Key, MouseButton, Point, Rect};
use gridcraft_engine::model::{Color as CellColor, Theme};
use serde_json::{Value as Json, json};

use crate::grid::ACCENT;
use crate::strips::{DIM, FIELD, RULE, TEXT};

const CELL: f64 = 20.0;
const PAD: f64 = 10.0;
const ROW: f64 = 26.0;
const COLS: usize = 10;
const WIDTH: f64 = COLS as f64 * CELL + 2.0 * PAD;
/// How much each row of the theme's block is lightened or darkened, in thousandths.
const TINTS: [i16; 6] = [0, 800, 600, 400, -250, -500];
const STANDARD: [u32; COLS] = [
    0xC00000, 0xFF0000, 0xFFC000, 0xFFFF00, 0x92D050, 0x00B050, 0x00B0F0, 0x0070C0, 0x002060,
    0x7030A0,
];

/// What the theme's colours and the standard ones are called, in the order they are shown.
const THEME_NAMES: [&str; COLS] = [
    "Background 1",
    "Text 1",
    "Background 2",
    "Text 2",
    "Accent 1",
    "Accent 2",
    "Accent 3",
    "Accent 4",
    "Accent 5",
    "Accent 6",
];
const STANDARD_NAMES: [&str; COLS] = [
    "Dark red",
    "Red",
    "Orange",
    "Yellow",
    "Light green",
    "Green",
    "Light blue",
    "Blue",
    "Dark blue",
    "Purple",
];
/// The key of the palette itself, for a screen reader, and of its first colour.
const LIST: u64 = 1 << 50;

thread_local! {
    /// The colours picked lately, the last one first.
    static RECENT: RefCell<Vec<CellColor>> = const { RefCell::new(Vec::new()) };
}

/// Remembers a colour for the row of recent ones, unless it is always there.
pub(crate) fn remember(color: CellColor) {
    if !matches!(color, CellColor::Rgb(v) if !STANDARD.contains(&v)) {
        return;
    }
    RECENT.with_borrow_mut(|recent| {
        recent.retain(|c| *c != color);
        recent.insert(0, color);
        recent.truncate(COLS);
    });
}

/// What was picked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Picked {
    /// `Auto` is none.
    Color(CellColor),
    /// Ask for another one.
    More,
    /// The one that is typed, once it is whole.
    Typed,
}

/// A colour as the commands that take one want it. `none` is what they call no colour.
pub(crate) fn as_param(color: CellColor, none: &str) -> Json {
    match color {
        CellColor::Auto => json!(none),
        CellColor::Rgb(v) => json!(format!("#{v:06X}")),
        CellColor::Theme(i, tint) => json!({"theme": i, "tint": f64::from(tint) / 1000.0}),
    }
}

pub(crate) fn on_screen(color: CellColor, theme: &Theme) -> Option<Color> {
    let [r, g, b] = color.resolve(theme)?;
    Some(Color::from_rgb8(r, g, b))
}

fn key(row: usize, col: usize) -> u64 {
    LIST + 1 + (row * COLS + col) as u64
}

/// One thing to pick, and where it is from the palette's top left.
struct Item {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    pick: Picked,
}

impl Item {
    fn has(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.x + self.w && p.y >= self.y && p.y < self.y + self.h
    }
}

pub(crate) enum Answer {
    Stays,
    Closes,
    Picks(Picked),
}

/// An open palette. It hangs below `anchor`, in its holder's coordinates.
pub(crate) struct Palette {
    none: &'static str,
    /// Offers a colour that is not here.
    more: bool,
    anchor: Point,
    theme: Theme,
    /// The row and place in it that is lit, by the pointer or the arrows.
    lit: Option<(usize, usize)>,
    recent: Vec<CellColor>,
    /// The digits of a colour typed so far.
    typed: String,
}

impl Palette {
    pub fn new(none: &'static str, more: bool, anchor: Point, theme: &Theme) -> Self {
        Self {
            none,
            more,
            anchor,
            theme: theme.clone(),
            lit: None,
            recent: RECENT.with_borrow(Clone::clone),
            typed: String::new(),
        }
    }

    fn height(&self) -> f64 {
        let more = if self.more { ROW } else { 0.0 };
        2.0 * PAD + 3.0 * ROW + 7.0 * CELL + 8.0 + self.recent_height() + more
    }

    /// The recent colours with the words over them.
    fn recent_height(&self) -> f64 {
        if self.recent.is_empty() {
            0.0
        } else {
            ROW + CELL
        }
    }

    /// Where the standard colours start.
    const fn standard() -> f64 {
        PAD + ROW + 6.0 * CELL + 8.0 + ROW
    }

    fn bounds(&self) -> Rect {
        let height = self.height();
        Rect::new(self.anchor.x, self.anchor.y - height, WIDTH, height)
    }

    /// Everything that can be picked, by rows.
    fn rows(&self) -> Vec<Vec<Item>> {
        let line = |y: f64, pick| {
            vec![Item {
                x: PAD - 4.0,
                y,
                w: WIDTH - 2.0 * PAD + 8.0,
                h: ROW - 4.0,
                pick,
            }]
        };
        let swatches = |y: f64, colors: Vec<CellColor>| {
            let item = |(i, color): (usize, CellColor)| Item {
                x: PAD + i as f64 * CELL,
                y,
                w: CELL,
                h: CELL,
                pick: Picked::Color(color),
            };
            colors.into_iter().enumerate().map(item).collect::<Vec<_>>()
        };
        let mut rows = vec![line(PAD, Picked::Color(CellColor::Auto))];
        let top = PAD + ROW;
        for (i, tint) in TINTS.into_iter().enumerate() {
            let gap = if i == 0 { 0.0 } else { 4.0 };
            let colors = (0..COLS as u8).map(|c| CellColor::Theme(c, tint)).collect();
            rows.push(swatches(top + i as f64 * CELL + gap, colors));
        }
        let standard = Self::standard();
        rows.push(swatches(standard, STANDARD.map(CellColor::Rgb).to_vec()));
        if !self.recent.is_empty() {
            rows.push(swatches(standard + CELL + ROW, self.recent.clone()));
        }
        let below = standard + CELL + self.recent_height() + 4.0;
        rows.push(line(below, Picked::Typed));
        if self.more {
            rows.push(line(below + ROW, Picked::More));
        }
        rows
    }

    fn at(&self, pos: Point) -> Option<(usize, usize)> {
        let b = self.bounds();
        let p = Point::new(pos.x - b.x, b.y + b.height - pos.y);
        self.rows()
            .iter()
            .enumerate()
            .find_map(|(r, row)| Some((r, row.iter().position(|item| item.has(p))?)))
    }

    fn step(&mut self, down: i32, right: i32) {
        let rows = self.rows();
        let (row, col) = match self.lit {
            None => (0, 0),
            Some((row, col)) => {
                let row = row.saturating_add_signed(down as isize).min(rows.len() - 1);
                (row, col.saturating_add_signed(right as isize))
            }
        };
        self.lit = Some((row, col.min(rows[row].len() - 1)));
    }

    /// Handles everything while it is open.
    pub fn event(&mut self, event: &Event) -> Answer {
        match event {
            Event::MouseMove { pos } => self.lit = self.at(*pos),
            Event::MouseDown { pos, button, .. } => {
                if !self.bounds().contains(*pos) {
                    return Answer::Closes;
                }
                self.lit = self.at(*pos);
                if *button == MouseButton::Left {
                    return self.picked();
                }
            }
            Event::KeyDown { key, .. } => match key {
                Key::Escape | Key::Tab => return Answer::Closes,
                Key::Enter | Key::Char(' ') => return self.picked(),
                Key::ArrowDown => self.step(1, 0),
                Key::ArrowUp => self.step(-1, 0),
                Key::ArrowRight => self.step(0, 1),
                Key::ArrowLeft => self.step(0, -1),
                Key::Char(c) if c.is_ascii_hexdigit() && self.typed.len() < 6 => {
                    self.typed.push(c.to_ascii_uppercase());
                    self.light_typed();
                }
                Key::Backspace => {
                    self.typed.pop();
                    self.light_typed();
                }
                _ => {}
            },
            _ => {}
        }
        agg_gui::animation::request_draw();
        Answer::Stays
    }

    /// Adds the palette to what its holder tells a screen reader.
    pub fn tell(&self, node: AccessNode) -> AccessNode {
        let b = self.bounds();
        let mut list = AccessNode::new(AccessRole::ListBox).with_name("Colors");
        let theme = |i: u8| THEME_NAMES.get(usize::from(i)).copied().unwrap_or("Link");
        for (r, row) in self.rows().iter().enumerate() {
            for (c, item) in row.iter().enumerate() {
                let name = match item.pick {
                    Picked::More => "More colors".to_string(),
                    Picked::Color(CellColor::Auto) => self.none.into(),
                    Picked::Typed => "A color typed as six digits".into(),
                    Picked::Color(CellColor::Rgb(v)) => match STANDARD.iter().position(|s| *s == v)
                    {
                        Some(i) => STANDARD_NAMES[i].into(),
                        None => format!("#{v:06X}"),
                    },
                    Picked::Color(CellColor::Theme(i, 0)) => theme(i).into(),
                    Picked::Color(CellColor::Theme(i, tint)) => {
                        let way = if tint > 0 { "lighter" } else { "darker" };
                        format!("{}, {}% {way}", theme(i), tint.abs() / 10)
                    }
                };
                let told = AccessNode::new(AccessRole::ListBoxOption)
                    .with_name(name)
                    .with_action(AccessActionKind::Click);
                let top = b.y + b.height - item.y - item.h;
                let at = Rect::new(b.x + item.x, top, item.w, item.h);
                list = list.with_virtual_child(AccessVirtualChild::new(key(r, c), at, told));
            }
        }
        let active = self.lit.map_or(LIST, |(r, c)| key(r, c));
        node.with_virtual_child(AccessVirtualChild::new(LIST, b, list))
            .with_active_child(Some(active))
    }

    /// Picks the colour a screen reader asks for.
    pub fn asked(&mut self, action: &AccessAction, part: Option<u64>) -> Option<Answer> {
        let part = part.filter(|_| *action == AccessAction::Click)?;
        let rows = self.rows();
        let mut all = (0..rows.len()).flat_map(|r| (0..rows[r].len()).map(move |c| (r, c)));
        self.lit = Some(all.find(|(r, c)| key(*r, *c) == part)?);
        Some(self.picked())
    }

    fn light_typed(&mut self) {
        let rows = self.rows();
        let line = rows.iter().position(|r| r[0].pick == Picked::Typed);
        self.lit = line.map(|row| (row, 0));
    }

    fn picked(&self) -> Answer {
        let Some((row, col)) = self.lit else {
            return Answer::Stays;
        };
        match self.rows()[row][col].pick {
            Picked::Typed => match CellColor::from_hex(&self.typed) {
                Some(color) if self.typed.len() == 6 => Answer::Picks(Picked::Color(color)),
                _ => Answer::Stays,
            },
            pick => Answer::Picks(pick),
        }
    }

    /// Moves it to where all of it is in the window. `ctx` is drawing its holder.
    fn fit(&mut self, ctx: &dyn DrawCtx) {
        let at = ctx.root_transform();
        let scale = at.sx.abs().max(f64::EPSILON);
        let (left, bottom) = (-at.tx / scale, -at.ty / scale);
        let most = left + current_viewport().width / scale.max(1.0) - WIDTH - 4.0;
        self.anchor.x = self.anchor.x.min(most).max(left);
        self.anchor.y = self.anchor.y.max(bottom + self.height() + 4.0);
    }

    pub fn paint(&mut self, ctx: &mut dyn DrawCtx, font: &Arc<Font>) {
        self.fit(ctx);
        let b = self.bounds();
        let top = b.y + b.height;
        let mut rect = |color: Color, x: f64, y: f64, w: f64, h: f64| {
            ctx.set_fill_color(color);
            ctx.begin_path();
            ctx.rect(b.x + x, top - y - h, w, h);
            ctx.fill();
        };
        let shadow = Color::black().with_alpha(0.14);
        rect(shadow, 2.0, 3.0, b.width, b.height);
        rect(RULE.now(), -1.0, -1.0, b.width + 2.0, b.height + 2.0);
        rect(FIELD.now(), 0.0, 0.0, b.width, b.height);
        let standard = Self::standard();
        let mut words = vec![("Standard colors", DIM.now(), standard - 8.0)];
        if !self.recent.is_empty() {
            words.push(("Recent colors", DIM.now(), standard + CELL + ROW - 8.0));
        }
        let typed = match self.typed.as_str() {
            "" => "Or type a code, like 1A73E8".to_string(),
            typed => format!("#{typed}"),
        };
        for (r, row) in self.rows().iter().enumerate() {
            for (c, item) in row.iter().enumerate() {
                let lit = self.lit == Some((r, c));
                let word = match item.pick {
                    Picked::Color(CellColor::Auto) => Some(self.none),
                    Picked::More => Some("More colors..."),
                    Picked::Typed => Some(typed.as_str()),
                    Picked::Color(_) => None,
                };
                if let Some(word) = word {
                    if lit {
                        rect(ACCENT.with_alpha(0.14), item.x, item.y, item.w, item.h);
                    }
                    let hint = item.pick == Picked::Typed && self.typed.is_empty();
                    let ink = if hint { DIM } else { TEXT }.now();
                    words.push((word, ink, item.y + 15.0));
                    if item.pick == Picked::Typed
                        && let Some(color) = CellColor::from_hex(&self.typed)
                        && self.typed.len() == 6
                    {
                        let color = on_screen(color, &self.theme).unwrap_or(Color::black());
                        let side = CELL - 4.0;
                        rect(
                            color,
                            item.x + item.w - side - 4.0,
                            item.y + 3.0,
                            side,
                            side,
                        );
                    }
                    continue;
                }
                let Picked::Color(color) = item.pick else {
                    continue;
                };
                let edge = if lit { ACCENT } else { RULE.now() };
                let out = if lit { 2.0 } else { 1.0 };
                let side = CELL - 4.0;
                let (x, y) = (item.x + 2.0, item.y + 2.0);
                rect(edge, x - out, y - out, side + 2.0 * out, side + 2.0 * out);
                let color = on_screen(color, &self.theme).unwrap_or(Color::black());
                rect(color, x, y, side, side);
            }
        }
        ctx.set_font(Arc::clone(font));
        ctx.set_font_size(12.5);
        for (word, color, y) in words {
            ctx.set_fill_color(color);
            ctx.fill_text(word, b.x + PAD + 2.0, top - y);
        }
    }
}
