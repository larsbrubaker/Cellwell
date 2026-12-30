//! Numbers in a file of text that would not come back as they were: `00123` read as a number is
//! 123, one of 20 digits loses its last, and `3-4` becomes the 4th of March of this year. They
//! are kept as the text the file has.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use gridcraft_engine::core::{CellRef, Value};
use gridcraft_engine::io::open_bytes_with;
use gridcraft_engine::model::{NumFmt, Style, Workbook};

use crate::Book;
use crate::plain_text::is_plain;
use crate::typed::loses_digits;

/// Whether a field is a whole number.
fn is_whole(field: &str) -> bool {
    let digits = field.trim().trim_start_matches(['+', '-']);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// Whether reading a field as a number would change it: a code, or a telephone number.
fn is_changed(field: &str) -> bool {
    let field = field.trim();
    let digits = field.trim_start_matches(['+', '-']);
    let zeros = digits.len() > 1 && digits.starts_with('0');
    let telephone = field.starts_with('+') && digits.len() > 7;
    is_whole(field) && (zeros || telephone || loses_digits(digits))
}

/// Whether a field would be read as a day of a year it does not name.
fn is_yearless(field: &str) -> bool {
    let short =
        |part: &str| matches!(part.len(), 1 | 2) && part.bytes().all(|b| b.is_ascii_digit());
    field
        .trim()
        .split_once(['-', '/'])
        .is_some_and(|(a, b)| short(a) && short(b))
}

/// Whether a file may have such a number, found without taking it apart.
fn may_change(bytes: &[u8]) -> bool {
    // Two bytes to a letter.
    if bytes.iter().take(64).any(|&b| b == 0) {
        return true;
    }
    // Where the digits begin, what is before them, and what is before those before that.
    let (mut from, mut before, mut earlier) = (0, b',', b',');
    for (at, &byte) in bytes.iter().chain(b"\n").enumerate() {
        if byte.is_ascii_digit() {
            continue;
        }
        let run = &bytes[from.min(at)..at];
        // Dates, times and fractions have zeros in front too.
        let part = b".:/-".contains(&before) || b".:/-".contains(&byte);
        if run.len() > 15
            || run.len() > 7 && before == b'+'
            || run.len() > 1 && run[0] == b'0' && !part
        {
            return true;
        }
        let joins = |b: u8| b"-/".contains(&b);
        if joins(before) && matches!(run.len(), 1 | 2) && !joins(byte) && !joins(earlier) {
            return true;
        }
        (from, before, earlier) = (at + 1, byte, before);
    }
    false
}

/// The cells to keep as text, with it. The other whole numbers of a column that has one go with
/// it, or half of its codes would be numbers.
fn changed(wb: &Workbook, name: &str, bytes: &[u8]) -> Vec<(CellRef, Value)> {
    let Ok((written, _)) = open_bytes_with(name, bytes, None, true) else {
        return Vec::new();
    };
    let Some((written, read)) = written.sheet(0).zip(wb.sheet(0)) else {
        return Vec::new();
    };
    let of = |test: fn(&str) -> bool| {
        let cells = written.cells.iter();
        cells.filter(move |(at, cell)| {
            let text = cell.value.as_text().is_some_and(test);
            text && matches!(read.value_ref(*at), Some(Value::Number(_)))
        })
    };
    let columns: HashSet<u32> = of(is_changed).map(|(at, _)| at.col).collect();
    let codes = of(is_whole).filter(|(at, _)| columns.contains(&at.col));
    let cells = codes.chain(of(is_yearless));
    cells.map(|(at, cell)| (at, cell.value.clone())).collect()
}

impl Book {
    /// Says which of the text just pasted became other numbers or dates than were written.
    pub(crate) fn tell_of_codes(&mut self, text: &str) {
        // Fields in quotes can have line ends inside.
        if text.contains('"') || !may_change(text.as_bytes()) {
            return;
        }
        let from = self.selection().ranges.first().map(|r| r.start);
        let Some((sheet, from)) = self.sheet().zip(from) else {
            return;
        };
        let mut changed = 0;
        for (row, line) in (from.row..).zip(text.lines()) {
            for (col, field) in (from.col..).zip(line.split('\t')) {
                if is_changed(field) || is_yearless(field) {
                    let read = sheet.value_ref(CellRef::new(row, col));
                    changed += usize::from(matches!(read, Some(Value::Number(_))));
                }
            }
        }
        if changed > 0 {
            let what = if changed == 1 {
                "One value was"
            } else {
                &format!("{changed} values were")
            };
            self.message = Some(format!(
                "{what} changed by being read as numbers or dates. To keep them as written, undo, give the cells the Text format and paste again."
            ));
        }
    }

    /// Puts right what opening the file in view changed, and says so.
    pub(crate) fn keep_as_written(&mut self) {
        let Some(path) = self
            .doc()
            .and_then(|d| d.path.clone())
            .filter(|p| is_plain(p))
        else {
            return;
        };
        let bytes = std::fs::read(&path).ok().filter(|bytes| may_change(bytes));
        let name = Path::new(&path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let cells = bytes
            .zip(self.workbook())
            .map_or(Vec::new(), |(bytes, wb)| changed(wb, &name, &bytes));
        let count = cells.len();
        if count == 0 {
            return;
        }
        if let Ok(doc) = self.session.doc_mut() {
            let wb = Arc::make_mut(&mut doc.wb);
            let text = wb.styles.intern(Style {
                num_fmt: NumFmt::new("@"),
                ..Style::default()
            });
            if let Some(sheet) = wb.sheet_mut(0) {
                for (at, value) in cells {
                    sheet.set_value(at, value);
                    sheet.set_style(at, text);
                }
            }
            // The file has just this: nothing is unsaved.
            doc.saved = Arc::clone(&doc.wb);
        }
        let (what, are) = if count == 1 {
            ("One value was".to_string(), "it is")
        } else {
            (format!("{count} values were"), "they are")
        };
        self.message = Some(format!(
            "{what} kept as text, just as {are} in the file: read as numbers or dates they would change."
        ));
    }
}
