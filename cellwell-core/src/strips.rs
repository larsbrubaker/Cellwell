//! The one-line strips around the grid. Here, what both share; [`crate::bar`] is the formula bar
//! above the grid and [`crate::tabs`] the strip below it.

use agg_gui::{Color, DrawCtx};

pub(crate) const HEIGHT: f64 = 28.0;
pub(crate) const FONT_SIZE: f64 = 13.0;
pub(crate) const BASELINE: f64 = 10.0;

pub(crate) const STRIP: Color = Color::from_rgb8(0xf3, 0xf4, 0xf6);
pub(crate) const RULE: Color = Color::from_rgb8(0xd0, 0xd4, 0xda);
pub(crate) const TEXT: Color = Color::from_rgb8(0x20, 0x24, 0x2a);
pub(crate) const DIM: Color = Color::from_rgb8(0x6a, 0x72, 0x7d);
pub(crate) const ERROR: Color = Color::from_rgb8(0xb4, 0x23, 0x18);

pub(crate) fn fill(ctx: &mut dyn DrawCtx, color: Color, x: f64, y: f64, w: f64, h: f64) {
    ctx.set_fill_color(color);
    ctx.begin_path();
    ctx.rect(x, y, w, h);
    ctx.fill();
}

/// The boilerplate a leaf widget needs.
macro_rules! leaf {
    ($name:literal) => {
        fn type_name(&self) -> &'static str {
            $name
        }
        fn bounds(&self) -> Rect {
            self.bounds
        }
        fn set_bounds(&mut self, bounds: Rect) {
            self.bounds = bounds;
        }
        fn children(&self) -> &[Box<dyn Widget>] {
            &self.children
        }
        fn children_mut(&mut self) -> &mut Vec<Box<dyn Widget>> {
            &mut self.children
        }
        fn layout(&mut self, available: Size) -> Size {
            Size::new(available.width, crate::strips::HEIGHT)
        }
        fn keeps_focus_on_press(&self) -> bool {
            true
        }
    };
}

pub(crate) use leaf;
