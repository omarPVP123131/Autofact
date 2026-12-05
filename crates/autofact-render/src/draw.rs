//! Dibujo de mundo cálido e iluminado, estructuras multi-celda (2×2) con rebote y sombras AO,
//! cintas animadas, ingeniero articulado con rotación continua 360° + linterna frontal, y partículas.

use crate::camera::Camera;
use crate::vfx::{ParticleKind, VfxState};
use crate::CELL;
use autofact_assets::{BeltShape, Sprite, SpriteKind, Sprites};
use autofact_core::{BuildKind, Dir, Footprint, ItemType, Position, World};
use std::f32::consts::FRAC_PI_2;

#[path = "draw/signals.rs"]
mod signals;
pub(crate) use signals::draw_machine_lamps;

const BELT_VISUAL_SPEED: f32 = 2.0;

/// Estado cinemático y de animación procedural del ingeniero.
#[derive(Clone, Copy, Debug)]
pub struct EngineerPose {
    pub x: f32,
    pub y: f32,
    /// Ángulo continuo en radianes (`0.0` = Este `+X`, `PI/2` = Sur `+Y`).
    pub angle: f32,
    /// Fase acumulada de zancada al caminar.
    pub walk_phase: f32,
    /// Velocidad normalizada (`0.0` quieto .. `1.0` carrera plena).
    pub speed_norm: f32,
    pub sim_time: f32,
}

/// Especificación visual de previsualización fantasma (*ghost*) o cursor de demolición.
#[derive(Clone, Copy, Debug)]
pub enum GhostSpec {
    Build {
        kind: BuildKind,
        anchor: Position,
        dir: Dir,
        valid: bool,
    },
    Slab {
        anchor: Position,
        valid: bool,
        already_paved: bool,
    },
    Demolish {
        anchor: Position,
        fp: Footprint,
        has_target: bool,
    },
}

#[inline]
fn footprint_screen_rect(
    cam: &Camera,
    cx: i32,
    cy: i32,
    fw: u8,
    fh: u8,
) -> (isize, isize, usize, usize) {
    let cell_f = CELL as f32;
    let (sx0, sy0) = cam.world_to_screen(cx as f32 * cell_f, cy as f32 * cell_f);
    let (sx1, sy1) = cam.world_to_screen(
        (cx + fw as i32) as f32 * cell_f,
        (cy + fh as i32) as f32 * cell_f,
    );
    let x0 = sx0.round() as isize;
    let y0 = sy0.round() as isize;
    let x1 = sx1.round() as isize;
    let y1 = sy1.round() as isize;
    let tw = (x1 - x0).max(1) as usize;
    let th = (y1 - y0).max(1) as usize;
    (x0, y0, tw, th)
}

#[inline]
fn cell_screen_rect(cam: &Camera, cx: i32, cy: i32) -> (isize, isize, usize, usize) {
    footprint_screen_rect(cam, cx, cy, 1, 1)
}

#[inline]
fn spatial_hash(cx: i32, cy: i32) -> u32 {
    let mut h = (cx as u32)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add((cy as u32).wrapping_mul(0x85EB_CA77));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h
}

/// Dibuja el suelo con variación orgánica cálida y losas industriales FICSIT donde estén pavimentadas.
pub fn draw_ground(
    buf: &mut [u32],
    world: &World,
    sprites: &Sprites,
    cam: &Camera,
    w: usize,
    h: usize,
) {
    let ground = sprites.get(SpriteKind::Ground);
    let (wx0, wy0) = cam.screen_to_world(0.0, 0.0);
    let (wx1, wy1) = cam.screen_to_world(w as f32, h as f32);
    let start_cx = (wx0 / CELL as f32).floor() as i32;
    let end_cx = (wx1 / CELL as f32).ceil() as i32;
    let start_cy = (wy0 / CELL as f32).floor() as i32;
    let end_cy = (wy1 / CELL as f32).ceil() as i32;

    for cy in start_cy..end_cy {
        for cx in start_cx..end_cx {
            let (x0, y0, tw, th) = cell_screen_rect(cam, cx, cy);
            let hsh = spatial_hash(cx, cy);
            let rot = (hsh & 3) as u8;
            blit_rect(buf, ground, x0, y0, tw, th, rot, w, h);

            if world.has_slab(cx, cy) {
                fill_world_rect(buf, x0, y0, tw, th, 0x354454, 96, w, h);
                if tw >= 6 && th >= 6 {
                    fill_world_rect(buf, x0, y0, tw, 1, 0x62788E, 90, w, h);
                    fill_world_rect(buf, x0, y0, 1, th, 0x62788E, 90, w, h);
                }
            } else {
                // Matiz cálido terroso/carbonífero por zonas de bioma
                let macro_noise = spatial_hash(cx >> 1, cy >> 1) & 0xFF;
                if macro_noise > 110 {
                    let warm_a = ((macro_noise - 110) / 8) as u8;
                    fill_world_rect(buf, x0, y0, tw, th, 0x5C432C, warm_a, w, h);
                } else if macro_noise < 55 {
                    let deep_a = ((55 - macro_noise) / 6) as u8;
                    fill_world_rect(buf, x0, y0, tw, th, 0x162432, deep_a, w, h);
                }
            }
        }
    }
}

/// Dibuja las vetas geológicas con halo mineral subterráneo (Hierro, Malaquita/Cobre y Antracita/Carbón).
pub fn draw_resources(
    buf: &mut [u32],
    world: &World,
    sprites: &Sprites,
    cam: &Camera,
    w: usize,
    h: usize,
) {
    let vein_sp = sprites.get(SpriteKind::OreVein);
    for (&(cx, cy), &item) in &world.resources {
        let (x0, y0, tw, th) = cell_screen_rect(cam, cx, cy);
        if (x0 + tw as isize) < 0 || (y0 + th as isize) < 0 || x0 >= w as isize || y0 >= h as isize
        {
            continue;
        }
        let glow_col = match item {
            ItemType::CopperOre => 0x2AD694,
            ItemType::Coal => 0x6E849E,
            _ => 0xD96B27,
        };
        draw_additive_glow(
            buf,
            x0 + (tw / 2) as isize,
            y0 + (th / 2) as isize,
            (tw * 4 / 5).max(4) as isize,
            glow_col,
            if item == ItemType::Coal { 24 } else { 40 },
            w,
            h,
        );
        let rot = (spatial_hash(cx, cy) & 3) as u8;
        match item {
            ItemType::CopperOre => {
                blit_rect_tinted(buf, vein_sp, x0, y0, tw, th, rot, 0x4CE6A8, 255, w, h);
            }
            ItemType::Coal => {
                blit_rect_tinted(buf, vein_sp, x0, y0, tw, th, rot, 0x262E3A, 255, w, h);
            }
            _ => {
                blit_rect(buf, vein_sp, x0, y0, tw, th, rot, w, h);
            }
        }
    }
}

/// Rejilla sutil y viñeta atmosférica cálida en los bordes (cacheada en `bg_cache`).
pub fn draw_grid_lines(buf: &mut [u32], cam: &Camera, w: usize, h: usize) {
    let tw_approx = (CELL as f32 * cam.zoom).round() as usize;
    if tw_approx >= 8 {
        let cols = ((w as f32 / cam.zoom) / CELL as f32).ceil() as i32 + 2;
        let start_cx = (cam.x / CELL as f32).floor() as i32;
        for i in 0..cols {
            let cx = start_cx + i;
            let wx = cx as f32 * CELL as f32;
            let sx = ((wx - cam.x) * cam.zoom).round() as i32;
            if sx >= 0 && sx < w as i32 {
                let alpha = if cx.rem_euclid(4) == 0 { 42 } else { 18 };
                let sxu = sx as usize;
                for y in 0..h {
                    let idx = y * w + sxu;
                    buf[idx] = blend(buf[idx], 0x4A88AD, alpha);
                }
            }
        }
        let rows = ((h as f32 / cam.zoom) / CELL as f32).ceil() as i32 + 2;
        let start_cy = (cam.y / CELL as f32).floor() as i32;
        for j in 0..rows {
            let cy = start_cy + j;
            let wy = cy as f32 * CELL as f32;
            let sy = ((wy - cam.y) * cam.zoom).round() as i32;
            if sy >= 0 && sy < h as i32 {
                let alpha = if cy.rem_euclid(4) == 0 { 42 } else { 18 };
                let row = sy as usize * w;
                for px in &mut buf[row..row + w] {
                    *px = blend(*px, 0x4A88AD, alpha);
                }
            }
        }
    }

    // Viñeta suave en los márgenes para enmarcar la iluminación central de la fábrica
    let band_y = (h / 7).max(1);
    for y in 0..band_y {
        let a = (((band_y - y) * 52) / band_y) as u8;
        let top_row = y * w;
        let bot_row = (h - 1 - y) * w;
        for x in 0..w {
            buf[top_row + x] = blend(buf[top_row + x], 0x06090E, a);
            buf[bot_row + x] = blend(buf[bot_row + x], 0x06090E, a);
        }
    }
}

pub fn draw_hover_reticle(
    buf: &mut [u32],
    world: &World,
    cam: &Camera,
    hover_cell: Option<(i32, i32)>,
    w: usize,
    h: usize,
) {
    if let Some((hcx, hcy)) = hover_cell {
        let (rx, ry, fp) = if let Some(id) = world.entity_at(hcx, hcy) {
            let anchor = world
                .positions
                .get(id)
                .copied()
                .unwrap_or(Position { x: hcx, y: hcy });
            (anchor.x, anchor.y, world.footprint_of(id))
        } else {
            (hcx, hcy, Footprint::ONE)
        };
        let (x0, y0, tw, th) = footprint_screen_rect(cam, rx, ry, fp.w, fp.h);
        if tw >= 8 && th >= 8 {
            draw_cell_reticle(buf, x0, y0, tw, th, w, h, 0x2CE8F5);
        }
    }
}

fn draw_cell_reticle(
    buf: &mut [u32],
    x0: isize,
    y0: isize,
    tw: usize,
    th: usize,
    w: usize,
    h: usize,
    color: u32,
) {
    let arm = (tw.min(th) / 4).clamp(3, 14) as isize;
    let x1 = x0 + tw as isize - 1;
    let y1 = y0 + th as isize - 1;

    let put = |buf: &mut [u32], px: isize, py: isize, a: u8| {
        if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
            let idx = py as usize * w + px as usize;
            buf[idx] = blend(buf[idx], color, a);
        }
    };

    for d in 0..arm {
        put(buf, x0 + d, y0, 220);
        put(buf, x0, y0 + d, 220);
        put(buf, x1 - d, y0, 220);
        put(buf, x1, y0 + d, 220);
        put(buf, x0 + d, y1, 220);
        put(buf, x0, y1 - d, 220);
        put(buf, x1 - d, y1, 220);
        put(buf, x1, y1 - d, 220);
    }
}

pub(crate) fn feeds_cell_from(world: &World, x: i32, y: i32, side: Dir) -> bool {
    let (dx, dy) = side.delta();
    let nx = x + dx;
    let ny = y + dy;
    let expected_out = side.opposite();

    if let Some(bid) = world.belt_at(nx, ny) {
        if let Some(nb) = world.belts.get(bid) {
            if nb.dir == expected_out {
                return true;
            }
        }
    }
    if let Some(uid) = world.underground_at(nx, ny) {
        if let Some(ug) = world.undergrounds.get(uid) {
            if ug.is_exit && ug.dir == expected_out {
                return true;
            }
        }
    }
    if let Some(mid) = world.miner_at(nx, ny) {
        if let Some(m) = world.miners.get(mid) {
            if m.dir == expected_out {
                return true;
            }
        }
    }
    if let Some(sm_id) = world.smelter_at(nx, ny) {
        if let Some(sm) = world.smelters.get(sm_id) {
            if sm.dir == expected_out {
                return true;
            }
        }
    }
    if let Some(asm_id) = world.assembler_at(nx, ny) {
        if let Some(asm) = world.assemblers.get(asm_id) {
            if asm.dir == expected_out {
                return true;
            }
        }
    }
    if let Some(sp_id) = world.splitter_at(nx, ny) {
        if let Some(sp) = world.splitters.get(sp_id) {
            if expected_out != sp.dir.opposite() {
                return true;
            }
        }
    }
    false
}

/// Entradas laterales reales; solo presentación, no cambia rutas ni prioridades de transporte.
pub(crate) fn belt_side_feed_mask(world: &World, pos: Position, out_dir: Dir) -> u8 {
    u8::from(feeds_cell_from(world, pos.x, pos.y, out_dir.ccw()))
        | (u8::from(feeds_cell_from(world, pos.x, pos.y, out_dir.cw())) << 1)
}

pub fn infer_belt_shape(world: &World, pos: Position, out_dir: Dir) -> (BeltShape, Dir) {
    let back = out_dir.opposite();
    if feeds_cell_from(world, pos.x, pos.y, back) {
        return (BeltShape::Straight, back);
    }
    let left_side = out_dir.ccw();
    let right_side = out_dir.cw();
    let from_left = feeds_cell_from(world, pos.x, pos.y, left_side);
    let from_right = feeds_cell_from(world, pos.x, pos.y, right_side);

    if from_left && !from_right {
        (BeltShape::CornerFromNorth, left_side)
    } else if from_right && !from_left {
        (BeltShape::CornerFromSouth, right_side)
    } else {
        (BeltShape::Straight, back)
    }
}

pub fn belt_item_world_center(
    pos: Position,
    in_side: Dir,
    out_dir: Dir,
    progress: f32,
) -> (f32, f32) {
    let t = progress.clamp(0.0, 1.0);
    let cx = pos.x as f32 + 0.5;
    let cy = pos.y as f32 + 0.5;
    let (idx, idy) = in_side.delta();
    let (odx, ody) = out_dir.delta();
    let (ix, iy) = (idx as f32, idy as f32);
    let (ox, oy) = (odx as f32, ody as f32);

    let (ux, uy) = if in_side == out_dir.opposite() {
        let p0x = cx + 0.5 * ix;
        let p0y = cy + 0.5 * iy;
        let p1x = cx + 0.5 * ox;
        let p1y = cy + 0.5 * oy;
        (p0x + (p1x - p0x) * t, p0y + (p1y - p0y) * t)
    } else {
        let piv_x = cx + 0.5 * ix + 0.5 * ox;
        let piv_y = cy + 0.5 * iy + 0.5 * oy;
        let ang = t * FRAC_PI_2;
        let c = ang.cos();
        let s = ang.sin();
        (
            piv_x - 0.5 * c * ox - 0.5 * s * ix,
            piv_y - 0.5 * c * oy - 0.5 * s * iy,
        )
    };

    (ux * CELL as f32, uy * CELL as f32)
}

#[inline]
fn scaled_rect(
    x0: isize,
    y0: isize,
    tw: usize,
    th: usize,
    scale: f32,
) -> (isize, isize, usize, usize) {
    if (scale - 1.0).abs() < 0.005 {
        return (x0, y0, tw, th);
    }
    let nw = ((tw as f32 * scale).round() as usize).max(2);
    let nh = ((th as f32 * scale).round() as usize).max(2);
    let nx0 = x0 + (tw as isize - nw as isize) / 2;
    let ny0 = y0 + (th as isize - nh as isize) / 2;
    (nx0, ny0, nw, nh)
}

/// Dibuja estructuras con sombras de contacto (AO), rebote al colocar, iluminación cálida
/// aditiva de hornos/mineros/silos e ítems en movimiento.
#[allow(clippy::too_many_arguments)]
pub fn draw_world(
    buf: &mut [u32],
    world: &World,
    sprites: &Sprites,
    cam: &Camera,
    vfx: &VfxState,
    sim_time: f32,
    w: usize,
    h: usize,
) {
    let belt_phase = sim_time * BELT_VISUAL_SPEED;

    // Pasada 1A: cintas transportadoras primero (para que máquinas pesadas proyecten sombra sobre ellas)
    for (pos, id) in world.spatial_entries() {
        let Some(b) = world.belts.get(id) else {
            continue;
        };
        let (bx0, by0, btw, bth) = cell_screen_rect(cam, pos.x, pos.y);
        if (bx0 + btw as isize) < 0
            || (by0 + bth as isize) < 0
            || bx0 >= w as isize
            || by0 >= h as isize
        {
            continue;
        }
        let scale = vfx.building_scale(pos.x, pos.y);
        let (x0, y0, tw, th) = scaled_rect(bx0, by0, btw, bth, scale);
        let (shape, _) = infer_belt_shape(world, pos, b.dir);
        let rot = b.dir.quarter_turns_from_east();
        let sp = sprites.get_belt(shape, belt_phase);
        blit_rect(buf, sp, x0, y0, tw, th, rot, w, h);
    }

    // Pasada 1B: máquinas pesadas (Mineros, Fundiciones 2×2, Splitters, Silos) con sombra AO y luces cálidas
    for (pos, id) in world.spatial_entries() {
        if world.belts.get(id).is_some() {
            continue;
        }
        let fp = world.footprint_of(id);
        let (bx0, by0, btw, bth) = footprint_screen_rect(cam, pos.x, pos.y, fp.w, fp.h);
        if (bx0 + btw as isize) < -40
            || (by0 + bth as isize) < -40
            || bx0 >= w as isize + 40
            || by0 >= h as isize + 40
        {
            continue;
        }

        let scale = vfx.building_scale(pos.x, pos.y);
        let (mut x0, mut y0, tw, th) = scaled_rect(bx0, by0, btw, bth, scale);
        let ao_off = (tw.min(th) / 11).clamp(2, 5) as isize;

        if let Some(m) = world.miners.get(id) {
            // Vibración mecánica sutil cuando el cabezal golpea la veta
            let has_vein = !world.require_veins || world.resource_at(pos.x, pos.y).is_some();
            if has_vein && m.interval > 0.05 {
                let ratio = (m.timer / m.interval).clamp(0.0, 1.0);
                if ratio > 0.72 {
                    let kick = ((sim_time * 42.0).sin() * 1.4).round() as isize;
                    let (dx, dy) = m.dir.delta();
                    x0 += dx as isize * kick;
                    y0 += dy as isize * kick;
                }
            }
            let rot = m.dir.quarter_turns_from_east();
            blit_shadow_rect(
                buf,
                sprites.get(SpriteKind::Miner),
                x0 + ao_off,
                y0 + ao_off,
                tw,
                th,
                rot,
                105,
                w,
                h,
            );
            blit_rect(
                buf,
                sprites.get(SpriteKind::Miner),
                x0,
                y0,
                tw,
                th,
                rot,
                w,
                h,
            );

            if has_vein {
                let pulse = ((sim_time * 4.5 + pos.x as f32).sin() * 0.5 + 0.5) * 26.0 + 22.0;
                draw_additive_glow(
                    buf,
                    x0 + (tw / 2) as isize,
                    y0 + (th / 2) as isize,
                    (tw * 3 / 4).max(4) as isize,
                    0x24D8FF,
                    pulse as u8,
                    w,
                    h,
                );
            }
        } else if let Some(sm) = world.smelters.get(id) {
            let rot = sm.dir.quarter_turns_from_east();
            blit_shadow_rect(
                buf,
                sprites.get(SpriteKind::Smelter),
                x0 + ao_off + 1,
                y0 + ao_off + 1,
                tw,
                th,
                rot,
                120,
                w,
                h,
            );
            blit_rect(
                buf,
                sprites.get(SpriteKind::Smelter),
                x0,
                y0,
                tw,
                th,
                rot,
                w,
                h,
            );

            let active = sm.input_ore > 0 || sm.output_plates > 0;
            let cx_px = x0 + (tw / 2) as isize;
            let cy_px = y0 + (th / 2) as isize;
            if active {
                // Halo cálido amplio que baña las cintas y el suelo alrededor del horno 2×2
                let flicker = ((sim_time * 6.2 + pos.x as f32).sin() * 0.5 + 0.5) * 26.0
                    + ((sim_time * 13.7).cos() * 0.5 + 0.5) * 12.0;
                draw_additive_glow(
                    buf,
                    cx_px,
                    cy_px,
                    (tw * 11 / 10).max(8) as isize,
                    0xFF771A,
                    (46.0 + flicker * 0.65) as u8,
                    w,
                    h,
                );
                // Corazón incandescente blanco-ámbar
                draw_additive_glow(
                    buf,
                    cx_px,
                    cy_px,
                    (tw / 3).max(4) as isize,
                    0xFFC857,
                    (75.0 + flicker) as u8,
                    w,
                    h,
                );
            } else {
                // Brasa tibia en reposo para que nunca se vea apagada
                draw_additive_glow(
                    buf,
                    cx_px,
                    cy_px,
                    (tw / 2).max(4) as isize,
                    0xE0631A,
                    28,
                    w,
                    h,
                );
            }
        } else if let Some(asm) = world.assemblers.get(id) {
            let rot = asm.dir.quarter_turns_from_east();
            blit_shadow_rect(
                buf,
                sprites.get(SpriteKind::Smelter),
                x0 + ao_off + 1,
                y0 + ao_off + 1,
                tw,
                th,
                rot,
                120,
                w,
                h,
            );
            blit_rect_tinted(
                buf,
                sprites.get(SpriteKind::Smelter),
                x0,
                y0,
                tw,
                th,
                rot,
                0x36C8E8,
                255,
                w,
                h,
            );
            let cx_px = x0 + (tw / 2) as isize;
            let cy_px = y0 + (th / 2) as isize;
            let glow = if asm.timer > 0.001 { 64 } else { 26 };
            draw_additive_glow(
                buf,
                cx_px,
                cy_px,
                (tw * 3 / 4).max(5) as isize,
                0x2CE8F5,
                glow,
                w,
                h,
            );
        } else if let Some(lab) = world.labs.get(id) {
            let rot = lab.dir.quarter_turns_from_east();
            blit_shadow_rect(
                buf,
                sprites.get(SpriteKind::Smelter),
                x0 + ao_off + 1,
                y0 + ao_off + 1,
                tw,
                th,
                rot,
                115,
                w,
                h,
            );
            blit_rect_tinted(
                buf,
                sprites.get(SpriteKind::Smelter),
                x0,
                y0,
                tw,
                th,
                rot,
                0xC8F0FF,
                255,
                w,
                h,
            );
            let cx_px = x0 + (tw / 2) as isize;
            let cy_px = y0 + (th / 2) as isize;
            let glow = if lab.timer > 0.001 { 82 } else { 32 };
            draw_additive_glow(
                buf,
                cx_px,
                cy_px,
                (tw * 4 / 5).max(5) as isize,
                0x48F5FF,
                glow,
                w,
                h,
            );
        } else if world.power_poles.get(id).is_some() {
            blit_rect_tinted(
                buf,
                sprites.get(SpriteKind::Silo),
                x0,
                y0,
                tw,
                th,
                0,
                0x5CE8FF,
                255,
                w,
                h,
            );
            let cx_px = x0 + (tw / 2) as isize;
            let cy_px = y0 + (th / 2) as isize;
            draw_additive_glow(
                buf,
                cx_px,
                cy_px,
                (tw * 2 / 3).max(4) as isize,
                0x2CE8F5,
                48,
                w,
                h,
            );
        } else if let Some(cg) = world.coal_generators.get(id) {
            let rot = cg.dir.quarter_turns_from_east();
            blit_shadow_rect(
                buf,
                sprites.get(SpriteKind::Smelter),
                x0 + ao_off + 1,
                y0 + ao_off + 1,
                tw,
                th,
                rot,
                115,
                w,
                h,
            );
            blit_rect_tinted(
                buf,
                sprites.get(SpriteKind::Smelter),
                x0,
                y0,
                tw,
                th,
                rot,
                0xFFB066,
                255,
                w,
                h,
            );
            let cx_px = x0 + (tw / 2) as isize;
            let cy_px = y0 + (th / 2) as isize;
            let glow = if cg.has_fuel() { 86 } else { 20 };
            draw_additive_glow(
                buf,
                cx_px,
                cy_px,
                (tw * 4 / 5).max(5) as isize,
                0xFF7B2C,
                glow,
                w,
                h,
            );
        } else if let Some(sp) = world.splitters.get(id) {
            let rot = sp.dir.quarter_turns_from_east();
            blit_shadow_rect(
                buf,
                sprites.get(SpriteKind::Splitter),
                x0 + ao_off,
                y0 + ao_off,
                tw,
                th,
                rot,
                100,
                w,
                h,
            );
            blit_rect(
                buf,
                sprites.get(SpriteKind::Splitter),
                x0,
                y0,
                tw,
                th,
                rot,
                w,
                h,
            );
            if sp.buffer.is_some() {
                draw_additive_glow(
                    buf,
                    x0 + (tw / 2) as isize,
                    y0 + (th / 2) as isize,
                    (tw / 2).max(3) as isize,
                    0x2CE8F5,
                    45,
                    w,
                    h,
                );
            }
        } else if let Some(silo) = world.silos.get(id) {
            blit_shadow_rect(
                buf,
                sprites.get(SpriteKind::Silo),
                x0 + ao_off,
                y0 + ao_off,
                tw,
                th,
                0,
                110,
                w,
                h,
            );
            blit_rect(buf, sprites.get(SpriteKind::Silo), x0, y0, tw, th, 0, w, h);
            let cx_px = x0 + (tw / 2) as isize;
            let cy_px = y0 + (th / 2) as isize;
            let base_glow = if silo.plate_count > 0 { 36 } else { 18 };
            draw_additive_glow(
                buf,
                cx_px,
                cy_px,
                (tw * 4 / 5).max(4) as isize,
                0x28E8B5,
                base_glow,
                w,
                h,
            );
            // Onda expansiva luminosa al recibir una placa nueva
            if let Some(&pulse_t) = vfx.silo_pulses.get(&(pos.x, pos.y)) {
                let ring_r = ((tw as f32 * (0.35 + pulse_t * 0.65)).round() as isize).max(3);
                let ring_a = ((1.0 - pulse_t) * 190.0) as u8;
                draw_ring(buf, cx_px, cy_px, ring_r, 0x58FFD0, ring_a, w, h);
            }
        } else if let Some(ug) = world.undergrounds.get(id) {
            let rot = ug.dir.quarter_turns_from_east();
            blit_rect(
                buf,
                sprites.get(SpriteKind::Belt),
                x0,
                y0,
                tw,
                th,
                rot,
                w,
                h,
            );
            let hood_col = if ug.is_exit { 0x35F29B } else { 0xE69B38 };
            fill_world_rect(
                buf,
                x0 + (tw / 6) as isize,
                y0 + (th / 6) as isize,
                (tw * 2 / 3).max(2),
                (th * 2 / 3).max(2),
                0x1A222C,
                220,
                w,
                h,
            );
            draw_dir_chevron(buf, x0, y0, tw, th, ug.dir, hood_col, w, h);
        } else if let Some(ins) = world.inserters.get(id) {
            let cx_px = x0 + (tw / 2) as isize;
            let cy_px = y0 + (th / 2) as isize;
            let base_w = (tw / 2).max(3);
            fill_world_rect(
                buf,
                cx_px - (base_w / 2) as isize,
                cy_px - (base_w / 2) as isize,
                base_w,
                base_w,
                0x2B3644,
                235,
                w,
                h,
            );
            let col = match ins.filter {
                Some(ItemType::Ore) => 0xE67E22,
                Some(ItemType::Plate) => 0x62C8FF,
                Some(ItemType::CopperOre) => 0x32D296,
                Some(ItemType::CopperPlate) | Some(ItemType::CopperWire) => 0xF0803C,
                Some(ItemType::IronGear) => 0xC8D6E5,
                Some(ItemType::Circuit) => 0x2EE59D,
                Some(ItemType::Coal) => 0x8EA4BE,
                Some(ItemType::Wood) => 0xC88A46,
                None => 0xF0B43A,
            };
            draw_dir_chevron(buf, x0, y0, tw, th, ins.dir, col, w, h);
        }
    }

    // Pasada 2: items interpolados sobre cintas (7 variantes con siluetas y matices distinguibles)
    let ore_sp = sprites.get(SpriteKind::Item);
    let plate_sp = sprites.get(SpriteKind::Plate);
    let item_px = ((CELL as f32 * 0.50 * cam.zoom).round() as usize).max(2);

    for (pos, id) in world.spatial_entries() {
        let Some(b) = world.belts.get(id) else {
            continue;
        };
        let Some(item_kind) = b.item else {
            continue;
        };
        let (_, in_side) = infer_belt_shape(world, pos, b.dir);
        let (wx, wy) = belt_item_world_center(pos, in_side, b.dir, b.progress);
        let (sx, sy) = cam.world_to_screen(wx, wy);
        let ix0 = (sx - item_px as f32 * 0.5).round() as isize;
        let iy0 = (sy - item_px as f32 * 0.5).round() as isize;
        if (ix0 + item_px as isize) < 0
            || (iy0 + item_px as isize) < 0
            || ix0 >= w as isize
            || iy0 >= h as isize
        {
            continue;
        }
        // Pequeña sombra bajo cada ítem para darle relieve sobre la banda de caucho
        fill_world_rect(buf, ix0 + 1, iy0 + 2, item_px, item_px, 0x05070A, 70, w, h);
        match item_kind {
            ItemType::Ore => blit_rect(buf, ore_sp, ix0, iy0, item_px, item_px, 0, w, h),
            ItemType::Plate => blit_rect(buf, plate_sp, ix0, iy0, item_px, item_px, 0, w, h),
            ItemType::CopperOre => blit_rect_tinted(
                buf, ore_sp, ix0, iy0, item_px, item_px, 0, 0x3CE09C, 255, w, h,
            ),
            ItemType::CopperPlate => blit_rect_tinted(
                buf, plate_sp, ix0, iy0, item_px, item_px, 0, 0xF57B38, 255, w, h,
            ),
            ItemType::CopperWire => blit_rect_tinted(
                buf, ore_sp, ix0, iy0, item_px, item_px, 0, 0xFF9A44, 255, w, h,
            ),
            ItemType::IronGear => blit_rect_tinted(
                buf, plate_sp, ix0, iy0, item_px, item_px, 0, 0xB8C8DC, 255, w, h,
            ),
            ItemType::Circuit => blit_rect_tinted(
                buf, plate_sp, ix0, iy0, item_px, item_px, 0, 0x2CE8A2, 255, w, h,
            ),
            ItemType::Coal => blit_rect_tinted(
                buf, ore_sp, ix0, iy0, item_px, item_px, 0, 0x222A36, 255, w, h,
            ),
            ItemType::Wood => blit_rect_tinted(
                buf, plate_sp, ix0, iy0, item_px, item_px, 0, 0xC88A46, 255, w, h,
            ),
        }
    }
}

pub fn draw_ghost(
    buf: &mut [u32],
    sprites: &Sprites,
    cam: &Camera,
    ghost: GhostSpec,
    sim_time: f32,
    w: usize,
    h: usize,
) {
    let pulse_a = (((sim_time * 5.0).sin() * 0.5 + 0.5) * 26.0 + 28.0) as u8;
    match ghost {
        GhostSpec::Build {
            kind,
            anchor,
            dir,
            valid,
        } => {
            let fp = kind.footprint();
            let (x0, y0, tw, th) = footprint_screen_rect(cam, anchor.x, anchor.y, fp.w, fp.h);
            if (x0 + tw as isize) < 0
                || (y0 + th as isize) < 0
                || x0 >= w as isize
                || y0 >= h as isize
            {
                return;
            }
            let accent = if valid { 0x35F29B } else { 0xFF4D5A };
            fill_world_rect(buf, x0, y0, tw, th, accent, pulse_a, w, h);

            let sp_kind = match kind {
                BuildKind::Belt | BuildKind::Underground => SpriteKind::Belt,
                BuildKind::Inserter | BuildKind::Splitter => SpriteKind::Splitter,
                BuildKind::Miner => SpriteKind::Miner,
                BuildKind::Smelter
                | BuildKind::Assembler
                | BuildKind::Depot
                | BuildKind::CoalGenerator => SpriteKind::Smelter,
                BuildKind::Silo | BuildKind::Lab | BuildKind::PowerPole => SpriteKind::Silo,
            };
            let rot = if kind.rotatable() {
                dir.quarter_turns_from_east()
            } else {
                0
            };
            blit_rect_tinted(
                buf,
                sprites.get(sp_kind),
                x0,
                y0,
                tw,
                th,
                rot,
                accent,
                172,
                w,
                h,
            );
            draw_cell_reticle(buf, x0, y0, tw, th, w, h, accent);
            if kind == BuildKind::PowerPole {
                let (zx0, zy0, zcw, zch) = cell_screen_rect(
                    cam,
                    anchor.x - autofact_core::POLE_SUPPLY_RADIUS,
                    anchor.y - autofact_core::POLE_SUPPLY_RADIUS,
                );
                let span = (autofact_core::POLE_SUPPLY_RADIUS * 2 + 1) as usize;
                draw_cell_reticle(buf, zx0, zy0, zcw * span, zch * span, w, h, 0x2CE8F5);
            }

            if kind.rotatable() {
                match kind {
                    BuildKind::Smelter | BuildKind::Assembler => {
                        let outs = autofact_core::systems::smelter_output_cells(anchor, dir);
                        for (cx_out, cy_out) in outs {
                            let (ox, oy, ow, oh) = cell_screen_rect(cam, cx_out, cy_out);
                            draw_dir_chevron(buf, ox, oy, ow, oh, dir, accent, w, h);
                        }
                    }
                    BuildKind::Splitter => {
                        for out_d in [dir.ccw(), dir, dir.cw()] {
                            let (dx, dy) = out_d.delta();
                            let (ox, oy, ow, oh) =
                                cell_screen_rect(cam, anchor.x + dx, anchor.y + dy);
                            draw_dir_chevron(buf, ox, oy, ow, oh, out_d, accent, w, h);
                        }
                    }
                    BuildKind::Belt | BuildKind::Underground | BuildKind::Miner => {
                        let (dx, dy) = dir.delta();
                        let (ox, oy, ow, oh) = cell_screen_rect(cam, anchor.x + dx, anchor.y + dy);
                        draw_dir_chevron(buf, ox, oy, ow, oh, dir, accent, w, h);
                    }
                    BuildKind::Inserter => {
                        let (dx, dy) = dir.delta();
                        let (ix, iy, iw, ih) = cell_screen_rect(cam, anchor.x - dx, anchor.y - dy);
                        draw_dir_chevron(buf, ix, iy, iw, ih, dir, 0xF5B841, w, h);
                        let (ox, oy, ow, oh) = cell_screen_rect(cam, anchor.x + dx, anchor.y + dy);
                        draw_dir_chevron(buf, ox, oy, ow, oh, dir, accent, w, h);
                    }
                    BuildKind::Silo
                    | BuildKind::Lab
                    | BuildKind::PowerPole
                    | BuildKind::CoalGenerator
                    | BuildKind::Depot => {}
                }
            }
        }
        GhostSpec::Slab {
            anchor,
            valid,
            already_paved,
        } => {
            let (x0, y0, tw, th) = cell_screen_rect(cam, anchor.x, anchor.y);
            let col = if !valid {
                0xFF4D5A
            } else if already_paved {
                0x6CE4FF
            } else {
                0x35F29B
            };
            fill_world_rect(buf, x0, y0, tw, th, col, pulse_a, w, h);
            draw_cell_reticle(buf, x0, y0, tw, th, w, h, col);
        }
        GhostSpec::Demolish {
            anchor,
            fp,
            has_target,
        } => {
            let (x0, y0, tw, th) = footprint_screen_rect(cam, anchor.x, anchor.y, fp.w, fp.h);
            let col = if has_target { 0xFF525E } else { 0xF5B841 };
            let fill_a = if has_target { pulse_a + 32 } else { 22 };
            fill_world_rect(buf, x0, y0, tw, th, col, fill_a, w, h);
            draw_cell_reticle(buf, x0, y0, tw, th, w, h, col);
            if has_target && tw >= 10 && th >= 10 {
                draw_cross_mark(buf, x0, y0, tw, th, col, w, h);
            }
        }
    }
}

/// Dibuja al ingeniero con rotación continua de 360°, respiración en reposo, ciclo de zancada
/// articulado (botas + brazo soldador oscilante) y cono cálido de linterna frontal.
pub fn draw_player(
    buf: &mut [u32],
    sprites: &Sprites,
    pose: EngineerPose,
    cam: &Camera,
    w: usize,
    h: usize,
) {
    let base_tw = ((CELL as f32 * 1.08 * cam.zoom).round() as usize).max(4);
    let (sx, sy) = cam.world_to_screen(pose.x, pose.y);

    let cos_a = pose.angle.cos();
    let sin_a = pose.angle.sin();
    // Vector lateral derecho perpendicular a la mirada
    let side_x = -sin_a;
    let side_y = cos_a;

    // 1) Cono cálido de linterna frontal proyectado sobre el suelo + aura sutil del traje
    draw_headlamp_cone(buf, sx, sy, cos_a, sin_a, base_tw as f32 * 2.55, w, h);
    draw_additive_glow(
        buf,
        sx.round() as isize,
        sy.round() as isize,
        (base_tw * 3 / 4).max(4) as isize,
        0x2CE8F5,
        24,
        w,
        h,
    );

    // 2) Animación procedural: respiración en reposo + rebote vertical y balanceo al caminar
    let idle_breath = (pose.sim_time * 2.7).sin() * 0.026 * (1.0 - pose.speed_norm * 0.7);
    let stride_sin = pose.walk_phase.sin();
    let stride_cos = pose.walk_phase.cos();
    let walk_hop = stride_sin.abs() * 2.6 * cam.zoom * pose.speed_norm;
    let sway = stride_sin * 0.075 * pose.speed_norm;

    let body_scale = 1.0 + idle_breath + stride_sin.abs() * 0.025 * pose.speed_norm;
    let draw_tw = ((base_tw as f32 * body_scale).round() as usize).max(4);

    // 3) Sombra elíptica de contacto (se contrae ligeramente en el punto alto de la zancada)
    let shadow_r = ((base_tw as f32 * (0.38 - 0.04 * stride_sin.abs() * pose.speed_norm)).round()
        as isize)
        .max(2);
    draw_shadow_ellipse(
        buf,
        sx.round() as isize,
        (sy + base_tw as f32 * 0.16).round() as isize,
        shadow_r,
        w,
        h,
    );

    // 4) Botas alternantes bajo el torso al caminar
    if pose.speed_norm > 0.04 {
        let stride_amp = base_tw as f32 * 0.24 * pose.speed_norm;
        let hip_sep = base_tw as f32 * 0.19;
        let boot_r = ((base_tw as f32 * 0.11).round() as isize).max(2);

        let lx = sx + side_x * (-hip_sep) + cos_a * (stride_sin * stride_amp);
        let ly = sy + side_y * (-hip_sep) + sin_a * (stride_sin * stride_amp);
        let rx = sx + side_x * hip_sep - cos_a * (stride_sin * stride_amp);
        let ry = sy + side_y * hip_sep - sin_a * (stride_sin * stride_amp);

        draw_filled_circle(
            buf,
            lx.round() as isize,
            ly.round() as isize,
            boot_r,
            0x26323F,
            235,
            w,
            h,
        );
        draw_filled_circle(
            buf,
            rx.round() as isize,
            ry.round() as isize,
            boot_r,
            0x26323F,
            235,
            w,
            h,
        );
    }

    // 5) Torso y casco rotados suavemente a cualquier ángulo 360° (con ligero balanceo de marcha)
    let body_cx = sx;
    let body_cy = sy - walk_hop;
    blit_rotated_smooth(
        buf,
        sprites.get(SpriteKind::Player),
        body_cx,
        body_cy,
        draw_tw,
        pose.angle + sway,
        w,
        h,
    );

    // 6) Guantelete de plasma derecho con oscilación de contrapeso y destello cian vivo
    let arm_swing = -stride_cos * base_tw as f32 * 0.13 * pose.speed_norm;
    let tool_x =
        body_cx + side_x * (base_tw as f32 * 0.30) + cos_a * (base_tw as f32 * 0.24 + arm_swing);
    let tool_y =
        body_cy + side_y * (base_tw as f32 * 0.30) + sin_a * (base_tw as f32 * 0.24 + arm_swing);
    let tip_pulse = (((pose.sim_time * 6.0).sin() * 0.5 + 0.5) * 60.0 + 165.0) as u8;
    let tip_r = ((base_tw as f32 * 0.075).round() as isize).max(2);
    draw_filled_circle(
        buf,
        tool_x.round() as isize,
        tool_y.round() as isize,
        tip_r,
        0x7AF7FF,
        tip_pulse,
        w,
        h,
    );
    draw_additive_glow(
        buf,
        tool_x.round() as isize,
        tool_y.round() as isize,
        tip_r * 3,
        0x2CE8F5,
        55,
        w,
        h,
    );
}

/// Dibuja todas las partículas, el haz láser de construcción/demolición y los avisos `+1` en silos.
pub fn draw_vfx(buf: &mut [u32], vfx: &VfxState, cam: &Camera, w: usize, h: usize) {
    // 1) Partículas de humo y polvo primero (mezcla alpha normal)
    for p in &vfx.particles {
        if p.kind != ParticleKind::Smoke && p.kind != ParticleKind::Dust {
            continue;
        }
        let t = (p.age / p.lifetime).clamp(0.0, 1.0);
        let alpha = ((1.0 - t) * (1.0 - t) * 115.0) as u8;
        if alpha == 0 {
            continue;
        }
        let (sx, sy) = cam.world_to_screen(p.x, p.y);
        let r = ((p.size * cam.zoom).round() as isize).max(1);
        draw_filled_circle(
            buf,
            sx.round() as isize,
            sy.round() as isize,
            r,
            p.color,
            alpha,
            w,
            h,
        );
    }

    // 2) Chispas y pavesas incandescentes (luz aditiva cálida)
    for p in &vfx.particles {
        if p.kind != ParticleKind::Spark && p.kind != ParticleKind::Ember {
            continue;
        }
        let t = (p.age / p.lifetime).clamp(0.0, 1.0);
        let alpha = ((1.0 - t) * 235.0) as u8;
        if alpha == 0 {
            continue;
        }
        let (sx, sy) = cam.world_to_screen(p.x, p.y);
        let r = ((p.size * cam.zoom).round() as isize).max(1);
        draw_additive_glow(
            buf,
            sx.round() as isize,
            sy.round() as isize,
            (r * 2).max(2),
            p.color,
            alpha / 2,
            w,
            h,
        );
        draw_filled_circle(
            buf,
            sx.round() as isize,
            sy.round() as isize,
            r,
            0xFFF4D2,
            alpha,
            w,
            h,
        );
    }

    // 3) Haz láser de construcción/demolición desde el ingeniero hacia la celda objetivo
    if let Some(beam) = vfx.beam {
        let t = (beam.age / beam.duration).clamp(0.0, 1.0);
        let alpha = ((1.0 - t) * 230.0) as u8;
        let (sx0, sy0) = cam.world_to_screen(beam.x0, beam.y0);
        let (sx1, sy1) = cam.world_to_screen(beam.x1, beam.y1);
        draw_glow_line(
            buf,
            sx0.round() as isize,
            sy0.round() as isize,
            sx1.round() as isize,
            sy1.round() as isize,
            beam.color,
            alpha,
            w,
            h,
        );
        draw_additive_glow(
            buf,
            sx1.round() as isize,
            sy1.round() as isize,
            (14.0 * cam.zoom * (1.0 - t * 0.5)).round().max(3.0) as isize,
            beam.color,
            alpha,
            w,
            h,
        );
    }

    // 4) Micro-indicadores flotantes `+` al entregar placas en Silos
    for tag in &vfx.floating_tags {
        if !tag.plus_one {
            continue;
        }
        let t = (tag.age / tag.duration).clamp(0.0, 1.0);
        let alpha = ((1.0 - t) * 230.0) as u8;
        let (sx, sy) = cam.world_to_screen(tag.wx, tag.wy);
        draw_plus_badge(
            buf,
            sx.round() as isize,
            sy.round() as isize,
            tag.color,
            alpha,
            w,
            h,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_headlamp_cone(
    buf: &mut [u32],
    sx: f32,
    sy: f32,
    cos_a: f32,
    sin_a: f32,
    len_px: f32,
    w: usize,
    h: usize,
) {
    if len_px < 6.0 {
        return;
    }
    let origin_x = sx + cos_a * 6.0;
    let origin_y = sy + sin_a * 6.0;
    let tip_x = origin_x + cos_a * len_px;
    let tip_y = origin_y + sin_a * len_px;
    let half_w = len_px * 0.56;

    let min_x = (origin_x.min(tip_x) - half_w).floor().max(0.0) as usize;
    let max_x = (origin_x.max(tip_x) + half_w).ceil().min(w as f32) as usize;
    let min_y = (origin_y.min(tip_y) - half_w).floor().max(0.0) as usize;
    let max_y = (origin_y.max(tip_y) + half_w).ceil().min(h as f32) as usize;

    let inv_len = 1.0 / len_px;
    for py in min_y..max_y {
        let dy = py as f32 - origin_y;
        let row = py * w;
        for px in min_x..max_x {
            let dx = px as f32 - origin_x;
            let fwd = dx * cos_a + dy * sin_a;
            if fwd <= 0.0 || fwd >= len_px {
                continue;
            }
            let lat = (-dx * sin_a + dy * cos_a).abs();
            let cone_r = 5.0 + fwd * 0.48;
            if lat >= cone_r {
                continue;
            }
            let u_fwd = 1.0 - fwd * inv_len;
            let u_lat = 1.0 - lat / cone_r;
            let strength = u_fwd * u_fwd * u_lat * u_lat;
            let add_a = (strength * 46.0) as u32;
            if add_a > 0 {
                buf[row + px] = add_color(buf[row + px], 0xFFDF9E, add_a);
            }
        }
    }
}

/// Rotación continua 360° con muestreo bilineal sobre el nivel mipmap adecuado.
#[allow(clippy::too_many_arguments)]
fn blit_rotated_smooth(
    buf: &mut [u32],
    sp: &Sprite,
    cx: f32,
    cy: f32,
    tw: usize,
    angle: f32,
    w: usize,
    h: usize,
) {
    let mip = sp.mip_for_size((tw * 3 / 2).max(16));
    let sw = mip.w as f32;
    let sh = mip.h as f32;
    let sw_i = mip.w as isize;
    let sh_i = mip.h as isize;

    // Radio envolvente √2 / 2 ≈ 0.72 para no recortar esquinas a 45°
    let half = (tw as f32 * 0.72).ceil() as isize;
    let icx = cx.round() as isize;
    let icy = cy.round() as isize;

    let cos_a = angle.cos();
    let sin_a = angle.sin();
    let scale = sw / (tw as f32).max(1.0);
    let src_cx = (sw - 1.0) * 0.5;
    let src_cy = (sh - 1.0) * 0.5;

    let y_start = (icy - half).max(0);
    let y_end = (icy + half).min(h as isize - 1);
    let x_start = (icx - half).max(0);
    let x_end = (icx + half).min(w as isize - 1);

    for py in y_start..=y_end {
        let dy = py as f32 - cy;
        let row = py as usize * w;
        for px in x_start..=x_end {
            let dx = px as f32 - cx;
            // Rotación inversa pantalla -> textura canónica (Este = 0 rad)
            let su = (dx * cos_a + dy * sin_a) * scale + src_cx;
            let sv = (-dx * sin_a + dy * cos_a) * scale + src_cy;

            let u0 = su.floor() as isize;
            let v0 = sv.floor() as isize;
            if u0 < 0 || v0 < 0 || u0 >= sw_i || v0 >= sh_i {
                continue;
            }
            let u1 = (u0 + 1).min(sw_i - 1) as usize;
            let v1 = (v0 + 1).min(sh_i - 1) as usize;
            let u0u = u0 as usize;
            let v0u = v0 as usize;
            let fu = su - u0 as f32;
            let fv = sv - v0 as f32;

            let swu = mip.w as usize;
            let p00 = mip.pixels[v0u * swu + u0u];
            let p10 = mip.pixels[v0u * swu + u1];
            let p01 = mip.pixels[v1 * swu + u0u];
            let p11 = mip.pixels[v1 * swu + u1];

            let w00 = (1.0 - fu) * (1.0 - fv);
            let w10 = fu * (1.0 - fv);
            let w01 = (1.0 - fu) * fv;
            let w11 = fu * fv;

            let a00 = ((p00 >> 24) & 0xFF) as f32 * w00;
            let a10 = ((p10 >> 24) & 0xFF) as f32 * w10;
            let a01 = ((p01 >> 24) & 0xFF) as f32 * w01;
            let a11 = ((p11 >> 24) & 0xFF) as f32 * w11;
            let a_sum = a00 + a10 + a01 + a11;
            if a_sum < 4.0 {
                continue;
            }

            let inv_a = 1.0 / a_sum;
            let r = (((p00 >> 16) & 0xFF) as f32 * a00
                + ((p10 >> 16) & 0xFF) as f32 * a10
                + ((p01 >> 16) & 0xFF) as f32 * a01
                + ((p11 >> 16) & 0xFF) as f32 * a11)
                * inv_a;
            let g = (((p00 >> 8) & 0xFF) as f32 * a00
                + ((p10 >> 8) & 0xFF) as f32 * a10
                + ((p01 >> 8) & 0xFF) as f32 * a01
                + ((p11 >> 8) & 0xFF) as f32 * a11)
                * inv_a;
            let b = ((p00 & 0xFF) as f32 * a00
                + (p10 & 0xFF) as f32 * a10
                + (p01 & 0xFF) as f32 * a01
                + (p11 & 0xFF) as f32 * a11)
                * inv_a;

            let fg = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
            let out_a = (a_sum as u32).min(255) as u8;
            let idx = row + px as usize;
            buf[idx] = if out_a == 255 {
                0xFF00_0000 | fg
            } else {
                blend(buf[idx], fg, out_a)
            };
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_additive_glow(
    buf: &mut [u32],
    cx: isize,
    cy: isize,
    r: isize,
    color: u32,
    max_strength: u8,
    w: usize,
    h: usize,
) {
    if r <= 0 || max_strength == 0 {
        return;
    }
    let y0 = (cy - r).max(0);
    let y1 = (cy + r).min(h as isize - 1);
    let x0 = (cx - r).max(0);
    let x1 = (cx + r).min(w as isize - 1);
    let inv_r2 = 1.0 / (r * r) as f32;

    for py in y0..=y1 {
        let dy = py - cy;
        let dy2 = (dy * dy) as f32;
        let row = py as usize * w;
        for px in x0..=x1 {
            let dx = px - cx;
            let d2 = ((dx * dx) as f32 + dy2) * inv_r2;
            if d2 < 1.0 {
                let falloff = (1.0 - d2) * (1.0 - d2);
                let s = (falloff * max_strength as f32) as u32;
                if s > 0 {
                    let idx = row + px as usize;
                    buf[idx] = add_color(buf[idx], color, s);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_filled_circle(
    buf: &mut [u32],
    cx: isize,
    cy: isize,
    r: isize,
    color: u32,
    alpha: u8,
    w: usize,
    h: usize,
) {
    let r2 = r * r;
    for dy in -r..=r {
        let py = cy + dy;
        if py < 0 || py >= h as isize {
            continue;
        }
        let row = py as usize * w;
        for dx in -r..=r {
            let px = cx + dx;
            if px < 0 || px >= w as isize {
                continue;
            }
            if dx * dx + dy * dy <= r2 {
                let idx = row + px as usize;
                buf[idx] = blend(buf[idx], color, alpha);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ring(
    buf: &mut [u32],
    cx: isize,
    cy: isize,
    r: isize,
    color: u32,
    alpha: u8,
    w: usize,
    h: usize,
) {
    let r_in2 = (r - 2).max(0).pow(2);
    let r_out2 = (r + 1).pow(2);
    for dy in -(r + 1)..=(r + 1) {
        let py = cy + dy;
        if py < 0 || py >= h as isize {
            continue;
        }
        let row = py as usize * w;
        for dx in -(r + 1)..=(r + 1) {
            let px = cx + dx;
            if px < 0 || px >= w as isize {
                continue;
            }
            let d2 = dx * dx + dy * dy;
            if d2 >= r_in2 && d2 <= r_out2 {
                let idx = row + px as usize;
                buf[idx] = add_color(buf[idx], color, alpha as u32);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_glow_line(
    buf: &mut [u32],
    x0: isize,
    y0: isize,
    x1: isize,
    y1: isize,
    color: u32,
    alpha: u8,
    w: usize,
    h: usize,
) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for i in 0..=steps {
        let px = x0 + (x1 - x0) * i / steps;
        let py = y0 + (y1 - y0) * i / steps;
        for oy in -1..=1 {
            for ox in -1..=1 {
                let xx = px + ox;
                let yy = py + oy;
                if xx >= 0 && yy >= 0 && (xx as usize) < w && (yy as usize) < h {
                    let s = if ox == 0 && oy == 0 {
                        alpha as u32
                    } else {
                        alpha as u32 / 3
                    };
                    let idx = yy as usize * w + xx as usize;
                    buf[idx] = add_color(buf[idx], color, s);
                }
            }
        }
    }
}

fn draw_plus_badge(
    buf: &mut [u32],
    cx: isize,
    cy: isize,
    color: u32,
    alpha: u8,
    w: usize,
    h: usize,
) {
    let coords = [
        (-3, 0),
        (-2, 0),
        (-1, 0),
        (0, 0),
        (1, 0),
        (-1, -2),
        (-1, -1),
        (-1, 1),
        (-1, 2),
        (3, -2),
        (4, -3),
        (4, -2),
        (4, -1),
        (4, 0),
        (4, 1),
        (4, 2),
    ];
    for (ox, oy) in coords {
        let px = cx + ox;
        let py = cy + oy;
        if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
            let idx = py as usize * w + px as usize;
            buf[idx] = blend(buf[idx], color, alpha);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_world_rect(
    buf: &mut [u32],
    x0: isize,
    y0: isize,
    tw: usize,
    th: usize,
    color: u32,
    alpha: u8,
    w: usize,
    h: usize,
) {
    let x_start = x0.max(0) as usize;
    let y_start = y0.max(0) as usize;
    let x_end = (x0 + tw as isize).clamp(0, w as isize) as usize;
    let y_end = (y0 + th as isize).clamp(0, h as isize) as usize;
    for y in y_start..y_end {
        let row = y * w;
        for x in x_start..x_end {
            buf[row + x] = blend(buf[row + x], color, alpha);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_dir_chevron(
    buf: &mut [u32],
    x0: isize,
    y0: isize,
    tw: usize,
    th: usize,
    dir: Dir,
    color: u32,
    w: usize,
    h: usize,
) {
    let cx = x0 + (tw as isize) / 2;
    let cy = y0 + (th as isize) / 2;
    let sz = (tw.min(th) as isize / 5).clamp(3, 8);
    let (dx, dy) = dir.delta();
    let (dx, dy) = (dx as isize, dy as isize);
    let (px, py) = (-dy, dx);

    let tip_x = cx - dx * (sz / 2);
    let tip_y = cy - dy * (sz / 2);

    let mut put = |x: isize, y: isize, a: u8| {
        if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
            let idx = y as usize * w + x as usize;
            buf[idx] = blend(buf[idx], color, a);
        }
    };

    for i in 0..=sz {
        for thick in 0..=1 {
            let ax = tip_x - dx * (i + thick) + px * i;
            let ay = tip_y - dy * (i + thick) + py * i;
            let bx = tip_x - dx * (i + thick) - px * i;
            let by = tip_y - dy * (i + thick) - py * i;
            put(ax, ay, 225);
            put(bx, by, 225);
        }
    }
}

fn draw_cross_mark(
    buf: &mut [u32],
    x0: isize,
    y0: isize,
    tw: usize,
    th: usize,
    color: u32,
    w: usize,
    h: usize,
) {
    let pad = (tw.min(th) / 4).max(3) as isize;
    let side = (tw.min(th) as isize - pad * 2).max(2);
    let sx = x0 + (tw as isize - side) / 2;
    let sy = y0 + (th as isize - side) / 2;
    for i in 0..side {
        for t in -1..=1 {
            let p1x = sx + i + t;
            let p1y = sy + i;
            let p2x = sx + (side - 1 - i) + t;
            let p2y = sy + i;
            if p1x >= 0 && p1y >= 0 && (p1x as usize) < w && (p1y as usize) < h {
                let idx = p1y as usize * w + p1x as usize;
                buf[idx] = blend(buf[idx], color, 220);
            }
            if p2x >= 0 && p2y >= 0 && (p2x as usize) < w && (p2y as usize) < h {
                let idx = p2y as usize * w + p2x as usize;
                buf[idx] = blend(buf[idx], color, 220);
            }
        }
    }
}

fn draw_shadow_ellipse(buf: &mut [u32], cx: isize, cy: isize, r: isize, w: usize, h: usize) {
    let ry = (r * 3 / 4).max(1);
    for dy in -ry..=ry {
        let py = cy + dy;
        if py < 0 || py >= h as isize {
            continue;
        }
        for dx in -r..=r {
            let px = cx + dx;
            if px < 0 || px >= w as isize {
                continue;
            }
            let nx = dx as f32 / r as f32;
            let ny = dy as f32 / ry as f32;
            let d2 = nx * nx + ny * ny;
            if d2 <= 1.0 {
                let a = ((1.0 - d2) * 95.0) as u8;
                let idx = py as usize * w + px as usize;
                buf[idx] = blend(buf[idx], 0x040609, a);
            }
        }
    }
}

/// Proyecta una sombra suave que respeta exactamente la silueta alfa rotada del sprite.
#[allow(clippy::too_many_arguments)]
pub fn blit_shadow_rect(
    buf: &mut [u32],
    sp: &Sprite,
    x0: isize,
    y0: isize,
    tw: usize,
    th: usize,
    rot_cw: u8,
    max_alpha: u8,
    w: usize,
    h: usize,
) {
    if tw == 0 || th == 0 {
        return;
    }
    let mip = sp.mip_for_size(tw.max(th));
    let sw = mip.w as usize;
    let sh = mip.h as usize;
    let rot = rot_cw & 3;

    let dy_start = if y0 < 0 { (-y0) as usize } else { 0 };
    let dy_end = th.min((h as isize - y0).max(0) as usize);
    let dx_start = if x0 < 0 { (-x0) as usize } else { 0 };
    let dx_end = tw.min((w as isize - x0).max(0) as usize);

    let step_u = (sw << 16) / tw;
    let step_v = (sh << 16) / th;
    let mut v_fp = dy_start * step_v;

    for dy in dy_start..dy_end {
        let y = (y0 + dy as isize) as usize;
        let v = (v_fp >> 16).min(sh - 1);
        v_fp += step_v;
        let row_offset = y * w;
        let mut u_fp = dx_start * step_u;
        for dx in dx_start..dx_end {
            let u = (u_fp >> 16).min(sw - 1);
            u_fp += step_u;
            let (sxs, sys) = match rot {
                0 => (u, v),
                1 => (v.min(sw - 1), (sh - 1).saturating_sub(u)),
                2 => ((sw - 1).saturating_sub(u), (sh - 1).saturating_sub(v)),
                _ => ((sw - 1).saturating_sub(v.min(sw - 1)), u.min(sh - 1)),
            };
            let src_a = (mip.pixels[sys * sw + sxs] >> 24) & 0xFF;
            if src_a < 16 {
                continue;
            }
            let sa = ((src_a * max_alpha as u32) >> 8) as u8;
            let idx = row_offset + (x0 + dx as isize) as usize;
            buf[idx] = blend(buf[idx], 0x040609, sa);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn blit_rect(
    buf: &mut [u32],
    sp: &Sprite,
    x0: isize,
    y0: isize,
    tw: usize,
    th: usize,
    rot_cw: u8,
    w: usize,
    h: usize,
) {
    if tw == 0 || th == 0 {
        return;
    }
    let mip = sp.mip_for_size(tw.max(th));
    let sw = mip.w as usize;
    let sh = mip.h as usize;
    let rot = rot_cw & 3;

    let dy_start = if y0 < 0 { (-y0) as usize } else { 0 };
    let dy_end = th.min((h as isize - y0).max(0) as usize);
    let dx_start = if x0 < 0 { (-x0) as usize } else { 0 };
    let dx_end = tw.min((w as isize - x0).max(0) as usize);

    let step_u = (sw << 16) / tw;
    let step_v = (sh << 16) / th;
    let mut v_fp = dy_start * step_v;

    for dy in dy_start..dy_end {
        let y = (y0 + dy as isize) as usize;
        let v = (v_fp >> 16).min(sh - 1);
        v_fp += step_v;
        let row_offset = y * w;
        let mut u_fp = dx_start * step_u;
        for dx in dx_start..dx_end {
            let x = (x0 + dx as isize) as usize;
            let u = (u_fp >> 16).min(sw - 1);
            u_fp += step_u;
            let (sxs, sys) = match rot {
                0 => (u, v),
                1 => (v.min(sw - 1), (sh - 1).saturating_sub(u)),
                2 => ((sw - 1).saturating_sub(u), (sh - 1).saturating_sub(v)),
                _ => ((sw - 1).saturating_sub(v.min(sw - 1)), u.min(sh - 1)),
            };
            let p = mip.pixels[sys * sw + sxs];
            let a = ((p >> 24) & 0xFF) as u8;
            if a == 0 {
                continue;
            }
            let idx = row_offset + x;
            buf[idx] = if a == 255 { p } else { blend(buf[idx], p, a) };
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn blit_rect_tinted(
    buf: &mut [u32],
    sp: &Sprite,
    x0: isize,
    y0: isize,
    tw: usize,
    th: usize,
    rot_cw: u8,
    tint: u32,
    alpha_scale: u8,
    w: usize,
    h: usize,
) {
    if tw == 0 || th == 0 {
        return;
    }
    let mip = sp.mip_for_size(tw.max(th));
    let sw = mip.w as usize;
    let sh = mip.h as usize;
    let rot = rot_cw & 3;
    let tr = (tint >> 16) & 0xFF;
    let tg = (tint >> 8) & 0xFF;
    let tb = tint & 0xFF;

    let dy_start = if y0 < 0 { (-y0) as usize } else { 0 };
    let dy_end = th.min((h as isize - y0).max(0) as usize);
    let dx_start = if x0 < 0 { (-x0) as usize } else { 0 };
    let dx_end = tw.min((w as isize - x0).max(0) as usize);

    let step_u = (sw << 16) / tw;
    let step_v = (sh << 16) / th;
    let mut v_fp = dy_start * step_v;

    for dy in dy_start..dy_end {
        let y = (y0 + dy as isize) as usize;
        let v = (v_fp >> 16).min(sh - 1);
        v_fp += step_v;
        let row_offset = y * w;
        let mut u_fp = dx_start * step_u;
        for dx in dx_start..dx_end {
            let x = (x0 + dx as isize) as usize;
            let u = (u_fp >> 16).min(sw - 1);
            u_fp += step_u;
            let (sxs, sys) = match rot {
                0 => (u, v),
                1 => (v.min(sw - 1), (sh - 1).saturating_sub(u)),
                2 => ((sw - 1).saturating_sub(u), (sh - 1).saturating_sub(v)),
                _ => ((sw - 1).saturating_sub(v.min(sw - 1)), u.min(sh - 1)),
            };
            let p = mip.pixels[sys * sw + sxs];
            let src_a = (p >> 24) & 0xFF;
            if src_a == 0 {
                continue;
            }
            let out_a = ((src_a * alpha_scale as u32) >> 8) as u8;
            if out_a == 0 {
                continue;
            }
            let r = (((p >> 16) & 0xFF) * 165 + tr * 91) >> 8;
            let g = (((p >> 8) & 0xFF) * 165 + tg * 91) >> 8;
            let b = ((p & 0xFF) * 165 + tb * 91) >> 8;
            let tinted = (r << 16) | (g << 8) | b;
            let idx = row_offset + x;
            buf[idx] = blend(buf[idx], tinted, out_a);
        }
    }
}

#[inline]
fn blend(bg: u32, fg: u32, a: u8) -> u32 {
    let alpha = a as u32 + 1;
    let inv = 256 - alpha;
    let r = (((bg >> 16) & 0xFF) * inv + ((fg >> 16) & 0xFF) * alpha) >> 8;
    let g = (((bg >> 8) & 0xFF) * inv + ((fg >> 8) & 0xFF) * alpha) >> 8;
    let b = ((bg & 0xFF) * inv + (fg & 0xFF) * alpha) >> 8;
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

/// Suma cromática saturada (iluminación aditiva cálida sin quemar el canal alfa).
#[inline]
fn add_color(bg: u32, light: u32, strength: u32) -> u32 {
    let s = strength + 1;
    let r = (((bg >> 16) & 0xFF) + ((((light >> 16) & 0xFF) * s) >> 8)).min(255);
    let g = (((bg >> 8) & 0xFF) + ((((light >> 8) & 0xFF) * s) >> 8)).min(255);
    let b = ((bg & 0xFF) + (((light & 0xFF) * s) >> 8)).min(255);
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

#[cfg(test)]
mod junction_visual_tests {
    use super::*;
    #[test]
    fn lateral_aprons_follow_actual_feeders_in_all_rotations() {
        for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
            let mut w = World::new();
            let pos = Position { x: 10, y: 10 };
            w.spawn_belt(10, 10, dir);
            assert_eq!(belt_side_feed_mask(&w, pos, dir), 0);
            let left = dir.ccw();
            let (dx, dy) = left.delta();
            let id = w.spawn_belt(10 + dx, 10 + dy, left.opposite());
            assert_eq!(belt_side_feed_mask(&w, pos, dir), 1);
            let right = dir.cw();
            let (rx, ry) = right.delta();
            w.spawn_belt(10 + rx, 10 + ry, right.opposite());
            assert_eq!(belt_side_feed_mask(&w, pos, dir), 3);
            w.belts.get_mut(id).unwrap().dir = left; // points away: not an inlet
            assert_eq!(belt_side_feed_mask(&w, pos, dir), 2);
            assert_eq!(infer_belt_shape(&w, pos, dir).0, BeltShape::CornerFromSouth);
        }
    }
}
