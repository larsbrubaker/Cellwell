//! The system's file windows and web links, which `cellwell-core` asks for and cannot do itself.
//! Shown between frames, never while an event is being handled: they run their own event loop.

use std::path::PathBuf;

use cellwell_core::SharedBook;
use cellwell_core::files::FileAsk;

/// What the engine opens.
const OPENS: &[&str] = &[
    "xlsx", "xlsm", "xltx", "xltm", "xls", "ods", "csv", "tsv", "txt", "json",
];

fn show(ask: &FileAsk) -> Option<PathBuf> {
    let window = rfd::FileDialog::new();
    match ask {
        FileAsk::Open => window.add_filter("Spreadsheets", OPENS).pick_file(),
        FileAsk::Import { command, .. } => {
            let (name, extensions) = FileAsk::kinds(command);
            window.add_filter(name, extensions).pick_file()
        }
        FileAsk::Save { name, .. } => window
            .add_filter("Excel workbook", &["xlsx"])
            .add_filter("Comma-separated values", &["csv"])
            .add_filter("GridCraft workbook", &["json"])
            .set_file_name(name)
            .save_file(),
        FileAsk::Export { name, .. } => {
            let extension = name.rsplit('.').next().unwrap_or("txt").to_string();
            window
                .add_filter(extension.to_uppercase(), &[extension.as_str()])
                .set_file_name(name)
                .save_file()
        }
    }
}

/// Shows the file window the app asks for, if any, and hands back the answer.
pub fn serve(book: &SharedBook) {
    let ask = book.borrow_mut().file_ask.take();
    if let Some(ask) = ask {
        let path = show(&ask);
        book.borrow_mut().file_picked(ask, path.as_deref());
    }
    for file in std::mem::take(&mut book.borrow_mut().open_files) {
        if open::that_detached(&file).is_err() {
            let text = format!("No program could show {}", file.display());
            book.borrow_mut().message = Some(text);
        }
    }
    for url in std::mem::take(&mut book.borrow_mut().open_urls) {
        // A workbook can hold any address; only these are for a browser or mail program.
        let safe = ["https://", "http://", "mailto:"]
            .iter()
            .any(|s| url.starts_with(s));
        if !safe || open::that_detached(&url).is_err() {
            book.borrow_mut().message = Some(format!("The link could not be opened: {url}"));
        }
    }
}
