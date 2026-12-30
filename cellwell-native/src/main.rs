//! # Desktop shell for cellwell
//!
//! agg-gui-shell owns the window, input and GPU; this crate opens what the command line names.
//!
//! `cellwell [FILE | --sample sales|budget|grades | --rows N]`
//!
//! `CELLWELL_SCREENSHOT=out.png` draws one picture and exits. `CELLWELL_BENCH=N` scrolls for N
//! frames as fast as the GPU takes them, prints the frame times and exits. `CELLWELL_DO` picks
//! engine commands at the start, one to a line as `id {"its": "parameters"}`, for a picture of
//! what they open.

mod bench;
mod keeper;
mod pick;
mod store;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use agg_gui::App;
use agg_gui_shell::wgpu::PresentMode;
use agg_gui_shell::{
    Frame, RedrawPolicy, ShellConfig, ShellControl, ShellError, ShellHost, WgpuGfxCtx, run,
};
use cellwell_core::commands::Invoke;
use cellwell_core::{Book, FontBook, SharedBook, build_app, share};

const USAGE: &str = "usage: cellwell [FILE | --sample sales|budget|grades | --rows N]";

struct Host {
    book: SharedBook,
    bench: Option<bench::Bench>,
    /// Not for a picture or a measurement, which are to come out the same every time.
    store: Option<store::Store>,
    keeper: Option<keeper::Keeper>,
    picker: pick::Picker,
}

impl ShellHost for Host {
    fn on_frame(&mut self, app: &mut App, frame: &Frame) {
        self.book.borrow().apply_appearance();
        if let Some(bench) = &mut self.bench {
            bench.frame(app, frame);
        }
    }

    fn paint(&mut self, app: &mut App, ctx: &mut WgpuGfxCtx, frame: &Frame) {
        let start = std::time::Instant::now();
        agg_gui_shell::default_paint(app, ctx, frame);
        if let Some(bench) = &mut self.bench {
            bench.painted(start.elapsed());
        }
    }

    fn on_idle(&mut self, _app: &mut App, control: &mut ShellControl<'_>) {
        if self.bench.as_ref().is_some_and(|b| b.finished()) {
            control.request_exit();
        }
        self.picker.serve(&self.book);
        if let Some(store) = &mut self.store {
            store.save(&self.book);
        }
        if let Some(keeper) = &mut self.keeper {
            keeper.look(&mut self.book.borrow_mut());
        }
        if self.book.borrow().quit {
            control.request_exit();
        }
    }

    /// Asks about unsaved workbooks first; the last answer ends the app from `on_idle`.
    fn on_close_requested(&mut self, _app: &mut App) -> bool {
        self.book.borrow_mut().close_window()
    }

    fn on_open_files(&mut self, _app: &mut App, paths: Vec<PathBuf>) {
        for path in paths {
            self.book.borrow_mut().open(&path);
        }
        agg_gui::animation::request_draw();
    }

    fn on_exit(&mut self, _app: &mut App) {
        if let Some(store) = &mut self.store {
            store.save(&self.book);
        }
        if let Some(keeper) = self.keeper.take() {
            keeper.finish();
        }
        if let Some(bench) = &self.bench {
            println!("{}", bench.report());
        }
    }
}

fn book_from(args: &[String]) -> Result<Book, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        [] => Ok(Book::new()),
        ["--sample", name] => Book::sample(name).ok_or_else(|| format!("no sample {name:?}")),
        ["--rows", n] => {
            let rows = n.parse().map_err(|_| format!("not a row count: {n:?}"))?;
            Ok(Book::large(rows))
        }
        [path] if !path.starts_with('-') => {
            let mut book = Book::new();
            if book.open(Path::new(path)) {
                Ok(book)
            } else {
                Err(book
                    .message
                    .unwrap_or_else(|| "it could not be opened".into()))
            }
        }
        _ => Err(USAGE.to_string()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let plain = ["CELLWELL_SCREENSHOT", "CELLWELL_BENCH"]
        .iter()
        .any(|name| std::env::var_os(name).is_some());
    let mut store = if plain { None } else { store::Store::find() };
    let book = match book_from(&args) {
        Ok(book) => book,
        Err(message) => {
            eprintln!("cellwell: {message}");
            return ExitCode::from(2);
        }
    };
    let title = book.doc().map_or_else(
        || "Cellwell".into(),
        |d| format!("{} - Cellwell", d.display_title()),
    );
    let mut config = ShellConfig::new(title)
        .with_logical_size(1280.0, 800.0)
        .with_min_logical_size(400.0, 300.0);
    if let Ok(path) = std::env::var("CELLWELL_SCREENSHOT") {
        config = config.with_screenshot(path, 8);
    }
    let bench = std::env::var("CELLWELL_BENCH")
        .ok()
        .and_then(|n| n.parse().ok())
        .map(bench::Bench::new);
    if bench.is_some() {
        // Not held to the display's refresh, so the times are the work's.
        config = config
            .with_present_mode(PresentMode::Immediate)
            .with_redraw_policy(RedrawPolicy::Continuous);
    }
    let mut book = book;
    book.local_minutes = || chrono::Local::now().offset().local_minus_utc() / 60;
    // How this computer writes numbers and dates, unless a region was picked.
    if let Some(tag) = sys_locale::get_locale().filter(|_| !plain) {
        let region = cellwell_core::region(&tag);
        book.session.set_system_region(region);
    }
    if let Some(store) = &mut store {
        book.appearance = agg_gui::ThemePreference::System;
        store.load(&mut book);
        // The file it was started with, which was opened before the list was read.
        book.note_recent();
    }
    let mut keeper = None;
    if let Some(folder) = store::own_folder().filter(|_| !plain) {
        match keeper::Keeper::start(&folder.join("recovery")) {
            Ok((started, copies)) => {
                if !copies.is_empty() {
                    book.offer_copies(copies);
                }
                keeper = Some(started);
            }
            Err(error) => eprintln!("cellwell: no copies are kept in case of a crash: {error}"),
        }
    }
    // One command to a line, each with its parameters after it if it has any.
    for line in std::env::var("CELLWELL_DO").unwrap_or_default().lines() {
        let (id, params) = line.split_once(' ').unwrap_or((line, "{}"));
        match serde_json::from_str(params) {
            Ok(params) => book.queue(Invoke::new(id, params)),
            Err(error) => eprintln!("cellwell: {id}: {error}"),
        }
    }
    let book = share(book);
    let result: Result<(), ShellError> = run(config, move |_init| {
        let app = build_app(book.clone(), Arc::new(FontBook::system()));
        Ok((
            app,
            Host {
                book,
                bench,
                store,
                keeper,
                picker: pick::Picker::default(),
            },
        ))
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cellwell: {error}");
            ExitCode::FAILURE
        }
    }
}
