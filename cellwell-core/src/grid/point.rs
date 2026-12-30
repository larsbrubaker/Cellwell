//! Writing a formula by pointing at its cells, and what is shown around it: the outlines of the
//! cells it names and the arguments of the function being typed.

use std::ops::Range;

use agg_gui::grid::{Area, GridHit};
use agg_gui::text::measure_advance;
use agg_gui::{Color, DrawCtx, HighlightSpan, Key, Modifiers, Point, StatefulHighlighter};
use gridcraft_engine::Selection;
use gridcraft_engine::core::{CellRef, RangeRef, quote_sheet};
use gridcraft_engine::selection::jump;

use super::input::{Drag, whole_cols, whole_lines, whole_rows};
use super::paint::Painter;
use super::{Grid, HEADER_FONT_SIZE};
use crate::formula::{self, Hint};
use crate::geometry::{block, cell_ref};
use crate::strips::{DIM, ERROR, FIELD, RULE, TEXT};

/// A reference put in the formula by pointing. Until something else is typed, pointing again
/// replaces it.
pub(super) struct Pointed {
    /// Where it is in the text.
    at: Range<usize>,
    /// The text as it was then.
    epoch: u64,
    selection: Selection,
}

/// Colours a formula's references. The state is the text before the line, or empty when the text
/// is no formula.
pub(super) struct References;

impl StatefulHighlighter for References {
    type State = Option<String>;

    fn highlight_line(
        &self,
        line: &str,
        before: &Self::State,
    ) -> (Vec<HighlightSpan>, Self::State) {
        let mut text = match before {
            None if formula::is_formula(line) => String::new(),
            Some(text) if !text.is_empty() => text.clone(),
            _ => return (Vec::new(), Some(String::new())),
        };
        let start = text.len();
        text.push_str(line);
        let spans = formula::references(&text)
            .into_iter()
            .filter(|r| r.at.start >= start)
            .map(|r| (r.at.start - start, r.at.end - start, r.color))
            .collect();
        text.push('\n');
        (spans, Some(text))
    }
}

impl Grid {
    /// Whether a click on a cell puts its address in the formula being typed.
    pub(super) fn pointing(&self) -> bool {
        let Some(edit) = &self.edit else { return false };
        let state = edit.state.borrow();
        self.pointed().is_some()
            || (state.selection_range().is_none()
                && formula::takes_reference(&state.text, state.cursor))
    }

    /// The reference last pointed at, while it is still the last thing done.
    fn pointed(&self) -> Option<&Pointed> {
        let edit = self.edit.as_ref()?;
        let state = edit.state.borrow();
        edit.pointed.as_ref().filter(|p| {
            // Just put in, or still selected as it was proposed.
            p.epoch == state.epoch
                && state.cursor == p.at.end
                && (state.anchor == p.at.end || state.anchor == p.at.start)
        })
    }

    /// Changes the text of the open editor, leaving the caret after it.
    pub(super) fn replace_draft(&mut self, at: Range<usize>, with: &str) {
        if let Some(edit) = &self.edit {
            let mut state = edit.state.borrow_mut();
            let end = at.start + with.len();
            state.text.replace_range(at, with);
            (state.cursor, state.anchor) = (end, end);
            state.note_text_change();
        }
        self.place_editor();
        agg_gui::animation::request_layout();
        agg_gui::animation::request_draw();
    }

    /// Selects the range of the formula just opened as if it had been pointed at, so that a
    /// press on other cells or typing takes its place. Without one the caret goes between the
    /// parentheses.
    pub(super) fn propose(&mut self) {
        let Some(edit) = &mut self.edit else { return };
        let mut state = edit.state.borrow_mut();
        let found = formula::references(&state.text).into_iter().next();
        if let Some(found) = found {
            (state.anchor, state.cursor) = (found.at.start, found.at.end);
            edit.pointed = Some(Pointed {
                at: found.at,
                epoch: state.epoch,
                selection: Selection::range(found.range),
            });
        } else if state.text.ends_with("()") {
            let between = state.text.len() - 1;
            (state.anchor, state.cursor) = (between, between);
        }
    }

    /// Points at `selection`, in place of what was pointed at before.
    fn point_at(&mut self, selection: Selection) {
        let Some(edit) = &self.edit else { return };
        let at = match self.pointed() {
            Some(p) => p.at.clone(),
            None => {
                let caret = edit.state.borrow().cursor;
                caret..caret
            }
        };
        let text = {
            let book = self.book.borrow();
            let sheet = match book.sheet() {
                Some(sheet) if book.key().sheet != edit.sheet => {
                    format!("{}!", quote_sheet(&sheet.name))
                }
                _ => String::new(),
            };
            let one = |range: &RangeRef| {
                // A merged cell goes by its first.
                let merged = book.sheet().and_then(|s| s.merge_at(range.start));
                let range = if merged == Some(*range) {
                    RangeRef::cell(range.start)
                } else {
                    *range
                };
                format!("{sheet}{}", range.a1())
            };
            let parts: Vec<String> = selection.ranges.iter().map(one).collect();
            parts.join(",")
        };
        let start = at.start;
        self.replace_draft(at, &text);
        if let Some(edit) = &mut self.edit {
            edit.pointed = Some(Pointed {
                at: start..start + text.len(),
                epoch: edit.state.borrow().epoch,
                selection,
            });
        }
    }

    /// A press on the grid while a reference can go in the formula.
    pub(super) fn point_press(&mut self, hit: Option<GridHit>, pos: Point, mods: Modifiers) {
        let before = self.pointed().map(|p| p.selection.clone());
        let anchor = before.as_ref().filter(|_| mods.shift).map(|s| s.anchor);
        let (mut selection, drag) = match hit {
            Some(GridHit::Cell(cell)) => {
                let cell = cell_ref(cell);
                let mut selection = Selection::at(anchor.unwrap_or(cell));
                selection.extend_to(cell);
                (selection, Drag::Cells { pos })
            }
            Some(GridHit::RowHeader(row)) => {
                let row = row as u32;
                let from = anchor.map_or(row, |a| a.row);
                let lines = whole_lines(CellRef::new(from, 0), whole_rows(from, row));
                (lines, Drag::Rows { pos })
            }
            Some(GridHit::ColHeader(col)) => {
                let col = col as u32;
                let from = anchor.map_or(col, |a| a.col);
                let lines = whole_lines(CellRef::new(0, from), whole_cols(from, col));
                (lines, Drag::Cols { pos })
            }
            _ => return,
        };
        self.grow_over_merges(&mut selection);
        // Another area beside the first, as in =SUM(A1:A3,C1:C3).
        if (mods.ctrl || mods.meta)
            && let Some(before) = before
        {
            selection.ranges.splice(0..0, before.ranges);
        }
        self.drag = Some(drag);
        self.point_at(selection);
    }

    fn grow_over_merges(&self, selection: &mut Selection) {
        if let Some(sheet) = self.book.borrow().sheet() {
            selection.expand_merges(sheet);
        }
    }

    /// Stretches the reference pointed at to the cell under a drag.
    pub(super) fn point_drag(&mut self, change: impl FnOnce(&mut Selection)) {
        let Some(before) = self.pointed().map(|p| p.selection.clone()) else {
            return;
        };
        let mut selection = before.clone();
        change(&mut selection);
        self.grow_over_merges(&mut selection);
        if selection != before {
            self.point_at(selection);
        }
    }

    /// The arrow keys, while a reference can go in the formula.
    pub(super) fn point_key(&mut self, key: &Key, mods: Modifiers) -> bool {
        let right = if self.mirrored() { -1 } else { 1 };
        let (dr, dc) = match key {
            Key::ArrowUp => (-1, 0),
            Key::ArrowDown => (1, 0),
            Key::ArrowLeft => (0, -right),
            Key::ArrowRight => (0, right),
            _ => return false,
        };
        let Some(edit) = &self.edit else { return false };
        let mut selection = match self.pointed() {
            Some(p) => p.selection.clone(),
            None => Selection::at(edit.cell),
        };
        {
            let book = self.book.borrow();
            let Some(sheet) = book.sheet() else {
                return false;
            };
            let far = mods.ctrl || mods.meta;
            if mods.shift && !far {
                selection.extend_by(sheet, dr, dc);
            } else if mods.shift {
                let to = jump(sheet, selection.moving_end(), dr, dc);
                selection.extend_to(to);
            } else {
                let from = selection.current();
                let edge = if dr + dc > 0 { from.end } else { from.start };
                let from = CellRef::new(
                    if dr == 0 { from.start.row } else { edge.row },
                    if dc == 0 { from.start.col } else { edge.col },
                );
                let mut to = if far {
                    jump(sheet, from, dr, dc)
                } else {
                    from.offset_clamped(dr, dc)
                };
                while sheet.is_row_hidden(to.row) || sheet.is_col_hidden(to.col) {
                    let next = to.offset_clamped(dr, dc);
                    if next == to {
                        break;
                    }
                    to = next;
                }
                selection = Selection::at(to);
            }
        }
        self.grow_over_merges(&mut selection);
        let end = selection.moving_end();
        self.point_at(selection);
        self.reveal(end);
        true
    }

    /// F4: moves the `$` signs of the reference at the caret on.
    pub(super) fn cycle_anchors(&mut self) {
        let Some(edit) = &self.edit else { return };
        let found = {
            let state = edit.state.borrow();
            formula::cycle_anchors(&state.text, state.cursor)
        };
        if let Some((at, new)) = found {
            self.replace_draft(at, &new);
        }
    }

    /// The outlines of the cells a formula names, under its editor.
    pub(super) fn paint_references(&self, p: &mut Painter<'_>) {
        let (Some(edit), Some(view)) = (&self.edit, self.view()) else {
            return;
        };
        let book = self.book.borrow();
        let Some(sheet) = book.sheet() else { return };
        let own = book.key().sheet == edit.sheet;
        for r in formula::references(&edit.state.borrow().text) {
            let here = match &r.sheet {
                None => own,
                Some(name) => name.eq_ignore_ascii_case(&sheet.name),
            };
            if here {
                let a = view.range(block(r.range));
                p.clipped(view.cells(), |p| {
                    p.fill(a, r.color.with_alpha(0.08));
                    p.frame(
                        Area::new(a.left - 1.0, a.top - 1.0, a.right, a.bottom),
                        2.0,
                        r.color,
                    );
                });
            }
        }
    }

    /// The function being typed and its arguments, or why the text was refused, beside the
    /// editor.
    pub(super) fn paint_hint(&self, ctx: &mut dyn DrawCtx) {
        let (Some(edit), Some(view)) = (&self.edit, self.view()) else {
            return;
        };
        if edit.completion.is_open() || self.book.borrow().key().sheet != edit.sheet {
            return;
        }
        let state = edit.state.borrow();
        let refused = edit.refused.as_ref().filter(|r| r.0 == state.epoch);
        let hint = match refused {
            Some((_, why)) => Some(Hint {
                parts: Default::default(),
                about: why.clone(),
            }),
            None => formula::hint_at(&state.text, state.cursor),
        };
        let Some(Hint { parts, about }) = hint else {
            return;
        };
        let font = self.fonts.ui();
        let size = HEADER_FONT_SIZE;
        let wide = |s: &str| measure_advance(&font, s, size);
        let max = (view.width - 24.0).max(80.0);
        let about = shorten(&about, max - 16.0, wide);
        let widths = parts.each_ref().map(|s| wide(s));
        let width = widths.iter().sum::<f64>().max(wide(&about)).min(max - 16.0) + 16.0;
        let height = if refused.is_some() { 24.0 } else { 40.0 };
        let left = edit.area.left.min(view.width - width - 8.0).max(4.0);
        let below = edit.area.bottom + 4.0;
        let top = if below + height <= view.height {
            below
        } else {
            (edit.area.top - height - 4.0).max(0.0)
        };
        let mut p = Painter {
            ctx,
            height: view.height,
        };
        let a = Area::new(left, top, left + width, top + height);
        p.fill(
            Area::new(a.left + 1.0, a.top + 2.0, a.right + 2.0, a.bottom + 2.0),
            Color::black().with_alpha(0.12),
        );
        p.fill(a, FIELD.now());
        p.frame(a, 1.0, RULE.now());
        p.clipped(a, |p| {
            p.ctx.set_font(std::sync::Arc::clone(&font));
            p.ctx.set_font_size(size);
            let mut x = left + 8.0;
            for (i, (part, wide)) in parts.iter().zip(widths).enumerate() {
                if i == 1 {
                    p.fill(
                        Area::new(x - 1.0, top + 4.0, x + wide + 1.0, top + 20.0),
                        super::ACCENT.with_alpha(0.16),
                    );
                }
                p.ctx.set_fill_color(TEXT.now());
                p.text(part, x, top + 16.0);
                x += wide;
            }
            p.ctx.set_fill_color(if refused.is_some() {
                ERROR.now()
            } else {
                DIM.now()
            });
            p.text(&about, left + 8.0, top + height - 7.0);
        });
    }
}

/// `text` cut to fit `max`, with an ellipsis.
fn shorten(text: &str, max: f64, wide: impl Fn(&str) -> f64) -> String {
    if wide(text) <= max {
        return text.to_string();
    }
    let mut out = String::new();
    for word in text.split_inclusive(' ') {
        if wide(&format!("{out}{word}...")) > max {
            break;
        }
        out.push_str(word);
    }
    format!("{}...", out.trim_end())
}
