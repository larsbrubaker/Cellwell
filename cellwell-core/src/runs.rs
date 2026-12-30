//! The parts of a line that are drawn on their own, in the order they are seen: those that run in
//! one direction each, and in one face each. agg-gui draws a line in the direction of its first
//! letter, so in one that starts in Hebrew or Arabic the digits would come out backwards.

use std::sync::Arc;

use agg_gui::text::{measure_advance, shape_and_flatten_text_via_agg};
use agg_gui::{DrawCtx, Font};
use gridcraft_engine::model::ReadingOrder;
use unicode_bidi::{BidiInfo, Direction, Level, get_base_direction};

use crate::fonts::FontBook;

/// Whether a text can need taking apart: it has letters of a script that runs from right to left
/// or whose letters join or change places, or marks that ask for a direction.
fn may_part(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c, '\u{590}'..='\u{1cff}' | '\u{200f}' | '\u{202b}' | '\u{202e}' | '\u{2067}'
            | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'
            | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}')
    })
}

/// Whether a text runs from right to left: told to, or by its first letter.
pub fn is_rtl(text: &str, order: Option<ReadingOrder>) -> bool {
    match order {
        Some(ReadingOrder::RightToLeft) => true,
        Some(ReadingOrder::LeftToRight) => false,
        None | Some(ReadingOrder::Context) => {
            may_part(text) && get_base_direction(text) == Direction::Rtl
        }
    }
}

type Run = (String, Option<Arc<Font>>);

/// A part of a line that runs one way in one face.
struct Part {
    text: String,
    width: f64,
    font: Arc<Font>,
}

#[derive(Default)]
pub struct Line {
    pub text: String,
    pub width: f64,
    /// Whether it is the last of its paragraph.
    pub ends: bool,
    /// What it is drawn as, from left to right, when it cannot be drawn as one.
    parts: Vec<Part>,
}

impl Line {
    pub fn new(text: String, width: f64) -> Self {
        Self {
            text,
            width,
            ..Self::default()
        }
    }

    /// Makes it as wide as `room` by repeating a character at a place in it, as `*` in a number
    /// format asks for: `$` at the left of a cell and the number at its right.
    pub fn spread(&mut self, filler: char, at: usize, room: f64, font: &Arc<Font>, size: f64) {
        let Some((start, end)) = self.text.split_at_checked(at) else {
            return;
        };
        let wide = |text: &str| measure_advance(font, text, size);
        let (first, last) = (wide(start), wide(end));
        let gap = (room - first - last).max(0.0);
        let one = wide(filler.encode_utf8(&mut [0; 4]));
        let times = if filler == ' ' || one <= 0.0 {
            0
        } else {
            (gap / one) as usize
        };
        let filled = filler.to_string().repeat(times);
        let parts = [
            (start.to_string(), first),
            (filled, gap),
            (end.to_string(), last),
        ];
        let part = |(text, width)| Part {
            text,
            width,
            font: Arc::clone(font),
        };
        self.parts = parts.map(part).into();
        self.width = first + gap + last;
    }

    /// Makes it as wide as `room` by moving its words apart.
    pub fn justify(&mut self, room: f64, font: &Arc<Font>, size: f64) {
        let words: Vec<&str> = self.text.split(' ').filter(|w| !w.is_empty()).collect();
        let wide = |text: &str| measure_advance(font, text, size);
        let all: f64 = words.iter().map(|w| wide(w)).sum();
        if words.len() < 2 || all > room || !self.parts.is_empty() {
            return;
        }
        let gap = (room - all) / (words.len() - 1) as f64;
        let part = |text: &&str| Part {
            text: text.to_string(),
            width: wide(text) + gap,
            font: Arc::clone(font),
        };
        self.parts = words.iter().map(part).collect();
        self.width = room;
    }

    /// Finds the parts it is to be drawn in, in a face that is bold, italic, both or neither.
    pub fn take_apart(
        &mut self,
        fonts: &FontBook,
        font: &Arc<Font>,
        slant: (bool, bool),
        size: f64,
        order: Option<ReadingOrder>,
    ) {
        if !self.parts.is_empty() {
            return;
        }
        let parts = of(&self.text, order, |c| fonts.instead(font, c, slant));
        if parts.is_empty() {
            return;
        }
        let part = |(text, face): Run| {
            let font = face.unwrap_or_else(|| Arc::clone(font));
            let width = measure_advance(&font, &text, size);
            Part { text, width, font }
        };
        self.parts = parts.into_iter().map(part).collect();
        self.width = self.parts.iter().map(|p| p.width).sum();
    }

    /// Draws it with its left end at `x` and its baseline at `y`, which counts up. `font` is the
    /// one that is set, and it still is afterwards.
    pub fn draw(&self, ctx: &mut dyn DrawCtx, font: &Arc<Font>, mut x: f64, y: f64) {
        if self.parts.is_empty() {
            return ctx.fill_text(&self.text, x, y);
        }
        for part in &self.parts {
            ctx.set_font(Arc::clone(&part.font));
            ctx.fill_text(&part.text, x, y);
            x += part.width;
        }
        ctx.set_font(Arc::clone(font));
    }

    /// Draws a line along the edges of its letters, in the context's stroke, from `x` on the
    /// baseline `y`.
    pub fn outline(&self, ctx: &mut dyn DrawCtx, font: &Arc<Font>, size: f64, x: f64, y: f64) {
        let mut trace = |text: &str, font: &Font, x: f64| {
            let lean = font.faux_italic_shear();
            for letter in shape_and_flatten_text_via_agg(font, text, size, x, y) {
                ctx.begin_path();
                for edge in letter {
                    for (i, [px, py]) in edge.into_iter().enumerate() {
                        let (px, py) = (f64::from(px), f64::from(py));
                        let px = px + (py - y) * lean;
                        if i == 0 {
                            ctx.move_to(px, py);
                        } else {
                            ctx.line_to(px, py);
                        }
                    }
                    ctx.close_path();
                }
                ctx.stroke();
            }
        };
        if self.parts.is_empty() {
            return trace(&self.text, font, x);
        }
        let mut x = x;
        for part in &self.parts {
            trace(&part.text, &part.font, x);
            x += part.width;
        }
    }
}

/// The parts of a line from left to right on screen, with the face of each where `instead` gives
/// one for its letters; empty when the line is drawn as one.
fn of(
    line: &str,
    order: Option<ReadingOrder>,
    instead: impl Fn(char) -> Option<Arc<Font>>,
) -> Vec<Run> {
    if !may_part(line) {
        return Vec::new();
    }
    let base = match order {
        None | Some(ReadingOrder::Context) => None,
        Some(ReadingOrder::LeftToRight) => Some(Level::ltr()),
        Some(ReadingOrder::RightToLeft) => Some(Level::rtl()),
    };
    let info = BidiInfo::new(line, base);
    let Some(paragraph) = info.paragraphs.first() else {
        return Vec::new();
    };
    let (levels, runs) = info.visual_runs(paragraph, paragraph.range.clone());
    let mut all = Vec::new();
    for run in runs {
        let mut faces = in_faces(&line[run.clone()], &instead);
        if levels[run.start].is_rtl() {
            faces.reverse();
        }
        all.append(&mut faces);
    }
    match &all[..] {
        [(_, None)] => Vec::new(),
        _ => all,
    }
}

/// A text where its face changes, and in another face its script too, as a script is shaped by
/// rules of its own. Spaces, digits and marks stay with the letters before them.
fn in_faces(text: &str, instead: &impl Fn(char) -> Option<Arc<Font>>) -> Vec<Run> {
    let mut parts: Vec<Run> = Vec::new();
    let mut kind = None;
    for c in text.chars() {
        let face = instead(c);
        // Each of the scripts in question has a block of 128 to itself.
        let new = face.as_ref().map(|f| (f.id(), u32::from(c) / 128));
        match parts.last_mut() {
            Some((part, _)) if !c.is_alphabetic() || kind == new => part.push(c),
            _ => {
                parts.push((c.to_string(), face));
                kind = new;
            }
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(line: &str, order: Option<ReadingOrder>) -> Vec<String> {
        let parts = super::of(line, order, |_| None);
        parts.into_iter().map(|p| p.0).collect()
    }

    #[test]
    fn digits_and_latin_words_are_parts_of_their_own() {
        assert!(of("Total 123", None).is_empty());
        assert!(of("שלום עולם", None).is_empty(), "all one way");
        // The number is read last, so it is seen first from the left.
        assert_eq!(of("שלום 123", None), ["123", "שלום "]);
        assert_eq!(of("Total שלום 5", None), ["Total ", "5", "שלום "]);
        assert_eq!(of("(שלום) abc", None), ["abc", "(שלום) "]);
    }

    #[test]
    fn a_text_runs_the_way_of_its_first_letter_or_as_told() {
        assert!(is_rtl("5 שלום abc", None));
        assert!(!is_rtl("abc שלום", None) && !is_rtl("5", None));
        assert!(is_rtl("abc", Some(ReadingOrder::RightToLeft)));
        assert!(!is_rtl("שלום", Some(ReadingOrder::LeftToRight)));
    }

    #[test]
    fn a_reading_order_that_is_asked_for_is_kept() {
        let mixed = "abc שלום";
        assert_eq!(of(mixed, Some(ReadingOrder::Context)), ["abc ", "שלום"]);
        assert_eq!(of(mixed, Some(ReadingOrder::RightToLeft)), [" שלום", "abc"]);
    }

    #[test]
    fn letters_the_face_lacks_are_parts_in_another() {
        let other = Arc::new(agg_gui::fonts::standard_ui_font());
        let thai = |c: char| {
            let is = ('\u{900}'..='\u{e7f}').contains(&c);
            is.then(|| Arc::clone(&other))
        };
        let parts = super::of("a ไทย 5 हि b", None, thai);
        let seen: Vec<_> = parts.iter().map(|p| (&*p.0, p.1.is_some())).collect();
        assert_eq!(
            seen,
            [("a ", false), ("ไทย 5 ", true), ("हि ", true), ("b", false)]
        );
    }
}
