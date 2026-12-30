//! The menu bar, built from the engine's own list of commands: each goes where the engine says
//! it belongs, and only those that can be reached are shown.

use std::rc::Rc;
use std::sync::Arc;

use agg_gui::widgets::menu::{MenuBar, MenuEntry, MenuItem, MenuWidth, TopMenu};
use agg_gui::{Font, HAnchor, Rebuilder, Widget};
use gridcraft_engine::model::ObjKind;
use serde_json::json;

use crate::book::{Book, SharedBook};
use crate::commands::{Invoke, Reach, reach, shortcuts};
use crate::settings;

/// Commands shown in a second place, where people look for them.
const ALSO: &[(&str, &str)] = &[
    ("Edit", "edit.cut"),
    ("Edit", "edit.copy"),
    ("Edit", "edit.paste"),
    ("Edit", "edit.pasteSpecial"),
    ("Edit", "edit.find"),
    ("Edit", "edit.replace"),
    ("Edit", "edit.goTo"),
];

/// Commands the engine gives no menu of their own, and where they go.
const PLACED: &[(&str, &[&str], &str)] = &[
    ("View", &["Show"], "view.showObjects"),
    ("View", &["Show"], "view.showSheetTabs"),
    ("View", &["Show"], "view.showHorizontalScrollBar"),
    ("View", &["Show"], "view.showVerticalScrollBar"),
    ("View", &["Show"], "view.statusBar"),
    (
        "File",
        &["Options", "General"],
        "options.newWorkbookColumnWidth",
    ),
    ("File", &["Options", "General"], "options.defaultAccounting"),
    ("File", &["Options", "General"], "app.region"),
    ("Data", &["Quick Analysis"], "analysis.addTotal"),
    ("Data", &["Quick Analysis"], "analysis.addSparklines"),
    ("Data", &["Solver Model"], "data.solverReport"),
    ("Data", &["Solver Model"], "data.solverSaveModel"),
    ("Data", &["Solver Model"], "data.solverLoadModel"),
    ("Format", &[], "wordArt.set"),
    ("View", &["Macros"], "automate.allScripts"),
    ("View", &["Window"], "window.close"),
    ("View", &["Macros"], "automate.recordActions"),
];

/// The menus always in the bar, in order. The rest appear for what is selected.
const ALWAYS: &[&str] = &[
    "File",
    "Edit",
    "Home",
    "Insert",
    "Page Layout",
    "Formulas",
    "Data",
    "Review",
    "View",
];
const SOMETIMES: &[&str] = &[
    "Table",
    "Table Design",
    "Chart Design",
    "Format",
    "PivotTable Analyze",
    "PivotTable Design",
];

/// Whether a menu that is not always there is of use now.
fn fits(book: &Book, name: &str) -> bool {
    let Some(sheet) = book.sheet() else {
        return false;
    };
    let object = book.object().map(|o| o.kind);
    match name {
        "Chart Design" => object == Some(ObjKind::Chart),
        "Format" => object.is_some(),
        name if name.starts_with("PivotTable") => object.is_none() && book.in_pivot(),
        _ => {
            let cell = book.selection().active;
            object.is_none() && sheet.tables.iter().any(|t| t.range.contains(cell))
        }
    }
}

/// One command as a menu row. A command that is off is greyed and says why.
pub(crate) fn row(book: &Book, id: &'static str) -> Option<MenuEntry> {
    let spec = gridcraft_engine::find_command(id)?;
    let how = reach(id)?;
    let mut item = match how {
        Reach::Direct(_) => return None,
        Reach::Choices(choices) => MenuItem::submenu(
            spec.label,
            choices
                .iter()
                .map(|(label, params)| {
                    let params = serde_json::from_str(params).unwrap_or(json!({}));
                    MenuItem::action(*label, Invoke::new(id, params).to_action()).into()
                })
                .collect(),
        ),
        _ => MenuItem::action(spec.label, Invoke::plain(id).to_action()),
    };
    if let Some(keys) = shortcuts::shown(id, agg_gui::platform::use_mac_key_bindings()) {
        item = item.shortcut(keys);
    }
    if let Err(why) = (spec.enabled)(&book.session) {
        item = item.disabled().tooltip(why);
    }
    Some(item.into())
}

/// Adds a row under its submenus, making those that are missing.
fn place(entries: &mut Vec<MenuEntry>, path: &[&str], row: MenuEntry) {
    let Some((first, rest)) = path.split_first() else {
        entries.push(row);
        return;
    };
    for entry in entries.iter_mut() {
        if let MenuEntry::Item(item) = entry
            && item.label == *first
            && item.has_submenu()
        {
            place(&mut item.submenu, rest, row);
            return;
        }
    }
    let mut inside = Vec::new();
    place(&mut inside, rest, row);
    entries.push(MenuItem::submenu(*first, inside).into());
}

/// What the menu `name` holds now.
fn entries(book: &Book, name: &str) -> Vec<MenuEntry> {
    let mut out = Vec::new();
    for spec in gridcraft_engine::command_specs() {
        let Some((tab, path)) = spec.menu.split_first() else {
            continue;
        };
        // The pen's few commands are a submenu, not a menu of their own.
        if *tab == "Draw" && name == "Insert" {
            if let Some(row) = row(book, spec.id) {
                place(&mut out, &["Draw"], row);
            }
            continue;
        }
        if *tab == name
            && let Some(row) = row(book, spec.id)
        {
            place(&mut out, path, row);
        }
    }
    for (menu, path, id) in PLACED {
        if *menu == name
            && (*id != "wordArt.set" || book.in_word_art())
            && let Some(row) = row(book, id)
        {
            place(&mut out, path, row);
        }
    }
    for (menu, id) in ALSO {
        if *menu == name {
            if out.len() == 3 {
                out.push(MenuEntry::Separator);
            }
            out.extend(row(book, id));
        }
    }
    if name == "View" {
        out.push(MenuEntry::Separator);
        out.push(appearance(book));
        let taller = Invoke::plain(settings::TALL_BAR).to_action();
        let mac = agg_gui::platform::use_mac_key_bindings();
        let mut item = MenuItem::action("Tall Formula Bar", taller).checked(book.tall_bar);
        if let Some(keys) = shortcuts::shown(settings::TALL_BAR, mac) {
            item = item.shortcut(keys);
        }
        out.push(item.into());
        let light = Invoke::plain(settings::ROW_LIGHT).to_action();
        let item = MenuItem::action("Highlight Active Row", light);
        out.push(item.checked(book.row_light).into());
    }
    if name == "File" {
        let options = Invoke::plain(settings::OPTIONS).to_action();
        out.push(MenuItem::action("Editing Options...", options).into());
        let open = crate::commands::label("file.open");
        let at = out
            .iter()
            .position(|e| matches!(e, MenuEntry::Item(item) if item.label == open));
        out.insert(at.map_or(0, |at| at + 1), recent(book));
        let windows = book.shown_windows();
        if windows.len() > 1 {
            out.push(MenuEntry::Separator);
            for (id, title, shown) in windows {
                let action = Invoke::new("view.switchWindows", json!({"window": id})).to_action();
                out.push(MenuItem::action(title, action).radio(shown).into());
            }
        }
    }
    out
}

/// Files opened lately, by name; with their folder where two have the same one.
fn recent(book: &Book) -> MenuEntry {
    let name = |path: &str| {
        let name = std::path::Path::new(path).file_name();
        name.map_or_else(|| path.into(), |n| n.to_string_lossy().into_owned())
    };
    let mut rows: Vec<MenuEntry> = Vec::new();
    for path in &book.recent {
        let short = name(path);
        let alone = book.recent.iter().filter(|p| name(p) == short).count() == 1;
        let action = Invoke::new(settings::OPEN_RECENT, json!({"path": path})).to_action();
        let label = if alone { short } else { path.clone() };
        rows.push(MenuItem::action(label, action).tooltip(path).into());
    }
    let mut item = if rows.is_empty() {
        MenuItem::action("Open Recent", "")
    } else {
        rows.push(MenuEntry::Separator);
        let clear = Invoke::plain(settings::CLEAR_RECENT).to_action();
        rows.push(MenuItem::action("Clear List", clear).into());
        MenuItem::submenu("Open Recent", rows)
    };
    if book.recent.is_empty() {
        item = item.disabled();
    }
    item.into()
}

/// Whether the interface is light or dark.
fn appearance(book: &Book) -> MenuEntry {
    use agg_gui::ThemePreference::{Dark, Light, System};
    let row = |(label, to): (&str, agg_gui::ThemePreference)| {
        let action = Invoke::new(settings::APPEARANCE, json!({"to": to.key()})).to_action();
        MenuItem::action(label, action)
            .radio(book.appearance == to)
            .into()
    };
    let rows = [("Light", Light), ("Dark", Dark), ("Same as System", System)];
    MenuItem::submenu("Appearance", rows.map(row).to_vec()).into()
}

/// The bar across the top of the window.
pub fn bar(book: &SharedBook, font: Arc<Font>) -> impl Widget + use<> {
    let (watched, shown) = (Rc::clone(book), Rc::clone(book));
    Rebuilder::new(
        move || {
            // One bit for each menu that comes and goes.
            let book = watched.borrow();
            let bits = SOMETIMES.iter().enumerate();
            bits.map(|(i, name)| u64::from(fits(&book, name)) << i)
                .sum()
        },
        move || {
            let names: Vec<&'static str> = {
                let book = shown.borrow();
                let some = SOMETIMES.iter().filter(|name| fits(&book, name));
                ALWAYS.iter().chain(some).copied().collect()
            };
            Box::new(bar_of(&shown, Arc::clone(&font), &names))
        },
    )
    .with_h_anchor(HAnchor::STRETCH)
}

fn bar_of(book: &SharedBook, font: Arc<Font>, names: &[&'static str]) -> MenuBar {
    let menus = names
        .iter()
        .copied()
        .map(|name| {
            let book = Rc::clone(book);
            TopMenu::new(name, Vec::new())
                .with_items_provider(move || entries(&book.borrow(), name))
        })
        .collect();
    let book = Rc::clone(book);
    MenuBar::new(font, menus, move |action| {
        book.borrow_mut().queue(Invoke::from_action(action));
        agg_gui::focus::request_focus(crate::grid::GRID_FOCUS);
    })
    .with_menu_width(MenuWidth::FitContent)
    .with_h_anchor(HAnchor::STRETCH)
    .with_id("menu-bar")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every row's command, with those in submenus.
    fn actions(entries: &[MenuEntry], out: &mut Vec<String>) {
        for entry in entries {
            if let MenuEntry::Item(item) = entry {
                out.extend(item.action.clone().map(|a| Invoke::from_action(&a).id));
                actions(&item.submenu, out);
            }
        }
    }

    #[test]
    fn every_reachable_command_with_a_place_is_in_a_menu() {
        let book = Book::sample("sales").expect("a sample");
        let mut found = Vec::new();
        for name in ALWAYS.iter().chain(SOMETIMES) {
            actions(&entries(&book, name), &mut found);
        }
        for spec in gridcraft_engine::command_specs() {
            let picked = !matches!(reach(spec.id), None | Some(Reach::Direct(_)));
            if picked && !spec.menu.is_empty() {
                assert!(found.iter().any(|f| f == spec.id), "{}", spec.id);
            }
        }
    }
}
