//! Copies of the workbooks with unsaved changes, in case the app stops without saving them.
//!
//! Each run has a folder of its own, with a file it holds a lock on. The system lets go of the
//! lock however the run ends, so a folder nobody holds is one that a crash left, and its copies
//! are offered. A run that ends as it should takes its folder away.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cellwell_core::Book;
use cellwell_core::files::{COPIES, copy_bytes};
use gridcraft_engine::model::Workbook;

use crate::store::replace;

/// How long a change waits before it is copied, so that typing does not write all the time.
const WAIT: Duration = Duration::from_secs(5);
const LOCK: &str = "in-use";

enum Job {
    Copy {
        uid: u64,
        title: String,
        wb: Arc<Workbook>,
    },
    /// It is saved or closed.
    Drop(u64),
    /// Copies of an earlier run are not needed any more. The changes known so far are copied first.
    Forget(Vec<PathBuf>),
}

/// Copies left by a run that did not end as it should.
struct Left {
    folder: PathBuf,
    /// Held, so that another window does not offer them too.
    lock: File,
}

pub struct Keeper {
    folder: PathBuf,
    lock: File,
    jobs: Sender<Job>,
    worker: JoinHandle<()>,
    /// The revision of each workbook that was last handed over.
    known: HashMap<u64, u64>,
    left: Vec<Left>,
}

impl Keeper {
    /// Starts keeping copies in `base`, and says which ones were left there: names and files.
    pub fn start(base: &Path) -> std::io::Result<(Self, Vec<(String, PathBuf)>)> {
        let (left, copies) = leftovers(base);
        let when = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let folder = base.join(format!("{}-{when}", std::process::id()));
        create_private(&folder)?;
        let lock = File::create(folder.join(LOCK))?;
        lock.try_lock()?;
        let (jobs, todo) = channel();
        let place = folder.clone();
        let worker = std::thread::Builder::new()
            .name("copies".into())
            .spawn(move || work(&place, &todo))?;
        let keeper = Self {
            folder,
            lock,
            jobs,
            worker,
            known: HashMap::new(),
            left,
        };
        Ok((keeper, copies))
    }

    /// Hands over what has changed. Cheap when nothing has: called after every event.
    pub fn look(&mut self, book: &mut Book) {
        let mut gone: Vec<u64> = self.known.keys().copied().collect();
        for doc in book.unsaved() {
            gone.retain(|uid| *uid != doc.uid);
            if self.known.insert(doc.uid, doc.revision) != Some(doc.revision) {
                self.send(Job::Copy {
                    uid: doc.uid,
                    title: doc.display_title(),
                    wb: Arc::clone(&doc.wb),
                });
            }
        }
        for uid in gone {
            self.known.remove(&uid);
            self.send(Job::Drop(uid));
        }
        if book.recovered.take().is_some() {
            let left = std::mem::take(&mut self.left);
            let let_go = |l: Left| {
                // Windows deletes no file that is locked.
                drop(l.lock);
                l.folder
            };
            self.send(Job::Forget(left.into_iter().map(let_go).collect()));
        }
    }

    /// A worker that has stopped has said why.
    fn send(&self, job: Job) {
        let _ = self.jobs.send(job);
    }

    /// The app ends as it should: everything is saved, or the person chose not to.
    pub fn finish(self) {
        drop(self.jobs);
        let _ = self.worker.join();
        drop(self.lock);
        if let Err(error) = std::fs::remove_dir_all(&self.folder) {
            eprintln!("cellwell: the copies were not taken away: {error}");
        }
    }
}

/// For the person alone, where the system has such folders.
fn create_private(folder: &Path) -> std::io::Result<()> {
    let mut make = std::fs::DirBuilder::new();
    make.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.create(folder)
}

fn leftovers(base: &Path) -> (Vec<Left>, Vec<(String, PathBuf)>) {
    let (mut left, mut copies) = (Vec::new(), Vec::new());
    let folders = std::fs::read_dir(base).into_iter().flatten().flatten();
    for folder in folders.map(|f| f.path()) {
        let Ok(lock) = File::open(folder.join(LOCK)) else {
            continue;
        };
        if lock.try_lock().is_err() {
            // Another window is using it.
            continue;
        }
        let files = std::fs::read_dir(&folder).into_iter().flatten().flatten();
        let mut found: Vec<_> = files
            .map(|f| f.path())
            .filter(|f| {
                f.extension()
                    .is_some_and(|e| COPIES.iter().any(|c| e == *c))
            })
            .collect();
        if found.is_empty() {
            drop(lock);
            let _ = std::fs::remove_dir_all(&folder);
            continue;
        }
        found.sort();
        for copy in found {
            let title = std::fs::read_to_string(copy.with_extension("title"));
            copies.push((title.unwrap_or_else(|_| "Workbook".into()), copy));
        }
        left.push(Left { folder, lock });
    }
    (left, copies)
}

struct Waiting {
    title: String,
    wb: Arc<Workbook>,
    since: Instant,
}

/// Writes the copies until the app ends.
fn work(folder: &Path, jobs: &Receiver<Job>) {
    let mut waiting: HashMap<u64, Waiting> = HashMap::new();
    // A large workbook takes long to write, and is written less often.
    let mut wait = WAIT;
    loop {
        let next = waiting.values().map(|w| w.since + wait).min();
        let job = match next {
            Some(at) => jobs.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => jobs.recv().map_err(RecvTimeoutError::from),
        };
        match job {
            Ok(Job::Copy { uid, title, wb }) => {
                let since = waiting.get(&uid).map_or_else(Instant::now, |w| w.since);
                waiting.insert(uid, Waiting { title, wb, since });
            }
            Ok(Job::Drop(uid)) => {
                waiting.remove(&uid);
                for extension in COPIES.iter().chain(&["title"]) {
                    let _ = std::fs::remove_file(place(folder, uid, extension));
                }
            }
            Ok(Job::Forget(folders)) => {
                let all: Vec<_> = waiting.drain().collect();
                if all.iter().all(|(uid, w)| write(folder, *uid, w)) {
                    for folder in folders {
                        let _ = std::fs::remove_dir_all(folder);
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                let start = Instant::now();
                let due = |w: &Waiting| w.since + wait <= start;
                let ready: Vec<_> = waiting.extract_if(|_, w| due(w)).collect();
                for (uid, w) in ready {
                    write(folder, uid, &w);
                }
                wait = WAIT.max(start.elapsed() * 20);
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn place(folder: &Path, uid: u64, extension: &str) -> PathBuf {
    folder.join(format!("{uid}.{extension}"))
}

fn write(folder: &Path, uid: u64, waiting: &Waiting) -> bool {
    let written = copy_bytes(&waiting.wb).and_then(|(bytes, kind)| {
        for other in COPIES.iter().filter(|c| **c != kind) {
            // From before it had slicers, or had none.
            let _ = std::fs::remove_file(place(folder, uid, other));
        }
        replace(&place(folder, uid, "title"), waiting.title.as_bytes())
            .and_then(|()| replace(&place(folder, uid, kind), &bytes))
            .map_err(|e| e.to_string())
    });
    if let Err(error) = &written {
        eprintln!("cellwell: no copy was kept of {}: {error}", waiting.title);
    }
    written.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn copies(base: &Path) -> Vec<(String, PathBuf)> {
        let (left, copies) = leftovers(base);
        // Not held on to, as the next one to look would find them in use.
        drop(left);
        copies
    }

    #[test]
    fn a_crash_leaves_copies_that_are_offered_and_an_end_leaves_none() {
        let base = std::env::temp_dir().join(format!("cellwell-keeper-{}", std::process::id()));
        let (mut keeper, found) = Keeper::start(&base).expect("a folder");
        assert!(found.is_empty());
        let mut book = Book::new();
        keeper.look(&mut book);
        let set = json!({"cell": "B2", "input": "kept"});
        assert!(book.run("cell.set", set).is_some());
        keeper.look(&mut book);
        assert!(copies(&base).is_empty(), "the run is still going");
        // Asked to forget something, it writes what waits at once.
        book.recovered = Some(true);
        keeper.look(&mut book);
        // As a crash does: nothing is taken away, and the lock is let go of.
        drop(keeper.jobs);
        keeper.worker.join().expect("it ended");
        drop(keeper.lock);

        let (mut next, found) = Keeper::start(&base).expect("a folder");
        assert_eq!(found.len(), 1);
        let mut after = Book::new();
        assert!(after.open(&found[0].1));
        let at = gridcraft_engine::core::CellRef::new(1, 1);
        assert_eq!(after.cell_text(at), "kept");
        // They are gone once the answer is in.
        let mut empty = Book::new();
        empty.recovered = Some(false);
        next.look(&mut empty);
        next.finish();
        assert_eq!(std::fs::read_dir(&base).expect("there").count(), 0);
        std::fs::remove_dir_all(&base).expect("the test's own folder");
    }
}
