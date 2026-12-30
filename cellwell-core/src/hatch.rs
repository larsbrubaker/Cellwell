//! Patterned fills. Each is eight by eight dots, repeated into a tile that is drawn dot for pixel,
//! as patterns turn to mud at any other size.

use std::collections::HashMap;
use std::sync::Arc;

use agg_gui::grid::Area;
use agg_gui::{Color, DrawCtx};
use gridcraft_engine::model::PatternType;

/// Dots across and down a tile. Most cells are smaller.
const TILE: u32 = 256;

/// Whether the dot at `x`, `y` is of the pattern's own colour.
fn dot(pattern: PatternType, x: u32, y: u32) -> bool {
    let (x, y) = (x % 8, y % 8);
    let (down, up) = ((x + 8 - y) % 4, (x + y) % 4);
    match pattern {
        PatternType::None => false,
        PatternType::Solid => true,
        PatternType::Gray75 => (x + 2 * y) % 4 != 0,
        PatternType::Gray50 => (x + y).is_multiple_of(2),
        PatternType::Gray25 => (x + 2 * y).is_multiple_of(4),
        PatternType::Gray125 => y.is_multiple_of(2) && (x + y).is_multiple_of(4),
        PatternType::Gray0625 => y.is_multiple_of(4) && (x + y / 2).is_multiple_of(4),
        PatternType::DarkHorizontal => y % 4 < 2,
        PatternType::DarkVertical => x % 4 < 2,
        PatternType::DarkDown => down < 2,
        PatternType::DarkUp => up < 2,
        PatternType::DarkGrid => (x / 2 + y / 2).is_multiple_of(2),
        PatternType::DarkTrellis => down < 2 || up < 2,
        PatternType::LightHorizontal => y.is_multiple_of(4),
        PatternType::LightVertical => x.is_multiple_of(4),
        PatternType::LightDown => down == 0,
        PatternType::LightUp => up == 0,
        PatternType::LightGrid => x.is_multiple_of(4) || y.is_multiple_of(4),
        PatternType::LightTrellis => down == 0 || up == 0,
    }
}

/// A patterned fill, ready to draw.
#[derive(Clone)]
pub struct Hatch(Arc<Vec<u8>>);

/// The fills in use, each made once.
#[derive(Default)]
pub struct Hatches(HashMap<(PatternType, [u8; 3], [u8; 3]), Hatch>);

impl Hatches {
    /// `ink` on `paper`.
    pub fn get(&mut self, pattern: PatternType, ink: [u8; 3], paper: [u8; 3]) -> Hatch {
        let make = || {
            let mut pixels = Vec::with_capacity((TILE * TILE * 4) as usize);
            for y in 0..TILE {
                for x in 0..TILE {
                    let [r, g, b] = if dot(pattern, x, y) { ink } else { paper };
                    pixels.extend([r, g, b, 255]);
                }
            }
            Hatch(Arc::new(pixels))
        };
        let made = self.0.entry((pattern, ink, paper)).or_insert_with(make);
        made.clone()
    }
}

impl Hatch {
    /// Fills `area`, which is Y down in a view of `height`. The dots stay in step with `origin`, a
    /// place that scrolls with the sheet, so that cells side by side make one pattern.
    pub fn paint(&self, ctx: &mut dyn DrawCtx, area: Area, height: f64, origin: (f64, f64)) {
        if area.is_empty() {
            return;
        }
        let scale = agg_gui::device_scale::device_scale().max(0.5);
        let size = f64::from(TILE) / scale;
        let step = 8.0 / scale;
        let first = |from: f64, origin: f64| origin + ((from - origin) / step).floor() * step;
        ctx.save();
        ctx.clip_rect(area.left, height - area.bottom, area.width(), area.height());
        let mut top = first(area.top, origin.1);
        while top < area.bottom {
            let mut left = first(area.left, origin.0);
            while left < area.right {
                let bottom = height - top - size;
                ctx.draw_image_rgba_arc(&self.0, TILE, TILE, left, bottom, size, size);
                left += size;
            }
            top += size;
        }
        ctx.restore();
    }
}

/// A colour's three parts, as the patterns are kept.
pub fn parts(color: Color) -> [u8; 3] {
    [color.r, color.g, color.b].map(|v| (v * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much ink each pattern has: the grays are named after it.
    #[test]
    fn patterns_are_as_dark_as_they_are_called() {
        let ink = |p| (0..64).filter(|i| dot(p, i % 8, i / 8)).count();
        assert_eq!(ink(PatternType::Gray75), 48);
        assert_eq!(ink(PatternType::Gray50), 32);
        assert_eq!(ink(PatternType::Gray25), 16);
        assert_eq!(ink(PatternType::Gray125), 8);
        assert_eq!(ink(PatternType::Gray0625), 4);
        for (dark, light) in [
            (PatternType::DarkHorizontal, PatternType::LightHorizontal),
            (PatternType::DarkVertical, PatternType::LightVertical),
            (PatternType::DarkDown, PatternType::LightDown),
            (PatternType::DarkUp, PatternType::LightUp),
            (PatternType::DarkTrellis, PatternType::LightTrellis),
        ] {
            assert!(ink(dark) > ink(light), "{dark:?}");
        }
    }
}
