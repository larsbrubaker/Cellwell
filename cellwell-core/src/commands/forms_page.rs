//! The dialogs about pages: paper, margins and scale, headers and footers, repeated titles. Each
//! opens on what the sheet has and sends only what was changed.

use gridcraft_engine::model::{Orientation, PrintSettings};
use serde_json::{Value as Json, json};

use super::forms::{Form, Kind, PLAIN, field};
use super::forms_home::{CHECK, NUMBER};

const LINE: Kind = Kind::Line;

/// The rows and columns printed on every page, as 1:2 and A:A.
fn titles(print: &PrintSettings) -> (Option<String>, Option<String>) {
    let col = crate::geometry::col_name;
    (
        print
            .title_rows
            .map(|(a, b)| format!("{}:{}", a + 1, b + 1)),
        print
            .title_cols
            .map(|(a, b)| format!("{}:{}", col(a), col(b))),
    )
}

/// Hundredths of an inch: a stored 0.7 is 0.699999988 when it is written out.
fn inches(v: f32) -> f64 {
    (f64::from(v) * 100.0).round() / 100.0
}

pub static PAGE_SETUP: Form = Form {
    title: "Page Setup",
    command: "pageLayout.pageSetup",
    fields: &[
        field(
            "orientation",
            "Orientation",
            Kind::Choice(&[("Portrait", "portrait"), ("Landscape", "landscape")]),
        ),
        field(
            "paper",
            "Paper size",
            Kind::Usual(&[
                ("Letter", "Letter"),
                ("Legal", "Legal"),
                ("Tabloid", "Tabloid"),
                ("A3", "A3"),
                ("A4", "A4"),
                ("A5", "A5"),
            ]),
        ),
        field("scale", "Scale, percent", NUMBER),
        field("fitWidth", "Fit to pages wide (0 is any number)", NUMBER),
        field("fitHeight", "Fit to pages tall (0 is any number)", NUMBER),
        field("margins.left", "Left margin, inches", NUMBER),
        field("margins.right", "Right", NUMBER),
        field("margins.top", "Top", NUMBER),
        field("margins.bottom", "Bottom", NUMBER),
        field("margins.header", "Paper's edge to header", NUMBER),
        field("margins.footer", "Paper's edge to footer", NUMBER),
        field("centerH", "Center between the sides", CHECK),
        field("centerV", "Center between top and bottom", CHECK),
        field("titleRows", "Rows on every page, as 1:2", LINE),
        field("titleCols", "Columns on every page, as A:A", LINE),
        field("gridlines", "Print gridlines", CHECK),
        field("headings", "Print row and column names", CHECK),
    ],
    pages: &[("Paper", 5), ("Margins", 8), ("Sheet", 4)],
    initial: |book| {
        let Some(print) = book.sheet().map(|s| &s.print) else {
            return Json::Null;
        };
        let (rows, cols) = titles(print);
        let [left, right, top, bottom, header, footer] = print.margins.map(inches);
        json!({
            "orientation": match print.orientation {
                Orientation::Portrait => "portrait",
                Orientation::Landscape => "landscape",
            },
            "paper": print.paper,
            "scale": print.scale,
            "fitWidth": print.fit_to.map(|f| f.0),
            "fitHeight": print.fit_to.map(|f| f.1),
            "margins": {
                "left": left, "right": right, "top": top, "bottom": bottom,
                "header": header, "footer": footer,
            },
            "centerH": print.center_h, "centerV": print.center_v,
            "titleRows": rows, "titleCols": cols,
            "gridlines": print.gridlines, "headings": print.headings,
        })
    },
    run: Some(|book, mut params| {
        // Fitted one way for the first time, the engine would also make it one page the other way.
        let fitted = book.sheet().is_some_and(|s| s.print.fit_to.is_some());
        for (one, other) in [("fitWidth", "fitHeight"), ("fitHeight", "fitWidth")] {
            if !fitted && params.get(one).is_some() && params.get(other).is_none() {
                params[other] = json!(0);
            }
        }
        book.ask("pageLayout.pageSetup", params)
    }),
    changed_only: true,
    ..PLAIN
};

pub static SCALE_TO_FIT: Form = Form {
    title: "Scale to Fit",
    command: "pageLayout.scaleToFit",
    fields: &[
        field("width", "Pages wide", NUMBER),
        field("height", "Pages tall", NUMBER),
        field("scale", "Scale, percent", NUMBER),
    ],
    initial: |book| {
        let Some(print) = book.sheet().map(|s| &s.print) else {
            return Json::Null;
        };
        let (width, height) = (print.fit_to.map(|f| f.0), print.fit_to.map(|f| f.1));
        json!({"width": width, "height": height, "scale": print.scale})
    },
    ..PLAIN
};

pub static HEADER_FOOTER: Form = Form {
    title: "Header & Footer",
    command: "pageLayout.headerFooter",
    note: "&L, &C and &R begin the left, center and right parts. &P is the page, &N the number \
           of pages, &D the date, &F the file and &A the sheet.",
    fields: &[
        field("header", "Header", LINE),
        field("footer", "Footer", LINE),
        field("differentFirst", "The first page has its own", CHECK),
        field("firstHeader", "First page's header", LINE),
        field("firstFooter", "First page's footer", LINE),
        field("differentOddEven", "Even pages have their own", CHECK),
        field("evenHeader", "Even pages' header", LINE),
        field("evenFooter", "Even pages' footer", LINE),
        field("scaleWithDoc", "As large as the sheet is printed", CHECK),
        field("alignWithMargins", "In line with the margins", CHECK),
    ],
    initial: |book| {
        let Some(print) = book.sheet().map(|s| &s.print) else {
            return Json::Null;
        };
        json!({
            "header": print.header, "footer": print.footer,
            "differentFirst": print.different_first,
            "firstHeader": print.first_header, "firstFooter": print.first_footer,
            "differentOddEven": print.different_odd_even,
            "evenHeader": print.even_header, "evenFooter": print.even_footer,
            "scaleWithDoc": print.hf_scale_with_doc,
            "alignWithMargins": print.hf_align_with_margins,
        })
    },
    changed_only: true,
    ..PLAIN
};

pub static PRINT_TITLES: Form = Form {
    title: "Print Titles",
    command: "pageLayout.printTitles",
    fields: &[
        field("rows", "Rows to repeat at top, as 1:2", LINE),
        field("cols", "Columns to repeat at left, as A:A", LINE),
    ],
    initial: |book| {
        let Some(print) = book.sheet().map(|s| &s.print) else {
            return Json::Null;
        };
        let (rows, cols) = titles(print);
        json!({"rows": rows, "cols": cols})
    },
    changed_only: true,
    ..PLAIN
};
