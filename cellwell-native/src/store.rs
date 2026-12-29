//! The settings file, in the folder the system keeps such things in.

use std::path::{Path, PathBuf};

use cellwell_core::{Book, SharedBook};

/// Where the settings are, by what the environment says of the person's folders.
fn place(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let base = if cfg!(target_os = "macos") {
        PathBuf::from(var("HOME")?).join("Library/Application Support")
    } else if cfg!(windows) {
        PathBuf::from(var("APPDATA")?)
    } else {
        match var("XDG_CONFIG_HOME").filter(|v| Path::new(v).is_absolute()) {
            Some(dir) => PathBuf::from(dir),
            None => PathBuf::from(var("HOME")?).join(".config"),
        }
    };
    Some(base.join("Cellwell").join("settings.json"))
}

pub struct Store {
    path: PathBuf,
    /// What the file holds, or what could not be written to it.
    kept: String,
}

impl Store {
    pub fn find() -> Option<Self> {
        let path = place(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))?;
        Some(Self {
            path,
            kept: String::new(),
        })
    }

    pub fn load(&mut self, book: &mut Book) {
        if let Ok(text) = std::fs::read_to_string(&self.path) {
            book.restore(&text);
        }
        self.kept = book.settings();
    }

    /// Writes the settings if they changed. A file that cannot be written is tried again only at
    /// the next change.
    pub fn save(&mut self, book: &SharedBook) {
        let now = book.borrow().settings();
        if now == self.kept {
            return;
        }
        if let Err(error) = replace(&self.path, &now) {
            eprintln!("cellwell: the settings were not kept: {error}");
        }
        self.kept = now;
    }
}

/// Puts `text` in the file whole or not at all.
fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let beside = path.with_extension(format!("{}.new", std::process::id()));
    std::fs::write(&beside, text)?;
    std::fs::rename(&beside, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_and_are_written_only_when_changed() {
        let folder = std::env::temp_dir().join(format!("cellwell-store-{}", std::process::id()));
        let path = folder.join("deep").join("settings.json");
        let store = || Store {
            path: path.clone(),
            kept: String::new(),
        };
        let mut book = Book::new();
        let mut first = store();
        first.load(&mut book);
        let book = cellwell_core::share(book);
        first.save(&book);
        assert!(!path.exists(), "nothing changed");
        book.borrow_mut().recent.push("/a/b.xlsx".into());
        first.save(&book);
        let mut again = Book::new();
        store().load(&mut again);
        assert_eq!(again.recent, ["/a/b.xlsx"]);
        std::fs::remove_dir_all(&folder).expect("the test's own folder");
    }
}
