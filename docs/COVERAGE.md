# Coverage

Generated from the engine's command list by `UPDATE_COVERAGE=1 cargo test --release coverage`; do not edit.

**177 of the 295 commands that have a place in the menus can be reached in Cellwell (60%).** This counts commands only: how well each works, and what happens in the grid itself, is tracked in [PLAN.md](PLAN.md).

| Tab | Reachable | All |
| --- | --- | --- |
| File | 9 | 13 |
| Window | 0 | 3 |
| Edit | 3 | 3 |
| Home | 84 | 89 |
| Insert | 5 | 21 |
| Table | 9 | 10 |
| Chart Design | 0 | 8 |
| Review | 12 | 17 |
| Data | 22 | 30 |
| Formulas | 13 | 28 |
| View | 7 | 23 |
| Page Layout | 11 | 22 |
| Format | 0 | 3 |
| Table Design | 2 | 3 |
| Automate | 0 | 4 |
| Draw | 0 | 4 |
| PivotTable Analyze | 0 | 9 |
| PivotTable Design | 0 | 5 |
| Not in a menu | 30 | 103 |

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
| Options | `file.options` | **not yet** |
| Default Zoom for New Workbooks | `view.defaultZoom` | **not yet** |
| Export as PDF | `file.exportPdf` | menu |
| Print… | `file.print` | **not yet** |
| Print Preview | `file.printPreview` | **not yet** |

## Window

| Command | Id | How |
| --- | --- | --- |
| Switch Window | `window.activate` | **not yet** |
| Close Window | `window.close` | **not yet** |
| Windows | `window.list` | **not yet** |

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
| Font | `home.fontName` | **not yet** |
| Font Size | `home.fontSize` | **not yet** |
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
| Orientation | `home.orientation` | menu, dialog |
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
| Cell Styles | `home.cellStyle` | menu, choices |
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
| Format as Table | `home.formatAsTable` | menu, choices |
| Conditional Formatting | `home.conditionalFormat` | menu, choices |
| Clear Rules | `home.clearRules` | menu, choices |
| Manage Rules… | `home.manageRules` | **not yet** |
| Draw Border | `home.drawBorder` | **not yet** |
| New Cell Style… | `home.newCellStyle` | menu, dialog |
| Add-ins | `home.addIns` | **not yet** |

## Insert

| Command | Id | How |
| --- | --- | --- |
| Table | `insert.table` | menu, Ctrl+T |
| Insert Chart | `insert.chart` | **not yet** |
| Recommended Charts | `insert.recommendedCharts` | **not yet** |
| Sparklines | `insert.sparkline` | **not yet** |
| Picture | `insert.picture` | **not yet** |
| Shapes | `insert.shape` | **not yet** |
| Icons | `insert.icons` | **not yet** |
| Text Box | `insert.textBox` | **not yet** |
| Link | `insert.link` | menu, dialog, Ctrl+K |
| Symbol | `insert.symbol` | menu, dialog |
| Button | `insert.button` | **not yet** |
| Slider | `insert.slider` | **not yet** |
| Spin Button | `insert.spinButton` | **not yet** |
| Equation | `insert.equation` | **not yet** |
| Header & Footer | `pageLayout.headerFooter` | menu, dialog |
| Checkbox | `insert.checkbox` | menu |
| WordArt | `insert.wordArt` | **not yet** |
| PivotTable | `insert.pivotTable` | **not yet** |
| Recommended PivotTables | `insert.recommendedPivotTables` | **not yet** |
| PivotChart | `insert.pivotChart` | **not yet** |
| Slicer | `insert.slicer` | **not yet** |

## Table

| Command | Id | How |
| --- | --- | --- |
| Total Row | `table.totalRow` | menu |
| Banded Rows | `table.bandedRows` | menu |
| Banded Columns | `table.bandedColumns` | menu |
| Header Row | `table.headerRow` | menu |
| First Column | `table.firstColumn` | menu |
| Last Column | `table.lastColumn` | menu |
| Table Styles | `table.style` | menu, choices |
| Table Name | `table.rename` | menu, dialog |
| Convert to Range | `table.convertToRange` | menu |
| Insert Slicer | `table.insertSlicer` | **not yet** |

## Chart Design

| Command | Id | How |
| --- | --- | --- |
| Chart Properties | `chart.set` | **not yet** |
| Switch Row/Column | `chart.switchRowColumn` | **not yet** |
| Add Chart Element | `chart.addElement` | **not yet** |
| Quick Layout | `chart.quickLayout` | **not yet** |
| Change Colors | `chart.changeColors` | **not yet** |
| Select Data… | `chart.selectData` | **not yet** |
| Change Chart Type… | `chart.changeType` | **not yet** |
| Move Chart… | `chart.move` | **not yet** |

## Review

| Command | Id | How |
| --- | --- | --- |
| New Note | `review.newNote` | menu, dialog, Shift+F2 |
| New Comment | `review.newComment` | menu, dialog, Ctrl+Shift+F2 |
| Delete Comment | `review.deleteComment` | menu |
| Show/Hide Note | `review.showNote` | **not yet** |
| Protect Sheet… | `review.protectSheet` | menu, dialog |
| Unprotect Sheet | `review.unprotectSheet` | menu, dialog |
| Protect Workbook | `review.protectWorkbook` | menu, dialog |
| Workbook Statistics | `review.workbookStatistics` | menu, shows the result |
| Allow Edit Ranges… | `review.allowEditRanges` | **not yet** |
| Check Accessibility | `review.checkAccessibility` | menu, shows the result |
| Previous Comment | `review.previousComment` | menu |
| Next Comment | `review.nextComment` | menu |
| Show Comments | `review.showComments` | **not yet** |
| Show All Notes | `review.showAllNotes` | **not yet** |
| Convert to Comments | `review.convertToComments` | menu |
| Spelling | `review.spelling` | menu, shows the result, F7 |
| Thesaurus | `review.thesaurus` | **not yet** |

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
| From Text/CSV | `data.fromTextCsv` | **not yet** |
| Get Data | `data.getData` | **not yet** |
| From Table/Range | `data.fromTableRange` | **not yet** |
| Queries & Connections | `data.queriesConnections` | **not yet** |
| Solver… | `data.solver` | **not yet** |
| Refresh All | `data.refreshAll` | **not yet** |
| Goal Seek… | `data.goalSeek` | menu, dialog |
| Scenario Manager… | `data.scenarioManager` | menu, shows the result |
| Data Table… | `data.dataTable` | menu, dialog |
| Advanced… | `data.advancedFilter` | menu, dialog |
| Consolidate… | `data.consolidate` | menu, dialog |
| Forecast Sheet | `data.forecastSheet` | **not yet** |
| Data Analysis… | `data.analysisToolPak` | **not yet** |

## Formulas

| Command | Id | How |
| --- | --- | --- |
| AutoSum | `formulas.autoSum` | menu, choices, Ctrl+Shift+T |
| Insert Function… | `formulas.insertFunction` | menu, Shift+F3 |
| Define Name… | `formulas.defineName` | menu, dialog |
| Name Manager | `formulas.nameManager` | menu, shows the result, Ctrl+F3 |
| Create from Selection | `formulas.createFromSelection` | menu, dialog, Ctrl+Shift+F3 |
| Paste Names… | `formulas.pasteName` | **not yet** |
| Trace Precedents | `formulas.tracePrecedents` | **not yet** |
| Trace Dependents | `formulas.traceDependents` | **not yet** |
| Trace Error | `formulas.traceError` | **not yet** |
| Select Precedents | `formulas.selectPrecedents` | menu, Ctrl+[ |
| Select Dependents | `formulas.selectDependents` | menu, Ctrl+] |
| Remove Arrows | `formulas.removeArrows` | **not yet** |
| Show Formulas | `formulas.showFormulas` | menu, Ctrl+` |
| Error Checking | `formulas.errorChecking` | menu, shows the result |
| Evaluate Formula | `formulas.evaluateFormula` | menu, shows the result |
| Calculate Now | `formulas.calculateNow` | menu, F9 |
| Calculate Sheet | `formulas.calculateSheet` | menu, Shift+F9 |
| Calculation Options | `formulas.calculationOptions` | menu, dialog |
| Recently Used | `formulas.recentlyUsed` | **not yet** |
| Financial | `formulas.financial` | **not yet** |
| Logical | `formulas.logical` | **not yet** |
| Text | `formulas.text` | **not yet** |
| Date & Time | `formulas.dateTime` | **not yet** |
| Lookup & Reference | `formulas.lookupReference` | **not yet** |
| Math & Trig | `formulas.mathTrig` | **not yet** |
| More Functions | `formulas.moreFunctions` | **not yet** |
| Use in Formula | `formulas.useInFormula` | **not yet** |
| Watch Window | `formulas.watchWindow` | **not yet** |

## View

| Command | Id | How |
| --- | --- | --- |
| Freeze Panes | `view.freezePanes` | menu |
| Freeze Top Row | `view.freezeTopRow` | menu |
| Freeze First Column | `view.freezeFirstColumn` | menu |
| Unfreeze Panes | `view.unfreezePanes` | menu |
| Gridlines | `view.gridlines` | menu |
| Headings | `view.headings` | **not yet** |
| Zoom | `view.zoom` | menu, dialog |
| 100% | `view.zoom100` | menu |
| Formula Bar | `view.formulaBar` | **not yet** |
| Zoom to Selection | `view.zoomToSelection` | **not yet** |
| Normal | `view.normal` | **not yet** |
| Page Layout | `view.pageLayout` | **not yet** |
| Page Break Preview | `view.pageBreakPreview` | **not yet** |
| Custom Views… | `view.customViews` | **not yet** |
| Split | `view.split` | **not yet** |
| New Window | `view.newWindow` | **not yet** |
| Arrange All | `view.arrangeAll` | **not yet** |
| Hide | `view.hideWindow` | **not yet** |
| Unhide… | `view.unhideWindow` | **not yet** |
| Switch Windows | `view.switchWindows` | **not yet** |
| Ruler | `view.ruler` | **not yet** |
| Macros | `view.macros` | **not yet** |
| Record Macro | `macro.record` | **not yet** |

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
| Bring Forward | `arrange.bringForward` | **not yet** |
| Send Backward | `arrange.sendBackward` | **not yet** |
| Selection Pane | `arrange.selectionPane` | **not yet** |
| Align | `arrange.align` | **not yet** |
| Group | `arrange.group` | **not yet** |
| Rotate | `arrange.rotate` | **not yet** |
| Colors | `pageLayout.themeColors` | **not yet** |
| Fonts | `pageLayout.themeFonts` | **not yet** |
| Effects | `pageLayout.themeEffects` | **not yet** |
| Background | `pageLayout.background` | **not yet** |
| Page Setup… | `pageLayout.pageSetup` | menu, dialog |

## Format

| Command | Id | How |
| --- | --- | --- |
| Format Selection | `chart.formatSelection` | **not yet** |
| Shape Fill | `chart.shapeFill` | **not yet** |
| Shape Outline | `chart.shapeOutline` | **not yet** |

## Table Design

| Command | Id | How |
| --- | --- | --- |
| Resize Table | `table.resize` | menu, dialog |
| Remove Duplicates | `table.removeDuplicates` | menu |
| Summarize with PivotTable | `table.summarizePivot` | **not yet** |

## Automate

| Command | Id | How |
| --- | --- | --- |
| Record Actions | `automate.recordActions` | **not yet** |
| New Script | `automate.newScript` | **not yet** |
| All Scripts | `automate.allScripts` | **not yet** |
| Trust Scripts | `automate.trustScripts` | **not yet** |

## Draw

| Command | Id | How |
| --- | --- | --- |
| Pen | `draw.pen` | **not yet** |
| Eraser | `draw.eraser` | **not yet** |
| Lasso Select | `draw.lasso` | **not yet** |
| Ink to Shape | `draw.inkToShape` | **not yet** |

## PivotTable Analyze

| Command | Id | How |
| --- | --- | --- |
| Calculated Field | `pivot.calculatedField` | **not yet** |
| Field List | `pivot.fieldList` | **not yet** |
| Value Field Settings | `pivot.valueSettings` | **not yet** |
| Group Field | `pivot.group` | **not yet** |
| Expand/Collapse Field | `pivot.collapse` | **not yet** |
| Refresh | `pivot.refresh` | **not yet** |
| Change Data Source | `pivot.changeSource` | **not yet** |
| PivotTable Options | `pivot.options` | **not yet** |
| Delete PivotTable | `pivot.delete` | **not yet** |

## PivotTable Design

| Command | Id | How |
| --- | --- | --- |
| PivotTable Layout | `pivot.layout` | **not yet** |
| Grand Totals | `pivot.grandTotals` | **not yet** |
| Subtotals | `pivot.subtotals` | **not yet** |
| Report Layout | `pivot.reportLayout` | **not yet** |
| PivotTable Styles | `pivot.style` | **not yet** |

## Not in a menu

| Command | Id | How |
| --- | --- | --- |
| Encode Workbook | `file.saveBytes` | **not yet** |
| Default Column Width for New Workbooks | `options.newWorkbookColumnWidth` | **not yet** |
| Enter Cell | `cell.set` | typing in a cell |
| Set Values | `range.setValues` | typing in a cell |
| Fill Range With Input | `range.fill` | **not yet** |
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
| Move Columns | `sheet.moveColumns` | **not yet** |
| Activate Sheet | `sheet.activate` | the sheet tabs |
| Next Sheet | `sheet.next` | Ctrl+PageDown |
| Previous Sheet | `sheet.previous` | Ctrl+PageUp |
| Totals Function | `table.totalFunction` | **not yet** |
| Chart Recommendations | `insert.chartRecommendations` | **not yet** |
| Delete Chart | `chart.delete` | **not yet** |
| Edit Text Box | `shape.setText` | **not yet** |
| Delete Object | `object.delete` | **not yet** |
| Move Object | `object.move` | **not yet** |
| Object Properties | `object.setAnchorMode` | **not yet** |
| Open Hyperlink | `link.open` | **not yet** |
| Reply | `review.replyComment` | dialog |
| Resolve Thread | `review.resolveComment` | **not yet** |
| Format Control | `control.format` | **not yet** |
| Assign Action | `control.assign` | **not yet** |
| Change Control Value | `control.setValue` | **not yet** |
| Press Button | `control.press` | **not yet** |
| Form Controls | `control.list` | **not yet** |
| Edit Equation | `equation.edit` | **not yet** |
| Filter Column | `data.filterBy` | dialog |
| Check Value Against Validation | `data.validate` | **not yet** |
| Validation List Items | `data.validationList` | the button beside a cell with a list |
| Show Outline Levels | `data.showLevels` | the numbered buttons beside the headers |
| List Functions | `formulas.functions` | **not yet** |
| Delete Name | `formulas.deleteName` | dialog |
| Convert to Number | `formulas.convertToNumber` |  |
| Evaluate | `formulas.evaluate` | **not yet** |
| Show Zeros | `view.showZeros` |  |
| Show Page Breaks | `view.showPageBreaks` | **not yet** |
| Show Outline Symbols | `view.showOutlineSymbols` | **not yet** |
| Show Objects | `view.showObjects` | **not yet** |
| Show Sheet Tabs | `view.showSheetTabs` | **not yet** |
| Show Horizontal Scroll Bar | `view.showHorizontalScrollBar` | **not yet** |
| Show Vertical Scroll Bar | `view.showVerticalScrollBar` | **not yet** |
| Default Accounting Currency | `options.defaultAccounting` | **not yet** |
| Region | `app.region` | **not yet** |
| Customize Status Bar | `view.statusBar` | **not yet** |
| Inspect Workbook | `document.inspect` | **not yet** |
| Read Range | `sheet.read` | **not yet** |
| Get Cell | `cell.get` | **not yet** |
| Selection Statistics | `selection.stats` | the status bar |
| Undo History | `history.list` | **not yet** |
| List Commands | `app.commands` | the menus |
| Set Scatter Series X Range | `chart.setScatterSeriesX` | **not yet** |
| Resize Chart Data | `chart.setValuesRange` | **not yet** |
| Run Script | `automate.runScript` | **not yet** |
| Delete Script | `automate.deleteScript` | **not yet** |
| Stop Action | `automate.stopAction` | **not yet** |
| Toggle Checkbox | `cell.toggleCheckbox` | **not yet** |
| List Macros | `macro.list` | **not yet** |
| Get Macro | `macro.get` | **not yet** |
| Save Macro | `macro.save` | **not yet** |
| Delete Macro | `macro.delete` | **not yet** |
| Rename Macro | `macro.rename` | **not yet** |
| Run Macro | `macro.run` | **not yet** |
| Check Macro | `macro.check` | **not yet** |
| Step Into | `macro.debug` | **not yet** |
| Ink Stroke | `draw.stroke` | **not yet** |
| Format WordArt | `wordArt.set` | **not yet** |
| Add to Dictionary | `review.addToDictionary` | **not yet** |
| Change | `review.changeSpelling` | **not yet** |
| Solver Reports | `data.solverReport` | **not yet** |
| Save Model | `data.solverSaveModel` | **not yet** |
| Load Model | `data.solverLoadModel` | **not yet** |
| Reset All | `data.solverReset` | **not yet** |
| PivotTable Fields | `pivot.fields` | **not yet** |
| PivotTables | `pivot.list` | **not yet** |
| Add Field | `pivot.addField` | **not yet** |
| Remove Field | `pivot.removeField` | **not yet** |
| Move Field | `pivot.moveField` | **not yet** |
| Filter Items | `pivot.filter` | **not yet** |
| Sort Field | `pivot.sort` | **not yet** |
| Show Details | `pivot.showDetails` | **not yet** |
| Set Python Code | `python.set` | **not yet** |
| Python Output | `python.output` | **not yet** |
| Toggle Slicer Value | `slicer.toggle` | **not yet** |
| Clear Slicer Filter | `slicer.selectAll` | **not yet** |
| Clear Slicer Filter | `slicer.clear` | **not yet** |
| Delete Slicer | `slicer.delete` | **not yet** |
| Add Scenario | `data.scenarioAdd` | dialog |
| Show Scenario | `data.scenarioShow` | dialog |
| Delete Scenario | `data.scenarioDelete` | dialog |
| Scenario Summary | `data.scenarioSummary` | dialog |
| Add Totals | `analysis.addTotal` | **not yet** |
| Add Sparklines | `analysis.addSparklines` | **not yet** |
