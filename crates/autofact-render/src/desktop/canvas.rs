//! CPU raster primitives and typography.
use super::*;

pub(super) struct Canvas<'a> {
    pub(super) buf: &'a mut [u32],
    pub(super) w: i32,
    pub(super) h: i32,
    pub(super) clip: Option<Rect>,
}
impl<'a> Canvas<'a> {
    pub(super) fn new(buf: &'a mut [u32], w: usize, h: usize) -> Self {
        Self {
            buf,
            w: w as i32,
            h: h as i32,
            clip: None,
        }
    }
    pub(super) fn pixel(&mut self, x: i32, y: i32, col: u32) {
        if x < 0
            || y < 0
            || x >= self.w
            || y >= self.h
            || self.clip.map_or(false, |r| !r.contains(x as f32, y as f32))
        {
            return;
        }
        let dst = &mut self.buf[(y * self.w + x) as usize];
        let a = col >> 24;
        if a == 255 || *dst == 0 {
            *dst = col;
            return;
        }
        if a == 0 {
            return;
        }
        let da = *dst >> 24;
        let oa = a + da * (255 - a) / 255;
        if oa == 0 {
            return;
        }
        let mut out = oa << 24;
        for sh in [0, 8, 16] {
            let v = (((col >> sh) & 255) * a + ((*dst >> sh) & 255) * da * (255 - a) / 255) / oa;
            out |= v << sh;
        }
        *dst = out;
    }
    pub(super) fn rect(&mut self, r: Rect, col: u32, radius: i32) {
        let rr = radius.min(r.w / 2).min(r.h / 2).max(0);
        for y in r.y.max(0)..(r.y + r.h).min(self.h) {
            for x in r.x.max(0)..(r.x + r.w).min(self.w) {
                if rr > 0 {
                    let dx = (rr - (x - r.x).min(r.x + r.w - 1 - x)).max(0);
                    let dy = (rr - (y - r.y).min(r.y + r.h - 1 - y)).max(0);
                    if dx * dx + dy * dy > rr * rr {
                        continue;
                    }
                }
                self.pixel(x, y, col);
            }
        }
    }
    pub(super) fn outline(&mut self, r: Rect, col: u32, rad: i32) {
        for x in r.x + rad..r.x + r.w - rad {
            self.pixel(x, r.y, col);
            self.pixel(x, r.y + r.h - 1, col);
        }
        for y in r.y + rad..r.y + r.h - rad {
            self.pixel(r.x, y, col);
            self.pixel(r.x + r.w - 1, y, col);
        }
        for sy in [-1, 1] {
            for sx in [-1, 1] {
                let cx = if sx < 0 {
                    r.x + rad
                } else {
                    r.x + r.w - rad - 1
                };
                let cy = if sy < 0 {
                    r.y + rad
                } else {
                    r.y + r.h - rad - 1
                };
                for a in 0..=rad {
                    let b = ((rad * rad - a * a) as f32).sqrt().round() as i32;
                    self.pixel(cx + sx * a, cy + sy * b, col);
                    self.pixel(cx + sx * b, cy + sy * a, col);
                }
            }
        }
    }
    pub(super) fn line(&mut self, x: i32, y: i32, xx: i32, yy: i32, col: u32) {
        self.rect(Rect::new(x, y, (xx - x).max(1), (yy - y).max(1)), col, 0);
    }
    pub(super) fn panel(&mut self, r: Rect, accent: u32) {
        self.rect(r, PANEL, 12);
        self.outline(r, EDGE, 12);
        self.line(r.x + 12, r.y + 1, r.x + r.w - 12, r.y + 3, accent);
    }
    pub(super) fn glyph(ch: char, size: i32, bold: bool) -> Option<&'static [i32; 9]> {
        let sizes = [10, 11, 12, 13, 14, 17, 19, 22, 23, 27];
        let si = sizes.iter().position(|&n| n == size)?;
        let chars = ui_assets::GLYPHS.len() / 20;
        let ci = if (' '..='~').contains(&ch) {
            ch as usize - 32
        } else {
            95 + ui_assets::GLYPHS[95..chars]
                .iter()
                .position(|g| g[0] == ch as i32)?
        };
        ui_assets::GLYPHS.get((si * 2 + usize::from(bold)) * chars + ci)
    }
    pub(super) fn measure(text: &str, size: i32, bold: bool) -> f32 {
        text.chars()
            .map(|ch| Self::glyph(ch, size, bold).map_or(size as f32 * 0.6, |g| g[7] as f32 / 64.))
            .sum()
    }
    pub(super) fn text(&mut self, text: &str, x: i32, y: i32, size: i32, bold: bool, color: u32) {
        let mut xx = x as f32;
        for ch in text.chars() {
            if let Some(g) = Self::glyph(ch, size, bold) {
                for gy in 0..g[6] {
                    for gx in 0..g[5] {
                        let alpha = ui_assets::FONT[(g[8] + gy * g[5] + gx) as usize] as u32;
                        self.pixel(
                            xx.round() as i32 + g[3] + gx,
                            y + g[4] + gy,
                            ((color >> 24) * alpha / 255) << 24 | (color & 0xffffff),
                        );
                    }
                }
                xx += g[7] as f32 / 64.;
            } else {
                xx += size as f32 * 0.6;
            }
        }
    }
    pub(super) fn center(&mut self, text: &str, r: Rect, size: i32, bold: bool, col: u32) {
        let lines: Vec<_> = text.split('\n').collect();
        let lineh = size + 5;
        let yy = r.y + (r.h - lines.len() as i32 * lineh) / 2 + size;
        for (i, l) in lines.iter().enumerate() {
            let x = r.x + (r.w - Self::measure(l, size, bold).round() as i32) / 2;
            self.text(l, x, yy + i as i32 * lineh, size, bold, col);
        }
    }
    pub(super) fn wrap(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        width: i32,
        size: i32,
        lineh: i32,
        bold: bool,
        col: u32,
    ) -> i32 {
        let mut line = String::new();
        let mut yy = y;
        for word in text.split_whitespace() {
            let test = if line.is_empty() {
                word.into()
            } else {
                format!("{line} {word}")
            };
            if Self::measure(&test, size, bold) > width as f32 && !line.is_empty() {
                self.text(&line, x, yy, size, bold, col);
                line = word.into();
                yy += lineh;
            } else {
                line = test;
            }
        }
        if !line.is_empty() {
            self.text(&line, x, yy, size, bold, col);
        }
        yy + lineh
    }
    pub(super) fn mono_glyph(ch: char, size: f32, bold: bool) -> Option<&'static [i32; 9]> {
        let si = mono_assets::SIZES.iter().position(|&n| n == size)?;
        let ci = if (' '..='~').contains(&ch) {
            ch as usize - 32
        } else {
            95 + mono_assets::GLYPHS[95..mono_assets::CHAR_COUNT]
                .iter()
                .position(|g| g[0] == ch as i32)?
        };
        mono_assets::GLYPHS.get((si * 2 + usize::from(bold)) * mono_assets::CHAR_COUNT + ci)
    }
    pub(super) fn mono_measure(text: &str, size: f32, bold: bool) -> f32 {
        text.chars()
            .map(|ch| Self::mono_glyph(ch, size, bold).map_or(size * 0.6, |g| g[7] as f32 / 64.))
            .sum()
    }
    pub(super) fn mono(&mut self, text: &str, x: i32, y: i32, size: f32, bold: bool, color: u32) {
        let mut xx = x as f32;
        for ch in text.chars() {
            if let Some(g) = Self::mono_glyph(ch, size, bold) {
                for gy in 0..g[6] {
                    for gx in 0..g[5] {
                        let alpha = mono_assets::FONT[(g[8] + gy * g[5] + gx) as usize] as u32;
                        self.pixel(
                            xx.round() as i32 + g[3] + gx,
                            y + g[4] + gy,
                            ((color >> 24) * alpha / 255) << 24 | (color & 0xffffff),
                        );
                    }
                }
                xx += g[7] as f32 / 64.;
            } else {
                xx += size * 0.6;
            }
        }
    }
    pub(super) fn mono_wrap(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        width: i32,
        size: f32,
        line_height: i32,
        bold: bool,
        color: u32,
    ) {
        let mut line = String::new();
        let mut yy = y;
        for word in text.split_whitespace() {
            let next = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && Self::mono_measure(&next, size, bold) > width as f32 {
                self.mono(&line, x, yy, size, bold, color);
                yy += line_height;
                line = word.to_string();
            } else {
                line = next;
            }
        }
        self.mono(&line, x, yy, size, bold, color);
    }
    pub(super) fn mono_right(
        &mut self,
        text: &str,
        right: i32,
        y: i32,
        size: f32,
        bold: bool,
        color: u32,
    ) {
        self.mono(
            text,
            right - Self::mono_measure(text, size, bold).round() as i32,
            y,
            size,
            bold,
            color,
        );
    }
    pub(super) fn gradient(&mut self, r: Rect, top: u32, bottom: u32, radius: i32) {
        // One rounded silhouette, interpolated in sRGB like the reference CSS gradient.
        let rad = radius.min(r.w / 2).min(r.h / 2).max(0);
        for yy in 0..r.h {
            let mut color = 0u32;
            for sh in [0, 8, 16, 24] {
                let a = ((top >> sh) & 255) as i32;
                let b = ((bottom >> sh) & 255) as i32;
                color |= ((a + (b - a) * yy / (r.h - 1).max(1)) as u32) << sh;
            }
            let corner = if yy < rad {
                rad - yy - 1
            } else if yy >= r.h - rad {
                yy - (r.h - rad)
            } else {
                0
            };
            let inset = if corner > 0 {
                rad - ((rad * rad - corner * corner) as f32).sqrt().floor() as i32
            } else {
                0
            };
            self.rect(
                Rect::new(r.x + inset, r.y + yy, r.w - 2 * inset, 1),
                color,
                0,
            );
        }
    }
    pub(super) fn icon(&mut self, index: usize, x: i32, y: i32, size: i32) {
        if index >= ui_assets::ICONS.len() / (46 * 46 * 4) {
            return;
        }
        let offset = index * 46 * 46 * 4;
        for dy in 0..size {
            for dx in 0..size {
                let p = offset + ((dy * 46 / size) * 46 + dx * 46 / size) as usize * 4;
                let a = ui_assets::ICONS[p + 3] as u32;
                let col = (a << 24)
                    | ((ui_assets::ICONS[p] as u32) << 16)
                    | ((ui_assets::ICONS[p + 1] as u32) << 8)
                    | ui_assets::ICONS[p + 2] as u32;
                self.pixel(x + dx, y + dy, col);
            }
        }
    }
}
