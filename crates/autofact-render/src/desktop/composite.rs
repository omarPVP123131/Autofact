use super::*;
// Native modal composition helpers. No browser, extra font engine or image assets.
// CSS box-shadow uses a cached three-box Gaussian approximation. It is not claimed
// bit-identical to Chromium/Skia's rasterization; the strict screenshot gate decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ShadowKey {
    pub(super) viewport: (i32, i32),
    pub(super) rect: Rect,
    pub(super) radius: i32,
    pub(super) offset_y: i32,
    pub(super) blur: i32,
    pub(super) opacity: u8,
}
pub(super) struct ModalShadow {
    pub(super) key: ShadowKey,
    pub(super) alpha: Vec<u8>,
}

pub(super) fn shadow_box_pass(
    src: &[u16],
    dst: &mut [u16],
    width: usize,
    height: usize,
    radius: usize,
    horizontal: bool,
) {
    let (lines, length, stride) = if horizontal {
        (height, width, 1)
    } else {
        (width, height, width)
    };
    let divisor = (2 * radius + 1) as u32;
    for line in 0..lines {
        let start = if horizontal { line * width } else { line };
        let mut sum = 0u32;
        for i in 0..=radius.min(length - 1) {
            sum += src[start + i * stride] as u32;
        }
        for i in 0..length {
            dst[start + i * stride] = ((sum + divisor / 2) / divisor) as u16;
            if i >= radius {
                sum -= src[start + (i - radius) * stride] as u32;
            }
            if i + radius + 1 < length {
                sum += src[start + (i + radius + 1) * stride] as u32;
            }
        }
    }
}
impl ModalShadow {
    pub(super) fn new(key: ShadowKey) -> Self {
        let sigma = key.blur as f64 / 2.0;
        let ideal = (4.0 * sigma * sigma + 1.0).sqrt();
        let low = (ideal.floor() as usize) | 1;
        let low = if low as f64 > ideal {
            low.saturating_sub(2).max(1)
        } else {
            low
        };
        let high = low + 2;
        let m = ((12.0 * sigma * sigma - 3.0 * (low * low) as f64 - 12.0 * low as f64 - 9.0)
            / (-4.0 * low as f64 - 4.0))
            .round()
            .clamp(0.0, 3.0) as usize;
        let radii: Vec<usize> = (0..3)
            .map(|i| if i < m { (low - 1) / 2 } else { (high - 1) / 2 })
            .collect();
        let pad = radii.iter().sum::<usize>() + 2;
        let width = key.viewport.0.max(1) as usize;
        let height = key.viewport.1.max(1) as usize;
        let pw = width + 2 * pad;
        let ph = height + 2 * pad;
        let mut a = vec![0u16; pw * ph];
        let mut b = vec![0u16; pw * ph];
        let r = key.rect;
        let rad = key.radius.min(r.w / 2).min(r.h / 2).max(0) as f32;
        // Cast the uncut rounded panel, including portions outside the viewport.
        for y in 0..r.h.max(0) {
            for x in 0..r.w.max(0) {
                let mut coverage = 0u32;
                for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    let xx = x as f32 + dx;
                    let yy = y as f32 + dy;
                    let cx = xx.clamp(rad, r.w as f32 - rad);
                    let cy = yy.clamp(rad, r.h as f32 - rad);
                    if (xx - cx).powi(2) + (yy - cy).powi(2) <= rad * rad {
                        coverage += 1;
                    }
                }
                let px = r.x + x + pad as i32;
                let py = r.y + y + key.offset_y + pad as i32;
                if px >= 0 && py >= 0 && px < pw as i32 && py < ph as i32 {
                    a[py as usize * pw + px as usize] = (coverage * 65535 / 4) as u16;
                }
            }
        }
        for radius in radii {
            shadow_box_pass(&a, &mut b, pw, ph, radius, true);
            shadow_box_pass(&b, &mut a, pw, ph, radius, false);
        }
        let mut alpha = vec![0; width * height];
        for y in 0..height {
            for x in 0..width {
                alpha[y * width + x] = ((a[(y + pad) * pw + x + pad] as u32 * key.opacity as u32
                    + 32767)
                    / 65535) as u8;
            }
        }
        Self { key, alpha }
    }
}
impl DesktopUi {
    pub(crate) fn backdrop_sigma(&self, s: &Session) -> f32 {
        if !self.modal(s) {
            0.0
        } else if self.inventory {
            3.0
        } else {
            5.0
        }
    }
    pub(super) fn draw_modal_shadow(&mut self, s: &Session, c: &mut Canvas, r: Rect) {
        let (radius, offset_y, blur, opacity) = if self.inventory {
            (3, 22, 60, 217)
        } else if is_research(s) {
            (12, 24, 90, 187)
        } else {
            (12, 24, 80, 153)
        };
        let key = ShadowKey {
            viewport: self.viewport,
            rect: r,
            radius,
            offset_y,
            blur,
            opacity,
        };
        if self
            .shadow_cache
            .as_ref()
            .is_none_or(|cache| cache.key != key)
        {
            self.shadow_cache = Some(ModalShadow::new(key));
        }
        if let Some(cache) = &self.shadow_cache {
            for (i, &a) in cache.alpha.iter().enumerate() {
                if a > 0 {
                    c.pixel(i as i32 % c.w, i as i32 / c.w, (a as u32) << 24);
                }
            }
        }
    }
}

#[cfg(test)]
mod composite_tests {
    use super::*;
    use crate::{HudConfig, World};
    #[test]
    fn backdrop_uses_css_sigma_and_inventory_tint() {
        let s = Session::new(World::new(), HudConfig::from_preset("immersive"), 1100, 820);
        let mut ui = DesktopUi::default();
        assert_eq!(ui.backdrop_sigma(&s), 0.0);
        ui.inventory = true;
        assert_eq!(ui.backdrop_sigma(&s), 3.0);
        let mut image = vec![0; 1100 * 820];
        ui.draw_foreground(&s, &mut image, 1100, 820);
        // Outside shadow support, exact CSS backdrop RGBA: rgba(6,9,14,.62).
        assert_eq!(image[0], 0x9e06090e);
        ui.inventory = false;
        ui.settings = true;
        assert_eq!(ui.backdrop_sigma(&s), 5.0);
    }
    #[test]
    fn shadow_mask_is_symmetric_bounded_and_cached() {
        let key = ShadowKey {
            viewport: (160, 120),
            rect: Rect::new(50, 30, 60, 40),
            radius: 6,
            offset_y: 10,
            blur: 12,
            opacity: 153,
        };
        let mask = ModalShadow::new(key);
        assert_eq!(mask.alpha.len(), 160 * 120);
        assert!(mask.alpha.iter().all(|&v| v <= 153));
        assert!(mask.alpha[60 * 160 + 80] > 140);
        assert!(mask.alpha[85 * 160 + 80] > mask.alpha[15 * 160 + 80]);
        for y in 0..120 {
            for x in 0..80 {
                assert_eq!(mask.alpha[y * 160 + x], mask.alpha[y * 160 + 159 - x]);
            }
        }
        let s = Session::new(World::new(), HudConfig::from_preset("immersive"), 320, 240);
        let mut ui = DesktopUi::default();
        ui.inventory = true;
        let mut image = vec![0; 320 * 240];
        ui.draw_foreground(&s, &mut image, 320, 240);
        let ptr = ui.shadow_cache.as_ref().unwrap().alpha.as_ptr();
        ui.draw_foreground(&s, &mut image, 320, 240);
        assert_eq!(ui.shadow_cache.as_ref().unwrap().alpha.as_ptr(), ptr);
    }
}
