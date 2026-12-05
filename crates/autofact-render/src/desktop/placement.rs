//! Minimal contextual annotation, replacing the generic ghost badge. No tutorial or commands.
use super::*;
use crate::placement_preview::{self, Preview};
use autofact_core::PlaceError;
pub(super) fn short_reason(p: Preview) -> String {
    let cell = p
        .blocker
        .map(|(x, y)| format!(" ({x},{y})"))
        .unwrap_or_default();
    match p.result {
        Ok(()) if p.reorient => "Girar sin coste".into(),
        Ok(()) => "Listo para colocar".into(),
        Err(PlaceError::Occupied(_)) => format!("Ocupado{cell}"),
        Err(PlaceError::ReservedByPod) => format!("Zona EV-07{cell}"),
        Err(PlaceError::BlockedByProp(_)) => format!("Obstáculo{cell} · Q: láser"),
        Err(PlaceError::MissingResourceVein) => "Falta una veta de mineral".into(),
        Err(PlaceError::TechLocked(_)) => "Falta investigar · T".into(),
        Err(PlaceError::InsufficientPlates { needed, available }) => {
            format!("Placas Fe: {available}/{needed}")
        }
        Err(PlaceError::InsufficientResource {
            item,
            needed,
            available,
        }) => format!("{}: {available}/{needed}", item.short_es()),
        Err(PlaceError::CannotPaveVein) => "Veta activa: no admite losa".into(),
    }
}
fn intersects(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
}
impl DesktopUi {
    pub(super) fn visible_placement(&self, s: &Session) -> Option<Preview> {
        if self.construction.route.is_some() {
            return None;
        }
        let d = self.visible_build_guide(s)?;
        let Tool::Build(kind) = s.tool else {
            return None;
        };
        Some(placement_preview::inspect(
            &s.world,
            kind,
            d.anchor,
            s.build_dir,
            s.build_mode,
        ))
    }
    pub(super) fn placement_chip(&self, s: &Session, p: Preview) -> Option<Rect> {
        let fp = p.kind.footprint();
        // Keep the entire footprint and its adjacent port labels clear, in both projections.
        let (ax, ay) = p.anchor;
        let corners = [
            (ax, ay),
            (ax + i32::from(fp.w), ay),
            (ax + i32::from(fp.w), ay + i32::from(fp.h)),
            (ax, ay + i32::from(fp.h)),
        ]
        .map(|(x, y)| {
            self.ui_project(
                s,
                x as f32 * crate::CELL as f32,
                y as f32 * crate::CELL as f32,
            )
        });
        if !corners.iter().all(|(x, y)| x.is_finite() && y.is_finite()) {
            return None;
        }
        let left = corners.iter().map(|p| p.0.floor() as i32).min()?;
        let right = corners.iter().map(|p| p.0.ceil() as i32).max()?;
        let top = corners.iter().map(|p| p.1.floor() as i32).min()?;
        let bottom = corners.iter().map(|p| p.1.ceil() as i32).max()?;
        let (x, y) = (left + (right - left) / 2, top + (bottom - top) / 2);
        let safe = Rect::new(16, 112, self.viewport.0 - 266, self.viewport.1 - 336);
        let (w, h, gap) = (240, 60, 42);
        [
            Rect::new(right + gap, y - h / 2, w, h),
            Rect::new(left - gap - w, y - h / 2, w, h),
            Rect::new(x - w / 2, top - gap - h, w, h),
            Rect::new(x - w / 2, bottom + gap, w, h),
        ]
        .into_iter()
        .find(|r| {
            r.x >= safe.x
                && r.y >= safe.y
                && r.x + r.w <= safe.x + safe.w
                && r.y + r.h <= safe.y + safe.h
                && !self.hits.iter().any(|hit| intersects(*r, hit.rect))
        })
    }
    pub(super) fn draw_placement(&self, s: &Session, c: &mut Canvas, p: Preview) {
        let saved = c.clip;
        c.clip = Some(Rect::new(
            16,
            112,
            self.viewport.0 - 266,
            self.viewport.1 - 336,
        ));
        let color = if p.result.is_ok() { GREEN } else { 0xffff8e7d };
        if let Some((bx, by)) = p.blocker {
            let corners = [(bx, by), (bx + 1, by), (bx + 1, by + 1), (bx, by + 1)].map(|(x, y)| {
                self.ui_project(
                    s,
                    x as f32 * crate::CELL as f32,
                    y as f32 * crate::CELL as f32,
                )
            });
            if corners.iter().all(|(x, y)| x.is_finite() && y.is_finite()) {
                for i in 0..4 {
                    let (x, y) = corners[i];
                    let (xx, yy) = corners[(i + 1) % 4];
                    qa_segment(c, x as i32, y as i32, xx as i32, yy as i32, color);
                }
                for (a, b) in [(0, 2), (1, 3)] {
                    qa_segment(
                        c,
                        corners[a].0 as i32,
                        corners[a].1 as i32,
                        corners[b].0 as i32,
                        corners[b].1 as i32,
                        color,
                    );
                }
            }
        }
        c.clip = saved;
        let Some(r) = self.placement_chip(s, p) else {
            return;
        };
        c.rect(r, 0xf0101923, 3);
        c.outline(r, color, 3);
        c.text(
            &format!("{} · {} · R: girar", p.kind.short_es(), cardinal(p.dir)),
            r.x + 9,
            r.y + 18,
            11,
            true,
            TEXT,
        );
        c.wrap(
            &short_reason(p),
            r.x + 9,
            r.y + 37,
            r.w - 18,
            11,
            14,
            false,
            color,
        );
        // Intentionally no hit: annotations never steal a construction click.
    }
}
#[cfg(test)]
#[path = "placement_tests.rs"]
mod tests;
