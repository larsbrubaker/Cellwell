//! Which command a key press means. The engine states most of them; [`MORE`] adds the
//! conventional ones that stand for a command with parameters.

use std::sync::OnceLock;

use agg_gui::{Key, Modifiers};
use serde_json::{Value as Json, json};

use super::{Invoke, reach};

/// Keys for a command with parameters, in the engine's notation: `Cmd` is Command on a Mac and
/// Ctrl elsewhere, `Ctrl` is Ctrl everywhere.
const MORE: &[(&str, &str, &str)] = &[
    ("Cmd+Shift+Z", "edit.redo", "{}"),
    ("Cmd+Shift+V", "edit.pasteSpecial", r#"{"what":"values"}"#),
    ("Ctrl+Shift+U", crate::settings::TALL_BAR, "{}"),
    (
        "Ctrl+Shift+~",
        "home.numberFormat",
        r#"{"format":"General"}"#,
    ),
    (
        "Ctrl+Shift+!",
        "home.numberFormat",
        r#"{"format":"Number"}"#,
    ),
    ("Ctrl+Shift+@", "home.numberFormat", r#"{"format":"Time"}"#),
    (
        "Ctrl+Shift+#",
        "home.numberFormat",
        r#"{"code":"d-mmm-yy"}"#,
    ),
    (
        "Ctrl+Shift+$",
        "home.numberFormat",
        r#"{"format":"Currency"}"#,
    ),
    (
        "Ctrl+Shift+^",
        "home.numberFormat",
        r#"{"format":"Scientific"}"#,
    ),
    ("Ctrl+2", "home.bold", "{}"),
    ("Ctrl+3", "home.italic", "{}"),
    ("Ctrl+4", "home.underline", "{}"),
    ("Ctrl+5", "home.strikethrough", "{}"),
    ("Ctrl+Shift+F", "home.formatCells", "{}"),
    ("Ctrl+Shift+G", "review.workbookStatistics", "{}"),
    ("F5", "edit.goTo", "{}"),
    ("F12", "file.saveAs", "{}"),
    ("Ctrl+F4", "file.close", "{}"),
    ("Alt+=", "formulas.autoSum", r#"{"function":"SUM"}"#),
    ("Alt+F1", "insert.chart", r#"{"type":"column"}"#),
    ("Alt+Shift+F1", "home.insertSheet", "{}"),
    ("Ctrl+Shift+Space", "edit.selectAll", "{}"),
    ("Shift+F5", "edit.find", "{}"),
    ("Ctrl+Alt+F9", "formulas.calculateNow", "{}"),
    ("Ctrl+Shift+&", "home.borders", r#"{"preset":"outside"}"#),
    ("Ctrl+Shift+_", "home.borders", r#"{"preset":"none"}"#),
];

/// Those of a Mac alone.
const MAC: &[(&str, &str, &str)] = &[
    ("Cmd+Shift+F", "data.filter", "{}"),
    ("Cmd+Shift+H", "edit.replace", "{}"),
    ("Cmd+Shift+R", "data.sort", "{}"),
    ("Cmd+Alt+V", "edit.pasteSpecial", "{}"),
    ("Cmd+Alt+0", "home.borders", r#"{"preset":"outside"}"#),
    ("Cmd+Alt+-", "home.borders", r#"{"preset":"none"}"#),
    ("Cmd+Shift+Space", "edit.selectAll", "{}"),
    ("Ctrl+L", "formulas.defineName", "{}"),
    ("Ctrl+U", "edit.beginEdit", "{}"),
];

/// Those of the other systems.
const OTHERS: &[(&str, &str, &str)] = &[("Ctrl+L", "insert.table", "{}")];

/// A key press as the tables state it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Chord {
    cmd: bool,
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: Press,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    /// Lower case, and without its Shift: `%` is `5`.
    Char(char),
    F(u8),
    Named(&'static str),
}

/// The key a symbol is typed on, on a US keyboard. Tables name the symbol and platforms report
/// either, so both sides are brought to the unshifted key.
fn unshifted(c: char) -> char {
    match c {
        '~' => '`',
        '!' => '1',
        '@' => '2',
        '#' => '3',
        '$' => '4',
        '%' => '5',
        '^' => '6',
        '&' => '7',
        '*' => '8',
        '(' => '9',
        ')' => '0',
        '_' => '-',
        '+' => '=',
        '{' => '[',
        '}' => ']',
        '<' => ',',
        '>' => '.',
        '?' => '/',
        ':' => ';',
        '"' => '\'',
        c => c.to_ascii_lowercase(),
    }
}

fn press(key: &Key) -> Option<Press> {
    Some(match key {
        Key::Char(' ') => Press::Named("space"),
        Key::Char(c) => Press::Char(unshifted(*c)),
        Key::F(n) => Press::F(*n),
        Key::Enter => Press::Named("enter"),
        Key::Escape => Press::Named("escape"),
        Key::Delete | Key::Backspace => Press::Named("delete"),
        Key::PageUp => Press::Named("pageup"),
        Key::PageDown => Press::Named("pagedown"),
        Key::ArrowLeft => Press::Named("left"),
        Key::ArrowRight => Press::Named("right"),
        _ => return None,
    })
}

fn parse(text: &str) -> Option<Chord> {
    let mut chord = Chord {
        cmd: false,
        ctrl: false,
        alt: false,
        shift: false,
        key: Press::Char('\0'),
    };
    let mut parts: Vec<&str> = text.split('+').collect();
    let key = parts.pop()?;
    for part in parts {
        match part {
            "Cmd" => chord.cmd = true,
            "Ctrl" => chord.ctrl = true,
            "Alt" => chord.alt = true,
            "Shift" => chord.shift = true,
            _ => return None,
        }
    }
    let lower = key.to_ascii_lowercase();
    let named = [
        "space", "enter", "escape", "delete", "pageup", "pagedown", "left", "right",
    ];
    let mut chars = key.chars();
    chord.key = match (chars.next(), chars.next()) {
        (Some(c), None) => Press::Char(unshifted(c)),
        (Some('F'), Some(_)) => Press::F(key[1..].parse().ok()?),
        _ => Press::Named(named.into_iter().find(|n| *n == lower)?),
    };
    Some(chord)
}

/// Every chord for a platform, with what it runs.
fn table(mac: bool) -> &'static [(Chord, Invoke)] {
    static TABLES: [OnceLock<Vec<(Chord, Invoke)>>; 2] = [OnceLock::new(), OnceLock::new()];
    TABLES[usize::from(mac)].get_or_init(|| {
        let stated = gridcraft_engine::command_specs().iter().filter_map(|c| {
            // A plain Space types one, unless the cell is a checkbox, which the grid decides.
            if reach(c.id).is_none() || c.shortcut == Some("Space") {
                return None;
            }
            Some((parse(&text(c.id, mac)?)?, Invoke::plain(c.id)))
        });
        let own = if mac { MAC } else { OTHERS };
        let more = MORE.iter().chain(own).filter_map(|(keys, id, params)| {
            let params: Json = serde_json::from_str(params).unwrap_or(json!({}));
            Some((parse(keys)?, Invoke::new(*id, params)))
        });
        stated.chain(more).collect()
    })
}

/// A command's shortcut on a platform, in the engine's notation.
fn text(id: &str, mac: bool) -> Option<String> {
    let spec = gridcraft_engine::find_command(id)?;
    match (spec.shortcut, spec.shortcut_mac) {
        (_, Some(own)) if mac => Some(own.to_string()),
        // The same key given twice marks a shortcut other platforms use for something else.
        (Some(any), Some(own)) if any == own => None,
        (any, _) => any.map(str::to_string),
    }
}

/// The shortcut as a menu shows it.
pub fn shown(id: &str, mac: bool) -> Option<String> {
    let text = text(id, mac)?;
    Some(if mac {
        let mut keys = text
            .replace("Ctrl+", "⌃")
            .replace("Alt+", "⌥")
            .replace("Shift+", "⇧")
            .replace("Cmd+", "⌘");
        if let Some(start) = keys.find("Delete") {
            keys.replace_range(start.., "⌫");
        }
        keys
    } else {
        text.replace("Cmd+", "Ctrl+")
    })
}

/// What a key press runs, if it is a shortcut.
pub fn find(key: &Key, mods: Modifiers) -> Option<Invoke> {
    find_on(key, mods, agg_gui::platform::use_mac_key_bindings())
}

fn find_on(key: &Key, mods: Modifiers, mac: bool) -> Option<Invoke> {
    let key = press(key)?;
    let same = |c: &Chord| c.key == key && c.alt == mods.alt && c.shift == mods.shift;
    let exact = |c: &Chord| {
        let wanted = if mac {
            (c.cmd, c.ctrl)
        } else {
            (false, c.cmd || c.ctrl)
        };
        wanted == (mods.meta, mods.ctrl)
    };
    // Command and Ctrl stand in for each other where that is not another shortcut: a Mac's
    // Command+H is as good as its Ctrl+H.
    let either = |c: &Chord| (c.cmd || c.ctrl) == (mods.meta || mods.ctrl);
    let table = table(mac);
    table
        .iter()
        .find(|(c, _)| same(c) && exact(c))
        .or_else(|| table.iter().find(|(c, _)| same(c) && either(c)))
        .map(|(_, invoke)| invoke.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Modifiers = Modifiers {
        shift: false,
        ctrl: false,
        alt: false,
        meta: false,
    };

    fn id(key: Key, mods: Modifiers, mac: bool) -> Option<String> {
        find_on(&key, mods, mac).map(|i| i.id)
    }

    #[test]
    fn a_mac_tells_command_from_control() {
        let cmd = Modifiers { meta: true, ..NONE };
        let ctrl = Modifiers { ctrl: true, ..NONE };
        assert_eq!(
            id(Key::Char('e'), cmd, true).as_deref(),
            Some("home.alignCenter")
        );
        assert_eq!(
            id(Key::Char('e'), ctrl, true).as_deref(),
            Some("edit.flashFill")
        );
        assert_eq!(
            id(Key::Char('e'), ctrl, false).as_deref(),
            Some("edit.flashFill")
        );
        // Not another shortcut's, so either will do.
        assert_eq!(id(Key::Char('b'), ctrl, true).as_deref(), Some("home.bold"));
    }

    #[test]
    fn a_symbol_matches_however_the_platform_reports_it() {
        let mods = Modifiers {
            ctrl: true,
            shift: true,
            ..NONE
        };
        for c in ['%', '5'] {
            assert_eq!(
                id(Key::Char(c), mods, false).as_deref(),
                Some("home.percent")
            );
        }
    }

    #[test]
    fn plain_typing_is_never_a_shortcut() {
        for c in ('a'..='z').chain(' '..='@') {
            for shift in [false, true] {
                let mods = Modifiers { shift, ..NONE };
                // Shift+Space selects the row.
                if (c, shift) != (' ', true) {
                    assert_eq!(id(Key::Char(c), mods, true), None, "{c:?} shift {shift}");
                }
            }
        }
    }

    #[test]
    fn every_extra_shortcut_is_understood() {
        for (keys, id, params) in MORE.iter().chain(MAC).chain(OTHERS) {
            assert!(parse(keys).is_some(), "{keys}");
            let ours = *id == crate::settings::TALL_BAR;
            assert!(ours || reach(id).is_some(), "{id}");
            assert!(serde_json::from_str::<Json>(params).is_ok(), "{params}");
        }
    }
}
