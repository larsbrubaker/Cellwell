//! The menu bar, built from the engine's own list of commands: each goes where the engine says
//! it belongs, and only those that can be reached are shown.

use std::rc::Rc;
use std::sync::Arc;

use agg_gui::widgets::menu::{MenuBar, MenuEntry, MenuItem, MenuWidth, TopMenu};
use agg_gui::{Font, HAnchor};
use serde_json::json;

use crate::book::{Book, SharedBook};
use crate::commands::{Invoke, Reach, reach, shortcuts};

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

/// The menus always in the bar, in order. The rest appear when the engine enables them.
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
const SOMETIMES: &[&str] = &["Table", "Table Design"];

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
        if *tab == name
            && let Some(row) = row(book, spec.id)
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
    if name == "File" {
        let docs = book.session.documents();
        if docs.len() > 1 {
            out.push(MenuEntry::Separator);
            for (index, doc) in docs.iter().enumerate() {
                let params = json!({"index": index});
                let action = Invoke::new("window.activate", params).to_action();
                out.push(
                    MenuItem::action(doc.display_title(), action)
                        .radio(index == book.session.active_index())
                        .into(),
                );
            }
        }
    }
    out
}

/// The bar across the top of the window.
pub fn bar(book: &SharedBook, font: Arc<Font>) -> MenuBar {
    let menus = ALWAYS
        .iter()
        .chain(SOMETIMES)
        .map(|name| {
            let book = Rc::clone(book);
            TopMenu::new(*name, Vec::new())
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
