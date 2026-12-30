# Coverage

Generated from the engine's command list by `UPDATE_COVERAGE=1 cargo test --release coverage`; do not edit.

**286 of the 295 commands that have a place in the menus can be reached in Cellwell (96%).** This counts commands only: how well each works, and what happens in the grid itself, is tracked in [PLAN.md](PLAN.md).

| Tab | Reachable | All |
| --- | --- | --- |
| File | 13 | 13 |
| Window | 3 | 3 |
| Edit | 3 | 3 |
| Home | 88 | 89 |
| Insert | 21 | 21 |
| Table | 10 | 10 |
| Chart Design | 8 | 8 |
| Review | 16 | 17 |
| Data | 30 | 30 |
| Formulas | 28 | 28 |
| View | 20 | 23 |
| Page Layout | 19 | 22 |
| Format | 3 | 3 |
| Table Design | 3 | 3 |
| Automate | 3 | 4 |
| Draw | 4 | 4 |
| PivotTable Analyze | 9 | 9 |
| PivotTable Design | 5 | 5 |
| Not in a menu | 89 | 103 |

## File

| Command | Id | How |
| --- | --- | --- |
| New Workbook | `file.new` | menu, Ctrl+N |
| Open… | `file.open` | menu, Ctrl+O |
| Save | `file.save` | menu, Ctrl+S |
| Save As… | `file.saveAs` | menu, Ctrl+Shift+S |
| Close | `file.close` | menu, Ctrl+W |
| Export as CSV | `file.exportCsv` | menu |
| Save as Web Page | `file.exportHtml` | menu |
| Properties | `file.properties` | menu, dialog |
| Options | `file.options` | the rows of File > Options |
| Default Zoom for New Workbooks | `view.defaultZoom` | menu, dialog |
| Export as PDF | `file.exportPdf` | menu |
| Print… | `file.print` | menu, Ctrl+P |
| Print Preview | `file.printPreview` | menu |

## Window

| Command | Id | How |
| --- | --- | --- |
| Switch Window | `window.activate` | the list of open workbooks |
| Close Window | `window.close` | menu |
| Windows | `window.list` | the list of open workbooks |

## Edit

| Command | Id | How |
| --- | --- | --- |
| Select All | `edit.selectAll` | menu, Ctrl+A |
| Undo | `edit.undo` | menu, Ctrl+Z |
| Redo | `edit.redo` | menu, Ctrl+Y |

## Home

| Command | Id | How |
| --- | --- | --- |
| Go To… | `edit.goTo` | menu, dialog, Ctrl+G |
| Go To Special… | `edit.goToSpecial` | menu, dialog |
| Copy | `edit.copy` | menu, Ctrl+C |
| Copy as Markdown Table | `edit.copyMarkdown` | menu |
| Cut | `edit.cut` | menu, Ctrl+X |
| Paste | `edit.paste` | menu, Ctrl+V |
| Paste Special… | `edit.pasteSpecial` | menu, dialog, Ctrl+Alt+V |
| Clear All | `edit.clearAll` | menu |
| Clear Formats | `edit.clearFormats` | menu |
| Clear Contents | `edit.clearContents` | menu, Delete |
| Clear Comments and Notes | `edit.clearComments` | menu |
| Clear Hyperlinks | `edit.clearHyperlinks` | menu |
| Fill Down | `edit.fillDown` | menu, Ctrl+D |
| Fill Right | `edit.fillRight` | menu, Ctrl+R |
| Fill Up | `edit.fillUp` | menu |
| Fill Left | `edit.fillLeft` | menu |
| Series… | `edit.fillSeries` | menu, dialog |
| Flash Fill | `edit.flashFill` | menu, Ctrl+E |
| Find… | `edit.find` | menu, dialog, Ctrl+F |
| Replace… | `edit.replace` | menu, dialog, Ctrl+H |
| Format Painter | `edit.formatPainter` | menu |
| Bold | `home.bold` | menu, Ctrl+B |
| Italic | `home.italic` | menu, Ctrl+I |
| Underline | `home.underline` | menu, Ctrl+U |
| Double Underline | `home.doubleUnderline` | menu |
| Strikethrough | `home.strikethrough` | menu, Ctrl+Shift+X |
| Superscript | `home.superscript` | menu |
| Subscript | `home.subscript` | menu |
| Font | `home.fontName` | the toolbar |
| Font Size | `home.fontSize` | the toolbar |
| Increase Font Size | `home.increaseFontSize` | menu, Ctrl+Shift+> |
| Decrease Font Size | `home.decreaseFontSize` | menu, Ctrl+Shift+< |
| Font Color | `home.fontColor` | menu, choices |
| Fill Color | `home.fillColor` | menu, choices |
| Borders | `home.borders` | menu, choices |
| Format Cells… | `home.formatCells` | menu, dialog, Ctrl+1 |
| Align Left | `home.alignLeft` | menu |
| Center | `home.alignCenter` | menu |
| Align Right | `home.alignRight` | menu |
| Justify | `home.justify` | menu |
| Top Align | `home.alignTop` | menu |
| Middle Align | `home.alignMiddle` | menu |
| Bottom Align | `home.alignBottom` | menu |
| Wrap Text | `home.wrapText` | menu |
| Increase Indent | `home.increaseIndent` | menu, Ctrl+Alt+Tab |
| Decrease Indent | `home.decreaseIndent` | menu, Ctrl+Alt+Shift+Tab |
| Orientation | `home.orientation` | menu, choices |
| Merge & Center | `home.mergeCenter` | menu |
| Merge Across | `home.mergeAcross` | menu |
| Merge Cells | `home.mergeCells` | menu |
| Unmerge Cells | `home.unmergeCells` | menu |
| Number Format | `home.numberFormat` | menu, choices |
| Accounting Number Format | `home.accounting` | menu |
| Percent Style | `home.percent` | menu, Ctrl+Shift+% |
| Comma Style | `home.comma` | menu |
| Increase Decimal | `home.increaseDecimal` | menu |
| Decrease Decimal | `home.decreaseDecimal` | menu |
| Cell Styles | `home.cellStyle` | menu, pictures |
| Row Height… | `home.rowHeight` | menu, dialog |
| Column Width… | `home.columnWidth` | menu, dialog |
| AutoFit Row Height | `home.autofitRowHeight` | menu |
| AutoFit Column Width | `home.autofitColumnWidth` | menu |
| Default Width… | `home.defaultWidth` | menu, dialog |
| Hide Rows | `home.hideRows` | menu, Ctrl+9 |
| Hide Columns | `home.hideColumns` | menu, Ctrl+0 |
| Unhide Rows | `home.unhideRows` | menu, Ctrl+Shift+9 |
| Unhide Columns | `home.unhideColumns` | menu, Ctrl+Shift+0 |
| Lock Cell | `home.lockCell` | menu |
| Insert Sheet Rows | `home.insertRows` | menu, Ctrl+Shift+= |
| Insert Sheet Columns | `home.insertColumns` | menu |
| Delete Sheet Rows | `home.deleteRows` | menu, Ctrl+- |
| Delete Sheet Columns | `home.deleteColumns` | menu |
| Insert Cells… | `home.insertCells` | menu, dialog |
| Insert Copied Cells | `home.insertCopiedCells` | menu |
| Delete Cells… | `home.deleteCells` | menu, dialog |
| Insert Sheet | `home.insertSheet` | menu, Shift+F11 |
| Delete Sheet | `home.deleteSheet` | menu |
| Rename Sheet | `sheet.rename` | menu, dialog |
| Move or Copy Sheet… | `sheet.move` | menu, dialog |
| Tab Color | `sheet.tabColor` | menu, choices |
| Hide Sheet | `sheet.hide` | menu |
| Unhide Sheet… | `sheet.unhide` | menu, dialog |
| Format as Table | `home.formatAsTable` | menu, pictures |
| Conditional Formatting | `home.conditionalFormat` | menu, choices |
| Clear Rules | `home.clearRules` | menu, choices |
| Manage Rules… | `home.manageRules` | menu |
| Draw Border | `home.drawBorder` | menu, choices |
| New Cell Style… | `home.newCellStyle` | menu, dialog |
| Add-ins | `home.addIns` | left out: the engine has none, and answers with an empty list |

## Insert

| Command | Id | How |
| --- | --- | --- |
| Table | `insert.table` | menu, Ctrl+T |
| Insert Chart | `insert.chart` | menu, choices |
| Recommended Charts | `insert.recommendedCharts` | menu |
| Sparklines | `insert.sparkline` | menu, dialog |
| Picture | `insert.picture` | menu |
| Shapes | `insert.shape` | menu, choices |
| Icons | `insert.icons` | menu, choices |
| Text Box | `insert.textBox` | menu |
| Link | `insert.link` | menu, dialog, Ctrl+K |
| Symbol | `insert.symbol` | menu, dialog |
| Button | `insert.button` | menu, dialog |
| Slider | `insert.slider` | menu, dialog |
| Spin Button | `insert.spinButton` | menu, dialog |
| Equation | `insert.equation` | menu, dialog |
| Header & Footer | `pageLayout.headerFooter` | menu, dialog |
| Checkbox | `insert.checkbox` | menu |
| WordArt | `insert.wordArt` | menu, choices |
| PivotTable | `insert.pivotTable` | menu, dialog |
| Recommended PivotTables | `insert.recommendedPivotTables` | menu |
| PivotChart | `insert.pivotChart` | menu, choices |
| Slicer | `insert.slicer` | menu, dialog |

## Table

| Command | Id | How |
| --- | --- | --- |
| Total Row | `table.totalRow` | menu |
| Banded Rows | `table.bandedRows` | menu |
| Banded Columns | `table.bandedColumns` | menu |
| Header Row | `table.headerRow` | menu |
| First Column | `table.firstColumn` | menu |
| Last Column | `table.lastColumn` | menu |
| Table Styles | `table.style` | menu, pictures |
| Table Name | `table.rename` | menu, dialog |
| Convert to Range | `table.convertToRange` | menu |
| Insert Slicer | `table.insertSlicer` | menu, dialog |

## Chart Design

| Command | Id | How |
| --- | --- | --- |
| Chart Properties | `chart.set` | menu, dialog |
| Switch Row/Column | `chart.switchRowColumn` | menu |
| Add Chart Element | `chart.addElement` | menu, choices |
| Quick Layout | `chart.quickLayout` | menu, choices |
| Change Colors | `chart.changeColors` | menu, choices |
| Select Data… | `chart.selectData` | menu, dialog |
| Change Chart Type… | `chart.changeType` | menu, choices |
| Move Chart… | `chart.move` | menu, dialog |

## Review

| Command | Id | How |
| --- | --- | --- |
| New Note | `review.newNote` | menu, dialog, Shift+F2 |
| New Comment | `review.newComment` | menu, dialog, Ctrl+Shift+F2 |
| Delete Comment | `review.deleteComment` | menu |
| Show/Hide Note | `review.showNote` | menu |
| Protect Sheet… | `review.protectSheet` | menu, dialog |
| Unprotect Sheet | `review.unprotectSheet` | menu, dialog |
| Protect Workbook | `review.protectWorkbook` | menu, dialog |
| Workbook Statistics | `review.workbookStatistics` | menu, shows the result |
| Allow Edit Ranges… | `review.allowEditRanges` | menu |
| Check Accessibility | `review.checkAccessibility` | menu, shows the result |
| Previous Comment | `review.previousComment` | menu |
| Next Comment | `review.nextComment` | menu |
| Show Comments | `review.showComments` | menu |
| Show All Notes | `review.showAllNotes` | menu |
| Convert to Comments | `review.convertToComments` | menu |
| Spelling | `review.spelling` | menu, F7 |
| Thesaurus | `review.thesaurus` | left out: the engine lists words that begin alike, not words that mean the same |

## Data

| Command | Id | How |
| --- | --- | --- |
| Sort A to Z | `data.sortAscending` | menu |
| Sort Z to A | `data.sortDescending` | menu |
| Sort… | `data.sort` | menu, dialog |
| Filter | `data.filter` | menu, Ctrl+Shift+L |
| Clear | `data.clearFilter` | menu |
| Reapply | `data.reapply` | menu |
| Remove Duplicates | `data.removeDuplicates` | menu, dialog |
| Text to Columns | `data.textToColumns` | menu, dialog |
| Data Validation… | `data.validation` | menu, dialog |
| Circle Invalid Data | `data.circleInvalid` | menu, shows the result |
| Group | `data.group` | menu, Alt+Shift+Right |
| Ungroup | `data.ungroup` | menu, Alt+Shift+Left |
| Hide Detail | `data.hideDetail` | menu |
| Show Detail | `data.showDetail` | menu |
| Outline Settings | `data.outlineSettings` | menu, dialog |
| Subtotal | `data.subtotal` | menu, dialog |
| Flash Fill | `data.flashFill` | menu |
| From Text/CSV | `data.fromTextCsv` | menu |
| Get Data | `data.getData` | menu |
| From Table/Range | `data.fromTableRange` | menu |
| Queries & Connections | `data.queriesConnections` | menu, shows the result |
| Solver… | `data.solver` | menu, dialog |
| Refresh All | `data.refreshAll` | menu, Ctrl+Alt+F5 |
| Goal Seek… | `data.goalSeek` | menu, dialog |
| Scenario Manager… | `data.scenarioManager` | menu, shows the result |
| Data Table… | `data.dataTable` | menu, dialog |
| Advanced… | `data.advancedFilter` | menu, dialog |
| Consolidate… | `data.consolidate` | menu, dialog |
| Forecast Sheet | `data.forecastSheet` | menu, dialog |
| Data Analysis… | `data.analysisToolPak` | menu, dialog |

## Formulas

| Command | Id | How |
| --- | --- | --- |
| AutoSum | `formulas.autoSum` | menu, choices, Ctrl+Shift+T |
| Insert Function… | `formulas.insertFunction` | menu, Shift+F3 |
| Define Name… | `formulas.defineName` | menu, dialog |
| Name Manager | `formulas.nameManager` | menu, Ctrl+F3 |
| Create from Selection | `formulas.createFromSelection` | menu, dialog, Ctrl+Shift+F3 |
| Paste Names… | `formulas.pasteName` | menu, F3 |
| Trace Precedents | `formulas.tracePrecedents` | menu |
| Trace Dependents | `formulas.traceDependents` | menu |
| Trace Error | `formulas.traceError` | menu |
| Select Precedents | `formulas.selectPrecedents` | menu, Ctrl+[ |
| Select Dependents | `formulas.selectDependents` | menu, Ctrl+] |
| Remove Arrows | `formulas.removeArrows` | menu |
| Show Formulas | `formulas.showFormulas` | menu, Ctrl+` |
| Error Checking | `formulas.errorChecking` | menu, shows the result |
| Evaluate Formula | `formulas.evaluateFormula` | menu, shows the result |
| Calculate Now | `formulas.calculateNow` | menu, F9 |
| Calculate Sheet | `formulas.calculateSheet` | menu, Shift+F9 |
| Calculation Options | `formulas.calculationOptions` | menu, dialog |
| Recently Used | `formulas.recentlyUsed` | menu |
| Financial | `formulas.financial` | menu |
| Logical | `formulas.logical` | menu |
| Text | `formulas.text` | menu |
| Date & Time | `formulas.dateTime` | menu |
| Lookup & Reference | `formulas.lookupReference` | menu |
| Math & Trig | `formulas.mathTrig` | menu |
| More Functions | `formulas.moreFunctions` | menu |
| Use in Formula | `formulas.useInFormula` | menu |
| Watch Window | `formulas.watchWindow` | menu |

## View

| Command | Id | How |
| --- | --- | --- |
| Freeze Panes | `view.freezePanes` | menu |
| Freeze Top Row | `view.freezeTopRow` | menu |
| Freeze First Column | `view.freezeFirstColumn` | menu |
| Unfreeze Panes | `view.unfreezePanes` | menu |
| Gridlines | `view.gridlines` | menu |
| Headings | `view.headings` | menu |
| Zoom | `view.zoom` | menu, dialog |
| 100% | `view.zoom100` | menu |
| Formula Bar | `view.formulaBar` | menu |
| Zoom to Selection | `view.zoomToSelection` | menu |
| Normal | `view.normal` | menu |
| Page Layout | `view.pageLayout` | **not yet** |
| Page Break Preview | `view.pageBreakPreview` | menu |
| Custom Views… | `view.customViews` | menu |
| Split | `view.split` | menu |
| New Window | `view.newWindow` | menu |
| Arrange All | `view.arrangeAll` | left out: Cellwell shows one window at a time |
| Hide | `view.hideWindow` | menu |
| Unhide… | `view.unhideWindow` | menu |
| Switch Windows | `view.switchWindows` | menu |
| Ruler | `view.ruler` | **not yet** |
| Macros | `view.macros` | menu |
| Record Macro | `macro.record` | menu, dialog |

## Page Layout

| Command | Id | How |
| --- | --- | --- |
| Sheet Right-to-Left | `view.rightToLeft` | **not yet** |
| Orientation | `pageLayout.orientation` | menu, choices |
| Size | `pageLayout.size` | menu, choices |
| Margins | `pageLayout.margins` | menu, choices |
| Set Print Area | `pageLayout.printArea` | menu |
| Print Titles | `pageLayout.printTitles` | menu, dialog |
| Scale to Fit | `pageLayout.scaleToFit` | menu, dialog |
| Print Gridlines | `pageLayout.printGridlines` | menu |
| Print Headings | `pageLayout.printHeadings` | menu |
| Breaks | `pageLayout.breaks` | menu, choices |
| Themes | `pageLayout.theme` | menu, choices |
| Bring Forward | `arrange.bringForward` | menu, choices |
| Send Backward | `arrange.sendBackward` | menu, choices |
| Selection Pane | `arrange.selectionPane` | menu |
| Align | `arrange.align` | menu, choices |
| Group | `arrange.group` | left out: the engine only lines the objects up on the left; Align does that |
| Rotate | `arrange.rotate` | menu |
| Colors | `pageLayout.themeColors` | menu, choices |
| Fonts | `pageLayout.themeFonts` | menu, dialog |
| Effects | `pageLayout.themeEffects` | left out: it changes nothing in the engine |
| Background | `pageLayout.background` | menu, choices |
| Page Setup… | `pageLayout.pageSetup` | menu, dialog |

## Format

| Command | Id | How |
| --- | --- | --- |
| Format Selection | `chart.formatSelection` | menu, dialog |
| Shape Fill | `chart.shapeFill` | menu, choices |
| Shape Outline | `chart.shapeOutline` | menu, choices |

## Table Design

| Command | Id | How |
| --- | --- | --- |
| Resize Table | `table.resize` | menu, dialog |
| Remove Duplicates | `table.removeDuplicates` | menu |
| Summarize with PivotTable | `table.summarizePivot` | menu, dialog |

## Automate

| Command | Id | How |
| --- | --- | --- |
| Record Actions | `automate.recordActions` | menu |
| New Script | `automate.newScript` | left out: for programs: it takes the steps as text; Record Actions makes one |
| All Scripts | `automate.allScripts` | menu |
| Trust Scripts | `automate.trustScripts` | the list of scripts |

## Draw

| Command | Id | How |
| --- | --- | --- |
| Pen | `draw.pen` | menu, choices |
| Eraser | `draw.eraser` | menu |
| Lasso Select | `draw.lasso` | menu |
| Ink to Shape | `draw.inkToShape` | menu |

## PivotTable Analyze

| Command | Id | How |
| --- | --- | --- |
| Calculated Field | `pivot.calculatedField` | menu, dialog |
| Field List | `pivot.fieldList` | menu |
| Value Field Settings | `pivot.valueSettings` | menu, dialog |
| Group Field | `pivot.group` | menu, dialog |
| Expand/Collapse Field | `pivot.collapse` | menu, dialog |
| Refresh | `pivot.refresh` | menu, Alt+F5 |
| Change Data Source | `pivot.changeSource` | menu, dialog |
| PivotTable Options | `pivot.options` | menu, dialog |
| Delete PivotTable | `pivot.delete` | menu |

## PivotTable Design

| Command | Id | How |
| --- | --- | --- |
| PivotTable Layout | `pivot.layout` | menu, choices |
| Grand Totals | `pivot.grandTotals` | menu, choices |
| Subtotals | `pivot.subtotals` | menu, choices |
| Report Layout | `pivot.reportLayout` | menu, choices |
| PivotTable Styles | `pivot.style` | menu, pictures |

## Not in a menu

| Command | Id | How |
| --- | --- | --- |
| Encode Workbook | `file.saveBytes` | left out: for programs, not people |
| Default Column Width for New Workbooks | `options.newWorkbookColumnWidth` | dialog |
| Enter Cell | `cell.set` | typing in a cell |
| Set Values | `range.setValues` | typing in a cell |
| Fill Range With Input | `range.fill` | Ctrl+Enter while typing |
| Select | `selection.set` | clicking and dragging |
| Move Selection | `selection.move` | the arrow keys |
| Next Cell in Selection | `selection.next` | Enter and Tab in a selection |
| Next Corner of Selection | `selection.nextCorner` | Ctrl+. |
| Select Current Region | `selection.currentRegion` | Ctrl+Shift+8 |
| Select Entire Row | `selection.row` | Shift+Space |
| Select Entire Column | `selection.column` | Ctrl+Space |
| Drag and Drop | `range.move` | dragging the selection's border |
| Cancel Copy | `edit.clearClipboard` | Escape |
| AutoFill | `edit.autoFill` | dragging the fill handle |
| Edit Cell | `edit.beginEdit` | F2 |
| Shrink to Fit | `home.shrinkToFit` |  |
| Move Columns | `sheet.moveColumns` | dragging the border of whole columns with Shift |
| Activate Sheet | `sheet.activate` | the sheet tabs |
| Next Sheet | `sheet.next` | Ctrl+PageDown |
| Previous Sheet | `sheet.previous` | Ctrl+PageUp |
| Totals Function | `table.totalFunction` | dialog |
| Chart Recommendations | `insert.chartRecommendations` | Recommended Charts |
| Delete Chart | `chart.delete` |  |
| Edit Text Box | `shape.setText` | dialog |
| Delete Object | `object.delete` |  |
| Move Object | `object.move` | dragging it, or the arrow keys |
| Object Properties | `object.setAnchorMode` | choices |
| Open Hyperlink | `link.open` |  |
| Reply | `review.replyComment` | dialog |
| Resolve Thread | `review.resolveComment` | choices |
| Format Control | `control.format` | dialog |
| Assign Action | `control.assign` | dialog |
| Change Control Value | `control.setValue` | pressing it on the sheet |
| Press Button | `control.press` | pressing it on the sheet |
| Form Controls | `control.list` | left out: for programs, not people |
| Edit Equation | `equation.edit` | dialog |
| Filter Column | `data.filterBy` | dialog |
| Check Value Against Validation | `data.validate` | left out: for programs, not people |
| Validation List Items | `data.validationList` | the button beside a cell with a list |
| Show Outline Levels | `data.showLevels` | the numbered buttons beside the headers |
| List Functions | `formulas.functions` | Insert Function |
| Delete Name | `formulas.deleteName` | dialog |
| Convert to Number | `formulas.convertToNumber` |  |
| Evaluate | `formulas.evaluate` | left out: for programs, not people |
| Show Zeros | `view.showZeros` |  |
| Show Page Breaks | `view.showPageBreaks` |  |
| Show Outline Symbols | `view.showOutlineSymbols` | Ctrl+8 |
| Show Objects | `view.showObjects` | Ctrl+6 |
| Show Sheet Tabs | `view.showSheetTabs` |  |
| Show Horizontal Scroll Bar | `view.showHorizontalScrollBar` |  |
| Show Vertical Scroll Bar | `view.showVerticalScrollBar` |  |
| Default Accounting Currency | `options.defaultAccounting` | dialog |
| Region | `app.region` | dialog |
| Customize Status Bar | `view.statusBar` | dialog |
| Inspect Workbook | `document.inspect` | left out: for programs, not people |
| Read Range | `sheet.read` | left out: for programs, not people |
| Get Cell | `cell.get` | left out: for programs, not people |
| Selection Statistics | `selection.stats` | the status bar |
| Undo History | `history.list` | left out: for programs, not people |
| List Commands | `app.commands` | the menus |
| Set Scatter Series X Range | `chart.setScatterSeriesX` | Select Data |
| Resize Chart Data | `chart.setValuesRange` | Select Data |
| Run Script | `automate.runScript` | the list of scripts |
| Delete Script | `automate.deleteScript` | the list of scripts |
| Stop Action | `automate.stopAction` | left out: no action is still running when a menu can be opened |
| Toggle Checkbox | `cell.toggleCheckbox` | Space, or a press on the box |
| List Macros | `macro.list` | the list of macros |
| Get Macro | `macro.get` | the list of macros |
| Save Macro | `macro.save` | left out: for programs, not people |
| Delete Macro | `macro.delete` | the list of macros |
| Rename Macro | `macro.rename` | the list of macros |
| Run Macro | `macro.run` | the list of macros |
| Check Macro | `macro.check` | the steps of a macro, from Macros |
| Step Into | `macro.debug` | the steps of a macro, from Macros |
| Ink Stroke | `draw.stroke` | the pen |
| Format WordArt | `wordArt.set` | choices |
| Add to Dictionary | `review.addToDictionary` | the list of misspelled words |
| Change | `review.changeSpelling` | the list of misspelled words |
| Solver Reports | `data.solverReport` | dialog |
| Save Model | `data.solverSaveModel` | dialog |
| Load Model | `data.solverLoadModel` | dialog |
| Reset All | `data.solverReset` |  |
| PivotTable Fields | `pivot.fields` | left out: for programs, not people |
| PivotTables | `pivot.list` | left out: for programs, not people |
| Add Field | `pivot.addField` | the PivotTable's field list |
| Remove Field | `pivot.removeField` | the PivotTable's field list |
| Move Field | `pivot.moveField` | the PivotTable's field list |
| Filter Items | `pivot.filter` | dialog |
| Sort Field | `pivot.sort` | dialog |
| Show Details | `pivot.showDetails` |  |
| Set Python Code | `python.set` | left out: the engine keeps Python cells but cannot run them |
| Python Output | `python.output` | left out: the engine keeps Python cells but cannot run them |
| Toggle Slicer Value | `slicer.toggle` | pressing its values |
| Clear Slicer Filter | `slicer.selectAll` | Clear Slicer Filter, which is the same |
| Clear Slicer Filter | `slicer.clear` |  |
| Delete Slicer | `slicer.delete` | the Delete key, as for any object |
| Add Scenario | `data.scenarioAdd` | dialog |
| Show Scenario | `data.scenarioShow` | dialog |
| Delete Scenario | `data.scenarioDelete` | dialog |
| Scenario Summary | `data.scenarioSummary` | dialog |
| Add Totals | `analysis.addTotal` | choices |
| Add Sparklines | `analysis.addSparklines` | choices |
