//! The faces cells are drawn with. A workbook names fonts (usually Calibri or Aptos, which are
//! not free to ship), so each name maps to an installed face where one is known, else to Arial,
//! else to agg-gui's bundled Noto Sans. A missing bold or italic face is imitated by agg-gui.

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

fn system_folders() -> Vec<PathBuf> {
    [
        "/System/Library/Fonts/Supplemental",
        "/Library/Fonts",
        "C:\\Windows\\Fonts",
        "/usr/share/fonts/truetype/msttcorefonts",
    ]
    .iter()
    .map(PathBuf::from)
    .collect()
}

impl FontBook {
    /// Only the bundled face: the same on every machine, for tests.
    pub fn bundled() -> Self {
        let regular = agg_gui::fonts::standard_ui_font();
        let faces = [
            Arc::new(regular.variant_with_faux_style(false, false)),
            Arc::new(regular.variant_with_faux_style(false, true)),
            Arc::new(regular.variant_with_faux_style(true, false)),
            Arc::new(regular.variant_with_faux_style(true, true)),
        ];
        Self {
            families: vec![Family {
                names: vec![],
                faces,
            }],
            ui: Arc::new(regular),
            maths: None,
        }
    }

    /// The installed families this knows about, ahead of the bundled face.
    pub fn system() -> Self {
        let mut book = Self::bundled();
        let folders = system_folders();
        let load = |file: &str| {
            let bytes = folders
                .iter()
                .find_map(|f| std::fs::read(f.join(file)).ok())?;
            let font = Font::from_bytes(bytes).ok()?;
            Some(Arc::new(agg_gui::fonts::with_standard_fallbacks(font)))
        };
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
        book.maths = MATHS.iter().find_map(|file| {
            let bytes = folders
                .iter()
                .find_map(|f| std::fs::read(f.join(file)).ok())?;
            Font::from_bytes(bytes).ok().map(Arc::new)
        });
        found.append(&mut book.families);
        book.families = found;
        book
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
