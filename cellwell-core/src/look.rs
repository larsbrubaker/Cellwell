//! A cell resolved for painting: its fill and borders, and its text already formatted, fitted
//! and measured. Resolving takes style, table and conditional-format lookups, so [`LookCache`]
//! keeps the result until the sheet changes; scrolling then only places cells.
//!
//! The rules (number fitting, `####`, alignment by value type, conditional formats over cell
//! styles) follow GridCraft's own grid painter.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::text::{measure_advance, measure_text_metrics};
use agg_gui::{Color, Font};
use gridcraft_engine::cf::{CfCache, CfLook};
use gridcraft_engine::core::{CellRef, Value};
use gridcraft_engine::model::{
    BorderLine, BorderStyle, Color as CellColor, HAlign, PatternType, ReadingOrder, Sheet, Style,
    Underline, VAlign, VertAlign, Workbook,
};
use gridcraft_engine::{display, numfmt};

use crate::book::SheetKey;
use crate::fonts::{FontBook, PX_PER_POINT};
use crate::grid::checks::Check;
use crate::hatch::{Hatch, Hatches, parts};
use crate::runs;

/// Space between a cell's side and its text, at 100% zoom.
pub const PAD: f64 = 2.5;
/// Cells kept resolved. A screen holds a few thousand; this covers scrolling back and forth.
const CACHE_LIMIT: usize = 60_000;

/// A part of a line that runs one way in one face.
pub struct Part {
    pub text: String,
    pub width: f64,
    pub font: Arc<Font>,
}

#[derive(Default)]
pub struct Line {
    pub text: String,
    pub width: f64,
    /// What it is drawn as, from left to right, when it cannot be drawn as one.
    pub parts: Vec<Part>,
}

impl Line {
    /// Draws it with its left end at `x` and its baseline at `y`, which counts up.
    pub fn draw(&self, ctx: &mut dyn agg_gui::DrawCtx, mut x: f64, y: f64) {
        if self.parts.is_empty() {
            return ctx.fill_text(&self.text, x, y);
        }
        for part in &self.parts {
            ctx.set_font(Arc::clone(&part.font));
            ctx.fill_text(&part.text, x, y);
            x += part.width;
        }
    }
}

pub struct CellText {
    pub lines: Vec<Line>,
    pub font: Arc<Font>,
    pub size: f64,
    pub color: Color,
    /// Never `General`: resolved from the value's type.
    pub h: HAlign,
    pub v: VAlign,
    pub indent: f64,
    pub pad: f64,
    pub ascent: f64,
    pub descent: f64,
    pub line_height: f64,
    /// Long text runs on over empty neighbours; numbers and wrapped text do not.
    pub overflows: bool,
    pub underline: Underline,
    pub strike: bool,
    /// Degrees, counter-clockwise.
    pub rotation: f64,
    /// How far above the line it stands; below it when negative.
    pub raise: f64,
}

/// Fraction of the cell, and colour.
pub type Bar = (f64, Color);

#[derive(Default)]
pub struct Look {
    pub fill: Option<Color>,
    /// A fill of dots or stripes, in place of a plain one.
    pub hatch: Option<Hatch>,
    /// Left, right, top, bottom.
    pub borders: [Option<(BorderStyle, Color)>; 4],
    /// From the top left down, and from the bottom left up.
    pub diagonals: [Option<(BorderStyle, Color)>; 2],
    pub bar: Option<Bar>,
    /// Position in its icon set (0 lowest) and the set's size.
    pub icon: Option<(Rc<str>, usize, usize)>,
    pub text: Option<CellText>,
    pub check: Option<Check>,
}

#[derive(Default)]
pub struct LookCache {
    key: SheetKey,
    zoom: f64,
    cells: HashMap<CellRef, Rc<Look>>,
    conditional: CfCache,
    hatches: Hatches,
}

impl LookCache {
    /// Forgets everything when the sheet or its zoom is not the one the cache was filled for.
    pub fn sync(&mut self, key: SheetKey, zoom: f64) {
        if self.key != key || self.zoom != zoom {
            *self = Self {
                key,
                zoom,
                ..Self::default()
            };
        }
    }

    /// The look of `cell`, which is `size` screen pixels large (a merged cell: all of it).
    pub fn get(
        &mut self,
        wb: &Workbook,
        sheet: &Sheet,
        fonts: &FontBook,
        cell: CellRef,
        size: (f64, f64),
    ) -> Rc<Look> {
        if let Some(look) = self.cells.get(&cell) {
            return Rc::clone(look);
        }
        if self.cells.len() >= CACHE_LIMIT {
            self.cells.clear();
        }
        let look = Rc::new(resolve(
            wb,
            self.key.sheet,
            sheet,
            fonts,
            cell,
            size,
            self.zoom,
            &mut self.conditional,
            &mut self.hatches,
        ));
        self.cells.insert(cell, Rc::clone(&look));
        look
    }
}

fn rgb([r, g, b]: [u8; 3]) -> Color {
    Color::from_rgb8(r, g, b)
}

pub(crate) fn color(c: CellColor, wb: &Workbook) -> Option<Color> {
    c.resolve(&wb.theme).map(rgb)
}

/// The cell's style with its table's and conditional formats' parts laid over it.
fn style_of(
    wb: &Workbook,
    index: usize,
    sheet: &Sheet,
    cell: CellRef,
    cf: &mut CfCache,
) -> (Style, Option<CfLook>) {
    let mut style = match sheet.table_at(cell) {
        Some(table) => {
            let edges = cf.table_edges(sheet, table);
            gridcraft_engine::tables::table_cell_shown_style(wb, index, table, edges, cell)
        }
        None => wb.styles.get(sheet.style_id(cell)).clone(),
    };
    let look = cf.look(wb, index, cell);
    if let Some(over) = look.as_ref().and_then(|l| l.style.as_ref()) {
        if over.fill.pattern != PatternType::None {
            style.fill = over.fill;
        }
        if over.font.color != CellColor::Auto {
            style.font.color = over.font.color;
        }
        style.font.bold |= over.font.bold;
        style.font.italic |= over.font.italic;
        style.font.strike |= over.font.strike;
        if over.font.underline != Underline::None {
            style.font.underline = over.font.underline;
        }
        // In a differential style, General means "not set".
        if over.num_fmt.as_str() != "General" {
            style.num_fmt = over.num_fmt.clone();
        }
        let (to, from) = (&mut style.borders, &over.borders);
        for (to, from) in [
            (&mut to.left, from.left),
            (&mut to.right, from.right),
            (&mut to.top, from.top),
            (&mut to.bottom, from.bottom),
        ] {
            if !from.is_none() {
                *to = from;
            }
        }
    }
    (style, look)
}

#[allow(clippy::too_many_arguments)]
fn resolve(
    wb: &Workbook,
    index: usize,
    sheet: &Sheet,
    fonts: &FontBook,
    cell: CellRef,
    size: (f64, f64),
    zoom: f64,
    cf: &mut CfCache,
    hatches: &mut Hatches,
) -> Look {
    let (style, conditional) = style_of(wb, index, sheet, cell, cf);
    let fill = match style.fill.pattern {
        PatternType::None => None,
        PatternType::Solid => color(style.fill.fg, wb),
        _ => None,
    };
    let hatch = match style.fill.pattern {
        PatternType::None | PatternType::Solid => None,
        pattern => {
            let ink = color(style.fill.fg, wb).unwrap_or(Color::black());
            let paper = color(style.fill.bg, wb).unwrap_or(Color::white());
            Some(hatches.get(pattern, parts(ink), parts(paper)))
        }
    };
    let conditional = conditional.unwrap_or_default();
    let edge = |line: BorderLine| {
        (!line.is_none()).then(|| (line.style, color(line.color, wb).unwrap_or(Color::black())))
    };
    let b = &style.borders;
    let icon = conditional.icon.as_ref().map(|(set, i)| {
        (
            Rc::from(set.as_str()),
            *i,
            gridcraft_engine::cf::icon_count(set),
        )
    });
    let icon_room = if icon.is_some() { 15.0 * zoom } else { 0.0 };
    let check = Check::of(sheet, cell, &style);
    Look {
        hatch: hatch.filter(|_| conditional.scale_fill.is_none()),
        fill: conditional.scale_fill.map(rgb).or(fill),
        borders: [edge(b.left), edge(b.right), edge(b.top), edge(b.bottom)],
        diagonals: [edge(b.diag_down), edge(b.diag_up)],
        bar: conditional
            .bar
            .map(|(part, c, _)| (f64::from(part).clamp(0.0, 1.0), rgb(c))),
        icon,
        check,
        text: if conditional.hide_value
            || check.is_some()
            || sheet.cell_pictures.contains_key(&cell)
        {
            None
        } else {
            text_of(wb, sheet, fonts, cell, &style, size, zoom, icon_room)
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn text_of(
    wb: &Workbook,
    sheet: &Sheet,
    fonts: &FontBook,
    cell: CellRef,
    style: &Style,
    (width, height): (f64, f64),
    zoom: f64,
    icon_room: f64,
) -> Option<CellText> {
    let value = sheet.value(cell);
    if value.is_empty() || (!sheet.show_zeros && value.as_f64() == Some(0.0)) {
        return None;
    }
    let font = Arc::clone(fonts.face(&style.font.name, style.font.bold, style.font.italic));
    let mut size = f64::from(style.font.size) * PX_PER_POINT * zoom;
    let pad = PAD * zoom;
    let indent = f64::from(style.align.indent) * 9.0 * zoom;
    let room = (width - 2.0 * pad - indent - icon_room).max(1.0);
    let measure = |text: &str, size: f64| measure_advance(&font, text, size);

    let formula = sheet
        .show_formulas
        .then(|| sheet.cell(cell).and_then(|c| c.formula.as_ref()))
        .flatten();
    let code = style.num_fmt.as_str();
    let (mut text, format_color, numeric) = match (&value, formula) {
        (_, Some(f)) => (format!("={}", f.text), None, false),
        // General drops decimals until the number fits its column.
        (Value::Number(n), None) if code == "General" => {
            let digits = (room / measure("0", size).max(1.0)).floor().max(1.0) as usize;
            let text = numfmt::format_general_fit_in(*n, digits.min(11), wb.region);
            (text.unwrap_or_else(|| "#".repeat(digits)), None, true)
        }
        _ => {
            let f = display::format(&value, code, wb);
            (f.text, f.color.and_then(|c| c.rgb()).map(rgb), f.numeric)
        }
    };
    if text.is_empty() {
        return None;
    }
    let h = match (style.align.h, &value) {
        (HAlign::General, Value::Number(_)) => HAlign::Right,
        (HAlign::General, Value::Bool(_) | Value::Error(_)) => HAlign::Center,
        (HAlign::General, _) if numeric => HAlign::Right,
        // Text told to run from right to left starts at the right, as the engine prints it.
        (HAlign::General, _) if style.align.reading_order == Some(ReadingOrder::RightToLeft) => {
            HAlign::Right
        }
        (HAlign::General, _) => HAlign::Left,
        (h, _) => h,
    };
    // Where the columns run from right to left, so does what has no side of its own; Left and
    // Right stay the sides they name.
    let h = match (h, style.align.h) {
        (h, _) if !sheet.right_to_left => h,
        (HAlign::Right, HAlign::General) => HAlign::Left,
        (HAlign::Left, HAlign::General) | (HAlign::Fill | HAlign::Justify, _) => HAlign::Right,
        (h, _) => h,
    };
    // 255 asks for upright letters one below the other.
    let stacked = style.align.rotation == 255;
    let h = match style.align.h {
        HAlign::General if stacked => HAlign::Center,
        _ => h,
    };
    let rotation = match style.align.rotation {
        255 => 0.0,
        degrees => f64::from(degrees),
    };
    let wraps = rotation == 0.0
        && !stacked
        && (style.align.wrap || style.align.h == HAlign::Justify)
        && display::cell_can_wrap(wb, sheet, cell, &value);

    // Raised or lowered, and smaller.
    let raise = match style.font.vert {
        VertAlign::Baseline => 0.0,
        VertAlign::Superscript => size * 0.3,
        VertAlign::Subscript => size * -0.13,
    };
    let whole = size;
    if raise != 0.0 {
        size *= 0.66;
    }
    let mut lines: Vec<Line> = if stacked {
        let letter = |c: char| {
            let text = c.to_string();
            let width = measure(&text, size);
            Line {
                text,
                width,
                ..Line::default()
            }
        };
        text.chars()
            .filter(|c| !c.is_control())
            .map(letter)
            .collect()
    } else if wraps {
        wrap(&text, room, |t| measure(t, size))
    } else {
        // With wrapping off a line break takes no space, as in Excel.
        text.retain(|c| c != '\n' && c != '\r');
        let mut wide = measure(&text, size);
        if style.align.shrink && wide > room {
            size = (size * room / wide).max(1.0);
            wide = measure(&text, size);
        }
        if (numeric || matches!(value, Value::Number(_))) && wide > room + 0.5 && rotation == 0.0 {
            let marks = (room / measure("#", size).max(1.0)).floor().max(1.0) as usize;
            text = "#".repeat(marks);
            wide = measure(&text, size);
        }
        vec![Line {
            text,
            width: wide,
            ..Line::default()
        }]
    };
    for line in &mut lines {
        let instead = |c| fonts.instead(&font, c, &style.font);
        let parts = runs::of(&line.text, style.align.reading_order, instead);
        line.parts = parts
            .into_iter()
            .map(|(text, face)| {
                let font = face.unwrap_or_else(|| Arc::clone(&font));
                let width = measure_advance(&font, &text, size);
                Part { text, width, font }
            })
            .collect();
        if !line.parts.is_empty() {
            line.width = line.parts.iter().map(|p| p.width).sum();
        }
    }
    // A shrunk line is as low as its letters; a raised one keeps its place on the line.
    let line = if raise == 0.0 { size } else { whole };
    let metrics = measure_text_metrics(&font, "Ag", line);
    // Letters that do not all fit are read from the first.
    let v = if stacked && metrics.line_height * lines.len() as f64 > height {
        VAlign::Top
    } else {
        style.align.v
    };
    Some(CellText {
        overflows: !wraps
            && !stacked
            && !numeric
            && !matches!(value, Value::Number(_))
            && rotation == 0.0
            && lines.first().is_some_and(|l| l.width > room),
        lines,
        size,
        color: format_color
            .or_else(|| color(style.font.color, wb))
            .unwrap_or(Color::black()),
        h,
        v,
        indent,
        pad,
        ascent: metrics.ascent,
        descent: metrics.descent,
        line_height: metrics.line_height,
        underline: style.font.underline,
        strike: style.font.strike,
        rotation,
        raise,
        font,
    })
}

/// Breaks text at spaces to fit `room`, and inside a word only when the word alone is too wide.
pub(crate) fn wrap(text: &str, room: f64, measure: impl Fn(&str) -> f64) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut push = |text: &str| {
        let text = text.trim_end();
        lines.push(Line {
            text: text.to_string(),
            width: measure(text),
            ..Line::default()
        });
    };
    for paragraph in text.split('\n') {
        let paragraph = paragraph.trim_end_matches('\r');
        let mut line = String::new();
        for word in paragraph.split_inclusive(' ') {
            if !line.is_empty() && measure(&format!("{line}{}", word.trim_end())) > room {
                push(&line);
                line.clear();
            }
            if line.is_empty() && measure(word.trim_end()) > room {
                for c in word.chars() {
                    line.push(c);
                    if line.chars().count() > 1 && measure(line.trim_end()) > room {
                        line.pop();
                        push(&line);
                        line.clear();
                        line.push(c);
                    }
                }
            } else {
                line.push_str(word);
            }
        }
        push(&line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrapped(text: &str, room: f64) -> Vec<String> {
        wrap(text, room, |t| t.chars().count() as f64)
            .into_iter()
            .map(|l| l.text)
            .collect()
    }

    #[test]
    fn wrapping_breaks_at_spaces_then_inside_long_words() {
        assert_eq!(wrapped("one two three", 7.0), ["one two", "three"]);
        assert_eq!(wrapped("a\nb", 10.0), ["a", "b"]);
        assert_eq!(wrapped("abcdefgh", 3.0), ["abc", "def", "gh"]);
        assert_eq!(wrapped("", 3.0), [""]);
    }
}
