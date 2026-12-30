//! Presses keys, clicks, drags, types and runs commands at random, to find what crashes. What it
//! does follows from the seed, so a failure can be repeated. For longer:
//! `MONKEY_SEEDS=100 MONKEY_STEPS=700 cargo test --release --test monkey -- --nocapture`

mod rig;

use agg_gui::{Key, Modifiers, MouseButton};
use cellwell_core::Book;
use rig::*;
use serde_json::json;

const KEYS: [Key; 27] = [
    Key::ArrowDown,
    Key::ArrowUp,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::Tab,
    Key::Enter,
    Key::Escape,
    Key::Home,
    Key::End,
    Key::PageDown,
    Key::PageUp,
    Key::Delete,
    Key::Backspace,
    Key::F(2),
    Key::F(4),
    Key::F(6),
    Key::F(8),
    Key::F(9),
    Key::F(10),
    Key::Char(' '),
    Key::Char('a'),
    Key::Char('z'),
    Key::Char('x'),
    Key::Char('v'),
    Key::Char('-'),
    Key::Char('1'),
    Key::Char('9'),
];

const TEXTS: [&str; 17] = [
    "=\"é😀\"&A1",
    "=😀",
    "=SUM(漢,",
    "12",
    "=A1+1",
    "=SUM(A1:B9)",
    "=A1:A5",
    "=",
    "1/2/2024",
    "50%",
    "=1/0",
    "é漢😀",
    "=IF(A1,",
    "'x",
    "\"q",
    "=SEQUENCE(5,3)",
    "1e300",
];

/// Random numbers that are the same each time.
struct Dice(u64);

impl Dice {
    fn to(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }

    fn of<T: Clone>(&mut self, all: &[T]) -> T {
        all[self.to(all.len())].clone()
    }

    fn place(&mut self) -> (f64, f64) {
        let (w, h) = (SIZE.width as usize, SIZE.height as usize);
        (self.to(w) as f64, self.to(h) as f64)
    }

    fn mods(&mut self) -> Modifiers {
        let both = Modifiers {
            shift: true,
            ..CTRL
        };
        self.of(&[NONE, NONE, NONE, SHIFT, SHIFT, CTRL, both])
    }
}

/// Does one thing, and says what.
fn act(rig: &mut Rig, dice: &mut Dice, ids: &[&'static str]) -> String {
    let (x, y) = dice.place();
    let mods = dice.mods();
    match dice.to(20) {
        0..=4 => {
            let key = dice.of(&KEYS);
            rig.key(key.clone(), mods);
            format!("key {key:?} {mods:?}")
        }
        5..=7 => {
            let (text, end) = (dice.of(&TEXTS), dice.of(&KEYS[..7]));
            for c in text.chars() {
                rig.key_only(Key::Char(c), NONE);
            }
            rig.key(end.clone(), NONE);
            format!("type {text:?} {end:?}")
        }
        8..=11 => {
            let button = dice.of(&[MouseButton::Left, MouseButton::Left, MouseButton::Right]);
            let clicks = dice.of(&[1, 1, 2]);
            rig.app.on_mouse_move(x, y);
            for n in 1..=clicks {
                rig.app.on_mouse_down_clicks(x, y, button, mods, n);
                rig.app.on_mouse_up(x, y, button, mods);
            }
            rig.frame();
            format!("click {button:?} {clicks} at {x} {y} {mods:?}")
        }
        12..=14 => {
            let to = dice.place();
            rig.app.on_mouse_move(x, y);
            rig.app.on_mouse_down(x, y, MouseButton::Left, mods);
            for (x, y) in [((x + to.0) / 2.0, (y + to.1) / 2.0), to] {
                rig.app.on_mouse_move(x, y);
                rig.frame();
            }
            rig.app.on_mouse_up(to.0, to.1, MouseButton::Left, mods);
            rig.frame();
            format!("drag {x} {y} to {to:?} {mods:?}")
        }
        15 => {
            let (dx, dy) = (dice.to(9) as f64 - 4.0, dice.to(9) as f64 - 4.0);
            rig.app.on_mouse_wheel_xy_mods(x, y, dx, dy, mods);
            rig.frame();
            format!("wheel {dx} {dy} {mods:?}")
        }
        _ => {
            let id = dice.of(ids);
            pick(rig, id, json!({}));
            format!("run {id}")
        }
    }
}

/// Prints what led to a crash.
struct Told(usize, Vec<String>);

impl Drop for Told {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let last = self.1.len().saturating_sub(12);
            println!("seed {}, step {}:", self.0, self.1.len());
            println!("{:#?}", &self.1[last..]);
        }
    }
}

/// Saves what has become of the workbook, opens it again and looks at every sheet.
fn reopen(rig: &mut Rig, told: &mut Told) {
    let path = std::env::temp_dir().join(format!("cellwell-monkey-{}.xlsx", std::process::id()));
    told.1.push("save".into());
    let saved = rig
        .book
        .borrow_mut()
        .run("file.saveAs", json!({"path": path}));
    if saved.is_none() {
        println!("not saved: {:?}", rig.book.borrow().message);
        return;
    }
    let mut book = Book::new();
    let opened = book.open(&path);
    std::fs::remove_file(&path).expect("it was written");
    assert!(opened, "{:?}", book.message);
    let mut again = Rig::new(book);
    for sheet in 0..again.sheets().len() {
        told.1.push(format!("look at sheet {sheet}"));
        // A hidden one cannot be shown.
        let sheet = json!({"sheet": sheet});
        again.book.borrow_mut().run("sheet.activate", sheet);
        again.frame();
    }
}

#[test]
fn nothing_done_at_random_crashes() {
    let number = |name: &str, or: usize| {
        let given = std::env::var(name).ok();
        given.and_then(|v| v.parse().ok()).unwrap_or(or)
    };
    let from = number("MONKEY_FROM", 1);
    // For a run that hangs, with `--nocapture`.
    let tell = number("MONKEY_TELL", 0) > 0;
    for seed in from..from + number("MONKEY_SEEDS", 3) {
        let sample = ["sales", "budget", "grades"][seed % 3];
        let mut rig = Rig::new(Book::sample(sample).expect("a sample"));
        let mut ids: Vec<_> = {
            let book = rig.book.borrow();
            book.session.commands().iter().map(|c| c.id).collect()
        };
        // Files are the host's, and a million cells to fill take long.
        ids.retain(|id| !id.starts_with("file.") && !id.starts_with("edit.fill"));
        let mut dice = Dice((seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut told = Told(seed, Vec::new());
        for _ in 0..number("MONKEY_STEPS", 120) {
            let did = act(&mut rig, &mut dice, &ids);
            if tell {
                println!("{did} -> {}", rig.selected());
            }
            told.1.push(did);
        }
        reopen(&mut rig, &mut told);
    }
}
