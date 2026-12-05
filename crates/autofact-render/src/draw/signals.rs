//! Small 2D housing lights, matching the existing 3D status beacons. No floating alerts.
use super::*;
pub(crate) fn lamp_rect(cam: &Camera, p: Position, fp: Footprint) -> Option<(isize, isize, usize)> {
    if cam.projection != crate::Projection::TopDown || CELL as f32 * cam.zoom < 24. {
        return None;
    }
    let (x, y, ww, hh) = footprint_screen_rect(cam, p.x, p.y, fp.w, fp.h);
    let size = (CELL as f32 * cam.zoom * 0.12).round().clamp(4., 8.) as usize;
    Some((
        x + ww as isize - size as isize - 3,
        y + (hh as f32 * 0.15).round() as isize,
        size,
    ))
}
pub(crate) fn draw_machine_lamps(
    buf: &mut [u32],
    world: &World,
    cam: &Camera,
    paused: bool,
    w: usize,
    h: usize,
) {
    for (id, p) in world.positions.iter() {
        let Some((x, y, size)) = lamp_rect(cam, *p, world.footprint_of(id)) else {
            continue;
        };
        if x < 0 || y < 0 || x + size as isize >= w as isize || y + size as isize >= h as isize {
            continue;
        }
        let Some(signal) = crate::machine_signal::inspect(world, id, paused) else {
            continue;
        };
        fill_world_rect(buf, x - 1, y - 1, size + 2, size + 2, 0x101923, 255, w, h);
        fill_world_rect(buf, x, y, size, size, signal.color & 0xffffff, 255, w, h);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lamps_are_readonly_culled_and_one_per_multicell_machine() {
        let mut w = World::new();
        let id = w.spawn_smelter(3, 3, Dir::East, 1.);
        w.spawn_silo(7, 3);
        let before = w.save_to_string();
        let mut cam = Camera::new(0., 0., 1.);
        cam.zoom = 1.;
        let mut pixels = vec![0; 640 * 480];
        draw_machine_lamps(&mut pixels, &w, &cam, false, 640, 480);
        let col = crate::machine_signal::inspect(&w, id, false).unwrap().color;
        assert_eq!(pixels.iter().filter(|&&p| p == col).count(), 16);
        assert_eq!(w.save_to_string(), before);
        pixels.fill(0);
        cam.zoom = 0.5;
        draw_machine_lamps(&mut pixels, &w, &cam, false, 640, 480);
        assert!(pixels.iter().all(|&p| p == 0));
    }
}
