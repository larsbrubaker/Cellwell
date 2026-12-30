//! How each command is reached. One that is missing here cannot be reached yet, and the coverage
//! report says so.

use super::Reach::{self, Ask, Choices, Direct, Run, Show};
use super::{
    forms_analysis as analysis, forms_data as form, forms_home as home, forms_lists as lists,
    forms_objects as objects, forms_page as page, forms_pivot as pivot,
};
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

const CHARTS: Reach = Choices(&[
    ("Column", r##"{"type":"column"}"##),
    (
        "Stacked Column",
        r##"{"type":"column","subtype":"stacked"}"##,
    ),
    (
        "100% Stacked Column",
        r##"{"type":"column","subtype":"stacked100"}"##,
    ),
    ("Bar", r##"{"type":"bar"}"##),
    ("Stacked Bar", r##"{"type":"bar","subtype":"stacked"}"##),
    ("Line", r##"{"type":"line"}"##),
    (
        "Line with Markers",
        r##"{"type":"line","subtype":"markers"}"##,
    ),
    ("Pie", r##"{"type":"pie"}"##),
    ("Doughnut", r##"{"type":"doughnut"}"##),
    ("Area", r##"{"type":"area"}"##),
    ("Stacked Area", r##"{"type":"area","subtype":"stacked"}"##),
    ("Scatter", r##"{"type":"scatter"}"##),
    ("Bubble", r##"{"type":"bubble"}"##),
    ("Radar", r##"{"type":"radar"}"##),
    ("Column and Line", r##"{"type":"combo"}"##),
    ("Histogram", r##"{"type":"histogram"}"##),
    ("Pareto", r##"{"type":"pareto"}"##),
    ("Waterfall", r##"{"type":"waterfall"}"##),
    ("Funnel", r##"{"type":"funnel"}"##),
    ("Treemap", r##"{"type":"treemap"}"##),
    ("Sunburst", r##"{"type":"sunburst"}"##),
    ("Box and Whisker", r##"{"type":"boxWhisker"}"##),
    ("Stock", r##"{"type":"stock"}"##),
]);

/// How a person reaches a command; `None` when Cellwell cannot do it yet.
pub fn reach(id: &str) -> Option<Reach> {
    Some(match id {
        // Working in the grid and its strips.
        "cell.set" | "range.setValues" => Direct("typing in a cell"),
        "selection.set" => Direct("clicking and dragging"),
        "data.showLevels" => Direct("the numbered buttons beside the headers"),
        "macro.check" | "macro.debug" => Direct("the steps of a macro, from Macros"),
        "data.validationList" => Direct("the button beside a cell with a list"),
        "data.filterBy" => Ask(&super::forms_filter::FILTER),
        "selection.move" => Direct("the arrow keys"),
        "selection.next" => Direct("Enter and Tab in a selection"),
        "edit.autoFill" => Direct("dragging the fill handle"),
        "range.move" => Direct("dragging the selection's border"),
        "sheet.moveColumns" => Direct("dragging the border of whole columns with Shift"),
        "sheet.activate" => Direct("the sheet tabs"),
        "selection.stats" => Direct("the status bar"),
        "app.commands" => Direct("the menus"),

        // Files. These are carried out by `files`, which asks for a file where one is needed.
        "file.new" | "file.open" | "file.save" | "file.saveAs" | "file.close"
        | "file.exportCsv" | "file.exportHtml" | "file.exportPdf" | "file.print"
        | "file.printPreview" => Run,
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
        "home.orientation" => Choices(&[
            ("Level", r#"{"angle":0}"#),
            ("Rising", r#"{"angle":"counterclockwise"}"#),
            ("Falling", r#"{"angle":"clockwise"}"#),
            ("One Letter Below Another", r#"{"angle":"vertical"}"#),
            ("Turned to Read Upwards", r#"{"angle":"up"}"#),
            ("Turned to Read Downwards", r#"{"angle":"down"}"#),
        ]),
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
        "data.solverReport" => Ask(&analysis::SOLVER_REPORT),
        "data.solverSaveModel" => Ask(&analysis::SOLVER_SAVE),
        "data.solverLoadModel" => Ask(&analysis::SOLVER_LOAD),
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
        | "review.showNote"
        | "review.showAllNotes"
        | "link.open"
        | "review.convertToComments" => Run,
        "review.resolveComment" => Choices(&[
            ("Resolved", r#"{"resolved":true}"#),
            ("Open Again", r#"{"resolved":false}"#),
        ]),
        "review.showComments" => Reach::Manage(Things::Comments),
        "review.protectSheet" => Ask(&form::PROTECT_SHEET),
        "review.unprotectSheet" => Ask(&form::UNPROTECT_SHEET),
        "review.protectWorkbook" => Ask(&form::PROTECT_WORKBOOK),
        "review.workbookStatistics" => Show("Workbook Statistics"),
        "review.checkAccessibility" => Show("Accessibility"),
        "review.spelling" => Reach::Manage(Things::Misspelled),
        "review.changeSpelling" | "review.addToDictionary" => {
            Direct("the list of misspelled words")
        }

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

        // Charts, pictures and shapes.
        "insert.chart" | "chart.changeType" => CHARTS,
        "insert.recommendedCharts"
        | "chart.switchRowColumn"
        | "chart.delete"
        | "insert.textBox" => Run,
        "insert.chartRecommendations" => Direct("Recommended Charts"),
        "insert.picture" | "data.fromTextCsv" => Run,
        "insert.slicer" | "table.insertSlicer" => Ask(&objects::SLICER),
        "slicer.clear" => Run,
        "slicer.selectAll" => Direct("Clear Slicer Filter, which is the same"),
        "slicer.delete" => Direct("the Delete key, as for any object"),
        "wordArt.set" => Choices(&[
            ("Classic", r##"{"style":"Classic"}"##),
            ("Midnight", r##"{"style":"Midnight"}"##),
            ("Sunrise", r##"{"style":"Sunrise"}"##),
            ("Lagoon", r##"{"style":"Lagoon"}"##),
            ("Ember", r##"{"style":"Ember"}"##),
            ("Mint Outline", r##"{"style":"Mint Outline"}"##),
            ("Ink Stamp", r##"{"style":"Ink Stamp"}"##),
            ("Orchid", r##"{"style":"Orchid"}"##),
            ("Graphite", r##"{"style":"Graphite"}"##),
            ("Lime Pop", r##"{"style":"Lime Pop"}"##),
        ]),
        "analysis.addTotal" => Choices(&[
            ("Sum Below", r##"{"function":"sum","direction":"columns"}"##),
            (
                "Average Below",
                r##"{"function":"average","direction":"columns"}"##,
            ),
            (
                "Count Below",
                r##"{"function":"count","direction":"columns"}"##,
            ),
            (
                "Share of Total, at the Right",
                r##"{"function":"percentTotal","direction":"columns"}"##,
            ),
            (
                "Running Total, at the Right",
                r##"{"function":"runningTotal","direction":"columns"}"##,
            ),
            (
                "Sum at the Right",
                r##"{"function":"sum","direction":"rows"}"##,
            ),
            (
                "Average at the Right",
                r##"{"function":"average","direction":"rows"}"##,
            ),
            (
                "Count at the Right",
                r##"{"function":"count","direction":"rows"}"##,
            ),
            (
                "Share of Total Below",
                r##"{"function":"percentTotal","direction":"rows"}"##,
            ),
            (
                "Running Total Below",
                r##"{"function":"runningTotal","direction":"rows"}"##,
            ),
        ]),
        "analysis.addSparklines" => Choices(&[
            (
                "Lines at the Right",
                r##"{"type":"line","direction":"rows"}"##,
            ),
            (
                "Columns at the Right",
                r##"{"type":"column","direction":"rows"}"##,
            ),
            (
                "Wins and Losses at the Right",
                r##"{"type":"winLoss","direction":"rows"}"##,
            ),
            ("Lines Below", r##"{"type":"line","direction":"columns"}"##),
            (
                "Columns Below",
                r##"{"type":"column","direction":"columns"}"##,
            ),
            (
                "Wins and Losses Below",
                r##"{"type":"winLoss","direction":"columns"}"##,
            ),
        ]),
        "insert.button" => Ask(&objects::BUTTON),
        "insert.slider" => Ask(&objects::SLIDER),
        "insert.spinButton" => Ask(&objects::SPIN),
        "insert.equation" => Ask(&objects::EQUATION),
        "equation.edit" => Ask(&objects::EDIT_EQUATION),
        "control.format" => Ask(&objects::FORMAT_CONTROL),
        "control.assign" => Ask(&objects::ASSIGN),
        "control.press" | "control.setValue" => Direct("pressing it on the sheet"),
        "slicer.toggle" => Direct("pressing its values"),
        "insert.sparkline" => Ask(&objects::SPARKLINE),
        "insert.shape" => Choices(&[
            ("Rectangle", r##"{"kind":"rectangle"}"##),
            ("Rounded Rectangle", r##"{"kind":"roundedRectangle"}"##),
            ("Ellipse", r##"{"kind":"ellipse"}"##),
            ("Triangle", r##"{"kind":"triangle"}"##),
            ("Line", r##"{"kind":"line"}"##),
            ("Arrow", r##"{"kind":"arrow"}"##),
        ]),
        "insert.wordArt" => Choices(&[
            ("Classic", r##"{"style":"Classic","text":"Your text"}"##),
            ("Midnight", r##"{"style":"Midnight","text":"Your text"}"##),
            ("Sunrise", r##"{"style":"Sunrise","text":"Your text"}"##),
            ("Lagoon", r##"{"style":"Lagoon","text":"Your text"}"##),
            ("Ember", r##"{"style":"Ember","text":"Your text"}"##),
            (
                "Mint Outline",
                r##"{"style":"Mint Outline","text":"Your text"}"##,
            ),
            ("Ink Stamp", r##"{"style":"Ink Stamp","text":"Your text"}"##),
            ("Orchid", r##"{"style":"Orchid","text":"Your text"}"##),
            ("Graphite", r##"{"style":"Graphite","text":"Your text"}"##),
            ("Lime Pop", r##"{"style":"Lime Pop","text":"Your text"}"##),
        ]),
        "chart.set" => Ask(&objects::CHART),
        "chart.selectData" => Ask(&objects::CHART_DATA),
        "chart.setValuesRange" | "chart.setScatterSeriesX" => Direct("Select Data"),
        "chart.move" => Ask(&objects::CHART_MOVE),
        "chart.formatSelection" => Ask(&objects::SERIES_COLOR),
        "chart.quickLayout" => Choices(&[
            ("Layout 1", r##"{"layout":1}"##),
            ("Layout 2", r##"{"layout":2}"##),
            ("Layout 3", r##"{"layout":3}"##),
            ("Layout 4", r##"{"layout":4}"##),
            ("Layout 5", r##"{"layout":5}"##),
            ("Layout 6", r##"{"layout":6}"##),
        ]),
        "chart.addElement" => Choices(&[
            (
                "Trendline\u{2026}",
                r##"{"element":"trendline","ask":true}"##,
            ),
            ("No Trendline", r##"{"element":"trendline","on":false}"##),
            ("Smooth Lines", r##"{"element":"smooth","on":true}"##),
            ("Straight Lines", r##"{"element":"smooth","on":false}"##),
            ("Data Labels", r##"{"element":"dataLabels","on":true}"##),
            ("No Data Labels", r##"{"element":"dataLabels","on":false}"##),
            ("Gridlines", r##"{"element":"gridlines","on":true}"##),
            ("No Gridlines", r##"{"element":"gridlines","on":false}"##),
        ]),
        "chart.changeColors" => Choices(&[
            ("Colorful", r##"{"palette":"colorful"}"##),
            ("One Color", r##"{"palette":"monochrome"}"##),
            ("Accent 1", r##"{"palette":"accent1"}"##),
            ("Accent 2", r##"{"palette":"accent2"}"##),
            ("Accent 3", r##"{"palette":"accent3"}"##),
            ("Accent 4", r##"{"palette":"accent4"}"##),
            ("Accent 5", r##"{"palette":"accent5"}"##),
            ("Accent 6", r##"{"palette":"accent6"}"##),
        ]),
        "chart.shapeFill" => colors!("No Fill", "none"),
        "chart.shapeOutline" => colors!("Automatic", "auto"),
        "shape.setText" => Ask(&objects::SHAPE_TEXT),
        "object.move" => Direct("dragging it, or the arrow keys"),
        "object.delete" => Run,
        "object.setAnchorMode" => Choices(&[
            ("Move and Size with Cells", r##"{"mode":"moveAndSize"}"##),
            ("Move but Don't Size", r##"{"mode":"moveOnly"}"##),
            ("Stay in Place", r##"{"mode":"absolute"}"##),
        ]),
        "arrange.bringForward" => Choices(&[
            ("One Step", r##"{"toFront":false}"##),
            ("To the Front", r##"{"toFront":true}"##),
        ]),
        "arrange.sendBackward" => Choices(&[
            ("One Step", r##"{"toBack":false}"##),
            ("To the Back", r##"{"toBack":true}"##),
        ]),
        "arrange.rotate" => Run,

        // Lists the engine keeps.
        "view.switchWindows" => Reach::Manage(Things::Books),
        "view.macros" => Reach::Manage(Things::Macros),
        "macro.record" => Ask(&lists::RECORD),
        "automate.allScripts" => Reach::Manage(Things::Scripts),
        "automate.recordActions" => Run,
        "automate.runScript" | "automate.deleteScript" | "automate.trustScripts" => {
            Direct("the list of scripts")
        }
        "macro.run" | "macro.rename" | "macro.delete" | "macro.list" | "macro.get" => {
            Direct("the list of macros")
        }
        "window.activate" | "window.list" => Direct("the list of open workbooks"),
        "view.newWindow" | "view.hideWindow" | "view.unhideWindow" | "window.close" => Run,
        "file.options" => Direct("the rows of File > Options"),
        "home.drawBorder" => Choices(&[
            (
                "Around the Cells Dragged Over",
                r##"{"pick":true,"edge":"outline"}"##,
            ),
            ("Grid", r##"{"pick":true,"edge":"grid"}"##),
            ("Erase", r##"{"pick":true,"edge":"none"}"##),
        ]),
        "formulas.watchWindow" => Reach::Manage(Things::Watches),
        "view.customViews" => Reach::Manage(Things::Views),
        "review.allowEditRanges" => Reach::Manage(Things::EditRanges),
        "arrange.selectionPane" => Reach::Manage(Things::Objects),
        "insert.recommendedPivotTables" => Reach::Manage(Things::Suggestions),
        "range.fill" => Direct("Ctrl+Enter while typing"),
        "home.fontName" | "home.fontSize" => Direct("the toolbar"),
        "cell.toggleCheckbox" => Direct("Space, or a press on the box"),
        "data.getData" => Run,
        "data.queriesConnections" => Show("Imported Tables"),

        "pageLayout.background" => Choices(&[
            ("Choose a Picture...", r##"{"pick":true}"##),
            ("Remove", r##"{"clear":true}"##),
        ]),
        "insert.icons" => Choices(&[
            ("Check Mark", r##"{"name":"check"}"##),
            ("Chart", r##"{"name":"chart"}"##),
            ("Table", r##"{"name":"table"}"##),
            ("Sum", r##"{"name":"sum"}"##),
            ("Funnel", r##"{"name":"filter"}"##),
            ("Lock", r##"{"name":"lock"}"##),
            ("Comment", r##"{"name":"comment"}"##),
            ("Picture", r##"{"name":"picture"}"##),
            ("Book", r##"{"name":"book"}"##),
            ("Folder", r##"{"name":"folder"}"##),
            ("Magnifier", r##"{"name":"search"}"##),
            ("Calculator", r##"{"name":"calc"}"##),
        ]),
        "arrange.align" => Choices(&[
            ("Left Edges", r##"{"align":"left"}"##),
            ("Centres", r##"{"align":"center"}"##),
            ("Right Edges", r##"{"align":"right"}"##),
            ("Top Edges", r##"{"align":"top"}"##),
            ("Middles", r##"{"align":"middle"}"##),
            ("Bottom Edges", r##"{"align":"bottom"}"##),
        ]),
        // The pen. Escape puts it down.
        "draw.pen" => Choices(&[
            ("Black", r##"{"on":true,"color":"#000000"}"##),
            ("Blue", r##"{"on":true,"color":"#1F5FC9"}"##),
            ("Red", r##"{"on":true,"color":"#D32F2F"}"##),
            ("Green", r##"{"on":true,"color":"#2E7D32"}"##),
            ("Thin", r##"{"on":true,"width":1}"##),
            ("Medium", r##"{"on":true,"width":2}"##),
            ("Thick", r##"{"on":true,"width":5}"##),
        ]),
        "draw.eraser" | "draw.lasso" | "draw.inkToShape" => Run,
        "draw.stroke" => Direct("the pen"),

        // What is shown, and preferences.
        "view.formulaBar"
        | "view.split"
        | "view.showObjects"
        | "view.showSheetTabs"
        | "view.showHorizontalScrollBar"
        | "view.showVerticalScrollBar" => Run,
        "view.statusBar" => Ask(&lists::STATUS_BAR),
        "view.defaultZoom" => Ask(&lists::DEFAULT_ZOOM),
        "options.newWorkbookColumnWidth" => Ask(&lists::COLUMN_WIDTH),
        "options.defaultAccounting" => Ask(&lists::ACCOUNTING),
        "app.region" => Ask(&lists::REGION),

        // PivotTables.
        "insert.pivotTable" | "table.summarizePivot" => Ask(&pivot::NEW),
        "insert.pivotChart" => CHARTS,
        "pivot.fieldList" => Reach::Manage(Things::Fields),
        "pivot.refresh" | "data.refreshAll" | "pivot.delete" | "pivot.showDetails" => Run,
        "pivot.valueSettings" => Ask(&pivot::VALUE),
        "pivot.group" => Ask(&pivot::GROUP),
        "pivot.collapse" => Ask(&pivot::COLLAPSE),
        "pivot.filter" => Ask(&pivot::FILTER),
        "pivot.sort" => Ask(&pivot::SORT),
        "pivot.changeSource" => Ask(&pivot::SOURCE),
        "pivot.options" => Ask(&pivot::OPTIONS),
        "pivot.calculatedField" => Ask(&pivot::CALCULATED),
        "pivot.addField" | "pivot.removeField" | "pivot.moveField" => {
            Direct("the PivotTable's field list")
        }
        "pivot.grandTotals" => Choices(&[
            ("Off", r##"{"mode":"off"}"##),
            ("On", r##"{"mode":"on"}"##),
            ("For Rows Only", r##"{"mode":"rows"}"##),
            ("For Columns Only", r##"{"mode":"columns"}"##),
        ]),
        "pivot.subtotals" => Choices(&[
            ("None", r##"{"mode":"none"}"##),
            ("Above Each Group", r##"{"mode":"top"}"##),
            ("Below Each Group", r##"{"mode":"bottom"}"##),
        ]),
        "pivot.reportLayout" => Choices(&[
            ("Compact", r##"{"layout":"compact"}"##),
            ("Outline", r##"{"layout":"outline"}"##),
            ("Tabular", r##"{"layout":"tabular"}"##),
        ]),
        "pivot.layout" => Choices(&[
            ("Show the Headers", r##"{"showHeaders":true}"##),
            ("Hide the Headers", r##"{"showHeaders":false}"##),
        ]),
        "pivot.style" => Choices(&[
            ("Light 1", r##"{"style":"PivotStyleLight1"}"##),
            ("Light 2", r##"{"style":"PivotStyleLight2"}"##),
            ("Light 3", r##"{"style":"PivotStyleLight3"}"##),
            ("Light 4", r##"{"style":"PivotStyleLight4"}"##),
            ("Light 9", r##"{"style":"PivotStyleLight9"}"##),
            ("Light 10", r##"{"style":"PivotStyleLight10"}"##),
            ("Light 16", r##"{"style":"PivotStyleLight16"}"##),
            ("Medium 1", r##"{"style":"PivotStyleMedium1"}"##),
            ("Medium 2", r##"{"style":"PivotStyleMedium2"}"##),
            ("Medium 3", r##"{"style":"PivotStyleMedium3"}"##),
            ("Medium 4", r##"{"style":"PivotStyleMedium4"}"##),
            ("Medium 9", r##"{"style":"PivotStyleMedium9"}"##),
            ("Medium 10", r##"{"style":"PivotStyleMedium10"}"##),
            ("Medium 16", r##"{"style":"PivotStyleMedium16"}"##),
            ("Dark 1", r##"{"style":"PivotStyleDark1"}"##),
            ("Dark 2", r##"{"style":"PivotStyleDark2"}"##),
            ("Dark 3", r##"{"style":"PivotStyleDark3"}"##),
            ("Dark 4", r##"{"style":"PivotStyleDark4"}"##),
            ("Dark 9", r##"{"style":"PivotStyleDark9"}"##),
            ("Dark 10", r##"{"style":"PivotStyleDark10"}"##),
            ("Dark 16", r##"{"style":"PivotStyleDark16"}"##),
        ]),

        // Page layout: kept in the file and used by the PDF export.
        "pageLayout.printGridlines" | "pageLayout.printHeadings" | "pageLayout.printArea" => Run,
        "view.normal" | "view.pageLayout" | "view.pageBreakPreview" | "view.showPageBreaks" => Run,
        "pageLayout.pageSetup" => Ask(&page::PAGE_SETUP),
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
        "pageLayout.scaleToFit" => Ask(&page::SCALE_TO_FIT),
        "pageLayout.headerFooter" => Ask(&page::HEADER_FOOTER),
        "pageLayout.printTitles" => Ask(&page::PRINT_TITLES),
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
