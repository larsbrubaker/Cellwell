//! The entry a word being typed could be: one already in its column, or in the cell's own list.

use gridcraft_engine::cmd::data::{filter_list_items, list_search_source};
use gridcraft_engine::core::{CellRef, MAX_ROWS, Value};

use crate::book::Book;
use crate::formula::is_formula;

/// How far up and down a column its entries are looked for.
const REACH: u32 = 5_000;
/// How many cells the source of a list is read from.
const LIST: usize = 10_000;

/// What is left of `entry` after `typed`, whatever the case of either.
fn rest<'a>(entry: &'a str, typed: &str) -> Option<&'a str> {
    let mut left = entry.chars();
    for c in typed.chars() {
        if !left.next()?.to_lowercase().eq(c.to_lowercase()) {
            return None;
        }
    }
    Some(left.as_str())
}

/// The only one of these that begins with what was typed.
fn only(entries: impl Iterator<Item = String>, typed: &str) -> Option<String> {
    let mut found: Option<String> = None;
    for entry in entries.filter(|e| !e.contains('\n') && rest(e, typed).is_some()) {
        match &found {
            Some(first) if first.to_lowercase() == entry.to_lowercase() => {}
            Some(_) => return None,
            None => found = Some(entry),
        }
    }
    found.filter(|e| rest(e, typed).is_some_and(|r| !r.is_empty()))
}

/// The entry that what was typed in a cell can only be, and its end that is still to be typed.
pub(crate) fn entry(book: &Book, cell: CellRef, typed: &str) -> Option<(String, String)> {
    if !book.session.prefs.autocomplete {
        return None;
    }
    if typed.trim().is_empty() || is_formula(typed) || typed.starts_with(['=', '+', '-', '\'']) {
        return None;
    }
    let (wb, sheet) = book.workbook().zip(book.sheet())?;
    let found = if let Some(rule) = book.list_rule(cell) {
        let items = list_search_source(wb, book.key().sheet, cell, rule, LIST).items;
        only(items.into_iter(), typed)
    } else {
        // The cells above and below without a gap, those that were typed as text.
        let filled = |row: u32| {
            let at = CellRef::new(row, cell.col);
            let value = sheet.value_ref(at).filter(|v| !v.is_empty())?;
            let typed = sheet.cell(at).is_none_or(|c| c.formula.is_none());
            Some(match value {
                Value::Text(text) if typed => Some(text.to_string()),
                _ => None,
            })
        };
        let above = (cell.row.saturating_sub(REACH)..cell.row).rev();
        let below = cell.row + 1..(cell.row + 1 + REACH).min(MAX_ROWS);
        let entries = above.map_while(filled).chain(below.map_while(filled));
        only(entries.flatten(), typed)
    }?;
    let rest = rest(&found, typed)?.to_string();
    Some((found, rest))
}

/// The most entries of a cell's list shown while one is typed.
const SHOWN: usize = 50;

/// The entries of the active cell's list with a word that begins as typed up to the caret.
pub(crate) fn listed(book: &Book, text: &str, caret: usize) -> Vec<String> {
    let typed = &text[..caret.min(text.len())];
    let cell = book.selection().active;
    let Some((wb, rule)) = book.workbook().zip(book.list_rule(cell)) else {
        return Vec::new();
    };
    if typed.trim().is_empty() {
        return Vec::new();
    }
    let items = list_search_source(wb, book.key().sheet, cell, rule, LIST).items;
    let found: Vec<String> = filter_list_items(&items, typed, SHOWN)
        .into_iter()
        .filter_map(|i| items.get(i).cloned())
        .collect();
    // Nothing to choose once it is written out.
    match found.as_slice() {
        [only] if only == text => Vec::new(),
        _ => found,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_entry_can_be_meant() {
        let of = |entries: &[&str], typed: &str| {
            only(entries.iter().map(|e| e.to_string()), typed).unwrap_or_default()
        };
        assert_eq!(of(&["North", "South"], "n"), "North");
        assert_eq!(of(&["North", "north", "South"], "No"), "North");
        assert_eq!(of(&["North", "Northeast"], "nor"), "");
        assert_eq!(
            of(&["North", "Northeast"], "North"),
            "",
            "it is one already"
        );
        assert_eq!(of(&["North"], "North"), "", "nothing is left to add");
        assert_eq!(of(&["Élan"], "é"), "Élan");
        assert_eq!(of(&["two\nlines"], "two"), "");
    }
}
