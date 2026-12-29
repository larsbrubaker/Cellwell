//! The coverage report: every command the engine has, and whether a person can reach it. It is
//! generated, kept in `docs/COVERAGE.md`, and a test fails when that file is out of date:
//! `UPDATE_COVERAGE=1 cargo test --release coverage` rewrites it.

use std::fmt::Write as _;

use super::{Reach, reach, shortcuts};

/// The whole report as Markdown.
pub fn report() -> String {
    let specs = gridcraft_engine::command_specs();
    let tab = |menu: &[&'static str]| menu.first().copied().unwrap_or("Not in a menu");
    let mut tabs: Vec<&str> = Vec::new();
    for spec in specs {
        let name = tab(spec.menu);
        if !tabs.contains(&name) {
            tabs.push(name);
        }
    }
    // The commands with no menu of their own come last: many are for scripts, not people.
    tabs.sort_by_key(|t| *t == "Not in a menu");

    let mut summary = String::new();
    let mut detail = String::new();
    let mut totals = (0, 0);
    for name in tabs {
        let all: Vec<_> = specs.iter().filter(|s| tab(s.menu) == name).collect();
        let done = all.iter().filter(|s| reach(s.id).is_some()).count();
        if name != "Not in a menu" {
            totals = (totals.0 + done, totals.1 + all.len());
        }
        let _ = writeln!(summary, "| {name} | {done} | {} |", all.len());
        let _ = write!(
            detail,
            "\n## {name}\n\n| Command | Id | How |\n| --- | --- | --- |\n"
        );
        for spec in all {
            let how = match reach(spec.id) {
                None => "**not yet**".to_string(),
                Some(Reach::Direct(how)) => how.to_string(),
                Some(kind) => {
                    let place = if spec.menu.is_empty() {
                        String::new()
                    } else {
                        "menu".to_string()
                    };
                    let kind = match kind {
                        Reach::Choices(_) => "choices",
                        Reach::Ask(_) => "dialog",
                        Reach::Show(_) => "shows the result",
                        _ => "",
                    };
                    let key = shortcuts::shown(spec.id, false).unwrap_or_default();
                    [place.as_str(), kind, key.as_str()]
                        .into_iter()
                        .filter(|t| !t.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            };
            let _ = writeln!(detail, "| {} | `{}` | {how} |", spec.label, spec.id);
        }
    }
    let (done, all) = totals;
    format!(
        "# Coverage\n\nGenerated from the engine's command list by \
         `UPDATE_COVERAGE=1 cargo test --release coverage`; do not edit.\n\n\
         **{done} of the {all} commands that have a place in the menus can be reached in \
         Cellwell ({}%).** This counts commands only: how well each works, and what happens in \
         the grid itself, is tracked in [PLAN.md](PLAN.md).\n\n\
         | Tab | Reachable | All |\n| --- | --- | --- |\n{summary}{detail}",
        done * 100 / all.max(1)
    )
}
