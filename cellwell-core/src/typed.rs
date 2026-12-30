//! What a person types, for the engine: its commands read numbers and dates the American way
//! whatever the region, and the interface translates.

use gridcraft_engine::calc::recalc::evaluate_expr;
use gridcraft_engine::core::parse::{canonical_typed_input, parse_input};
use gridcraft_engine::core::{CellError, CellRef, Value, number_to_text};
use gridcraft_engine::links::{LinkKind, classify};
use gridcraft_engine::model::{Sheet, Workbook};
use gridcraft_engine::{Session, display};
use serde_json::json;

use crate::Book;
use crate::extending::follow_format;
use crate::formula::is_formula;

/// Whether the last digits of a whole number are others once it is entered.
pub(crate) fn loses_digits(input: &str) -> bool {
    let digits = input.trim().trim_start_matches(['-', '+', '0']);
    digits.len() > 15
        && digits.bytes().all(|b| b.is_ascii_digit())
        && digits.parse::<f64>().is_ok_and(|n| n.to_string() != digits)
}

/// A long whole number with all its digits, which the engine would round to 15 of them.
fn all_digits(wb: &Workbook, sheet: &Sheet, cell: CellRef) -> Option<String> {
    let held = sheet.cell(cell).filter(|c| c.formula.is_none())?;
    let Value::Number(n) = held.value else {
        return None;
    };
    // Up to here every whole number is held exactly.
    let long = n.fract() == 0.0 && (1e15..9_007_199_254_740_992.0).contains(&n.abs());
    let plain = ["General", "0"].contains(&wb.styles.get(sheet.style_id(cell)).num_fmt.as_str());
    (long && plain).then(|| n.to_string())
}

/// `Dec 15`, `15 December` or `January 2026` with the dash the engine wants between the two.
fn spaced_date(input: &str, wb: &Workbook) -> Option<String> {
    let (a, b) = input.trim().split_once(' ')?;
    let (word, number) = if a.starts_with(|c: char| c.is_ascii_digit()) {
        (b.trim(), a)
    } else {
        (a, b.trim())
    };
    if !number.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let word = word.trim_end_matches('.').to_lowercase();
    let is = |name: &str| name.trim_end_matches('.').to_lowercase() == word;
    let region = wb.region;
    let names = [
        Some(region.months),
        Some(region.months_abbr),
        region.months_genitive,
    ];
    let month = names
        .into_iter()
        .flatten()
        .find_map(|n| n.iter().position(|n| is(n)))?;
    let month = crate::region("en-US").months_abbr[month];
    let dashed = match (number.len(), number == a) {
        (1 | 2, _) => format!("{number}-{month}"),
        (4, false) => format!("{month}-{number}"),
        _ => return None,
    };
    // Not the 30th of February.
    let date = matches!(parse_input(&dashed, wb.date_system).value, Value::Number(_));
    date.then_some(dashed)
}

/// A value as a formula writes it. Lines of an array end in semicolons.
fn literal(value: &Value) -> String {
    match value {
        // An empty cell counts as nothing.
        Value::Empty => "0".into(),
        Value::Number(n) => n.to_string(),
        Value::Text(text) => format!("\"{}\"", text.replace('"', "\"\"")),
        Value::Bool(on) => if *on { "TRUE" } else { "FALSE" }.into(),
        Value::Error(why) => why.as_str().to_string(),
        Value::Array(array) => {
            let line = |row: &[Value]| row.iter().map(literal).collect::<Vec<_>>().join(",");
            let lines: Vec<String> = array.data.chunks(array.cols.max(1)).map(line).collect();
            format!("{{{}}}", lines.join(";"))
        }
    }
}

/// What to open for a text that is an address of the web or of somebody's mail, and nothing else.
fn address(text: &str) -> Option<String> {
    let named = |host: &str| {
        let end = host.split(['/', '?', '#', ':']).next().unwrap_or(host);
        let (name, last) = end.rsplit_once('.')?;
        let letters = last.len() >= 2 && last.chars().all(char::is_alphabetic);
        (!name.is_empty() && !name.starts_with('.') && letters).then_some(())
    };
    if text.contains(|c: char| c.is_whitespace() || matches!(c, '"' | '<' | '>'))
        || text.ends_with("//")
    {
        return None;
    }
    let lower = text.to_lowercase();
    let target = if lower.starts_with("http://") || lower.starts_with("https://") {
        text.to_string()
    } else if let Some(host) = lower.strip_prefix("www.") {
        named(host)?;
        format!("https://{text}")
    } else {
        let (who, host) = text.split_once('@')?;
        let plain = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '+');
        let whole = !who.is_empty() && who.chars().all(plain) && !host.contains(['@', '/']);
        named(host).filter(|_| whole)?;
        format!("mailto:{text}")
    };
    matches!(classify(&target), LinkKind::External(_)).then_some(target)
}

/// The value of a cell that shows a percentage, as one. A number typed in such a cell is a
/// percentage from 1 up and a fraction below it, so 150% opened as `1.5` and changed to `1.6`
/// would become 1.6%.
fn percent(wb: &Workbook, sheet: &Sheet, at: CellRef) -> Option<String> {
    let cell = sheet.cell(at)?;
    let Value::Number(n) = cell.value else {
        return None;
    };
    let format = wb.styles.get(cell.style).num_fmt.as_str();
    // What is in quotes is text.
    let shows = format.split('"').step_by(2).any(|part| part.contains('%'));
    if !shows || cell.formula.is_some() || cell.py.is_some() {
        return None;
    }
    let text = number_to_text(n * 100.0);
    let plain = !text.contains('E');
    plain.then(|| format!("{}%", text.replace('.', &wb.region.decimal.to_string())))
}

/// The number format of a cell whose column may have to widen for what it shows: a date or an
/// amount of money would be nothing but `#`. The engine widens a column nobody sized when a
/// format is picked, so picking the one there is again does it, by its rules.
fn widening(wb: &Workbook, sheet: usize, cell: CellRef) -> Option<String> {
    let sheet = wb.sheet(sheet)?;
    let sized = sheet.cols.get(&cell.col).is_some_and(|c| c.custom);
    let number = matches!(sheet.value_ref(cell), Some(Value::Number(_)));
    let format = wb.styles.get(sheet.style_id(cell)).num_fmt.as_str();
    (number && !sized && format != "General").then(|| format.to_string())
}

impl Book {
    /// What a part of a formula in this cell comes to, as a formula writes it.
    pub(crate) fn worked_out(&self, sheet: usize, cell: CellRef, part: &str) -> Option<String> {
        let read = gridcraft_engine::formula::parse(part).ok()?;
        let value = evaluate_expr(self.workbook()?, sheet, cell, &read);
        let written = literal(&value);
        // More than a cell can hold.
        (written.len() <= 8192).then_some(written)
    }

    /// `input` as the engine's commands read it: `1,5` typed in Germany is `1.5`.
    pub(crate) fn as_typed(&self, sheet: usize, cell: CellRef, input: &str) -> String {
        let translated = self.workbook().and_then(|wb| {
            let style = wb.sheet(sheet)?.style_id(cell);
            // A cell of text keeps what is typed.
            if wb.styles.get(style).num_fmt.as_str() == "@" {
                return None;
            }
            canonical_typed_input(input, wb.date_system, wb.region)
                .or_else(|| spaced_date(input, wb))
        });
        translated.unwrap_or_else(|| input.to_string())
    }

    /// Enters `input` in a cell as typed. The sheet is named because an editor left open can be
    /// committed after another sheet was picked.
    pub fn enter(&mut self, sheet: usize, cell: CellRef, input: &str) -> bool {
        let input = self.as_typed(sheet, cell, input);
        let set = json!({"cell": cell.a1(), "sheet": sheet, "input": input});
        // Only a number can be too wide to show.
        let number = is_formula(&input)
            || self.workbook().is_some_and(|wb| {
                matches!(parse_input(&input, wb.date_system).value, Value::Number(_))
            });
        if !number {
            let done = self.together("Enter Cell", "cell.set", |session| {
                if !input.is_empty() {
                    follow_format(session, sheet, cell);
                }
                session.execute("cell.set", set)
            });
            self.message = done.err();
            let done = self.message.is_none();
            if done && let Some(target) = address(&input) {
                self.link(sheet, cell, &target);
            }
            return done;
        }
        let widen = |session: &mut Session| {
            let format = session
                .doc()
                .ok()
                .and_then(|d| widening(&d.wb, sheet, cell));
            if let Some(format) = format {
                // A sheet that is protected keeps its width.
                let given = json!({"range": cell.a1(), "sheet": sheet, "code": format});
                let _ = session.execute("home.numberFormat", given);
            }
        };
        let fresh = self
            .workbook()
            .and_then(|wb| wb.sheet(sheet))
            .is_some_and(|s| {
                let held = s.cell(cell);
                held.is_none_or(|c| !c.has_content())
            });
        let calculated = is_formula(&input) && self.is_calculated(sheet, cell);
        let done = self.together("Enter Cell", "cell.set", |session| {
            follow_format(session, sheet, cell);
            session.execute("cell.set", set)?;
            widen(session);
            Ok(())
        });
        // A formula may be made from that total, which would then count itself.
        if done.is_ok() && fresh && !is_formula(&input) {
            self.extend_totals(sheet, cell);
        }
        if done.is_ok() && is_formula(&input) {
            self.fill_column(sheet, cell, calculated);
        }
        self.message = done.err();
        let done = self.message.is_none();
        if done && is_formula(&input) && self.is_circular(sheet, cell) {
            let why = "This formula needs its own result, directly or through other cells.";
            self.message = Some(why.into());
        } else if done && loses_digits(&input) && self.holds_number(sheet, cell) {
            let why = "A number keeps about 15 digits, and this one has more. To keep them all, \
                       type an apostrophe (') before it.";
            self.message = Some(why.into());
        }
        done
    }

    /// A cell of text keeps digits as they are.
    fn holds_number(&self, sheet: usize, cell: CellRef) -> bool {
        let sheet = self.workbook().and_then(|wb| wb.sheet(sheet));
        sheet.is_some_and(|s| matches!(s.value(cell), Value::Number(_)))
    }

    fn is_circular(&self, sheet: usize, cell: CellRef) -> bool {
        let sheet = self.workbook().and_then(|wb| wb.sheet(sheet));
        sheet.is_some_and(|s| matches!(s.value(cell), Value::Error(CellError::Circ)))
    }

    /// Makes a link of the address just entered, as a step of its own: undo leaves the text.
    fn link(&mut self, sheet: usize, cell: CellRef, target: &str) {
        let text = self.workbook().is_some_and(|wb| {
            wb.sheet(sheet).is_some_and(|s| {
                let format = wb.styles.get(s.style_id(cell)).num_fmt.as_str() == "@";
                format || s.hyperlinks.contains_key(&cell)
            })
        });
        if !text {
            let given = json!({"cell": cell.a1(), "sheet": sheet, "target": target});
            // A sheet that is protected keeps the text.
            let _ = self.together("Link", "insert.link", |session| {
                session.execute("insert.link", given)
            });
        }
    }

    /// Which way Enter goes from a cell, in rows and columns; back with Shift.
    pub(crate) fn enter_step(&self, back: bool) -> (i64, i64) {
        let (dr, dc) = match self.session.prefs.enter_direction.as_str() {
            "right" => (0, 1),
            "up" => (-1, 0),
            "left" => (0, -1),
            "none" => (0, 0),
            _ => (1, 0),
        };
        if back { (-dr, -dc) } else { (dr, dc) }
    }

    /// The text an editor opens with: the formula, or the value as it would be typed.
    pub fn edit_text(&self, cell: CellRef) -> String {
        match (self.workbook(), self.sheet()) {
            (Some(wb), Some(sheet)) if !display::formula_hidden(wb, sheet, cell) => {
                let own = percent(wb, sheet, cell).or_else(|| all_digits(wb, sheet, cell));
                own.unwrap_or_else(|| display::edit_text(wb, sheet, cell))
            }
            _ => String::new(),
        }
    }

    /// What the bar shows for a cell that is not being edited.
    pub fn bar_text(&self, cell: CellRef) -> String {
        let text = self.edit_text(cell);
        let whole = self
            .sheet()
            .and_then(|s| s.cell(cell))
            .map(|c| c.bar_text());
        match whole {
            // A formula over several cells is in braces.
            Some(whole) if whole.starts_with("{=") && !text.is_empty() => whole,
            _ => text,
        }
    }

    /// The formula whose values run over into a cell that holds nothing itself.
    pub fn spilled_formula(&self, cell: CellRef) -> Option<String> {
        let from = self.sheet()?.spill_anchor(cell)?;
        let text = self.edit_text(from);
        (!text.is_empty()).then_some(text)
    }
}
