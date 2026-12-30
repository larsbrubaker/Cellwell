//! The system's file windows and web links, which `cellwell-core` asks for and cannot do itself.
//! Shown between frames, never while an event is being handled: some run their own event loop.

use cellwell_core::SharedBook;
use cellwell_core::files::FileAsk;

/// What the engine opens.
const OPENS: &[&str] = &[
    "xlsx", "xlsm", "xltx", "xltm", "xls", "ods", "csv", "tsv", "txt", "json",
];

/// What a file window is to have: the kinds of file it lists by name and ending, and the name it
/// proposes when it is for saving.
fn wanted(ask: &FileAsk) -> (Vec<(String, Vec<&str>)>, Option<&str>) {
    let kind = |name: &str, endings: &[&'static str]| (name.to_string(), endings.to_vec());
    match ask {
        FileAsk::Open => (vec![kind("Spreadsheets", OPENS)], None),
        FileAsk::Import { command, .. } => {
            let (name, endings) = FileAsk::kinds(command);
            (vec![(name.to_string(), endings.to_vec())], None)
        }
        FileAsk::Save { name, .. } => (
            vec![
                kind("Excel workbook", &["xlsx"]),
                kind("Comma-separated values", &["csv"]),
                kind("GridCraft workbook", &["json"]),
            ],
            Some(name),
        ),
        FileAsk::Export { name, .. } => {
            let ending = name.rsplit('.').next().unwrap_or("txt");
            (vec![(ending.to_uppercase(), vec![ending])], Some(name))
        }
    }
}

/// The system's file window. On macOS it hangs from the app's own while that goes on running: a
/// window that blocks winit's loop there keeps its timer going off, and a processor core busy.
/// Elsewhere it blocks, and with that keeps the workbook from being changed behind it.
#[derive(Default)]
pub struct Picker {
    #[cfg(target_os = "macos")]
    open: Option<(FileAsk, Answer)>,
}

#[cfg(target_os = "macos")]
type Answer = std::pin::Pin<Box<dyn Future<Output = Option<rfd::FileHandle>>>>;

impl Picker {
    #[cfg(target_os = "macos")]
    fn ask(&mut self, book: &SharedBook) {
        use std::task::{Context, Poll, Waker};

        if self.open.is_none() {
            let Some(ask) = book.borrow_mut().file_ask.take() else {
                return;
            };
            let mut window = rfd::AsyncFileDialog::new();
            let (kinds, name) = wanted(&ask);
            for (kind, endings) in kinds {
                window = window.add_filter(kind, &endings);
            }
            let answer: Answer = match name {
                Some(name) => Box::pin(window.set_file_name(name).save_file()),
                None => Box::pin(window.pick_file()),
            };
            self.open = Some((ask, answer));
        }
        let Some((_, answer)) = &mut self.open else {
            return;
        };
        // The window answers on this thread, and an idle step always follows that.
        let mut context = Context::from_waker(Waker::noop());
        if let Poll::Ready(file) = answer.as_mut().poll(&mut context)
            && let Some((ask, _)) = self.open.take()
        {
            let path = file.map(|f| f.path().to_path_buf());
            book.borrow_mut().file_picked(ask, path.as_deref());
            agg_gui::animation::request_draw();
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn ask(&mut self, book: &SharedBook) {
        let Some(ask) = book.borrow_mut().file_ask.take() else {
            return;
        };
        let mut window = rfd::FileDialog::new();
        let (kinds, name) = wanted(&ask);
        for (kind, endings) in kinds {
            window = window.add_filter(kind, &endings);
        }
        let path = match name {
            Some(name) => window.set_file_name(name).save_file(),
            None => window.pick_file(),
        };
        book.borrow_mut().file_picked(ask, path.as_deref());
    }

    /// Shows what the app asks for, if anything, and hands back the answer once there is one.
    pub fn serve(&mut self, book: &SharedBook) {
        self.ask(book);
        show_others(book);
    }
}

/// Files and links for other programs.
fn show_others(book: &SharedBook) {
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
