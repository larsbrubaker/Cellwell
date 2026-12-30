//! What a file of plain text (CSV and the like) leaves out of a workbook.

use std::path::Path;

use gridcraft_engine::core::{Value, parse::parse_input};
use gridcraft_engine::display::cell_text;
use gridcraft_engine::model::{NumFmt, Style, Workbook};

/// Whether a file is one of plain text, by its name.
pub(crate) fn is_plain(path: &str) -> bool {
    let extension = Path::new(path).extension().and_then(|e| e.to_str());
    extension.is_some_and(|e| ["csv", "tsv", "tab", "txt"].contains(&e.to_lowercase().as_str()))
}

/// What a text file of the sheet in view would not hold, in words; empty when that is nothing.
pub(crate) fn left_out(wb: &Workbook) -> String {
    let active = wb.active_sheet();
    let Some(sheet) = wb.sheet(active) else {
        return String::new();
    };
    let mut others = wb.sheets.iter().enumerate().filter(|(i, _)| *i != active);
    let others = others.any(|(_, s)| {
        !s.charts.is_empty() || !s.images.is_empty() || s.cells.iter().any(|(_, c)| c.has_content())
    });
    let mut seen = std::collections::HashSet::new();
    let (mut formulas, mut formats, mut digits) = (false, false, false);
    for (at, cell) in sheet.cells.iter() {
        if !cell.has_content() {
            continue;
        }
        formulas |= cell.formula.is_some();
        let style = wb.styles.get(sheet.style_id(at));
        if !formats && seen.insert(sheet.style_id(at)) {
            let bare = Style {
                num_fmt: NumFmt::default(),
                ..style.clone()
            };
            formats = bare != Style::default();
        }
        // One of a few digits is shown whole, unless a format rounds it.
        let short = |n: f64| {
            let thousands = n * 1000.0;
            style.num_fmt.as_str() == "General" && thousands.fract() == 0.0 && n.abs() < 1e7
        };
        if !digits
            && let Value::Number(n) = cell.value
            && !short(n)
        {
            let read = parse_input(&cell_text(wb, sheet, at), wb.date_system).value;
            digits = !matches!(read, Value::Number(m) if (m - n).abs() <= n.abs() * 1e-12);
        }
    }
    let rules = !(sheet.validations.is_empty() && sheet.cond_formats.is_empty());
    let parts = [
        (others, "the other sheets"),
        (formulas, "formulas"),
        (formats, "formats"),
        (digits, "digits that are not shown"),
        (!sheet.charts.is_empty(), "charts"),
        (!sheet.images.is_empty(), "pictures"),
        (!sheet.shapes.is_empty(), "shapes"),
        (!sheet.tables.is_empty(), "tables"),
        (rules, "rules for cells"),
        (!sheet.comments.is_empty(), "notes"),
    ];
    let parts: Vec<_> = parts.iter().filter(|p| p.0).map(|p| p.1).collect();
    match parts.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => (*last).to_string(),
        None => String::new(),
    }
}

/// How a file of text is written: what the engine does its own way whatever the file had.
pub(crate) struct Form {
    /// It begins with a mark of its encoding, without which other programs guess the letters.
    marked: bool,
    /// Its lines end the way of Unix.
    unix: bool,
}

const MARK: &[u8] = b"\xef\xbb\xbf";

impl Form {
    /// That of a file of text there is.
    pub fn of(path: &str) -> Option<Self> {
        let bytes = is_plain(path).then(|| std::fs::read(path).ok())??;
        // One of another encoding becomes UTF-8, which has to be said too.
        let marked = bytes.starts_with(MARK) || std::str::from_utf8(&bytes).is_err();
        let unix = bytes.contains(&b'\n') && !bytes.contains(&b'\r');
        (marked || unix).then_some(Self { marked, unix })
    }

    /// Gives a file just written this form. If that fails the file stays as it is, and whole.
    pub fn give(&self, path: &str) -> std::io::Result<()> {
        let path = std::fs::canonicalize(path)?;
        let written = std::fs::read(&path)?;
        let mut bytes = Vec::with_capacity(written.len() + MARK.len());
        if self.marked && !written.starts_with(MARK) {
            bytes.extend_from_slice(MARK);
        }
        for (at, &byte) in written.iter().enumerate() {
            if !(self.unix && byte == b'\r' && written.get(at + 1) == Some(&b'\n')) {
                bytes.push(byte);
            }
        }
        let beside = path.with_extension(format!("cellwell-{}", std::process::id()));
        let done = std::fs::write(&beside, bytes)
            .and_then(|()| {
                std::fs::set_permissions(&beside, std::fs::metadata(&path)?.permissions())
            })
            .and_then(|()| std::fs::rename(&beside, &path));
        if done.is_err() {
            let _ = std::fs::remove_file(&beside);
        }
        done
    }
}
