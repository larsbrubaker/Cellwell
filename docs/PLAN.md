# Cellwell: the plan

Cellwell is being taken to feature parity with [GridCraft](https://github.com/storytold/gridcraft).
This file says what that means, in what order it happens, and the rules it follows. Keep it current
when a decision changes.

## Why

Cellwell exists to make [agg-gui](https://github.com/larsbrubaker/agg-gui) stronger: to prove it
carries an app this complex, to find what it lacks, and to add that to it.

So there are two rules, and they decide most questions:

1. **Everything that is not interface comes from GridCraft, as a dependency.** Its crates are used
   unmodified, so its fixes and improvements arrive by moving one pinned revision. We do not copy
   its code, keep a fork, or write a second version of something its crates do.
2. **Everything that is interface is ours, on agg-gui.** GridCraft's egui layer is not used or
   ported. What agg-gui lacks is added to agg-gui, not worked around here.

Some logic that is not drawing lives in GridCraft's egui crate all the same (which references a
formula names and where, column completion). Our choice there is, in order: use what the engine's
crates already offer to do it; propose that GridCraft move it below its interface; write it here,
small, until they do.

## What is shared

| Crate | Used for |
| --- | --- |
| `gridcraft-engine` | sessions, 300+ commands, undo, clipboard, fill, sort, filter, pivots, printing, files |
| its re-exports (`core`, `model`, `numfmt`, `formula`, `functions`, `calc`, `xlsx`) | cells, styles, parsing, the function library |
| `gridcraft-chart` | charts and sparklines laid out as plain shapes, which we paint |
| `gridcraft-math` | equations laid out as glyphs and paths |

Every action goes through `Session::execute(id, params)`. `Session::commands()` lists each command
with its label, menu place, shortcut, parameters, and whether and why it is disabled; menus,
shortcuts and the ribbon are built from that, so a new command upstream shows up in our coverage
report the day the pin moves.

## What parity means

Parity is with **one pinned revision** (`Cargo.toml`), not with a moving target. A nightly check
reports what is new upstream; moving the pin is its own commit, with the tests run.

`docs/COVERAGE.md` is generated from the engine's command list: which commands a person can reach in
Cellwell, and which not yet. A test fails when it is out of date. It measures breadth only. Behaviour
in the grid, which no command list shows, is tracked in the milestones below.

Not planned: the translations, the MCP server and control channel, the macro and Python editors, the
updater, and several windows on one workbook. Each can be added later if wanted.

GridCraft calls itself alpha. Engine faults are reported to it, not patched here.

## Milestones

Each leaves Cellwell usable. An item is ticked when it works by mouse and keyboard, is tested, and
was seen working in the real window.

- [x] **0. Foundation.** Commands dispatched in one place with every interface request answered; the
  coverage report; CI, including a clone on its own; a browser build checked early.
- [x] **1. Files.** New, open, save, save as, close; a prompt for unsaved changes; a
  warning, before a file is replaced, of what the format cannot keep; recent files; settings kept
  between runs; copies of unsaved workbooks, offered after a crash; a warning before a file that
  another program changed is replaced. Files of text keep codes as they are, and say what they
  leave out.
- [x] **2. The grid by hand.** Resize and AutoFit rows and columns, fill handle, dragging cells,
  context menus, hiding, inserting and deleting; all of the engine's shortcuts; sheet tabs added,
  renamed, moved, coloured and hidden; status bar and zoom. *The cells in
  view that hold something, the active cell, charts and tabs are told to screen readers, as lists.
  Left: as a table and tabs, which agg-gui's main has roles for and no release does yet.*
- [x] **3. Entering formulas.** Formula bar and Name Box, pointing at cells, coloured references,
  completion, argument hints, Insert Function; composed input (Japanese, Chinese) begun on a cell. *Left: composed input
  is tested without a window, and still has to be tried with a real input method.*
- [x] **4. Toolbar and formatting.** One toolbar under the menus, in place of a ribbon with tabs: the
  menus already reach every command, and a ribbon would take four times the height from the grid.
  *Done: the toolbar, colours, format painter, Paste Special, Find and Replace, dialog fields that
  pick ranges on the grid, Format Cells, light and dark, and the styles of cells, tables and
  PivotTables picked from pictures.*
- [x] **5. Data.** Sort, filters, tables, validation, conditional format rules, names, outline,
  remove duplicates, text to columns. *Done: filter buttons with their list, search and conditions;
  the lists of cells whose values come from one; the outline beside the headers; hidden rows of a
  filtered list spared by deleting, filling and formatting, where the engine reaches them;
  rules and names in lists to add to, change and reorder; arrows for traced formulas. Solver, the
  forecast sheet and the analysis tools of milestone 8 came with them.*
- [x] **6. Objects.** Sparklines, charts, pictures, shapes, text boxes, links, comments. *Slicers,
  buttons, sliders, spin buttons and equations came with them.*
- [ ] **7. Pages.** Page setup, page breaks, page layout view, headers and footers, PDF, printing.
  *Done, the sheet background too, but for the page layout view, which waits for
  an agg-gui release. Printing goes through a PDF in the
  system's viewer, which knows the printers.*
- [x] **8. Analysis and the rest.** Pivot tables, Goal Seek, Solver, scenarios, protection, spelling,
  equations, form controls, and whatever the coverage report still lists.
  *Done, with macros, scripts and Quick Analysis. The coverage report says which commands are left out, and why.*

Throughout: every control has a name for screen readers and works from the keyboard; a test opens
every dialog to check the names. The rows of the lists in dialogs (names, rules, functions) are not
told yet: that too waits for the next agg-gui. Right-to-left
sheets wait for bidirectional text in agg-gui, which is a project of its own.

## How we work

- **Tests first.** `cellwell-core/tests` drives the whole app without a window. A bug gets a failing
  test before its fix. No test is weakened to pass.
- **State lives in the engine.** No second undo stack or selection.
- **Speed is measured.** `CELLWELL_BENCH` and `--rows 200000` before and after changes to the grid;
  the average frame stays under 10 ms. Nothing is done per frame for cells that are not in view.
- Files stay at or below 800 lines and begin with what they are for. No stubs or placeholders: a
  request Cellwell cannot serve yet is refused with a message that says so.
- A push must build for someone who clones only this repository, against released agg-gui.

## Moving the GridCraft pin

1. In `Cargo.toml`, set the `rev` of every `gridcraft-*` dependency.
2. Set `hayro-jbig2` in `[patch.crates-io]` to the `craft-libs` revision in GridCraft's own
   `Cargo.toml` at that commit.
3. `cargo test --release`, regenerate the coverage report, and read what became reachable or new.
