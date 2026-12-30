//! The outline of grouped rows and columns, in a gutter beside the headers: a bracket and a
//! button for each group, and a button for each level. The engine finds the groups and opens and
//! closes them.

use agg_gui::grid::Area;
use agg_gui::text::measure_advance;
use agg_gui::{DrawCtx, Point};
use gridcraft_engine::outline::{OutlineGroup, groups_with, max_level, summary_before};
use serde_json::json;

use super::paint::Painter;
use super::{Grid, HEADER_H};
use crate::commands::Invoke;
use crate::geometry::{View, col_name};
use crate::strips::{DIM, FIELD, RULE, STRIP};

/// The room one level takes across the gutter.
const STEP: f64 = 15.0;
const EDGE: f64 = 4.0;
/// Half a button's side.
const HALF: f64 = 5.5;

/// The groups of a sheet's rows and of its columns, and how deep each goes.
#[derive(Default)]
pub struct Outline {
    rows: (Vec<OutlineGroup>, u8),
    cols: (Vec<OutlineGroup>, u8),
}

impl Outline {
    pub fn of(sheet: &gridcraft_engine::model::Sheet) -> Self {
        if !sheet.show_outline_symbols {
            return Self::default();
        }
        let of = |lines, rows| {
            (
                groups_with(lines, summary_before(sheet, rows)),
                max_level(lines),
            )
        };
        Self {
            rows: of(&sheet.rows, true),
            cols: of(&sheet.cols, false),
        }
    }

    fn side(&self, rows: bool) -> &(Vec<OutlineGroup>, u8) {
        if rows { &self.rows } else { &self.cols }
    }

    /// The gutter's width left of the row headers, or height above the column headers. There is
    /// a button for one level more than there are, which shows everything.
    pub fn gutter(&self, rows: bool) -> f64 {
        match self.side(rows).1 {
            0 => 0.0,
            deepest => (f64::from(deepest) + 1.0) * STEP + 2.0 * EDGE,
        }
    }
}

/// The middle of a level's place across the gutter.
fn across(level: u8) -> f64 {
    EDGE + (f64::from(level) - 0.5) * STEP
}

/// A box for `along` a gutter's direction and `across` it, for either gutter.
fn turned(rows: bool, along: (f64, f64), across: (f64, f64)) -> Area {
    if rows {
        Area::new(across.0, along.0, across.1, along.1)
    } else {
        Area::new(along.0, across.0, along.1, across.1)
    }
}

fn button(view: &View<'_>, rows: bool, along: f64, level: u8) -> Area {
    let mid = across(level);
    let area = turned(rows, (along - HALF, along + HALF), (mid - HALF, mid + HALF));
    outward(view, rows, area)
}

/// The gutter of the rows is at the outer side of their names, which can be the right one.
fn outward(view: &View<'_>, rows: bool, a: Area) -> Area {
    if rows && view.mirrored {
        Area::new(view.width - a.right, a.top, view.width - a.left, a.bottom)
    } else {
        a
    }
}

/// The middle of the button of a group, along the gutter; `None` when its summary line is hidden
/// or there is none. Hidden with its group's detail or not, it is where the next line begins.
fn handle(view: &View<'_>, rows: bool, group: &OutlineGroup) -> Option<f64> {
    let line = group.has_summary().then(|| group.summary() as usize)?;
    let (a, b) = if rows {
        view.row_span(line)
    } else {
        view.col_span(line)
    };
    (b - a > 1.0).then_some((a + b) / 2.0)
}

/// The stretches of a gutter with lines in them: frozen ones, and those that scroll.
fn bands(view: &View<'_>, rows: bool) -> Vec<(std::ops::Range<usize>, f64, f64)> {
    if rows {
        view.row_bands().collect()
    } else {
        view.col_bands().collect()
    }
}

impl Grid {
    fn outline(&self) -> Option<&Outline> {
        self.lines.as_ref().map(|l| &l.2.outline)
    }

    pub(super) fn paint_outline(&self, ctx: &mut dyn DrawCtx) {
        let (Some(view), Some(outline)) = (self.view(), self.outline()) else {
            return;
        };
        let font = self.fonts.ui();
        let mut p = Painter {
            ctx,
            height: view.height,
        };
        for rows in [true, false] {
            let wide = outline.gutter(rows);
            if wide == 0.0 {
                continue;
            }
            let length = if rows { view.height } else { view.width };
            let strip =
                |from: (f64, f64), to: (f64, f64)| outward(&view, rows, turned(rows, from, to));
            p.fill(strip((0.0, length), (0.0, wide)), STRIP.now());
            p.fill(strip((0.0, length), (wide - 1.0, wide)), RULE.now());
            for (lines, from, to) in bands(&view, rows) {
                p.clipped(strip((from, to), (0.0, wide)), |p| {
                    for group in &outline.side(rows).0 {
                        bracket(p, &view, rows, group, &lines);
                        if let Some(at) = handle(&view, rows, group) {
                            sign(p, button(&view, rows, at, group.level), group.collapsed);
                        }
                    }
                });
            }
            // The levels, beside the headers of the other direction.
            p.ctx.set_font(std::sync::Arc::clone(&font));
            p.ctx.set_font_size(10.0);
            for level in 1..=outline.side(rows).1 + 1 {
                let a = button(&view, rows, self.levels_at(&view, rows), level);
                p.fill(a, FIELD.now());
                p.frame(a, 1.0, DIM.now());
                let name = level.to_string();
                let wide = measure_advance(&font, &name, 10.0);
                p.ctx.set_fill_color(DIM.now());
                p.text(&name, (a.left + a.right - wide) / 2.0, a.bottom - 2.0);
            }
        }
    }

    /// Where the row of level buttons is, along the gutter.
    fn levels_at(&self, view: &View<'_>, rows: bool) -> f64 {
        if rows {
            view.header_h - HEADER_H / 2.0
        } else {
            let along = view.header_w - 14.0;
            if view.mirrored {
                view.width - along
            } else {
                along
            }
        }
    }

    /// What a press in a gutter does: `None` outside both of them.
    pub(super) fn outline_press(&mut self, pos: Point) -> Option<Option<Invoke>> {
        self.sync();
        let (view, outline) = (self.view()?, self.outline()?);
        let outer = if view.mirrored {
            view.width - pos.x
        } else {
            pos.x
        };
        let rows = if outer < outline.gutter(true) {
            true
        } else if pos.y < outline.gutter(false) {
            false
        } else {
            return None;
        };
        // A little more than the button, for an easier target.
        let hit = |along: f64, level: u8| {
            let a = button(&view, rows, along, level);
            Area::new(a.left - 2.0, a.top - 2.0, a.right + 2.0, a.bottom + 2.0).contains(pos)
        };
        let name = if rows { "rows" } else { "cols" };
        let levels = self.levels_at(&view, rows);
        if let Some(level) = (1..=outline.side(rows).1 + 1).find(|l| hit(levels, *l)) {
            return Some(Some(Invoke::new("data.showLevels", json!({name: level}))));
        }
        let along = if rows { pos.y } else { pos.x };
        let seen = bands(&view, rows)
            .iter()
            .any(|(_, from, to)| along >= *from && along < *to);
        let group = outline.side(rows).0.iter().find(|group| {
            seen && handle(&view, rows, group).is_some_and(|at| hit(at, group.level))
        });
        Some(group.map(|group| {
            let lines = if rows {
                format!("{}:{}", group.start + 1, group.end + 1)
            } else {
                format!("{}:{}", col_name(group.start), col_name(group.end))
            };
            let id = if group.collapsed {
                "data.showDetail"
            } else {
                "data.hideDetail"
            };
            Invoke::new(id, json!({name: lines, "level": group.level}))
        }))
    }
}

/// A group's bracket: a line along its lines, turned in at the end away from the button.
fn bracket(
    p: &mut Painter<'_>,
    view: &View<'_>,
    rows: bool,
    group: &OutlineGroup,
    lines: &std::ops::Range<usize>,
) {
    let from = (group.start as usize).max(lines.start);
    let to = (group.end as usize).min(lines.end.saturating_sub(1));
    if group.collapsed || from > to {
        return;
    }
    let span = |line| {
        if rows {
            view.row_span(line)
        } else {
            view.col_span(line)
        }
    };
    let turned_over = view.mirrored && !rows;
    let (first, last) = if turned_over { (to, from) } else { (from, to) };
    let (start, end) = (span(first).0 + 2.0, span(last).1);
    let mid = across(group.level).floor();
    p.fill(
        outward(view, rows, turned(rows, (start, end), (mid, mid + 1.0))),
        DIM.now(),
    );
    let tip = if group.summary_before != turned_over {
        end - 1.0
    } else {
        start
    };
    p.fill(
        outward(view, rows, turned(rows, (tip, tip + 1.0), (mid, mid + 5.0))),
        DIM.now(),
    );
}

/// A plus or a minus in a box.
fn sign(p: &mut Painter<'_>, a: Area, plus: bool) {
    p.fill(a, FIELD.now());
    p.frame(a, 1.0, DIM.now());
    let (x, y) = ((a.left + a.right) / 2.0, (a.top + a.bottom) / 2.0);
    p.fill(Area::new(x - 3.0, y - 0.5, x + 3.0, y + 0.5), DIM.now());
    if plus {
        p.fill(Area::new(x - 0.5, y - 3.0, x + 0.5, y + 3.0), DIM.now());
    }
}
