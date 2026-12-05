use super::*;
// Research-only vector coverage. Geometry comes from CSS, not screenshot masks.
// Supersampling is restricted to edge pixels; opaque interiors use exact fills.
pub(super) fn research_coverage(rect: [f32; 4], rx: f32, ry: f32, x: i32, y: i32) -> f32 {
    let [left, top, width, height] = rect;
    if width <= 0. || height <= 0. {
        return 0.;
    }
    let right = left + width;
    let bottom = top + height;
    let rx = rx.max(0.).min(width / 2.);
    let ry = ry.max(0.).min(height / 2.);
    let overlap = ((right.min(x as f32 + 1.) - left.max(x as f32)).max(0.))
        * ((bottom.min(y as f32 + 1.) - top.max(y as f32)).max(0.));
    if overlap == 0. || rx == 0. || ry == 0. {
        return overlap;
    }
    let px = x as f32 + 0.5;
    let py = y as f32 + 0.5;
    let cx = px.clamp(left + rx, right - rx);
    let cy = py.clamp(top + ry, bottom - ry);
    if cx == px || cy == py {
        return overlap;
    }
    let distance = (((px - cx) / rx).powi(2) + ((py - cy) / ry).powi(2)).sqrt();
    let margin = 0.72 / rx.min(ry);
    if distance < 1. - margin {
        return overlap;
    }
    if distance > 1. + margin {
        return 0.;
    }
    let mut count = 0;
    for sy in 0..16 {
        for sx in 0..16 {
            let xx = x as f32 + (sx as f32 + 0.5) / 16.;
            let yy = y as f32 + (sy as f32 + 0.5) / 16.;
            if xx < left || yy < top || xx >= right || yy >= bottom {
                continue;
            }
            let dx = (xx - xx.clamp(left + rx, right - rx)) / rx;
            let dy = (yy - yy.clamp(top + ry, bottom - ry)) / ry;
            if dx * dx + dy * dy <= 1. {
                count += 1;
            }
        }
    }
    count as f32 / 256.
}
impl Canvas<'_> {
    pub(super) fn research_shape(
        &mut self,
        rect: [f32; 4],
        radius: f32,
        fill: Option<(u32, u32)>,
        stroke: Option<(u32, f32)>,
    ) {
        let [x, y, w, h] = rect;
        for py in (y.floor() as i32).max(0)..((y + h).ceil() as i32).min(self.h) {
            let t = ((py as f32 + 0.5 - y) / h).clamp(0., 1.);
            for px in (x.floor() as i32).max(0)..((x + w).ceil() as i32).min(self.w) {
                let outer = research_coverage(rect, radius, radius, px, py);
                if outer == 0. {
                    continue;
                }
                let (border, bw) = stroke.unwrap_or((0, 0.));
                let inner = if stroke.is_some() {
                    research_coverage(
                        [x + bw, y + bw, w - 2. * bw, h - 2. * bw],
                        (radius - bw).max(0.),
                        (radius - bw).max(0.),
                        px,
                        py,
                    )
                    .min(outer)
                } else {
                    outer
                };
                let bc = outer - inner;
                let fc = if fill.is_some() { inner } else { 0. };
                let coverage = bc + fc;
                if coverage == 0. {
                    continue;
                }
                let (top, bottom) = fill.unwrap_or((0, 0));
                let mut color = ((coverage * 255.).round() as u32) << 24;
                for shift in [0, 8, 16] {
                    let a = (top >> shift & 255) as f32;
                    let b = (bottom >> shift & 255) as f32;
                    let v =
                        ((a + (b - a) * t) * fc + (border >> shift & 255) as f32 * bc) / coverage;
                    color |= (v.round() as u32) << shift;
                }
                self.pixel(px, py, color);
            }
        }
    }
    pub(super) fn research_panel_corners(&self, r: Rect) -> Vec<(i32, i32, u32)> {
        let mut saved = Vec::with_capacity(576);
        for dy in 0..12 {
            for dx in 0..12 {
                for (x, y) in [
                    (r.x + dx, r.y + dy),
                    (r.x + r.w - 1 - dx, r.y + dy),
                    (r.x + dx, r.y + r.h - 1 - dy),
                    (r.x + r.w - 1 - dx, r.y + r.h - 1 - dy),
                ] {
                    if x >= 0 && y >= 0 && x < self.w && y < self.h {
                        saved.push((x, y, self.buf[(y * self.w + x) as usize]));
                    }
                }
            }
        }
        saved
    }
    pub(super) fn research_panel_finish(&mut self, r: Rect, saved: &[(i32, i32, u32)]) {
        let outer = [r.x as f32, r.y as f32, r.w as f32, r.h as f32];
        let inner = [outer[0] + 1., outer[1] + 3., outer[2] - 2., outer[3] - 4.];
        for &(x, y, bg) in saved {
            self.buf[(y * self.w + x) as usize] = bg;
            let oc = research_coverage(outer, 12., 12., x, y);
            let top = y < r.y + 12;
            let ic = research_coverage(inner, 11., if top { 9. } else { 11. }, x, y).min(oc);
            if oc == 0. {
                continue;
            }
            let border: u32 = if top { 0xff62d8cb } else { 0xff365467 };
            let fill: u32 = if top {
                0xff15232e
            } else if x < r.x + 300 {
                0xff0d1720
            } else {
                PANEL
            };
            let mut color = ((oc * 255.).round() as u32) << 24;
            for shift in [0, 8, 16] {
                color |= ((((fill >> shift & 255) as f32 * ic
                    + (border >> shift & 255) as f32 * (oc - ic))
                    / oc)
                    .round() as u32)
                    << shift;
            }
            self.pixel(x, y, color);
        }
    }
}

#[cfg(test)]
mod research_shape_tests {
    use super::*;
    #[test]
    fn coverage_is_symmetric_bounded_and_matches_rounded_rectangle_area() {
        let rect = [2.25, 3.75, 100., 40.];
        let mut area = 0.;
        for y in 0..48 {
            for x in 0..106 {
                let a = research_coverage(rect, 10., 10., x, y);
                assert!((0. ..=1.).contains(&a));
                area += a;
            }
        }
        let expected = 4000. - (4. - std::f32::consts::PI) * 100.;
        assert!(
            (area - expected).abs() < 1.,
            "area {area} expected {expected}"
        );
        for y in 0..40 {
            for x in 0..100 {
                assert_eq!(
                    research_coverage([0., 0., 100., 40.], 10., 10., x, y),
                    research_coverage([0., 0., 100., 40.], 10., 10., 99 - x, 39 - y)
                );
            }
        }
        assert_eq!(research_coverage([0., 0., 0., 40.], 10., 10., 0, 0), 0.);
    }
    #[test]
    fn fractional_shape_has_opaque_interior_antialiased_edge_and_obeys_clip() {
        let mut buffer = vec![0xff101010; 64 * 64];
        let mut c = Canvas::new(&mut buffer, 64, 64);
        c.clip = Some(Rect::new(0, 0, 32, 64));
        c.research_shape(
            [5.25, 6.25, 50., 40.],
            8.,
            Some((0xff123456, 0xff123456)),
            Some((0xffaabbcc, 1.)),
        );
        assert_eq!(c.buf[25 * 64 + 25], 0xff123456);
        assert_eq!(c.buf[25 * 64 + 40], 0xff101010);
        assert_eq!(c.buf[6 * 64 + 5], 0xff101010);
        assert_ne!(c.buf[6 * 64 + 14], 0xffaabbcc); // 3/4 pixel vertical coverage
        assert_ne!(c.buf[6 * 64 + 14], 0xff101010);
    }
    #[test]
    fn panel_corners_restore_backdrop_and_keep_css_border_colors() {
        let mut buffer = vec![0xff090a0b; 100 * 100];
        let mut c = Canvas::new(&mut buffer, 100, 100);
        let r = Rect::new(10, 10, 80, 80);
        let saved = c.research_panel_corners(r);
        c.rect(r, 0xff15232e, 0);
        c.research_panel_finish(r, &saved);
        assert_eq!(c.buf[10 * 100 + 10], 0xff090a0b);
        assert_eq!(c.buf[12 * 100 + 21], 0xff62d8cb);
        assert_eq!(c.buf[20 * 100 + 20], 0xff15232e);
    }
}
