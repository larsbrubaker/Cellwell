//! How each command is reached. One that is missing here cannot be reached yet, and the coverage
//! report says so.

use super::Reach::{self, Ask, Choices, Direct, Run, Show};
use super::{forms_analysis as analysis, forms_data as form, forms_home as home};
use crate::dialogs::manager::Things;

/// Text and fill colours offered until the ribbon has its palette.
macro_rules! colors {
    ($none:literal, $none_value:literal) => {
        Choices(&[
            ($none, concat!(r#"{"color":""#, $none_value, r#""}"#)),
            ("Black", r##"{"color":"#000000"}"##),
            ("White", r##"{"color":"#FFFFFF"}"##),
            ("Dark Red", r##"{"color":"#C00000"}"##),
            ("Red", r##"{"color":"#FF0000"}"##),
            ("Orange", r##"{"color":"#FFC000"}"##),
            ("Yellow", r##"{"color":"#FFFF00"}"##),
            ("Light Green", r##"{"color":"#92D050"}"##),
            ("Green", r##"{"color":"#00B050"}"##),
            ("Light Blue", r##"{"color":"#00B0F0"}"##),
            ("Blue", r##"{"color":"#0070C0"}"##),
            ("Purple", r##"{"color":"#7030A0"}"##),
        ])
    };
}

const NUMBER_FORMATS: Reach = Choices(&[
    ("General", r#"{"format":"General"}"#),
    ("Number", r#"{"format":"Number"}"#),
    ("Currency", r#"{"format":"Currency"}"#),
    ("Accounting", r#"{"format":"Accounting"}"#),
    ("Short Date", r#"{"format":"Short Date"}"#),
    ("Long Date", r#"{"format":"Long Date"}"#),
    ("Time", r#"{"format":"Time"}"#),
    ("Percentage", r#"{"format":"Percentage"}"#),
    ("Fraction", r#"{"format":"Fraction"}"#),
    ("Scientific", r#"{"format":"Scientific"}"#),
    ("Text", r#"{"format":"Text"}"#),
]);

const BORDERS: Reach = Choices(&[
    ("Bottom Border", r#"{"preset":"bottom"}"#),
    ("Top Border", r#"{"preset":"top"}"#),
    ("Left Border", r#"{"preset":"left"}"#),
    ("Right Border", r#"{"preset":"right"}"#),
    ("No Border", r#"{"preset":"none"}"#),
    ("All Borders", r#"{"preset":"all"}"#),
    ("Outside Borders", r#"{"preset":"outside"}"#),
    ("Thick Outside Borders", r#"{"preset":"thickOutside"}"#),
    ("Bottom Double Border", r#"{"preset":"doubleBottom"}"#),
    ("Thick Bottom Border", r#"{"preset":"thickBottom"}"#),
    ("Top and Bottom Border", r#"{"preset":"topBottom"}"#),
]);

const CELL_STYLES: Reach = Choices(&[
    ("Normal", r#"{"name":"Normal"}"#),
    ("Good", r#"{"name":"Good"}"#),
    ("Bad", r#"{"name":"Bad"}"#),
    ("Neutral", r#"{"name":"Neutral"}"#),
    ("Title", r#"{"name":"Title"}"#),
    ("Heading 1", r#"{"name":"Heading 1"}"#),
    ("Heading 2", r#"{"name":"Heading 2"}"#),
    ("Total", r#"{"name":"Total"}"#),
    ("Accent1", r#"{"name":"Accent1"}"#),
    ("Accent2", r#"{"name":"Accent2"}"#),
]);

const CONDITIONAL: Reach = Choices(&[
    ("New Rule\u{2026}", r#"{"new":true}"#),
    (
        "Duplicate Values",
        r#"{"rule":{"type":"duplicate","preset":"lightRedFillDarkRedText"}}"#,
    ),
    (
        "Top 10 Items",
        r#"{"rule":{"type":"top10","rank":10,"preset":"greenFill"}}"#,
    ),
    (
        "Bottom 10 Items",
        r#"{"rule":{"type":"top10","rank":10,"bottom":true,"preset":"lightRedFill"}}"#,
    ),
    (
        "Above Average",
        r#"{"rule":{"type":"aboveAverage","preset":"greenFill"}}"#,
    ),
    (
        "Below Average",
        r#"{"rule":{"type":"aboveAverage","below":true,"preset":"lightRedFill"}}"#,
    ),
    ("Data Bars", r#"{"rule":{"type":"dataBar"}}"#),
    ("Color Scale", r#"{"rule":{"type":"colorScale"}}"#),
    ("Icon Set", r#"{"rule":{"type":"iconSet"}}"#),
]);

const TABLE_STYLES: Reach = Choices(&[
    ("Light 1", r#"{"style":"TableStyleLight1"}"#),
    ("Light 9", r#"{"style":"TableStyleLight9"}"#),
    ("Medium 2", r#"{"style":"TableStyleMedium2"}"#),
    ("Medium 3", r#"{"style":"TableStyleMedium3"}"#),
    ("Medium 4", r#"{"style":"TableStyleMedium4"}"#),
    ("Medium 7", r#"{"style":"TableStyleMedium7"}"#),
    ("Medium 9", r#"{"style":"TableStyleMedium9"}"#),
    ("Dark 1", r#"{"style":"TableStyleDark1"}"#),
]);

const AUTO_SUM: Reach = Choices(&[
    ("Sum", r#"{"function":"SUM"}"#),
    ("Average", r#"{"function":"AVERAGE"}"#),
    ("Count Numbers", r#"{"function":"COUNT"}"#),
    ("Max", r#"{"function":"MAX"}"#),
    ("Min", r#"{"function":"MIN"}"#),
]);

/// How a person reaches a command; `None` when Cellwell cannot do it yet.
pub fn reach(id: &str) -> Option<Reach> {
    Some(match id {
        // Working in the grid and its strips.
        "cell.set" | "range.setValues" => Direct("typing in a cell"),
        "selection.set" => Direct("clicking and dragging"),
        "data.showLevels" => Direct("the numbered buttons beside the headers"),
        "data.validationList" => Direct("the button beside a cell with a list"),
        "data.filterBy" => Ask(&super::forms_filter::FILTER),
        "selection.move" => Direct("the arrow keys"),
        "selection.next" => Direct("Enter and Tab in a selection"),
        "edit.autoFill" => Direct("dragging the fill handle"),
        "range.move" => Direct("dragging the selection's border"),
        "sheet.activate" => Direct("the sheet tabs"),
        "selection.stats" => Direct("the status bar"),
        "app.commands" => Direct("the menus"),

        // Files. These are carried out by `files`, which asks for a file where one is needed.
        "file.new" | "file.open" | "file.save" | "file.saveAs" | "file.close"
        | "file.exportCsv" | "file.exportHtml" | "file.exportPdf" => Run,
        "file.properties" => Ask(&form::PROPERTIES),

        // Editing.
        "edit.undo"
        | "edit.redo"
        | "edit.selectAll"
        | "edit.copy"
        | "edit.cut"
        | "edit.paste"
        | "edit.copyMarkdown"
        | "edit.clearClipboard"
        | "edit.clearAll"
        | "edit.clearFormats"
        | "edit.clearContents"
        | "edit.clearComments"
        | "edit.clearHyperlinks"
        | "edit.fillDown"
        | "edit.fillRight"
        | "edit.fillUp"
        | "edit.fillLeft"
        | "edit.flashFill"
        | "data.flashFill"
        | "edit.beginEdit"
        | "selection.nextCorner"
        | "selection.currentRegion"
        | "selection.row"
        | "selection.column" => Run,
        "edit.pasteSpecial" => Ask(&home::PASTE_SPECIAL),
        "edit.fillSeries" => Ask(&home::SERIES),
        "edit.goTo" => Ask(&home::GO_TO),
        "edit.goToSpecial" => Ask(&home::GO_TO_SPECIAL),
        "edit.find" => Ask(&home::FIND),
        "edit.replace" => Ask(&home::REPLACE),

        // Home.
        "home.bold"
        | "home.italic"
        | "home.underline"
        | "home.doubleUnderline"
        | "home.strikethrough"
        | "home.superscript"
        | "home.subscript"
        | "home.increaseFontSize"
        | "home.decreaseFontSize"
        | "home.alignLeft"
        | "home.alignCenter"
        | "home.alignRight"
        | "home.justify"
        | "home.alignTop"
        | "home.alignMiddle"
        | "home.alignBottom"
        | "home.wrapText"
        | "home.shrinkToFit"
        | "home.increaseIndent"
        | "home.decreaseIndent"
        | "home.mergeCenter"
        | "home.mergeAcross"
        | "home.mergeCells"
        | "home.unmergeCells"
        | "home.accounting"
        | "home.percent"
        | "home.comma"
        | "home.increaseDecimal"
        | "home.decreaseDecimal"
        | "home.autofitRowHeight"
        | "home.autofitColumnWidth"
        | "home.hideRows"
        | "home.hideColumns"
        | "home.unhideRows"
        | "home.unhideColumns"
        | "home.lockCell"
        | "home.insertRows"
        | "home.insertColumns"
        | "home.deleteRows"
        | "home.deleteColumns"
        | "home.insertCopiedCells"
        | "home.insertSheet"
        | "home.deleteSheet" => Run,
        "home.fontColor" => colors!("Automatic", "auto"),
        "home.fillColor" => colors!("No Fill", "none"),
        "home.borders" => BORDERS,
        "home.numberFormat" => NUMBER_FORMATS,
        "home.cellStyle" => CELL_STYLES,
        "home.conditionalFormat" => CONDITIONAL,
        "home.clearRules" => Choices(&[
            ("From Selected Cells", "{}"),
            ("From the Whole Sheet", r#"{"sheet":true}"#),
        ]),
        "home.formatAsTable" => TABLE_STYLES,
        "home.newCellStyle" => Ask(&home::NEW_STYLE),
        "home.formatCells" => Ask(&home::FORMAT_CELLS),
        "home.orientation" => Ask(&home::ORIENTATION),
        "home.rowHeight" => Ask(&home::ROW_HEIGHT),
        "home.columnWidth" => Ask(&home::COLUMN_WIDTH),
        "home.defaultWidth" => Ask(&home::DEFAULT_WIDTH),
        "home.insertCells" => Ask(&home::INSERT_CELLS),
        "home.deleteCells" => Ask(&home::DELETE_CELLS),

        // Sheets.
        "sheet.hide" | "sheet.next" | "sheet.previous" => Run,
        "sheet.rename" => Ask(&home::RENAME_SHEET),
        "sheet.move" => Ask(&home::MOVE_SHEET),
        "sheet.unhide" => Ask(&home::UNHIDE_SHEET),
        "sheet.tabColor" => colors!("No Color", "none"),

        // Insert.
        "insert.table" | "insert.checkbox" => Run,
        "insert.link" => Ask(&form::LINK),
        "insert.symbol" => Ask(&form::SYMBOL),

        // Tables.
        "table.totalRow"
        | "table.bandedRows"
        | "table.bandedColumns"
        | "table.headerRow"
        | "table.firstColumn"
        | "table.lastColumn"
        | "table.convertToRange"
        | "table.removeDuplicates" => Run,
        "table.style" => TABLE_STYLES,
        "table.rename" => Ask(&form::TABLE_NAME),
        "table.totalFunction" => Ask(&form::TOTAL),
        "table.resize" => Ask(&form::TABLE_RANGE),

        // Data.
        "data.sortAscending"
        | "data.sortDescending"
        | "data.filter"
        | "data.clearFilter"
        | "data.reapply"
        | "data.group"
        | "data.ungroup"
        | "data.hideDetail"
        | "data.showDetail" => Run,
        "data.sort" => Ask(&form::SORT),
        "data.removeDuplicates" => Ask(&form::REMOVE_DUPLICATES),
        "data.textToColumns" => Ask(&form::TEXT_TO_COLUMNS),
        "data.validation" => Ask(&form::VALIDATION),
        "data.circleInvalid" => Show("Invalid Data"),
        "data.outlineSettings" => Ask(&form::OUTLINE),
        "data.subtotal" => Ask(&form::SUBTOTAL),
        "data.fromTableRange" => Run,
        "data.solver" => Ask(&analysis::SOLVER),
        "data.solverReset" => Run,
        "data.forecastSheet" => Ask(&analysis::FORECAST),
        "data.analysisToolPak" => Ask(&analysis::TOOLS),
        "data.consolidate" => Ask(&form::CONSOLIDATE),
        "data.advancedFilter" => Ask(&form::ADVANCED_FILTER),
        "data.goalSeek" => Ask(&form::GOAL_SEEK),
        "data.dataTable" => Ask(&form::DATA_TABLE),
        "data.scenarioManager" => Show("Scenarios"),
        "data.scenarioAdd" => Ask(&form::ADD_SCENARIO),
        "data.scenarioShow" => Ask(&form::SHOW_SCENARIO),
        "data.scenarioDelete" => Ask(&form::DELETE_SCENARIO),
        "data.scenarioSummary" => Ask(&form::SCENARIO_SUMMARY),

        // Formulas.
        "formulas.calculateNow"
        | "formulas.calculateSheet"
        | "formulas.showFormulas"
        | "formulas.insertFunction"
        | "edit.formatPainter"
        | "formulas.selectPrecedents"
        | "formulas.selectDependents"
        | "formulas.convertToNumber" => Run,
        "formulas.autoSum" => AUTO_SUM,
        "formulas.defineName" => Ask(&form::DEFINE_NAME),
        "formulas.deleteName" => Ask(&form::DELETE_NAME),
        "formulas.nameManager" | "formulas.pasteName" | "formulas.useInFormula" => {
            Reach::Manage(Things::Names)
        }
        "home.manageRules" => Reach::Manage(Things::Rules),
        "formulas.recentlyUsed" => Reach::Functions(crate::dialogs::functions::RECENT),
        "formulas.financial" => Reach::Functions("Financial"),
        "formulas.logical" => Reach::Functions("Logical"),
        "formulas.text" => Reach::Functions("Text"),
        "formulas.dateTime" => Reach::Functions("Date & Time"),
        "formulas.lookupReference" => Reach::Functions("Lookup & Reference"),
        "formulas.mathTrig" => Reach::Functions("Math & Trig"),
        "formulas.moreFunctions" => Reach::Functions(""),
        "formulas.functions" => Direct("Insert Function"),
        "formulas.tracePrecedents"
        | "formulas.traceDependents"
        | "formulas.traceError"
        | "formulas.removeArrows" => Run,
        "formulas.createFromSelection" => Ask(&form::NAMES_FROM_SELECTION),
        "formulas.errorChecking" => Show("Error Checking"),
        "formulas.evaluateFormula" => Show("Evaluate Formula"),
        "formulas.calculationOptions" => Ask(&form::CALCULATION),

        // Review.
        "review.newNote" => Ask(&form::NOTE),
        "review.newComment" => Ask(&form::COMMENT),
        "review.replyComment" => Ask(&form::REPLY),
        "review.deleteComment"
        | "review.previousComment"
        | "review.nextComment"
        | "review.convertToComments" => Run,
        "review.protectSheet" => Ask(&form::PROTECT_SHEET),
        "review.unprotectSheet" => Ask(&form::UNPROTECT_SHEET),
        "review.protectWorkbook" => Ask(&form::PROTECT_WORKBOOK),
        "review.workbookStatistics" => Show("Workbook Statistics"),
        "review.checkAccessibility" => Show("Accessibility"),
        "review.spelling" => Show("Spelling"),

        // View.
        "view.freezePanes"
        | "view.freezeTopRow"
        | "view.freezeFirstColumn"
        | "view.unfreezePanes"
        | "view.gridlines"
        | "view.headings"
        | "view.showOutlineSymbols"
        | "view.zoomToSelection"
        | "view.showZeros"
        | "view.zoom100" => Run,
        "view.zoom" => Ask(&form::ZOOM),

        // Page layout: kept in the file and used by the PDF export.
        "pageLayout.printGridlines" | "pageLayout.printHeadings" | "pageLayout.printArea" => Run,
        "pageLayout.pageSetup" => Ask(&form::PAGE_SETUP),
        "pageLayout.orientation" => Choices(&[
            ("Portrait", r#"{"orientation":"portrait"}"#),
            ("Landscape", r#"{"orientation":"landscape"}"#),
        ]),
        "pageLayout.size" => Choices(&[
            ("Letter", r#"{"paper":"Letter"}"#),
            ("Legal", r#"{"paper":"Legal"}"#),
            ("Tabloid", r#"{"paper":"Tabloid"}"#),
            ("A3", r#"{"paper":"A3"}"#),
            ("A4", r#"{"paper":"A4"}"#),
            ("A5", r#"{"paper":"A5"}"#),
        ]),
        "pageLayout.margins" => Choices(&[
            ("Normal", r#"{"preset":"normal"}"#),
            ("Wide", r#"{"preset":"wide"}"#),
            ("Narrow", r#"{"preset":"narrow"}"#),
        ]),
        "pageLayout.breaks" => Choices(&[
            ("Insert Page Break", r#"{"insert":true}"#),
            ("Remove Page Break", r#"{"remove":true}"#),
            ("Reset All Page Breaks", r#"{"reset":true}"#),
        ]),
        "pageLayout.themeColors" => Choices(&[
            ("Craft", r#"{"name":"Craft"}"#),
            ("Slate", r#"{"name":"Slate"}"#),
            ("Meadow", r#"{"name":"Meadow"}"#),
            ("Ember", r#"{"name":"Ember"}"#),
            ("Ocean", r#"{"name":"Ocean"}"#),
            ("Orchid", r#"{"name":"Orchid"}"#),
            ("Graphite", r#"{"name":"Graphite"}"#),
        ]),
        "pageLayout.themeFonts" => Ask(&form::THEME_FONTS),
        "pageLayout.scaleToFit" => Ask(&form::SCALE_TO_FIT),
        "pageLayout.headerFooter" => Ask(&form::HEADER_FOOTER),
        "pageLayout.printTitles" => Ask(&form::PRINT_TITLES),
        "pageLayout.theme" => Choices(&[
            ("Craft", r#"{"name":"Craft"}"#),
            ("Slate", r#"{"name":"Slate"}"#),
            ("Meadow", r#"{"name":"Meadow"}"#),
            ("Ember", r#"{"name":"Ember"}"#),
            ("Ocean", r#"{"name":"Ocean"}"#),
            ("Orchid", r#"{"name":"Orchid"}"#),
            ("Graphite", r#"{"name":"Graphite"}"#),
        ]),
        _ => return None,
    })
}
