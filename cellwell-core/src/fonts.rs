//! The faces cells are drawn with. A workbook names fonts (usually Calibri or Aptos, which are
//! not free to ship), so each name maps to an installed face where one is known, else to Arial,
//! else to agg-gui's bundled Noto Sans. A missing bold or italic face is imitated by agg-gui.
//! Letters that a face lacks are taken from installed ones that have many scripts.

use std::path::PathBuf;
use std::sync::Arc;

use agg_gui::Font;
use agg_gui::text::measure_advance;
use gridcraft_engine::model::Font as CellFont;

/// Pixels per point at 96 dpi, the unit sheets measure columns and rows in.
pub const PX_PER_POINT: f64 = 96.0 / 72.0;

/// Regular, bold, italic and bold italic of one family.
struct Family {
    names: Vec<String>,
    faces: [Arc<Font>; 4],
}

pub struct FontBook {
    /// The first family is the default.
    families: Vec<Family>,
    ui: Arc<Font>,
    /// Faces with the letters of many scripts, each as itself and imitated bold, italic and both.
    wide: Vec<[Arc<Font>; 4]>,
    /// One with the signs of mathematics, where the system has it.
    maths: Option<Arc<Font>>,
}

/// Families looked for on the system: the names that ask for one, then its files.
const SYSTEM: &[(&[&str], [&str; 4])] = &[
    (
        &["arial", "helvetica", "liberation sans"],
        [
            "Arial.ttf",
            "Arial Bold.ttf",
            "Arial Italic.ttf",
            "Arial Bold Italic.ttf",
        ],
    ),
    (
        &["times new roman", "times", "cambria"],
        [
            "Times New Roman.ttf",
            "Times New Roman Bold.ttf",
            "Times New Roman Italic.ttf",
            "Times New Roman Bold Italic.ttf",
        ],
    ),
    (
        &["courier new", "consolas", "courier"],
        [
            "Courier New.ttf",
            "Courier New Bold.ttf",
            "Courier New Italic.ttf",
            "Courier New Bold Italic.ttf",
        ],
    ),
    (
        &["verdana", "tahoma"],
        [
            "Verdana.ttf",
            "Verdana Bold.ttf",
            "Verdana Italic.ttf",
            "Verdana Bold Italic.ttf",
        ],
    ),
    (
        &["georgia"],
        [
            "Georgia.ttf",
            "Georgia Bold.ttf",
            "Georgia Italic.ttf",
            "Georgia Bold Italic.ttf",
        ],
    ),
];

const MATHS: &[&str] = &["STIXTwoMath.otf", "seguisym.ttf", "Symbola.ttf"];

/// Faces for the letters the others lack: one with nearly all on macOS, several on Windows and
/// Linux. Only the first face of a collection is used.
const WIDE: &[&str] = &[
    "Arial Unicode.ttf",
    // Chinese, Korean and Japanese; the scripts of India; Thai, Lao and Khmer; signs.
    "msyh.ttc",
    "malgun.ttf",
    "YuGothM.ttc",
    "Nirmala.ttf",
    "Nirmala.ttc",
    "LeelawUI.ttf",
    "seguisym.ttf",
    "DejaVuSans.ttf",
    "NotoSansCJK-Regular.ttc",
    "DroidSansFallbackFull.ttf",
    "NotoSansDevanagari-Regular.ttf",
    "NotoSansThai-Regular.ttf",
];

/// A face as itself, and imitated bold, italic and both.
fn imitated(face: Font) -> [Arc<Font>; 4] {
    let faux = |italic, bold| Arc::new(face.variant_with_faux_style(italic, bold));
    [
        faux(false, false),
        faux(false, true),
        faux(true, false),
        faux(true, true),
    ]
}

fn system_folders() -> Vec<PathBuf> {
    [
        "/System/Library/Fonts/Supplemental",
        "/Library/Fonts",
        "C:\\Windows\\Fonts",
        "/usr/share/fonts/truetype/msttcorefonts",
        "/usr/share/fonts/truetype/dejavu",
        "/usr/share/fonts/truetype/droid",
        "/usr/share/fonts/truetype/noto",
        "/usr/share/fonts/opentype/noto",
    ]
    .iter()
    .map(PathBuf::from)
    .collect()
}

impl FontBook {
    /// Only the bundled face: the same on every machine, for tests.
    pub fn bundled() -> Self {
        Self::on(agg_gui::fonts::standard_ui_font())
    }

    /// One family, which the interface is written in too.
    fn on(regular: Font) -> Self {
        let faces = imitated(regular);
        Self {
            ui: Arc::clone(&faces[0]),
            families: vec![Family {
                names: vec![],
                faces,
            }],
            wide: Vec::new(),
            maths: None,
        }
    }

    /// The installed families this knows about, ahead of the bundled face.
    pub fn system() -> Self {
        use agg_gui::fonts::{FONT_AWESOME_4_7, NOTO_SANS_REGULAR, shortcut_symbols_font};
        let folders = system_folders();
        let read = |file: &str| {
            let bytes = folders
                .iter()
                .find_map(|f| std::fs::read(f.join(file)).ok())?;
            Font::from_bytes(bytes).ok()
        };
        // What every face falls back on, the last first. Arial is among them for what the
        // bundled face lacks: Hebrew and Arabic.
        let behind = |font: Font, rest: &Option<Arc<Font>>| match rest {
            Some(rest) => font.with_fallback(Arc::clone(rest)),
            None => font,
        };
        let mut rest = None;
        let mut wide = Vec::new();
        for font in ["Arial.ttf"]
            .iter()
            .chain(WIDE)
            .rev()
            .filter_map(|f| read(f))
        {
            let font = behind(font, &rest);
            rest = Some(Arc::new(font.variant_with_faux_style(false, false)));
            wide.insert(0, imitated(font));
        }
        let icons = Font::from_slice(FONT_AWESOME_4_7).expect("the bundled icons");
        let signs = Arc::new(behind(shortcut_symbols_font(), &rest));
        let rest = Arc::new(icons.with_fallback(signs));
        let bundled = Font::from_slice(NOTO_SANS_REGULAR).expect("the bundled face");
        let mut book = Self::on(bundled.with_fallback(Arc::clone(&rest)));
        book.wide = wide;
        let load = |file: &str| Some(Arc::new(read(file)?.with_fallback(Arc::clone(&rest))));
        let mut found = Vec::new();
        for (names, files) in SYSTEM {
            let [regular, bold, italic, both] = files.map(load);
            let Some(regular) = regular else { continue };
            let faux = |i, b| Arc::new(regular.variant_with_faux_style(i, b));
            found.push(Family {
                names: names.iter().map(|n| n.to_string()).collect(),
                faces: [
                    Arc::clone(&regular),
                    bold.unwrap_or_else(|| faux(false, true)),
                    italic.unwrap_or_else(|| faux(true, false)),
                    both.unwrap_or_else(|| faux(true, true)),
                ],
            });
        }
        book.maths = MATHS.iter().find_map(|file| read(file)).map(Arc::new);
        found.append(&mut book.families);
        book.families = found;
        book
    }

    /// The face to write a letter in when the one asked for lacks it and it is of a script whose
    /// letters join or change places: agg-gui falls back on others a letter at a time, which
    /// does for the rest. `slant` says whether it is bold, and italic.
    pub fn instead(&self, face: &Font, letter: char, slant: (bool, bool)) -> Option<Arc<Font>> {
        let has = |f: &Font| f.glyph_visual_rect(letter, 16.0).is_some();
        if !('\u{590}'..='\u{1cff}').contains(&letter) || has(face) {
            return None;
        }
        let at = usize::from(slant.0) + 2 * usize::from(slant.1);
        let faces = self.wide.iter().map(|w| &w[at]);
        faces.into_iter().find(|f| has(f)).map(Arc::clone)
    }

    /// The face that has a mathematical sign: the one asked for, if it does.
    pub fn with_sign<'a>(&'a self, face: &'a Arc<Font>, sign: char) -> Option<&'a Arc<Font>> {
        [Some(face), self.maths.as_ref(), Some(&self.ui)]
            .into_iter()
            .flatten()
            .find(|f| f.has_glyph(sign))
    }

    /// The face for the interface itself (headers, strips).
    pub fn ui(&self) -> Arc<Font> {
        Arc::clone(&self.ui)
    }

    /// The families that are drawn as themselves, by the names people know.
    pub fn names(&self) -> Vec<String> {
        let title = |name: &str| {
            let words = name.split(' ').map(|w| {
                let (first, rest) = w.split_at(w.len().min(1));
                first.to_uppercase() + rest
            });
            words.collect::<Vec<_>>().join(" ")
        };
        self.families
            .iter()
            .filter_map(|f| f.names.first())
            .map(|name| title(name))
            .collect()
    }

    /// The face a cell font is drawn with.
    pub fn face(&self, name: &str, bold: bool, italic: bool) -> &Arc<Font> {
        let name = name.to_ascii_lowercase();
        let family = self
            .families
            .iter()
            .find(|f| f.names.contains(&name))
            .unwrap_or(&self.families[0]);
        &family.faces[usize::from(bold) + 2 * usize::from(italic)]
    }

    /// Unzoomed width of `text` in a cell font, which the engine asks for when it fits columns.
    pub fn width(&self, text: &str, font: &CellFont) -> f64 {
        measure_advance(
            self.face(&font.name, font.bold, font.italic),
            text,
            f64::from(font.size) * PX_PER_POINT,
        )
    }
}
