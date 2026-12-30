# Cellwell

![Cellwell showing a sales workbook](readme_hero.png)

A spreadsheet drawn entirely with [agg-gui](https://github.com/larsbrubaker/agg-gui). It exists to
show what agg-gui can do in a demanding app, and to find what it still lacks.

Workbooks, formulas and XLSX files are handled by the engine of
[GridCraft](https://github.com/storytold/gridcraft) (MIT OR Apache-2.0), used unmodified. This
project is not affiliated with GridCraft.

It is on its way to doing everything GridCraft does: [the plan](docs/PLAN.md), and
[what can be reached so far](docs/COVERAGE.md).

**Keep a copy of files that matter.** The engine is young, and parts of a workbook that it does
not know can be missing after a save. Cellwell asks before it writes over a file it did not make,
or one that another program changed since it was opened.

Workbooks with unsaved changes are copied to Cellwell's own folder every few seconds. If the app stops
without saving them, it offers the copies the next time it starts; they are deleted when it closes as
it should. A workbook opened with a password is not copied, as the copy would have none.

## Run

You need Rust; the right version is picked up from `rust-toolchain.toml`.

```
cargo run --release -- file.xlsx
cargo run --release -- --sample sales      # or budget, grades
cargo run --release -- --rows 200000       # a made-up sheet, 20 columns wide
```

A file can also be dropped on the window.

| Keys | |
| --- | --- |
| Type, F2 or double-click | edit; Enter, Tab or a click elsewhere commits, Escape cancels |
| Alt/Option + Enter | a line break in the cell |
| Arrows, Page Up/Down, Home, End | move; with Shift extend, with Cmd/Ctrl jump |
| Tab in a table's last cell | starts another row of it |
| Alt/Option + Down | open the button of a filtered header or a cell with a list |
| Cmd/Ctrl + O, S, N, W | open, save, new, close |
| Cmd/Ctrl + C, X, V, Z, Y, A | copy, cut, paste, undo, redo, select all |
| Cmd/Ctrl + Shift + V | paste only the values |
| Cmd/Ctrl + B, I, U, 1 | bold, italic, underline, Format Cells |
| F6 | to the Name Box, and from there with Shift + Tab to the tools; F6 or Escape goes back |

| Mouse | |
| --- | --- |
| Drag or double-click a header's edge | resize, or fit to the content |
| Drag or double-click the square at a selection's corner | continue a series, or fill beside the data |
| Drag a selection's border | move the cells |
| Drag the line after frozen rows or columns | freeze more or fewer; at the start of the sheet, none |
| Right-click cells, headers or tabs | the commands for them |
| Drag, double-click a sheet tab | reorder, rename |
| The button in a filtered header, or beside a cell with a list | choose the values to show, or the value |
| The boxes beside the headers of grouped rows or columns | hide or show a group, or all of a level |
| Click or drag a chart, picture or shape | select or move it; its handles resize it, a double-click opens its dialog |
| Drag a field in the PivotTable Fields dialog | from the list or another area to where it belongs, or out of them all |
| Rest the pointer on a cell with a marked corner or a link | read the note or comment, or see where the link goes |
| Cmd/Ctrl + click a link | follow it; one that leaves the workbook shows its address and asks first |
| Click a slicer's values, with Cmd/Ctrl for several | filter its table; the header moves it, its cross shows all |
| Click or drag a button, slider or spin button | work it; a right click or Cmd/Ctrl + click takes hold of it instead |
| Cmd/Ctrl + wheel | zoom |

| In a formula | |
| --- | --- |
| Click or drag cells, or the arrows | put their address in; Shift stretches it, Cmd/Ctrl adds another |
| Click another sheet's tab first | the same with that sheet's cells |
| Ctrl/Cmd + Enter | puts what is typed in every selected cell |
| Tab | takes the function, name or table offered for the word being typed |
| F4 | goes round `A1`, `$A$1`, `A$1`, `$A1` |
| F2 | switches the arrows between pointing and moving the caret |

The toolbar shows how the active cell is formatted and changes the selection. Its
colours keep the ones used lately, and take any other as six digits. The format painter
(the brush) gives the next cells selected the formats of these ones; Escape puts it down. A window
too narrow for the whole toolbar leaves its last tools out; the menus have them all.

Find, Replace and the dialogs that ask for cells are windows beside the grid. While one asks for
cells, clicking or dragging on the grid, on any sheet, fills the field.

Letters that a cell's font lacks (Chinese, Japanese, Korean, Thai, the scripts of India, signs) are
taken from the system's fonts. Hebrew and Arabic are read from right to left with their numbers the right way
round in the cells; the formula bar and the cell being edited still show such a line all one way.

The Name Box, left of the formula, goes to an address or name typed in it, and names the selection
when the name is new. The menus show the rest.

A selected chart, picture or shape has its commands in the Chart Design and Format menus and on a right
click. The arrows nudge it (Shift for ten times as far), Tab goes to the next one, Enter opens its
dialog, Delete removes it and Escape lets go of it. Copy puts a picture of it on the clipboard, for any program. Shift + click takes several, to
move, delete or align (Page Layout > Arrange) together.

Print and Print Preview open the pages as a PDF in the system's viewer, to be printed from there. View >
Page Break Preview shows on the grid where the pages divide.

In a filtered list what is done goes to the rows shown: they are cleared, filled, copied, formatted and
deleted without the hidden ones between them, and AutoSum adds up only them. What would lose or mix up
something without showing it asks first: merging cells that hold something, sorting one column of a list,
splitting text over other cells, saving to a file that cannot hold everything.

Codes in a CSV file, such as `00123` or an ID of 20 digits, stay as the file has them: read as numbers they
would lose their zeros or last digits, and saving would lose them from the file. So does `3-4`, which would
become a day of this year.

A formula typed in a table goes down its whole column, a number typed right above a total is counted in it,
and web and mail addresses become links, each as a step of its own to undo. An entry below a list looks
like the list.

A PivotTable sums up a list by its columns. Its field list puts them in rows, columns, values and
filters, and its own menus appear while the active cell is in it.

Data > Quick Analysis adds totals or sparklines beside the selected block. Whole columns dragged by
their border and dropped with Shift go in between the others.

Insert > Draw has a pen and an eraser; Escape puts them down. Home > Draw Border does the same for
borders. Page Layout > Background lays a picture
under the cells.

In Page Break Preview the lines between pages are dragged; one dropped outside the printed cells is
taken out. View > New Window shows another place in the same workbook, and the File menu switches
between windows.

View > Macros runs, renames and deletes macros; Record Macro keeps what is done until it is picked again,
and Ctrl+Shift with a macro's letter runs it. Steps... lists what a macro does, to change, reorder or
turn off, and runs it one step at a time. File > Options holds the engine's preferences.

View > Appearance makes the interface light, dark or the same as the system; the sheet stays white.
That choice, the files opened lately and the engine's preferences are kept in `settings.json` in the
system's folder for such things, under `Cellwell`.

`CELLWELL_SCREENSHOT=out.png` draws one picture and exits; `CELLWELL_BENCH=400` scrolls that
many frames and prints their times. `cargo test --release` drives the whole app without a window.

## Not drawn yet

The page layout view of a right-to-left sheet, which shows it left to right. Colour emoji: agg-gui draws letters from their outlines, and those are
pictures. In PDFs, and so in print, letters that are not Western, Chinese or Japanese can come out as
others (Russian, Greek, Hebrew, Korean, Thai): the engine has no fonts for them yet, and Cellwell says so when it
happens. Only one table or list on a
sheet can be filtered at a time, which is the engine's limit.

## What agg-gui lacks for this

Found while building; the fixes belong in agg-gui.

- **Tab in modal sheets.** `ModalSheet` swallowed Tab, so the keyboard could not leave a dialog's first
  field, and Ctrl+Tab went on to the widgets behind the sheet. Fixed in agg-gui, not yet released; until
  then Cellwell moves the keyboard on itself.
- **A complete data grid widget.** agg-gui's `grid` module works out where the cells are (scrolling
  both ways, frozen panes, hidden lines, zoom), and Cellwell uses it. Selecting ranges, scrolling
  while dragging past an edge and merged cells are still written here.
- **Curves drawn through a scale.** Round shapes made for a zoomed or turned drawing showed corners, and
  on a 2x screen every curve had half the points it should. Fixed in agg-gui, not yet released.
- **Turned text.** Text at an angle had no smoothed edges on the graphics card. Fixed in agg-gui, not yet
  released.
- **Space between a grid's lines.** Each row began exactly where the last one ended, so pages could not
  be shown apart. Fixed in agg-gui, not yet released; the page layout view waits for it.
- **Lines in two directions.** agg-gui draws a line the way its first letter runs, so the digits in a
  Hebrew or Arabic one came out backwards, and it falls back on other fonts a letter at a time, which
  breaks up scripts whose letters join. Cellwell takes the lines of its cells apart itself; text fields
  would need it in agg-gui.
- **Smaller scroll bar issues.** `ScrollbarAxis::page_at` checks only the position along the track,
  so a caller that does not also check `pos_in_hover` pages on any click. Offsets are rounded to
  whole pixels.
- **System windows that block.** On macOS a window that blocks the event loop from
  `ShellHost::on_idle`, as `rfd::FileDialog` does, keeps winit's timer going off and a processor core
  busy. Cellwell uses rfd's async windows there; agg-gui-shell's guide should say so.
- **Sheet tabs.** `DocumentTabs` is made for documents: it always has a close button, and has no
  tab colours. The tabs here are Cellwell's own.
- **Scroll bars over a light page in a dark interface.** Their colours come only from the theme, so
  the light thumb would vanish on white cells. Cellwell paints a dark track beneath.
- **Disabled toolbar buttons.** A disabled `Button::with_ghost` is painted as a grey box, where an
  idle one is clear.
- **Right-to-left layout.**

## Licence

MIT, see [LICENSE](LICENSE). The GridCraft engine is a dependency under its own licence (MIT OR
Apache-2.0).
