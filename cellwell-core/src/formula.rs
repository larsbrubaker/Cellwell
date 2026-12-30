//! What a formula being typed means so far: the cells it names, the function the caret is in,
//! where a click on a cell can put a reference, and what a word could become.
//!
//! The words are GridCraft's own tokens and the functions its own list. Offsets are bytes into
//! the whole text, with its `=`.

use std::ops::Range;
use std::sync::OnceLock;

use agg_gui::Color;
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::formula::lexer::{Tok, Token, tokenize};
use gridcraft_engine::functions::params::{Params, describe};
use gridcraft_engine::model::Workbook;

/// The colours that tell a formula's references apart, in the order they appear.
const COLORS: [Color; 7] = [
    Color::from_rgb8(0x1f, 0x5f, 0xd6),
    Color::from_rgb8(0xc6, 0x28, 0x28),
    Color::from_rgb8(0x7b, 0x3f, 0xc4),
    Color::from_rgb8(0x1b, 0x87, 0x4b),
    Color::from_rgb8(0xb0, 0x4a, 0x9c),
    Color::from_rgb8(0xc7, 0x6a, 0x0a),
    Color::from_rgb8(0x0e, 0x7c, 0x86),
];

/// Functions offered before the others that start with the same letters.
const EVERYDAY: [&str; 24] = [
    "SUM", "AVERAGE", "COUNT", "COUNTA", "COUNTIF", "SUMIF", "SUMIFS", "MIN", "MAX", "IF",
    "IFERROR", "AND", "OR", "NOT", "ROUND", "VLOOKUP", "XLOOKUP", "INDEX", "MATCH", "TODAY", "NOW",
    "DATE", "TEXT", "CONCAT",
];

/// A reference written in a formula.
#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
    pub at: Range<usize>,
    /// The sheet it names; `None` for the formula's own.
    pub sheet: Option<String>,
    pub range: RangeRef,
    pub color: Color,
}

/// Whether text is a formula, as opposed to a value.
pub fn is_formula(text: &str) -> bool {
    text.starts_with('=') || (text.len() > 1 && text.starts_with(['+', '-']))
}

/// The tokens of a formula, as far as it can be read. Text or a sheet name still open at its end
/// is left out: nothing in it is a reference.
fn tokens(text: &str) -> Vec<Token> {
    // A formula can begin with a sign, which is part of it.
    let (body, from) = match text.strip_prefix('=') {
        Some(body) => (body, 1),
        None if text.starts_with(['+', '-']) => (text, 0),
        None => return Vec::new(),
    };
    let read = tokenize(body).or_else(|e| match body.get(..e.pos) {
        Some(before) => tokenize(before),
        None => Err(e),
    });
    let mut tokens = read.unwrap_or_default();
    tokens.retain(|t| t.tok != Tok::Eof);
    for t in &mut tokens {
        t.start += from;
        t.end += from;
    }
    tokens
}

/// Whether the text ends inside quotes when read up to `caret`.
fn in_quotes(text: &str, caret: usize) -> bool {
    let body = text.get(1..caret).unwrap_or_default();
    tokenize(body).is_err()
}

/// Every reference to cells, each with its colour. The same cells share one.
pub fn references(text: &str) -> Vec<Reference> {
    let tokens = tokens(text);
    let mut out: Vec<Reference> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let mut next = i + 1;
        let (mut start, mut sheet) = (tokens[i].start, None);
        let mut first = i;
        if let Tok::Sheet(name, None) = &tokens[i].tok {
            sheet = Some(name.clone());
            first = i + 1;
        }
        let part = |i: usize| match tokens.get(i) {
            Some(Token {
                tok: Tok::Word(_) | Tok::Number(_),
                start,
                end,
            }) => text.get(*start..*end),
            _ => None,
        };
        let read = |s: &str| RangeRef::parse(&s.replace('$', ""));
        // `A1:B2` before `A1` alone; `A:B` and `1:2` only mean cells as pairs.
        let pair = match (part(first), part(first + 2)) {
            (Some(a), Some(b)) if tokens[first + 1].tok == Tok::Colon => {
                read(&format!("{a}:{b}")).map(|r| (r, first + 2))
            }
            _ => None,
        };
        let one = || {
            let cell = CellRef::parse(&part(first)?.replace('$', ""))?;
            Some((RangeRef::cell(cell), first))
        };
        if let Some((range, last)) = pair.or_else(one) {
            if sheet.is_none() {
                start = tokens[first].start;
            }
            let same = out
                .iter()
                .find(|r| r.range == range && r.sheet == sheet)
                .map(|r| r.color);
            let color = same.unwrap_or_else(|| {
                let mut seen: Vec<_> = Vec::new();
                for r in &out {
                    if !seen.contains(&(&r.sheet, r.range)) {
                        seen.push((&r.sheet, r.range));
                    }
                }
                COLORS[seen.len() % COLORS.len()]
            });
            out.push(Reference {
                at: start..tokens[last].end,
                sheet,
                range,
                color,
            });
            next = last + 1;
        }
        i = next;
    }
    out
}

/// Whether a reference can go at the caret: after an operator, a bracket or a separator, with
/// nothing already there.
pub fn takes_reference(text: &str, caret: usize) -> bool {
    if !text.starts_with(['=', '+', '-']) || caret == 0 || in_quotes(text, caret) {
        return false;
    }
    let tokens = tokens(text);
    let before = tokens
        .iter()
        .rfind(|t| t.end <= caret && t.tok != Tok::Space);
    let open = match before.map(|t| &t.tok) {
        None => true,
        Some(Tok::Op(op)) => *op != "%" && *op != "#",
        Some(tok) => matches!(
            tok,
            Tok::LParen | Tok::Func(_) | Tok::Comma | Tok::Semicolon | Tok::Colon | Tok::Sheet(..)
        ),
    };
    let after = text.get(caret..).and_then(|t| t.chars().next());
    open && after.is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '$' | '"' | '\'' | '(')))
}

/// The function whose brackets the caret is in, and which of its arguments, from 0.
pub fn call_at(text: &str, caret: usize) -> Option<(String, usize)> {
    let mut open: Vec<(Option<String>, usize)> = Vec::new();
    for t in tokens(text).into_iter().take_while(|t| t.end <= caret) {
        match t.tok {
            Tok::Func(name) => open.push((Some(name), 0)),
            Tok::LParen | Tok::LBrace => open.push((None, 0)),
            Tok::RParen | Tok::RBrace => {
                open.pop();
            }
            Tok::Comma => {
                if let Some((_, argument)) = open.last_mut() {
                    *argument += 1;
                }
            }
            _ => {}
        }
    }
    // Brackets that only group belong to the call around them.
    open.into_iter()
        .rev()
        .find_map(|(name, argument)| Some((name?, argument)))
}

/// One call in a formula.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub name: String,
    /// From its name to the bracket that closes it, or to the end when none does yet.
    pub at: Range<usize>,
    pub arguments: Vec<String>,
}

/// Every call, in the order they begin.
fn calls(text: &str) -> Vec<Call> {
    struct Open {
        /// Its place among the calls; brackets that only group have none.
        call: Option<usize>,
        from: usize,
    }
    let mut out: Vec<Call> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let end = |out: &mut Vec<Call>, last: &Open, at: usize, closes: usize, more: bool| {
        let Some(call) = last.call.and_then(|i| out.get_mut(i)) else {
            return;
        };
        let argument = text.get(last.from..at).unwrap_or_default().trim();
        // Empty brackets hold no argument.
        if more || !argument.is_empty() || !call.arguments.is_empty() {
            call.arguments.push(argument.into());
        }
        call.at.end = closes;
    };
    for t in tokens(text) {
        match t.tok {
            Tok::Func(name) => {
                out.push(Call {
                    name,
                    at: t.start..text.len(),
                    arguments: Vec::new(),
                });
                open.push(Open {
                    call: Some(out.len() - 1),
                    from: t.end,
                });
            }
            Tok::LParen | Tok::LBrace => open.push(Open {
                call: None,
                from: t.end,
            }),
            Tok::RParen | Tok::RBrace => {
                if let Some(last) = open.pop() {
                    end(&mut out, &last, t.start, t.end, false);
                }
            }
            Tok::Comma => {
                if let Some(last) = open.last_mut() {
                    end(&mut out, last, t.start, text.len(), true);
                    last.from = t.end;
                }
            }
            _ => {}
        }
    }
    while let Some(last) = open.pop() {
        end(&mut out, &last, text.len(), text.len(), false);
    }
    out
}

/// The innermost call around the caret, or the first one when there is no caret or it is in none.
pub fn call_to_edit(text: &str, caret: Option<usize>) -> Option<Call> {
    let mut calls = calls(text);
    calls.retain(|c| function(&c.name).is_some());
    let around = |c: &Call| caret.is_some_and(|at| c.at.start <= at && at <= c.at.end);
    // Of those around the caret the last to begin is the innermost.
    let at = calls.iter().rposition(around).unwrap_or(0);
    (at < calls.len()).then(|| calls.swap_remove(at))
}

/// A function as the engine lists it.
#[derive(Clone, Debug)]
pub struct Function {
    pub name: String,
    pub category: String,
    pub signature: String,
    pub description: String,
}

/// Every function, by name.
pub fn functions() -> &'static [Function] {
    static ALL: OnceLock<Vec<Function>> = OnceLock::new();
    ALL.get_or_init(|| {
        gridcraft_engine::cmd::formulas::function_list()
            .iter()
            .map(|f| {
                let text = |key: &str| f[key].as_str().unwrap_or_default().to_string();
                Function {
                    name: text("name"),
                    category: text("category"),
                    signature: text("signature"),
                    description: text("description"),
                }
            })
            .collect()
    })
}

pub fn function(name: &str) -> Option<&'static Function> {
    functions()
        .iter()
        .find(|f| f.name.eq_ignore_ascii_case(name))
}

/// The names of a function's arguments, for a caret right after its name or its bracket: the text
/// to put there, and where in it the first one is.
pub fn arguments_at(text: &str, caret: usize) -> Option<(String, Range<usize>)> {
    let before = text.get(..caret)?;
    // Only at the end, or before what closes the call around it.
    let after = text.get(caret..)?.trim_start();
    if !(after.is_empty() || after.starts_with([')', ','])) {
        return None;
    }
    let open = before.ends_with('(');
    let name = before.strip_suffix('(').unwrap_or(before);
    let letter = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_');
    let start = name.trim_end_matches(letter).len();
    if start == 0 || !is_formula(text) {
        return None;
    }
    let function = function(&name[start..])?;
    let params = Params::parse(&function.signature).params;
    let names: Vec<&str> = params.iter().map(|p| p.name.as_str()).collect();
    let bracket = if open { "" } else { "(" };
    let first = names.first().map_or(0, |n| n.len());
    let close = if after.starts_with(')') && open {
        ""
    } else {
        ")"
    };
    let written = format!("{bracket}{}{close}", names.join(","));
    Some((written, bracket.len()..bracket.len() + first))
}

/// What is shown while a function's arguments are typed.
#[derive(Clone, Debug, PartialEq)]
pub struct Hint {
    /// Before the argument being typed, the argument, and after it.
    pub parts: [String; 3],
    /// What that argument is.
    pub about: String,
}

pub fn hint_at(text: &str, caret: usize) -> Option<Hint> {
    let (name, argument) = call_at(text, caret)?;
    let function = function(&name)?;
    let params = Params::parse(&function.signature);
    // A repeated group is written out as far as the caret has come.
    let fields = params.fields(argument + 1);
    let shown = |p: &gridcraft_engine::functions::params::Param| {
        if p.optional {
            format!("[{}]", p.name)
        } else {
            p.name.clone()
        }
    };
    let list = |fields: &[_]| fields.iter().map(shown).collect::<Vec<_>>().join(", ");
    let Some(current) = fields.get(argument) else {
        return Some(Hint {
            parts: [function.signature.clone(), String::new(), String::new()],
            about: function.description.clone(),
        });
    };
    let before = list(&fields[..argument]);
    let mut after = list(&fields[argument + 1..]);
    if params.repeat.is_some() {
        after = if after.is_empty() {
            "...".into()
        } else {
            format!("{after}, ...")
        };
    }
    let comma = |s: &str| if s.is_empty() { "" } else { ", " };
    let about = describe(&function.name, current.base())
        .map_or_else(|| function.description.clone(), str::to_string);
    Some(Hint {
        parts: [
            format!("{}({before}{}", function.name, comma(&before)),
            shown(current),
            format!("{}{after})", comma(&after)),
        ],
        about,
    })
}

/// Something a word being typed could become.
#[derive(Clone, Debug, PartialEq)]
pub struct Completion {
    pub text: String,
    pub detail: String,
}

/// The word being typed at the caret, and what it could become: functions, then the workbook's
/// names and tables.
pub fn completions(
    text: &str,
    caret: usize,
    wb: Option<&Workbook>,
) -> Option<(Range<usize>, Vec<Completion>)> {
    if !text.starts_with('=') || in_quotes(text, caret) {
        return None;
    }
    let before = text.get(..caret)?;
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.');
    let start = before.rfind(|c| !word(c)).map_or(0, |i| {
        i + before[i..].chars().next().map_or(1, char::len_utf8)
    });
    let typed = &before[start..];
    // In the middle of a word nothing is being completed, and `$A` or `Sheet1!A` is a cell.
    let led = before[..start].ends_with(['$', '!', '\'', '[']);
    let inside = text[caret..].chars().next().is_some_and(word);
    if led || inside || !typed.chars().next().is_some_and(char::is_alphabetic) {
        return None;
    }
    let upper = typed.to_uppercase();
    let mut out: Vec<Completion> = functions()
        .iter()
        .filter(|f| f.name.starts_with(&upper))
        .map(|f| Completion {
            text: format!("{}(", f.name),
            detail: f.description.clone(),
        })
        .collect();
    // The everyday ones first, then by name: AVERAGE before AVEDEV.
    out.sort_by_cached_key(|c| {
        let name = c.text.trim_end_matches('(');
        let everyday = EVERYDAY.iter().position(|e| *e == name);
        (everyday.unwrap_or(EVERYDAY.len()), c.text.clone())
    });
    if let Some(wb) = wb {
        let matches = |name: &str| name.to_uppercase().starts_with(&upper);
        let names = wb
            .names
            .iter()
            .filter(|n| !n.hidden && matches(&n.name))
            .map(|n| Completion {
                text: n.name.clone(),
                detail: format!("={}", n.formula),
            });
        let tables = wb
            .sheets
            .iter()
            .flat_map(|s| s.tables.iter())
            .filter(|t| matches(&t.name))
            .map(|t| Completion {
                text: t.name.to_string(),
                detail: format!("Table {}", t.range.a1()),
            });
        out.extend(names.chain(tables));
    }
    out.truncate(40);
    // A word that is already all there needs no list.
    out.retain(|c| c.text != typed);
    (!out.is_empty()).then_some((start..caret, out))
}

/// The next of `A1`, `$A$1`, `A$1`, `$A1` for one end of a reference.
fn next_anchor(cell: &str) -> String {
    let (col_fixed, rest) = cell.strip_prefix('$').map_or((false, cell), |r| (true, r));
    let split = rest
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(rest.len());
    let (col, row) = rest.split_at(split);
    let (row_fixed, row) = row.strip_prefix('$').map_or((false, row), |r| (true, r));
    let mark = |on: bool| if on { "$" } else { "" };
    // A whole row or column has only the one part to fix.
    if col.is_empty() || row.is_empty() {
        return format!("{}{col}{row}", mark(!(col_fixed || row_fixed)));
    }
    let (col_fixed, row_fixed) = match (col_fixed, row_fixed) {
        (false, false) => (true, true),
        (true, true) => (false, true),
        (false, true) => (true, false),
        (true, false) => (false, false),
    };
    format!("{}{col}{}{row}", mark(col_fixed), mark(row_fixed))
}

/// The reference at the caret with its `$` signs moved on, as F4 does: where it is, and what
/// takes its place.
pub fn cycle_anchors(text: &str, caret: usize) -> Option<(Range<usize>, String)> {
    let found = references(text)
        .into_iter()
        .find(|r| r.at.start <= caret && caret <= r.at.end)?;
    let written = &text[found.at.clone()];
    let (sheet, cells) = match written.rfind('!') {
        Some(i) => written.split_at(i + 1),
        None => ("", written),
    };
    let first = cells.split(':').next()?;
    let changed = next_anchor(first);
    // Both ends go the way of the first, so that they never disagree.
    let like = |end: &str| {
        let bare = end.replace('$', "");
        let mut out = bare.clone();
        for _ in 0..4 {
            let shape = |s: &str| (s.starts_with('$'), s[1..].contains('$'));
            if shape(&out) == shape(&changed) {
                break;
            }
            out = next_anchor(&out);
        }
        out
    };
    let new = match cells.split_once(':') {
        Some((_, end)) => format!("{sheet}{changed}:{}", like(end)),
        None => format!("{sheet}{changed}"),
    };
    Some((found.at, new))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refs(text: &str) -> Vec<(String, String)> {
        references(text)
            .into_iter()
            .map(|r| (text[r.at].to_string(), r.range.a1()))
            .collect()
    }

    #[test]
    fn references_are_found_where_they_are_written() {
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            refs("=SUM($A$1:B2, Sheet2!C3)*A1 + \"D4\" & LOG10(5)"),
            [
                pair("$A$1:B2", "A1:B2"),
                pair("Sheet2!C3", "C3"),
                pair("A1", "A1")
            ]
        );
        assert_eq!(refs("=SUM(B:C)+SUM(2:$3)").len(), 2);
        assert_eq!(refs("='My sheet'!A1")[0].0, "'My sheet'!A1");
        assert_eq!(refs("=A1&\"open B2"), [pair("A1", "A1")]);
        assert!(refs("A1+B2").is_empty(), "not a formula");
    }

    #[test]
    fn the_same_cells_have_one_colour() {
        let r = references("=A1+B1+A1+Sheet2!A1");
        assert_eq!(r[0].color, r[2].color);
        assert_ne!(r[0].color, r[1].color);
        assert_ne!(r[0].color, r[3].color);
    }

    #[test]
    fn a_reference_goes_after_an_operator_or_a_bracket() {
        let at_end = |text: &str| takes_reference(text, text.len());
        for text in ["=", "=A1+", "=SUM(", "=SUM(A1,", "=SUM(A1, ", "=A1:", "=-"] {
            assert!(at_end(text), "{text}");
        }
        for text in ["", "5", "=A1", "=5", "=SUM(A1)", "=\"a", "=\"a+", "=50%"] {
            assert!(!at_end(text), "{text}");
        }
        assert!(takes_reference("=SUM()", 5));
        assert!(!takes_reference("=1+B2", 3), "something is there");
    }

    #[test]
    fn the_hint_follows_the_argument() {
        let at_end = |text: &str| hint_at(text, text.len());
        let hint = at_end("=VLOOKUP(A1,").expect("a hint");
        assert_eq!(hint.parts[0], "VLOOKUP(lookup_value, ");
        assert_eq!(hint.parts[1], "table_array");
        assert!(hint.parts[2].starts_with(", col_index_num"), "{hint:?}");
        let inner = at_end("=IF((1+SUM(A1,B1").expect("a hint");
        assert!(inner.parts[0].starts_with("SUM("), "{inner:?}");
        let outer = at_end("=IF((1+SUM(A1,B1)").expect("a hint");
        assert!(outer.parts[0].starts_with("IF("), "{outer:?}");
        assert_eq!(at_end("=SUM(A1)"), None);
    }

    #[test]
    fn the_names_of_arguments_are_written_out() {
        let written = |text: &str| {
            let (new, first) = arguments_at(text, text.len())?;
            Some(format!("{text}{new} {}", &new[first]))
        };
        let sumif = "=SUMIF(range,criteria,sum_range) range";
        assert_eq!(written("=SUMIF(").as_deref(), Some(sumif));
        assert_eq!(written("=SUMIF").as_deref(), Some(sumif));
        assert_eq!(written("=1+PI").as_deref(), Some("=1+PI() "));
        assert_eq!(written("=1+2"), None);
        assert_eq!(written("SUMIF("), None, "not a formula");
        assert_eq!(arguments_at("=ABS()", 5), Some(("number".into(), 0..6)));
        // Letters of more than one byte before it.
        assert_eq!(written("=é漢😀"), None);
        assert_eq!(arguments_at("=😀ABS()", 9), Some(("number".into(), 0..6)));
    }

    #[test]
    fn words_complete_to_functions_the_everyday_ones_first() {
        let list = |text: &str| completions(text, text.len(), None);
        let (at, found) = list("=1+su").expect("a list");
        assert_eq!(at, 3..5);
        assert_eq!(found[0].text, "SUM(");
        assert!(found.iter().any(|c| c.text == "SUMIFS("));
        for text in ["=\"su", "su", "=$A", "=1", "=Sheet1!s", "=zzzz"] {
            assert_eq!(list(text), None, "{text}");
        }
    }

    #[test]
    fn f4_goes_round_the_four_ways() {
        let mut text = "=A1:B2".to_string();
        let mut seen = Vec::new();
        for _ in 0..4 {
            let (at, new) = cycle_anchors(&text, 2).expect("a reference");
            text.replace_range(at, &new);
            seen.push(text.clone());
        }
        assert_eq!(seen, ["=$A$1:$B$2", "=A$1:B$2", "=$A1:$B2", "=A1:B2"]);
        let (_, column) = cycle_anchors("=SUM(B:C)", 6).expect("a column");
        assert_eq!(column, "$B:$C");
        assert_eq!(cycle_anchors("=SUM(", 5), None);
    }

    #[test]
    fn a_call_is_taken_apart_into_its_arguments() {
        let call = |text: &str, caret| call_to_edit(text, caret).map(|c| (c.name, c.arguments));
        let of = |name: &str, args: &[&str]| {
            Some((
                name.to_string(),
                args.iter().map(|a| a.to_string()).collect(),
            ))
        };
        let text = "=1+IF(A1>(2,3),SUM(B1:B3, 4),\"a,b\")*2";
        let outer = of("IF", &["A1>(2,3)", "SUM(B1:B3, 4)", "\"a,b\""]);
        assert_eq!(call(text, None), outer);
        assert_eq!(call(text, Some(8)), outer);
        assert_eq!(call(text, Some(22)), of("SUM", &["B1:B3", "4"]));
        assert_eq!(&text[call_to_edit(text, None).unwrap().at], &text[3..35]);
        assert_eq!(call("=SUM(", Some(5)), of("SUM", &[]));
        assert_eq!(call("=IF(A1,", Some(7)), of("IF", &["A1", ""]));
        assert_eq!(call("=TODAY()", None), of("TODAY", &[]));
        assert_eq!(call("=A1+2", None), None);
    }
}
