//! Light and dark, recent files, and what is kept from one run to the next.

mod rig;

use agg_gui::ThemePreference;
use cellwell_core::Book;
use cellwell_core::commands::Invoke;
use rig::*;
use serde_json::json;

fn dark_pixels(rig: &Rig) -> usize {
    let pixels = rig.pixels.pixels_flipped();
    pixels.chunks(4).filter(|p| p[0] < 80).count()
}

#[test]
fn the_interface_goes_dark_and_back_and_the_sheet_stays_white() {
    let mut rig = Rig::new(Book::new());
    rig.frame();
    let (before, light) = (dark_pixels(&rig), rig.pixels.pixels_flipped());
    let to = |to: &str| Invoke::new("app.appearance", json!({"to": to}));
    rig.book.borrow_mut().queue(to("dark"));
    rig.frame();
    rig.frame();
    assert!(dark_pixels(&rig) > before + 50_000);
    let (x, y) = at(3.0, 5.0);
    let row = (y + MENU) as usize * SIZE.width as usize;
    let cell = 4 * (row + x as usize);
    assert_eq!(rig.pixels.pixels_flipped()[cell..cell + 3], [255; 3]);
    rig.book.borrow_mut().queue(to("light"));
    rig.frame();
    rig.frame();
    let now = rig.pixels.pixels_flipped();
    let w = SIZE.width as usize;
    let differ: Vec<_> = (0..now.len() / 4)
        .filter(|i| now[i * 4..i * 4 + 4] != light[i * 4..i * 4 + 4])
        .map(|i| (i % w, i / w))
        .collect();
    let x = differ.iter().map(|d| d.0);
    let y = differ.iter().map(|d| d.1);
    let span = (x.clone().min(), x.max(), y.clone().min(), y.max());
    assert!(differ.is_empty(), "{} differ, in {span:?}", differ.len());
}

#[test]
fn files_opened_and_saved_are_remembered_the_last_one_first() {
    let folder = std::env::temp_dir().join(format!("cellwell-recent-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let mut book = Book::new();
    for name in ["a.xlsx", "b.xlsx"] {
        book.write(&path(name), cellwell_core::files::Then::Nothing);
    }
    assert_eq!(book.recent, [path("b.xlsx"), path("a.xlsx")]);
    let open = |name: &str| Invoke::new("app.openRecent", json!({"path": path(name)}));
    book.invoke(open("a.xlsx"));
    assert_eq!(book.recent, [path("a.xlsx"), path("b.xlsx")]);
    // One that is gone says so and leaves the list.
    std::fs::remove_file(path("b.xlsx")).expect("the test's own file");
    let kept = book.settings();
    let mut book = Book::new();
    book.restore(&kept);
    book.invoke(open("b.xlsx"));
    assert!(book.message.is_some());
    assert_eq!(book.recent, [path("a.xlsx")]);
    book.invoke(Invoke::plain("app.clearRecent"));
    assert!(book.recent.is_empty());
    std::fs::remove_dir_all(&folder).expect("the test's own folder");
}

#[test]
fn settings_survive_a_run_and_a_damaged_part_costs_only_itself() {
    let mut book = Book::new();
    book.appearance = ThemePreference::Dark;
    book.recent = vec!["/x/y.xlsx".into()];
    book.session.prefs.enter_direction = "right".into();
    let mut next = Book::new();
    next.restore(&book.settings());
    assert_eq!(next.settings(), book.settings());
    next.restore(r#"{"appearance": 7, "recent": ["/z.csv", 4], "engine": "no"}"#);
    assert_eq!(next.appearance, ThemePreference::Dark);
    assert_eq!(next.recent, ["/z.csv"]);
    assert_eq!(next.session.prefs.enter_direction, "right");
    next.restore("not json at all");
    assert_eq!(next.recent, ["/z.csv"]);
}
