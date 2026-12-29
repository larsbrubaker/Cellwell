//! The one-line strips around the grid. Here, what both share; [`crate::bar`] is the formula bar
//! above the grid and [`crate::tabs`] the strip below it.

use agg_gui::{Color, DrawCtx};

pub(crate) const HEIGHT: f64 = 28.0;
pub(crate) const FONT_SIZE: f64 = 13.0;
pub(crate) const BASELINE: f64 = 10.0;

/// A colour of the interface: what it is when that is light, and when it is dark. The sheet
/// itself is paper, black on white unless the workbook says otherwise, and stays so.
#[derive(Clone, Copy)]
pub(crate) struct Ink(Color, Color);

impl Ink {
    pub const fn new(light: u32, dark: u32) -> Self {
        const fn color(v: u32) -> Color {
            Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8)
        }
        Self(color(light), color(dark))
    }

    pub fn now(self) -> Color {
        if is_dark() { self.1 } else { self.0 }
    }
}

pub(crate) fn is_dark() -> bool {
    agg_gui::current_visuals().is_dark()
}

pub(crate) const STRIP: Ink = Ink::new(0xf3f4f6, 0x26272b);
/// What is written on: fields, menus, the sheet tab in front.
pub(crate) const FIELD: Ink = Ink::new(0xffffff, 0x1b1c1f);
pub(crate) const RULE: Ink = Ink::new(0xd0d4da, 0x43454c);
pub(crate) const TEXT: Ink = Ink::new(0x20242a, 0xe6e7ea);
pub(crate) const DIM: Ink = Ink::new(0x6a727d, 0x9ea3ad);
pub(crate) const ERROR: Ink = Ink::new(0xb42318, 0xff8a7e);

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
