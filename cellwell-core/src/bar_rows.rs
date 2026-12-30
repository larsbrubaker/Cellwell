//! The rows the formula bar lays its text in: one, or as many as it takes when the bar is tall.

use std::ops::Range;

/// The parts of a text that are on each row, in order. A break between two rows is part of the
/// first one, so that every place in the text is on a row.
pub(crate) struct Rows(pub Vec<Range<usize>>);

impl Rows {
    pub fn one(text: &str) -> Self {
        Self(std::iter::once(0..text.len()).collect())
    }

    /// Rows no wider than `room`, broken after spaces and commas where that is possible.
    /// `breaks` are the places of the line breaks in the text.
    pub fn wrapped(text: &str, breaks: &[usize], room: f64, wide: impl Fn(&str) -> f64) -> Self {
        let mut rows = Vec::new();
        let mut from = 0;
        let ends = breaks.iter().map(|b| b + 1).chain([text.len()]);
        for end in ends {
            while wide(text[from..end].trim_end()) > room {
                let letters = text[from..end]
                    .char_indices()
                    .map(|(i, c)| i + c.len_utf8());
                let places: Vec<usize> = letters.collect();
                let fit = places.partition_point(|&p| wide(&text[from..from + p]) <= room);
                // At least one letter, however narrow the bar.
                let fit = places[fit.max(1) - 1];
                let after = text[from..from + fit].rfind([' ', ',', ';', ')']);
                let step = after.map_or(fit, |i| i + 1);
                if from + step >= end {
                    break;
                }
                rows.push(from..from + step);
                from += step;
            }
            rows.push(from..end);
            from = end;
        }
        Self(rows)
    }

    /// The row with a place in the text; the later one where two meet.
    pub fn of(&self, at: usize) -> usize {
        self.0.partition_point(|r| r.start <= at).max(1) - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrapped(text: &str, breaks: &[usize], room: f64) -> Vec<String> {
        let rows = Rows::wrapped(text, breaks, room, |t| t.chars().count() as f64);
        rows.0.iter().map(|r| text[r.clone()].to_string()).collect()
    }

    #[test]
    fn rows_break_after_words_and_at_line_breaks() {
        assert_eq!(wrapped("=SUM(A1, B2)", &[], 8.0), ["=SUM(A1,", " B2)"]);
        assert_eq!(wrapped("one two", &[3], 20.0), ["one ", "two"]);
        assert_eq!(wrapped("abcdefgh", &[], 3.0), ["abc", "def", "gh"]);
        assert_eq!(wrapped("", &[], 3.0), [""]);
        assert_eq!(wrapped("a ", &[1], 9.0), ["a ", ""], "an empty last line");
        assert_eq!(wrapped("éé", &[], 0.5), ["é", "é"]);
    }

    #[test]
    fn every_place_is_on_a_row() {
        let rows = Rows(vec![0..4, 4..7]);
        assert_eq!([0, 3, 4, 7].map(|at| rows.of(at)), [0, 0, 1, 1]);
    }
}
