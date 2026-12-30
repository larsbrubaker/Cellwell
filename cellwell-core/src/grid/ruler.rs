//! The rulers of the page layout view: inches along the pages in view, counted from the margins,
//! whose edges can be dragged.

use agg_gui::grid::Area;
use agg_gui::text::measure_advance;
use agg_gui::{CursorIcon, DrawCtx, Point};
use serde_json::json;

use super::Grid;
use super::input::Drag;
use super::paint::Painter;
use crate::geometry::View;
use crate::strips::{DIM, FIELD, RULE, STRIP};

/// The room a ruler takes beside the headers.
pub(super) const RULER: f64 = 18.0;
/// How near a margin's edge the pointer has to come.
const NEAR: f64 = 4.0;
const NUMBERS: f64 = 9.0;
/// The least there is left between two margins, in inches.
const LEAST: f64 = 0.5;

/// A page along a ruler, in window pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Along {
    /// Where the paper starts and ends.
    pub paper: (f64, f64),
    /// Where its margins do.
    pub inner: (f64, f64),
}

/// The edge of a margin, while it is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Edge {
    /// Whether it is on the ruler beside the rows.
    rows: bool,
    /// Whether it is the margin at the end of the page.
    far: bool,
    page: Along,
    inch: f64,
    /// Where it is now.
    at: f64,
    /// From the pointer to the edge, which stays as it was taken.
    grab: f64,
}

impl Edge {
    pub fn cursor(self) -> CursorIcon {
        if self.rows {
            CursorIcon::ResizeRow
        } else {
            CursorIcon::ResizeColumn
        }
    }

    pub fn moved(self, pos: Point) -> Edge {
        let at = if self.rows { pos.y } else { pos.x } + self.grab;
        let least = LEAST * self.inch;
        let (paper, inner) = (self.page.paper, self.page.inner);
        let (from, to) = if self.far {
            (inner.0 + least, paper.1)
        } else {
            (paper.0, inner.1 - least)
        };
        Edge {
            at: at.clamp(from.min(to), to),
            ..self
        }
    }

    /// The margin it would leave, in hundredths of an inch.
    fn inches(self) -> f64 {
        let wide = if self.far {
            self.page.paper.1 - self.at
        } else {
            self.at - self.page.paper.0
        };
        (wide / self.inch * 100.0).round() / 100.0
    }

    fn name(self) -> &'static str {
        match (self.rows, self.far) {
            (false, false) => "left",
            (false, true) => "right",
            (true, false) => "top",
            (true, true) => "bottom",
        }
    }

    /// The line it stands for, and what is said beside it.
    pub fn shown(self, view: &View<'_>) -> (Area, String) {
        let line = if self.rows {
            Area::new(0.0, self.at - 0.5, view.width, self.at + 0.5)
        } else {
            Area::new(self.at - 0.5, 0.0, self.at + 0.5, view.height)
        };
        let (name, inches) = (self.name(), self.inches());
        let first = name[..1].to_uppercase();
        (
            line,
            format!("{first}{} margin: {inches}\u{2033}", &name[1..]),
        )
    }
}

/// How far apart the marks are: eighths of an inch when there is room, else halves or whole ones.
fn marks(inch: f64) -> u32 {
    [8, 4, 2]
        .into_iter()
        .find(|n| inch / f64::from(*n) >= 6.0)
        .unwrap_or(1)
}

/// Every how many inches there is room for a number.
fn numbered(inch: f64) -> u32 {
    [1, 2, 5, 10]
        .into_iter()
        .find(|n| inch * f64::from(*n) >= 22.0)
        .unwrap_or(20)
}

impl Grid {
    /// Where the rulers are: beside the rows, and above the columns.
    fn rulers(&self) -> Option<[Area; 2]> {
        let lines = &self.lines.as_ref()?.2;
        if !lines.ruler {
            return None;
        }
        let view = self.view()?;
        let (x, y) = (lines.outline.gutter(true), lines.outline.gutter(false));
        Some([
            Area::new(x, view.header_h, x + RULER, view.height),
            Area::new(view.header_w, y, view.width, y + RULER),
        ])
    }

    /// The edge of a margin under the pointer, or whether it is on a ruler at all.
    pub(super) fn edge_at(&self, pos: Point) -> Option<Option<Edge>> {
        let on = self.rulers()?.map(|a| a.contains(pos));
        let rows = on[0];
        if !on.contains(&true) {
            return None;
        }
        let view = self.view()?;
        let paper = self.lines.as_ref()?.2.paper.as_ref()?;
        let inch = paper.inch(&view);
        let at = if rows { pos.y } else { pos.x };
        let edges = paper.along(&view, rows).into_iter().flat_map(|page| {
            [(false, page.inner.0), (true, page.inner.1)].map(|(far, edge)| Edge {
                rows,
                far,
                page,
                inch,
                at: edge,
                grab: edge - at,
            })
        });
        let near = edges.filter(|e| e.grab.abs() <= NEAR);
        Some(near.min_by(|a, b| a.grab.abs().total_cmp(&b.grab.abs())))
    }

    /// Gives the margin the width it was dragged to, on every page.
    pub(super) fn drop_edge(&mut self, edge: Edge) {
        agg_gui::animation::request_draw();
        let was = if edge.far {
            edge.page.inner.1
        } else {
            edge.page.inner.0
        };
        if (edge.at - was).abs() < 1.0 {
            return;
        }
        let params = json!({edge.name(): edge.inches()});
        self.book.borrow_mut().run("pageLayout.margins", params);
    }

    pub(super) fn paint_rulers(&self, ctx: &mut dyn DrawCtx) {
        let (Some([left, top]), Some(view)) = (self.rulers(), self.view()) else {
            return;
        };
        let Some(paper) = self.lines.as_ref().and_then(|l| l.2.paper.as_ref()) else {
            return;
        };
        let font = self.fonts.ui();
        let mut p = Painter {
            ctx,
            height: view.height,
        };
        p.ctx.set_font(std::sync::Arc::clone(&font));
        p.ctx.set_font_size(NUMBERS);
        let inch = paper.inch(&view);
        for (rows, strip) in [(true, left), (false, top)] {
            // A box this far along the ruler and across it.
            let turned = |along: (f64, f64), across: (f64, f64)| {
                if rows {
                    let x = strip.left;
                    Area::new(x + across.0, along.0, x + across.1, along.1)
                } else {
                    let y = strip.top;
                    Area::new(along.0, y + across.0, along.1, y + across.1)
                }
            };
            p.fill(strip, STRIP.now());
            p.clipped(strip, |p| {
                for page in paper.along(&view, rows) {
                    p.fill(turned(page.paper, (3.0, RULER - 4.0)), RULE.now());
                    p.fill(turned(page.inner, (3.0, RULER - 4.0)), FIELD.now());
                    // Both ways from the margin, as far as the paper goes.
                    let step = marks(inch);
                    let each = numbered(inch);
                    let gap = inch / f64::from(step);
                    let count = |far: f64| (far.abs() / gap) as i64;
                    let first = -count(page.inner.0 - page.paper.0);
                    let last = count(page.paper.1 - page.inner.0);
                    for i in first..=last {
                        let at = page.inner.0 + i as f64 * gap;
                        let whole = i % i64::from(step) == 0;
                        let inches = (i / i64::from(step)).unsigned_abs();
                        if whole && inches != 0 && inches % u64::from(each) == 0 {
                            let text = inches.to_string();
                            let wide = measure_advance(&font, &text, NUMBERS);
                            p.ctx.set_fill_color(DIM.now());
                            let (x, y) = if rows {
                                (strip.left + (RULER - 1.0 - wide) / 2.0, at + 3.0)
                            } else {
                                (at - wide / 2.0, strip.top + 12.0)
                            };
                            p.text(&text, x, y);
                        } else if i != 0 {
                            let half = if whole {
                                3.0
                            } else if i * 2 % i64::from(step) == 0 {
                                2.0
                            } else {
                                1.0
                            };
                            let mid = (RULER - 1.0) / 2.0;
                            let line = (at.round() - 0.5, at.round() + 0.5);
                            p.fill(turned(line, (mid - half, mid + half)), DIM.now());
                        }
                    }
                }
            });
            p.fill(
                turned(
                    if rows {
                        (strip.top, strip.bottom)
                    } else {
                        (strip.left, strip.right)
                    },
                    (RULER - 1.0, RULER),
                ),
                RULE.now(),
            );
        }
    }

    /// The edge that is held, if one is.
    pub(super) fn held_edge(&self) -> Option<Edge> {
        match self.drag {
            Some(Drag::Edge(edge)) => Some(edge),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_and_numbers_keep_their_distance() {
        for inch in [5.0, 12.0, 24.0, 50.0, 96.0, 400.0] {
            assert!(inch / f64::from(marks(inch)) >= 5.0, "{inch}");
            assert!(inch * f64::from(numbered(inch)) >= 22.0, "{inch}");
        }
    }

    #[test]
    fn margins_stay_on_the_paper_and_apart() {
        let page = Along {
            paper: (100.0, 900.0),
            inner: (150.0, 850.0),
        };
        let edge = |far| Edge {
            rows: false,
            far,
            page,
            inch: 100.0,
            at: 0.0,
            grab: 0.0,
        };
        let to = |far, x| edge(far).moved(Point::new(x, 0.0)).inches();
        assert_eq!(to(false, 175.0), 0.75);
        assert_eq!(to(false, 20.0), 0.0);
        assert_eq!(to(false, 2000.0), 7.0);
        assert_eq!(to(true, 800.0), 1.0);
        assert_eq!(to(true, 2000.0), 0.0);
        assert_eq!(to(true, 0.0), 7.0);
    }
}
