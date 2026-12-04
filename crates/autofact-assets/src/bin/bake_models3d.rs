//! Horneador 3D Dimétrico (`45°`) con Ray-Marching SDF/CSG, Oclusión Ambiental (AO)
//! y Mapas de Normales + Materiales PBR exactos para Autofact (Escritorio OpenGL + WebGL2).
//!
//! Genera `sprites/atlas3d_albedo.png` y `sprites/atlas3d_normal.png` (`8×8` celdas de `192×192` = `1536×1536`),
//! combinando complejidad mecánica industrial estilo *Factorio* con paneles modulares naranja/titanio
//! de ingeniería pionera estilo *Satisfactory* + la Cápsula de Evacuación Estrellada de la historia.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const TILE: usize = 192;
const ATLAS_COLS: usize = 8;
const ATLAS_ROWS: usize = 8;
const ATLAS_W: usize = TILE * ATLAS_COLS;
const ATLAS_H: usize = TILE * ATLAS_ROWS;
const TOTAL_LAYERS: usize = 62;

// Proyección dimétrica estilo Factorio:
// Base (z=0) coincide 1:1 con la celda cuadrada; la altura Z sube con pendiente `OBLIQUE_K = 0.62`.
const QUAD_W: f32 = 1.35;
const QUAD_H: f32 = 1.65;
const ANCHOR_U: f32 = 0.50;
const ANCHOR_V: f32 = 0.62;
const OBLIQUE_K: f32 = 0.62;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mat {
    DarkIron,
    Gunmetal,
    BrushedSteel,
    Chrome,
    PioneerOrange,
    PioneerWhite,
    Hazard,
    Copper,
    FoundryBrick,
    Rubber,
    ScorchedHull,
    OreRock,
    OreVeinCrystal,
    EmitCyan,
    EmitMolten,
    EmitEmerald,
    EmitAmber,
}

#[derive(Clone, Copy)]
struct V3 {
    x: f32,
    y: f32,
    z: f32,
}

#[inline]
fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    #[inline]
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    #[inline]
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    #[inline]
    fn scale(self, s: f32) -> V3 {
        v3(self.x * s, self.y * s, self.z * s)
    }
    #[inline]
    fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
    #[inline]
    fn norm(self) -> V3 {
        let l = self.len().max(1e-6);
        self.scale(1.0 / l)
    }
}

#[inline]
fn rot_xy(x: f32, y: f32, ang: f32) -> (f32, f32) {
    let (s, c) = ang.sin_cos();
    (x * c + y * s, -x * s + y * c)
}

/// Convierte punto de mundo `(x, y, z)` al marco canónico de la máquina (`+X = Este` cuando `dir_q = 0`).
/// `dir_q`: `0` = Este (+X), `1` = Sur (+Y), `2` = Oeste (-X), `3` = Norte (-Y).
#[inline]
fn world_to_local(p: V3, dir_q: u8) -> V3 {
    match dir_q & 3 {
        0 => p,
        1 => v3(p.y, -p.x, p.z),
        2 => v3(-p.x, -p.y, p.z),
        _ => v3(-p.y, p.x, p.z),
    }
}

#[derive(Clone, Copy)]
struct Hit {
    d: f32,
    mat: Mat,
}

#[inline]
fn hit(d: f32, mat: Mat) -> Hit {
    Hit { d, mat }
}

#[inline]
fn op_u(a: Hit, b: Hit) -> Hit {
    if a.d <= b.d {
        a
    } else {
        b
    }
}

#[inline]
fn sd_box(p: V3, c: V3, half: V3, bevel: f32) -> f32 {
    let qx = (p.x - c.x).abs() - (half.x - bevel);
    let qy = (p.y - c.y).abs() - (half.y - bevel);
    let qz = (p.z - c.z).abs() - (half.z - bevel);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    let oz = qz.max(0.0);
    (ox * ox + oy * oy + oz * oz).sqrt() + qx.max(qy.max(oz.min(qz))).min(0.0) - bevel
}

#[inline]
fn sd_cyl_z(p: V3, cx: f32, cy: f32, z0: f32, z1: f32, r: f32, bevel: f32) -> f32 {
    let zc = (z0 + z1) * 0.5;
    let hz = (z1 - z0) * 0.5;
    let dr = ((p.x - cx).hypot(p.y - cy)) - (r - bevel);
    let dz = (p.z - zc).abs() - (hz - bevel);
    let or = dr.max(0.0);
    let oz = dz.max(0.0);
    (or * or + oz * oz).sqrt() + dr.max(dz).min(0.0) - bevel
}

#[inline]
fn sd_cyl_x(p: V3, x0: f32, x1: f32, cy: f32, cz: f32, r: f32, bevel: f32) -> f32 {
    let xc = (x0 + x1) * 0.5;
    let hx = (x1 - x0) * 0.5;
    let dr = ((p.y - cy).hypot(p.z - cz)) - (r - bevel);
    let dx = (p.x - xc).abs() - (hx - bevel);
    (dr.max(0.0).powi(2) + dx.max(0.0).powi(2)).sqrt() + dr.max(dx).min(0.0) - bevel
}

#[inline]
fn sd_cyl_y(p: V3, cx: f32, y0: f32, y1: f32, cz: f32, r: f32, bevel: f32) -> f32 {
    let yc = (y0 + y1) * 0.5;
    let hy = (y1 - y0) * 0.5;
    let dr = ((p.x - cx).hypot(p.z - cz)) - (r - bevel);
    let dy = (p.y - yc).abs() - (hy - bevel);
    (dr.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dr.max(dy).min(0.0) - bevel
}

#[inline]
fn sd_capsule(p: V3, a: V3, b: V3, r: f32) -> f32 {
    let pa = p.sub(a);
    let ba = b.sub(a);
    let h = ((pa.x * ba.x + pa.y * ba.y + pa.z * ba.z)
        / (ba.x * ba.x + ba.y * ba.y + ba.z * ba.z).max(1e-6))
    .clamp(0.0, 1.0);
    pa.sub(ba.scale(h)).len() - r
}

#[inline]
fn sd_gear_y(p: V3, cx: f32, y0: f32, y1: f32, cz: f32, r: f32, teeth: f32, phase: f32) -> f32 {
    let dx = p.x - cx;
    let dz = p.z - cz;
    let ang = dz.atan2(dx) + phase;
    let tooth = (ang * teeth).cos().clamp(-0.6, 0.8) * 0.024;
    let dr = dx.hypot(dz) - (r + tooth);
    let yc = (y0 + y1) * 0.5;
    let hy = (y1 - y0) * 0.5;
    let dy = (p.y - yc).abs() - hy;
    (dr.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dr.max(dy).min(0.0)
}

#[inline]
fn hash3(x: i32, y: i32, z: i32) -> f32 {
    let mut n = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add((z as u32).wrapping_mul(2_147_483_647));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65535.0
}

fn noise3(p: V3) -> f32 {
    let ix = p.x.floor() as i32;
    let iy = p.y.floor() as i32;
    let iz = p.z.floor() as i32;
    let fx = p.x - ix as f32;
    let fy = p.y - iy as f32;
    let fz = p.z - iz as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let uz = fz * fz * (3.0 - 2.0 * fz);

    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let c00 = lerp(hash3(ix, iy, iz), hash3(ix + 1, iy, iz), ux);
    let c10 = lerp(hash3(ix, iy + 1, iz), hash3(ix + 1, iy + 1, iz), ux);
    let c01 = lerp(hash3(ix, iy, iz + 1), hash3(ix + 1, iy, iz + 1), ux);
    let c11 = lerp(hash3(ix, iy + 1, iz + 1), hash3(ix + 1, iy + 1, iz + 1), ux);
    let c0 = lerp(c00, c10, uy);
    let c1 = lerp(c01, c11, uy);
    lerp(c0, c1, uz)
}

// ============================================================================
// DEFINICIÓN DE ESCENAS 3D MECÁNICAS (CAPAS 2..61)
// ============================================================================

/// Capa 2: Veta geológica 3D de mineral cristalino sobresaliendo de la roca fracturada.
fn sdf_ore_vein(p: V3) -> Hit {
    let mut res = hit(99.0, Mat::OreRock);
    let boulders = [
        (-0.22, -0.18, 0.23, 0.17),
        (0.20, -0.20, 0.21, 0.15),
        (-0.18, 0.21, 0.24, 0.18),
        (0.22, 0.18, 0.22, 0.16),
        (0.0, 0.02, 0.29, 0.24),
        (-0.33, 0.02, 0.17, 0.12),
        (0.32, -0.02, 0.17, 0.12),
    ];
    let n = (noise3(p.scale(14.0)) - 0.5) * 0.045;
    for &(bx, by, rxy, rz) in &boulders {
        let dx = (p.x - bx) / rxy;
        let dy = (p.y - by) / rxy;
        let dz = (p.z - 0.03) / rz;
        let d = ((dx * dx + dy * dy + dz * dz).sqrt() - 1.0) * rxy.min(rz) + n;
        res = op_u(res, hit(d, Mat::OreRock));
    }
    // Cristales prismáticos metálicos ricos en hierro/cobre
    let crystals = [
        (v3(-0.08, -0.06, 0.05), v3(-0.16, -0.14, 0.34), 0.075),
        (v3(0.09, -0.04, 0.05), v3(0.20, -0.10, 0.32), 0.070),
        (v3(-0.02, 0.10, 0.05), v3(-0.06, 0.20, 0.30), 0.068),
        (v3(0.04, 0.02, 0.08), v3(0.07, 0.04, 0.39), 0.082),
        (v3(-0.24, 0.12, 0.04), v3(-0.31, 0.18, 0.24), 0.055),
        (v3(0.22, 0.14, 0.04), v3(0.29, 0.21, 0.25), 0.055),
    ];
    let facet = (noise3(p.scale(24.0)) - 0.5) * 0.022;
    for &(a, b, r) in &crystals {
        let d = sd_capsule(p, a, b, r) + facet;
        res = op_u(res, hit(d, Mat::OreVeinCrystal));
    }
    res
}

/// Capas 3..14: Cinta transportadora 3D elevada con faldón lateral de acero, patas, rodillos y rieles.
/// Nota importante: jamás devolver `99.0` por recorte prematuro de caja, para que el sphere-tracing sea exacto.
fn sdf_belt(pw: V3, shape: u8, dir_q: u8) -> Hit {
    let p = world_to_local(pw, dir_q);
    let mut res = hit(99.0, Mat::Gunmetal);

    match shape {
        0 => {
            // Cinta recta Oeste -> Este (`x ∈ [-0.50, +0.50]`)
            for &sx in &[-0.37f32, 0.37f32] {
                for &sy in &[-0.28f32, 0.28f32] {
                    let leg = sd_box(p, v3(sx, sy, 0.055), v3(0.058, 0.048, 0.055), 0.010);
                    res = op_u(res, hit(leg, Mat::DarkIron));
                }
            }
            // Cama estructural y faldón lateral con rodillos visibles
            let bed = sd_box(p, v3(0.0, 0.0, 0.105), v3(0.502, 0.295, 0.046), 0.012);
            res = op_u(res, hit(bed, Mat::Gunmetal));
            for &rx in &[-0.38f32, -0.13f32, 0.13f32, 0.38f32] {
                let roller = sd_cyl_y(p, rx, -0.320, 0.320, 0.102, 0.034, 0.006);
                res = op_u(res, hit(roller, Mat::Chrome));
            }
            // Rieles laterales elevados con franja hazard + faldón naranja pionero
            for &ry in &[-0.272f32, 0.272f32] {
                let rail = sd_box(p, v3(0.0, ry, 0.180), v3(0.502, 0.044, 0.042), 0.010);
                res = op_u(res, hit(rail, Mat::Hazard));
                let skirt = sd_box(p, v3(0.0, ry * 1.13, 0.132), v3(0.498, 0.018, 0.028), 0.006);
                res = op_u(res, hit(skirt, Mat::PioneerOrange));
            }
            // Banda central de caucho oscuro (`Mat::Rubber` -> `mat_byte = 0.14` animado por GPU!)
            let rub = sd_box(p, v3(0.0, 0.0, 0.154), v3(0.502, 0.224, 0.018), 0.004);
            res = op_u(res, hit(rub, Mat::Rubber));
        }
        1 | 2 => {
            // Curvas 90°: `1` = Norte (-Y) -> Este (+X), pivote en (+0.5, -0.5)
            //             `2` = Sur (+Y)   -> Este (+X), pivote en (+0.5, +0.5)
            let piv_y = if shape == 1 { -0.5f32 } else { 0.5f32 };
            let dx = 0.5 - p.x;
            let dy = if shape == 1 { p.y + 0.5 } else { 0.5 - p.y };
            let r = dx.hypot(dy);
            // Recorte suave de cuadrante mediante distancia CSG exacta (`max` con caja de celda)
            let cell_clip = p.x.abs().max(p.y.abs()) - 0.502;
            let quad_clip = (-dx).max(-dy).max(cell_clip);

            let radial_dist = (r - 0.5).abs();
            let d_bed_r = (radial_dist - 0.295).max(quad_clip);
            let d_bed_z = (p.z - 0.105).abs() - 0.046;
            let bed = (d_bed_r.max(0.0).powi(2) + d_bed_z.max(0.0).powi(2)).sqrt()
                + d_bed_r.max(d_bed_z).min(0.0)
                - 0.010;
            res = op_u(res, hit(bed, Mat::Gunmetal));

            for &ang in &[0.36f32, 1.21f32] {
                for &rr in &[0.23f32, 0.77f32] {
                    let lx = 0.5 - rr * ang.cos();
                    let ly = if shape == 1 {
                        piv_y + rr * ang.sin()
                    } else {
                        piv_y - rr * ang.sin()
                    };
                    let leg = sd_cyl_z(p, lx, ly, 0.0, 0.11, 0.044, 0.008);
                    res = op_u(res, hit(leg, Mat::DarkIron));
                }
            }

            for &rr in &[0.228f32, 0.772f32] {
                let dr = ((r - rr).abs() - 0.044).max(quad_clip);
                let dz = (p.z - 0.180).abs() - 0.042;
                let rail = (dr.max(0.0).powi(2) + dz.max(0.0).powi(2)).sqrt() + dr.max(dz).min(0.0)
                    - 0.008;
                res = op_u(res, hit(rail, Mat::Hazard));
            }

            let dr_rub = (radial_dist - 0.224).max(quad_clip);
            let dz_rub = (p.z - 0.154).abs() - 0.018;
            let rub = (dr_rub.max(0.0).powi(2) + dz_rub.max(0.0).powi(2)).sqrt()
                + dr_rub.max(dz_rub).min(0.0);
            res = op_u(res, hit(rub, Mat::Rubber));
        }
        _ => {}
    }
    res
}

/// Capas 15..30: Minero Pesado Pionero Mk.1 (`4 dirs × 4 frames` con broca espiral, pistones y engranaje).
fn sdf_miner(pw: V3, dir_q: u8, frame: usize) -> Hit {
    let p = world_to_local(pw, dir_q);
    let phase = (frame as f32 / 4.0) * TAU;
    let mut res = hit(99.0, Mat::Gunmetal);

    // 1) 4 patas estructurales H-beam ancladas al terreno + topes hazard
    for &sx in &[-0.36f32, 0.36f32] {
        for &sy in &[-0.36f32, 0.36f32] {
            let pad = sd_box(p, v3(sx, sy, 0.045), v3(0.105, 0.105, 0.045), 0.012);
            res = op_u(res, hit(pad, Mat::Hazard));
            let strut = sd_capsule(p, v3(sx, sy, 0.07), v3(sx * 0.68, sy * 0.68, 0.42), 0.058);
            res = op_u(res, hit(strut, Mat::DarkIron));
        }
    }

    // 2) Anillo estabilizador inferior alrededor del pozo de perforación
    let collar = sd_cyl_z(p, -0.04, 0.0, 0.02, 0.14, 0.26, 0.018);
    let collar_hole = sd_cyl_z(p, -0.04, 0.0, -0.02, 0.18, 0.17, 0.005);
    res = op_u(res, hit(collar.max(-collar_hole), Mat::Gunmetal));

    // 3) Broca helicoidal de tungsteno giratoria (`phase` rota las estrías espirales!)
    let drill_r = 0.145 * (0.45 + 0.55 * (p.z / 0.44).clamp(0.0, 1.0));
    let dx = p.x + 0.04;
    let dy = p.y;
    let spiral = ((dy.atan2(dx) * 3.0 + p.z * 26.0 - phase * 2.0).sin()) * 0.026;
    let auger = sd_cyl_z(
        p,
        -0.04,
        0.0,
        0.0,
        0.46,
        (drill_r + spiral).max(0.03),
        0.008,
    );
    res = op_u(res, hit(auger, Mat::Chrome));

    // 4) Dos pistones hidráulicos laterales bombeando en contrafase
    for (idx, &sy) in [-0.30f32, 0.30f32].iter().enumerate() {
        let stroke = (phase + idx as f32 * PI).sin() * 0.055;
        let barrel = sd_cyl_z(p, -0.05, sy, 0.14, 0.46, 0.068, 0.010);
        res = op_u(res, hit(barrel, Mat::Copper));
        let rod = sd_cyl_z(p, -0.05, sy, 0.38, 0.68 + stroke, 0.038, 0.006);
        res = op_u(res, hit(rod, Mat::Chrome));
        let cap = sd_cyl_z(p, -0.05, sy, 0.64 + stroke, 0.72 + stroke, 0.058, 0.010);
        res = op_u(res, hit(cap, Mat::PioneerOrange));
    }

    // 5) Rueda dentada mecánica giratoria en el costado derecho (`+Y`)
    let gear = sd_gear_y(p, -0.06, 0.25, 0.33, 0.48, 0.145, 9.0, phase);
    res = op_u(res, hit(gear, Mat::BrushedSteel));
    let gear_hub = sd_cyl_y(p, -0.06, 0.24, 0.35, 0.48, 0.055, 0.008);
    res = op_u(res, hit(gear_hub, Mat::Copper));

    // 6) Chasis central pesado + Capó superior inclinado Naranja Pionero (estilo Satisfactory Mk.1)
    let chassis = sd_box(p, v3(-0.04, 0.0, 0.48), v3(0.28, 0.26, 0.16), 0.025);
    res = op_u(res, hit(chassis, Mat::Gunmetal));

    let hood = sd_box(p, v3(-0.03, 0.0, 0.66), v3(0.25, 0.22, 0.11), 0.032);
    res = op_u(res, hit(hood, Mat::PioneerOrange));
    let stripe = sd_box(p, v3(-0.03, 0.0, 0.74), v3(0.21, 0.055, 0.045), 0.012);
    res = op_u(res, hit(stripe, Mat::PioneerWhite));

    // 7) Módulo trasero de condensadores (`-X`) + Chimenea de escape + Núcleo de plasma y baliza
    let rear_pack = sd_box(p, v3(-0.33, 0.0, 0.46), v3(0.09, 0.18, 0.14), 0.02);
    res = op_u(res, hit(rear_pack, Mat::DarkIron));
    let coil = sd_cyl_x(p, -0.44, -0.26, -0.10, 0.48, 0.055, 0.01);
    res = op_u(res, hit(coil, Mat::Copper));

    let exhaust = sd_cyl_z(p, -0.24, -0.20, 0.55, 0.92, 0.048, 0.008);
    res = op_u(res, hit(exhaust, Mat::DarkIron));
    let exhaust_lip = sd_cyl_z(p, -0.24, -0.20, 0.87, 0.94, 0.062, 0.008);
    res = op_u(res, hit(exhaust_lip, Mat::BrushedSteel));

    // Ventana de reactor cian + baliza superior
    let core = sd_cyl_z(p, 0.04, 0.0, 0.74, 0.83, 0.085, 0.015);
    res = op_u(res, hit(core, Mat::EmitCyan));
    let beacon = sd_cyl_z(p, -0.18, 0.17, 0.76, 0.89, 0.040, 0.015);
    res = op_u(res, hit(beacon, Mat::EmitAmber));

    // 8) Tolva / rampa blindada frontal de descarga hacia `+X` (conecta exacto con la cinta en x=+0.50!)
    let chute = sd_box(p, v3(0.34, 0.0, 0.23), v3(0.17, 0.21, 0.11), 0.018);
    let chute_hollow = sd_box(p, v3(0.38, 0.0, 0.22), v3(0.16, 0.15, 0.07), 0.005);
    res = op_u(res, hit(chute.max(-chute_hollow), Mat::Gunmetal));
    let chute_hood = sd_box(p, v3(0.31, 0.0, 0.35), v3(0.13, 0.22, 0.035), 0.010);
    res = op_u(res, hit(chute_hood, Mat::PioneerOrange));

    res
}

/// Capas 31..46: Alto Horno de Fundición Modular `2×2` (`4 dirs × 4 frames` en coordenadas normalizadas `[-0.5..+0.5]`).
fn sdf_smelter(pw: V3, dir_q: u8, frame: usize) -> Hit {
    let p = world_to_local(pw, dir_q);
    let phase = (frame as f32 / 4.0) * TAU;
    let mut res = hit(99.0, Mat::Gunmetal);

    // 1) Plataforma pesada 2×2 con bordillo biselado y esquineros hazard
    let deck = sd_box(p, v3(0.0, 0.0, 0.055), v3(0.475, 0.475, 0.055), 0.016);
    res = op_u(res, hit(deck, Mat::DarkIron));
    for &sx in &[-0.41f32, 0.41f32] {
        for &sy in &[-0.41f32, 0.41f32] {
            let pad = sd_box(p, v3(sx, sy, 0.085), v3(0.075, 0.075, 0.05), 0.01);
            res = op_u(res, hit(pad, Mat::Hazard));
        }
    }

    // 2) Dos tolvas traseras (`-X`) y dos bocas frontales (`+X`) en `y = ±0.25` (alineadas a las 2 celdas del 2×2!)
    for &ly in &[-0.25f32, 0.25f32] {
        // Tolva de entrada de mineral (`-X`)
        let in_box = sd_box(p, v3(-0.39, ly, 0.16), v3(0.11, 0.13, 0.085), 0.014);
        res = op_u(res, hit(in_box, Mat::Gunmetal));
        let in_trim = sd_box(p, v3(-0.42, ly, 0.25), v3(0.07, 0.14, 0.025), 0.008);
        res = op_u(res, hit(in_trim, Mat::PioneerOrange));

        // Canaleta frontal de salida de lingotes (`+X`)
        let out_box = sd_box(p, v3(0.39, ly, 0.15), v3(0.11, 0.125, 0.075), 0.014);
        res = op_u(res, hit(out_box, Mat::Gunmetal));
        let molten_slot = sd_box(p, v3(0.33, ly, 0.18), v3(0.09, 0.065, 0.045), 0.008);
        res = op_u(res, hit(molten_slot, Mat::EmitMolten));
    }

    // 3) Cámara central de ladrillo refractario y hierro forjado + Escudos laterales Naranja Pionero
    let body = sd_box(p, v3(-0.02, 0.0, 0.34), v3(0.31, 0.34, 0.24), 0.028);
    res = op_u(res, hit(body, Mat::FoundryBrick));

    // Costillas verticales de acero pesado
    for &rx in &[-0.24f32, 0.0f32, 0.20f32] {
        let rib = sd_box(p, v3(rx, 0.0, 0.34), v3(0.032, 0.365, 0.25), 0.01);
        res = op_u(res, hit(rib, Mat::DarkIron));
    }

    // Escudos blindados modulares estilo Satisfactory en ambos flancos (`±Y`)
    for &sy in &[-0.35f32, 0.35f32] {
        let shield = sd_box(p, v3(-0.02, sy, 0.40), v3(0.26, 0.045, 0.16), 0.018);
        res = op_u(res, hit(shield, Mat::PioneerOrange));
        let white_band = sd_box(p, v3(-0.02, sy * 1.06, 0.44), v3(0.20, 0.025, 0.035), 0.008);
        res = op_u(res, hit(white_band, Mat::PioneerWhite));
    }

    // 4) Crisol superior abierto + Boca frontal arqueada con hierro fundido hirviendo (`phase`)
    let rim = sd_cyl_z(p, 0.03, 0.0, 0.54, 0.66, 0.21, 0.02);
    let rim_hole = sd_cyl_z(p, 0.03, 0.0, 0.52, 0.70, 0.145, 0.008);
    res = op_u(res, hit(rim.max(-rim_hole), Mat::DarkIron));

    let wave = ((p.x * 24.0 + phase).sin() * (p.y * 24.0 - phase).cos()) * 0.016;
    let lava_pool = sd_cyl_z(p, 0.03, 0.0, 0.48, 0.61 + wave, 0.15, 0.01);
    res = op_u(res, hit(lava_pool, Mat::EmitMolten));

    // Ventana de fuego frontal hacia `+X`
    let front_fire = sd_box(p, v3(0.28, 0.0, 0.34), v3(0.045, 0.14, 0.10), 0.015);
    res = op_u(res, hit(front_fire, Mat::EmitMolten));

    // 5) Dos altas chimeneas industriales remachadas (`z` hasta `0.94` = casi 2 pisos en escala 2×2!)
    for &cy in &[-0.20f32, 0.20f32] {
        let stack = sd_cyl_z(p, -0.17, cy, 0.52, 0.94, 0.082, 0.010);
        res = op_u(res, hit(stack, Mat::DarkIron));
        for &rz in &[0.66f32, 0.82f32, 0.92f32] {
            let ring = sd_cyl_z(p, -0.17, cy, rz - 0.018, rz + 0.018, 0.098, 0.008);
            res = op_u(res, hit(ring, Mat::Gunmetal));
        }
        let flue = sd_cyl_z(p, -0.17, cy, 0.90, 0.955, 0.056, 0.008);
        res = op_u(res, hit(flue, Mat::EmitMolten));
    }

    // 6) Tuberías térmicas de cobre + Turbina rotatoria lateral (`+Y`)
    for &py_s in &[-1.0f32, 1.0f32] {
        let pipe_v = sd_capsule(
            p,
            v3(-0.18, py_s * 0.39, 0.20),
            v3(0.16, py_s * 0.39, 0.52),
            0.034,
        );
        res = op_u(res, hit(pipe_v, Mat::Copper));
    }
    let fan = sd_gear_y(p, 0.12, 0.36, 0.42, 0.28, 0.105, 6.0, -phase);
    res = op_u(res, hit(fan, Mat::Chrome));

    res
}

/// Capas 47..54: Splitter Logístico Mecánico Mk.1 (`4 dirs × 2 estados de compuerta desviadora`).
fn sdf_splitter(pw: V3, dir_q: u8, state: usize) -> Hit {
    let p = world_to_local(pw, dir_q);
    let mut res = hit(99.0, Mat::Gunmetal);

    // Pórtico en puente sobre la línea + bocas en Oeste (entrada), Este (salida A) y Sur (+Y, salida B)
    let base_l = sd_box(p, v3(0.0, -0.35, 0.22), v3(0.42, 0.09, 0.22), 0.018);
    let base_r = sd_box(p, v3(-0.14, 0.35, 0.22), v3(0.28, 0.09, 0.22), 0.018);
    res = op_u(res, hit(base_l.min(base_r), Mat::DarkIron));

    // Túneles de cinta (Este y Sur)
    let bed_main = sd_box(p, v3(0.0, 0.0, 0.10), v3(0.49, 0.25, 0.05), 0.01);
    let bed_side = sd_box(p, v3(0.0, 0.24, 0.10), v3(0.24, 0.25, 0.05), 0.01);
    res = op_u(res, hit(bed_main.min(bed_side), Mat::Gunmetal));

    // Cubierta blindada superior Naranja Pionero
    let bridge = sd_box(p, v3(-0.02, 0.0, 0.44), v3(0.34, 0.36, 0.11), 0.026);
    res = op_u(res, hit(bridge, Mat::PioneerOrange));
    let cap = sd_box(p, v3(-0.02, 0.0, 0.55), v3(0.24, 0.24, 0.045), 0.016);
    res = op_u(res, hit(cap, Mat::Gunmetal));

    // Brazo desviador mecánico superior que bascula físicamente según `state` (0 vs 1)
    let swing_y = if state == 0 { -0.09 } else { 0.11 };
    let pivot = sd_cyl_z(p, -0.10, 0.0, 0.56, 0.67, 0.065, 0.010);
    res = op_u(res, hit(pivot, Mat::Copper));
    let arm = sd_capsule(p, v3(-0.10, 0.0, 0.62), v3(0.17, swing_y, 0.62), 0.042);
    res = op_u(res, hit(arm, Mat::Chrome));

    // Dos indicadores LED cian en las salidas Este y Sur
    let led_front = sd_box(p, v3(0.29, 0.0, 0.48), v3(0.035, 0.12, 0.030), 0.010);
    let led_right = sd_box(p, v3(0.0, 0.33, 0.48), v3(0.12, 0.035, 0.030), 0.010);
    res = op_u(res, hit(led_front.min(led_right), Mat::EmitCyan));

    res
}

/// Capas 55..58: Silo / Torre de Enlace Orbital Mk.1 (`4 frames` con antena parabólica giratoria 360°!).
fn sdf_silo(p: V3, frame: usize) -> Hit {
    let dish_ang = (frame as f32 / 4.0) * TAU + 0.4;
    let mut res = hit(99.0, Mat::Gunmetal);

    // 1) Búnker octogonal pesado de cimentación + 4 rampas de entrada N/S/E/W
    let ax = p.x.abs();
    let ay = p.y.abs();
    let oct = ax.max(ay).max((ax + ay) * 0.7071) - 0.45;
    let dz = (p.z - 0.11).abs() - 0.11;
    let bunker = (oct.max(0.0).powi(2) + dz.max(0.0).powi(2)).sqrt() + oct.max(dz).min(0.0) - 0.015;
    res = op_u(res, hit(bunker, Mat::DarkIron));

    for &(rx, ry, sx, sy) in &[
        (0.42, 0.0, 0.09, 0.18),
        (-0.42, 0.0, 0.09, 0.18),
        (0.0, 0.42, 0.18, 0.09),
        (0.0, -0.42, 0.18, 0.09),
    ] {
        let ramp = sd_box(p, v3(rx, ry, 0.12), v3(sx, sy, 0.08), 0.012);
        res = op_u(res, hit(ramp, Mat::Hazard));
    }

    // 2) Tambor cilíndrico blindado de almacenamiento con costillas y medidores esmeralda
    let drum = sd_cyl_z(p, 0.0, 0.0, 0.18, 0.78, 0.32, 0.02);
    res = op_u(res, hit(drum, Mat::Gunmetal));
    let collar = sd_cyl_z(p, 0.0, 0.0, 0.64, 0.76, 0.345, 0.018);
    res = op_u(res, hit(collar, Mat::PioneerOrange));

    for i in 0..4 {
        let a = i as f32 * FRAC_PI_2 + 0.785;
        let rx = a.cos() * 0.32;
        let ry = a.sin() * 0.32;
        let rib = sd_capsule(p, v3(rx, ry, 0.20), v3(rx, ry, 0.78), 0.032);
        res = op_u(res, hit(rib, Mat::DarkIron));

        let ga = i as f32 * FRAC_PI_2;
        let gx = ga.cos() * 0.325;
        let gy = ga.sin() * 0.325;
        let gauge = sd_capsule(p, v3(gx, gy, 0.28), v3(gx, gy, 0.58), 0.024);
        res = op_u(res, hit(gauge, Mat::EmitEmerald));
    }

    // 3) Mástil superior + Antena Parabólica Orbital 3D buscando a la tripulación perdida
    let mast = sd_cyl_z(p, 0.0, 0.0, 0.76, 1.02, 0.065, 0.01);
    res = op_u(res, hit(mast, Mat::BrushedSteel));

    let (dx_r, dy_r) = rot_xy(p.x, p.y, dish_ang);
    // Inclinación de 38° hacia adelante en el marco rotado de la antena
    let (qx, qz) = rot_xy(dx_r, p.z - 1.06, -0.66);
    let qy = dy_r;
    let r_dish = qx.hypot(qy);
    if r_dish < 0.25 {
        let curve_z = 0.16 * (r_dish / 0.24).powi(2);
        let shell_d = ((qz - curve_z).abs() - 0.022).max(r_dish - 0.235);
        res = op_u(res, hit(shell_d, Mat::PioneerWhite));
    }
    // Emisor focal cian en la punta del brazo de la antena
    let horn_local = v3(qx, qy, qz - 0.15);
    let horn_d = horn_local.len() - 0.042;
    res = op_u(res, hit(horn_d, Mat::EmitCyan));
    let strut_d = sd_capsule(
        v3(qx, qy, qz),
        v3(0.0, 0.0, 0.01),
        v3(0.0, 0.0, 0.14),
        0.018,
    );
    res = op_u(res, hit(strut_d, Mat::Chrome));

    res
}

/// Capa 59: Mineral crudo 3D con vetas metálicas brillantes.
fn sdf_item_ore(p: V3) -> Hit {
    let n = (noise3(p.scale(18.0)) - 0.5) * 0.055 + (noise3(p.scale(35.0)) - 0.5) * 0.025;
    let c = v3(0.0, 0.0, 0.17);
    let d_rock =
        ((p.x - c.x) / 0.27).powi(2) + ((p.y - c.y) / 0.25).powi(2) + ((p.z - c.z) / 0.20).powi(2);
    let d = (d_rock.sqrt() - 1.0) * 0.22 + n;
    let vein_band = ((p.x * 16.0 + p.y * 11.0 + p.z * 14.0).sin()).abs();
    let m = if vein_band < 0.24 {
        Mat::Copper
    } else {
        Mat::OreVeinCrystal
    };
    hit(d, m)
}

/// Capa 60: Pila 3D de lingotes / placas de acero cepillado recién fundidas.
fn sdf_item_plate(p: V3) -> Hit {
    let mut res = hit(99.0, Mat::BrushedSteel);
    // 2 lingotes inferiores + 1 superior cruzado con fleje naranja industrial
    let b1 = sd_box(p, v3(-0.09, 0.0, 0.065), v3(0.082, 0.22, 0.055), 0.016);
    let b2 = sd_box(p, v3(0.09, 0.0, 0.065), v3(0.082, 0.22, 0.055), 0.016);
    let top = sd_box(p, v3(0.0, 0.0, 0.165), v3(0.19, 0.115, 0.052), 0.016);
    res = op_u(res, hit(b1.min(b2).min(top), Mat::Chrome));
    let strap = sd_box(p, v3(0.0, 0.0, 0.115), v3(0.205, 0.032, 0.112), 0.008);
    res = op_u(res, hit(strap, Mat::PioneerOrange));
    res
}

/// Capa 61: Cápsula de Evacuación Estrellada (`EV-07`) — hito narrativo 3D al Oeste de la base.
fn sdf_escape_pod(pw: V3) -> Hit {
    let mut res = hit(99.0, Mat::OreRock);

    // 1) Cráter / trinchera de impacto levantada alrededor de la proa clavada
    let rim_r = (pw.x - 0.06).hypot(pw.y);
    if rim_r < 0.56 {
        let mound_h = (1.0 - (rim_r - 0.34).abs() / 0.22).clamp(0.0, 1.0) * 0.14
            + (noise3(pw.scale(15.0)) - 0.5) * 0.035;
        let d_mound = pw.z - mound_h.max(0.01);
        if pw.z >= 0.0 && rim_r > 0.16 {
            res = op_u(res, hit(d_mound.max(rim_r - 0.54), Mat::OreRock));
        }
    }

    // Transformar al eje inclinado de la cápsula estrellada (proa clavada hacia el Este-Sur)
    let (rx, ry) = rot_xy(pw.x, pw.y, -0.28);
    let (lx, lz) = rot_xy(rx, pw.z - 0.30, 0.44);
    let q = v3(lx, ry, lz);

    // Fuselaje cónico-hexagonal blindado (evaluado sin recortes discontinuos)
    let t = ((q.x + 0.42) / 0.82).clamp(0.0, 1.0);
    let hull_r = 0.28 * (1.0 - 0.58 * t * t);
    let rad = q.y.hypot(q.z);
    let d_hull = (rad - hull_r).max(q.x.abs() - 0.42);
    let hull_mat = if q.z < -0.04 || (q.x > 0.10 && noise3(q.scale(18.0)) > 0.58) {
        Mat::ScorchedHull
    } else if (q.x - 0.04).abs() < 0.11 {
        Mat::PioneerOrange
    } else {
        Mat::PioneerWhite
    };
    res = op_u(res, hit(d_hull, hull_mat));

    // Costillas estructurales y escotilla abierta de emergencia
    for &rx_rib in &[-0.22f32, -0.08f32, 0.16f32] {
        let rt = ((rx_rib + 0.42) / 0.82).clamp(0.0, 1.0);
        let rr = 0.288 * (1.0 - 0.58 * rt * rt);
        let rib_d = ((rad - rr).abs() - 0.014).max((q.x - rx_rib).abs() - 0.016);
        res = op_u(res, hit(rib_d, Mat::Gunmetal));
    }

    // Ventanilla de cabina cian agrietada en el lomo superior
    let canopy = sd_box(q, v3(0.12, 0.0, 0.15), v3(0.11, 0.085, 0.045), 0.02);
    res = op_u(res, hit(canopy, Mat::EmitCyan));

    // Tobera trasera quemada (`q.x = -0.46`) + 4 aletas aerofreno desplegadas
    let bell_r = 0.13 + (-q.x - 0.40).clamp(0.0, 0.14) * 0.45;
    let d_bell = (q.y.hypot(q.z) - bell_r).max((q.x + 0.46).abs() - 0.07);
    res = op_u(res, hit(d_bell, Mat::ScorchedHull));

    for &ay in &[-1.0f32, 1.0f32] {
        let fin = sd_box(q, v3(-0.34, ay * 0.27, 0.10), v3(0.11, 0.08, 0.022), 0.008);
        res = op_u(res, hit(fin, Mat::PioneerOrange));
    }

    // Baliza SOS de emergencia ámbar brillante sobre el fuselaje
    let sos = sd_cyl_z(pw, -0.06, -0.04, 0.44, 0.58, 0.048, 0.018);
    res = op_u(res, hit(sos, Mat::EmitAmber));

    res
}

fn eval_layer_sdf(layer: usize, p: V3) -> Hit {
    match layer {
        2 => sdf_ore_vein(p),
        3..=6 => sdf_belt(p, 0, (layer - 3) as u8),
        7..=10 => sdf_belt(p, 1, (layer - 7) as u8),
        11..=14 => sdf_belt(p, 2, (layer - 11) as u8),
        15..=30 => {
            let idx = layer - 15;
            sdf_miner(p, (idx / 4) as u8, idx % 4)
        }
        31..=46 => {
            let idx = layer - 31;
            sdf_smelter(p, (idx / 4) as u8, idx % 4)
        }
        47..=54 => {
            let idx = layer - 47;
            sdf_splitter(p, (idx / 2) as u8, idx % 2)
        }
        55..=58 => sdf_silo(p, layer - 55),
        59 => sdf_item_ore(p),
        60 => sdf_item_plate(p),
        61 => sdf_escape_pod(p),
        _ => hit(99.0, Mat::Gunmetal),
    }
}

fn calc_normal(layer: usize, p: V3) -> V3 {
    let e = 0.0022;
    let dx = eval_layer_sdf(layer, v3(p.x + e, p.y, p.z)).d
        - eval_layer_sdf(layer, v3(p.x - e, p.y, p.z)).d;
    let dy = eval_layer_sdf(layer, v3(p.x, p.y + e, p.z)).d
        - eval_layer_sdf(layer, v3(p.x, p.y - e, p.z)).d;
    let dz = eval_layer_sdf(layer, v3(p.x, p.y, p.z + e)).d
        - eval_layer_sdf(layer, v3(p.x, p.y, p.z - e)).d;
    v3(dx, dy, dz).norm()
}

fn calc_ao(layer: usize, p: V3, n: V3) -> f32 {
    let mut occ = 0.0f32;
    let mut weight = 1.0f32;
    for i in 1..=5 {
        let h = 0.028 * i as f32;
        let sample_p = p.add(n.scale(h));
        // Oclusión tanto contra la propia máquina como contra el suelo (z=0)
        let d_scene = eval_layer_sdf(layer, sample_p).d.min(sample_p.z);
        occ += (h - d_scene).max(0.0) * weight;
        weight *= 0.68;
    }
    (1.0 - 2.6 * occ).clamp(0.24, 1.0)
}

/// Curvatura convexa local para desgaste metálico automático en aristas (*edge wear*).
fn calc_edge_wear(layer: usize, p: V3, n: V3) -> f32 {
    let e = 0.008;
    let d0 = eval_layer_sdf(layer, p).d;
    let dn = eval_layer_sdf(layer, p.sub(n.scale(e))).d;
    let lap = (eval_layer_sdf(layer, v3(p.x + e, p.y, p.z)).d
        + eval_layer_sdf(layer, v3(p.x - e, p.y, p.z)).d
        + eval_layer_sdf(layer, v3(p.x, p.y + e, p.z)).d
        + eval_layer_sdf(layer, v3(p.x, p.y - e, p.z)).d
        - 4.0 * d0)
        / e;
    let _ = dn;
    (lap * 1.8).clamp(0.0, 1.0)
}

fn shade_material(mat: Mat, p: V3, ao: f32, edge: f32) -> ([f32; 3], f32) {
    let grain = noise3(p.scale(42.0)) - 0.5;
    let fine = noise3(p.scale(95.0)) - 0.5;
    // Juntas de paneles modulares grabadas estilo Satisfactory/Factorio
    let seam = (((p.x * 9.0).fract() - 0.5).abs() > 0.465)
        || (((p.y * 9.0).fract() - 0.5).abs() > 0.465)
        || (((p.z * 9.0).fract() - 0.5).abs() > 0.470);
    let seam_mul = if seam { 0.82 } else { 1.0 };

    let (mut rgb, mat_byte) = match mat {
        Mat::DarkIron => (
            [
                0.145 + grain * 0.025,
                0.172 + grain * 0.025,
                0.210 + grain * 0.03,
            ],
            0.34,
        ),
        Mat::Gunmetal => (
            [
                (0.245 + grain * 0.03) * seam_mul,
                (0.292 + grain * 0.03) * seam_mul,
                (0.350 + grain * 0.035) * seam_mul,
            ],
            0.38,
        ),
        Mat::BrushedSteel => (
            [0.45 + fine * 0.04, 0.51 + fine * 0.04, 0.58 + fine * 0.04],
            0.44,
        ),
        Mat::Chrome => (
            [0.68 + fine * 0.04, 0.74 + fine * 0.04, 0.82 + fine * 0.04],
            0.48,
        ),
        Mat::PioneerOrange => (
            [
                (0.89 + grain * 0.03) * seam_mul,
                (0.45 + grain * 0.025) * seam_mul,
                (0.10 + grain * 0.015) * seam_mul,
            ],
            0.26,
        ),
        Mat::PioneerWhite => (
            [
                (0.80 + grain * 0.03) * seam_mul,
                (0.84 + grain * 0.03) * seam_mul,
                (0.88 + grain * 0.03) * seam_mul,
            ],
            0.28,
        ),
        Mat::Hazard => {
            let stripe = ((p.x + p.y + p.z * 0.5) * 22.0).floor() as i32;
            if stripe.rem_euclid(2) == 0 {
                ([0.90, 0.66, 0.11], 0.26)
            } else {
                ([0.12, 0.14, 0.17], 0.24)
            }
        }
        Mat::Copper => (
            [0.79 + fine * 0.04, 0.43 + fine * 0.03, 0.23 + fine * 0.02],
            0.45,
        ),
        Mat::FoundryBrick => {
            let mortar = ((p.z * 28.0).fract() < 0.14) || (((p.x + p.y) * 16.0).fract() < 0.10);
            if mortar {
                ([0.16, 0.15, 0.16], 0.16)
            } else {
                (
                    [
                        0.36 + grain * 0.04,
                        0.22 + grain * 0.03,
                        0.19 + grain * 0.02,
                    ],
                    0.20,
                )
            }
        }
        Mat::Rubber => {
            // Chevrons base sutiles + `mat_byte = 0.14` exacto para que el shader anime la banda!
            (
                [
                    0.130 + fine * 0.012,
                    0.154 + fine * 0.012,
                    0.188 + fine * 0.012,
                ],
                0.14,
            )
        }
        Mat::ScorchedHull => (
            [
                0.13 + grain * 0.04,
                0.12 + grain * 0.03,
                0.13 + grain * 0.03,
            ],
            0.22,
        ),
        Mat::OreRock => (
            [
                0.20 + grain * 0.04,
                0.19 + grain * 0.03,
                0.22 + grain * 0.04,
            ],
            0.18,
        ),
        Mat::OreVeinCrystal => {
            let copper_mix = (noise3(p.scale(19.0)) > 0.53) as i32 as f32;
            let r = 0.44 * (1.0 - copper_mix) + 0.84 * copper_mix;
            let g = 0.56 * (1.0 - copper_mix) + 0.48 * copper_mix;
            let b = 0.70 * (1.0 - copper_mix) + 0.24 * copper_mix;
            ([r + fine * 0.05, g + fine * 0.05, b + fine * 0.05], 0.45)
        }
        Mat::EmitCyan => return ([0.22, 0.94, 1.00], 0.95),
        Mat::EmitMolten => {
            let hot = (noise3(p.scale(26.0))).clamp(0.0, 1.0);
            return ([1.00, 0.46 + hot * 0.38, 0.10 + hot * 0.22], 0.98);
        }
        Mat::EmitEmerald => return ([0.22, 0.98, 0.66], 0.94),
        Mat::EmitAmber => return ([1.00, 0.72, 0.16], 0.94),
    };

    // Desgaste plateado sutil en aristas metálicas vivas
    let wear = edge * 0.22;
    rgb[0] = (rgb[0] * (1.0 - wear) + 0.68 * wear) * ao;
    rgb[1] = (rgb[1] * (1.0 - wear) + 0.73 * wear) * ao;
    rgb[2] = (rgb[2] * (1.0 - wear) + 0.80 * wear) * ao;
    (rgb, mat_byte)
}

/// Renderiza una losa plana无缝 (`Layer 0` = Plataforma Pionera, `Layer 1` = Regolito Alienígena).
fn bake_flat_ground_tile(is_alien: bool) -> (Vec<u8>, Vec<u8>) {
    let mut alb = vec![0u8; TILE * TILE * 4];
    let mut nrm = vec![0u8; TILE * TILE * 4];
    let mut hmap = vec![0.0f32; TILE * TILE];

    for y in 0..TILE {
        for x in 0..TILE {
            let u = x as f32 / TILE as f32;
            let v = y as f32 / TILE as f32;
            let idx = y * TILE + x;

            if !is_alien {
                // Losa modular de acero y hormigón estilo Satisfactory con bisel perimetral, rejilla y pernos
                let edge_d = u.min(1.0 - u).min(v.min(1.0 - v));
                let bevel = (edge_d / 0.045).clamp(0.0, 1.0);
                let sub_seam = ((u - 0.5).abs() < 0.010) || ((v - 0.5).abs() < 0.010);
                let tread =
                    (((u + v) * 16.0 * PI).sin().abs() > 0.86) && edge_d > 0.12 && edge_d < 0.38;
                let mut h = bevel * 0.65;
                if sub_seam {
                    h -= 0.18;
                }
                if tread {
                    h += 0.08;
                }
                // 4 pernos hexagonales en las esquinas
                let mut is_bolt = false;
                for &bx in &[0.10f32, 0.90f32] {
                    for &by in &[0.10f32, 0.90f32] {
                        if (u - bx).hypot(v - by) < 0.026 {
                            h += 0.20;
                            is_bolt = true;
                        }
                    }
                }
                hmap[idx] = h;

                let n = (hash3(x as i32, y as i32, 7) - 0.5) * 0.025;
                let (r, g, b, mat) = if edge_d < 0.032 {
                    (0.14 + n, 0.17 + n, 0.21 + n, 0.34)
                } else if is_bolt {
                    (0.42 + n, 0.48 + n, 0.55 + n, 0.44)
                } else if sub_seam {
                    (0.17 + n, 0.20 + n, 0.25 + n, 0.28)
                } else {
                    (0.24 + n, 0.28 + n, 0.33 + n, 0.24)
                };
                alb[idx * 4] = (r.clamp(0.0, 1.0) * 255.0) as u8;
                alb[idx * 4 + 1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
                alb[idx * 4 + 2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
                alb[idx * 4 + 3] = 255;
                nrm[idx * 4 + 3] = (mat * 255.0) as u8;
            } else {
                // Superficie rocosa basáltica del planeta fronterizo (con envoltura periódica)
                let a1 = u * TAU;
                let a2 = v * TAU;
                let p1 = v3(a1.cos() * 1.4, a1.sin() * 1.4, a2.cos() * 1.4);
                let p2 = v3(a2.sin() * 2.7, a1.cos() * 2.7, a2.cos() * 2.7);
                let ridge = (noise3(p1) * 0.65 + noise3(p2) * 0.35).clamp(0.0, 1.0);
                hmap[idx] = ridge * 0.85;
                let r = 0.105 + ridge * 0.075;
                let g = 0.118 + ridge * 0.072;
                let b = 0.148 + ridge * 0.088;
                alb[idx * 4] = (r * 255.0) as u8;
                alb[idx * 4 + 1] = (g * 255.0) as u8;
                alb[idx * 4 + 2] = (b * 255.0) as u8;
                alb[idx * 4 + 3] = 255;
                nrm[idx * 4 + 3] = 36;
            }
        }
    }

    for y in 0..TILE {
        for x in 0..TILE {
            let xm = (x + TILE - 1) % TILE;
            let xp = (x + 1) % TILE;
            let ym = (y + TILE - 1) % TILE;
            let yp = (y + 1) % TILE;
            let dx = hmap[y * TILE + xp] - hmap[y * TILE + xm];
            let dy = hmap[yp * TILE + x] - hmap[ym * TILE + x];
            let n = v3(-dx * 2.2, -dy * 2.2, 1.0).norm();
            let idx = y * TILE + x;
            nrm[idx * 4] = ((n.x * 0.5 + 0.5) * 255.0) as u8;
            nrm[idx * 4 + 1] = ((n.y * 0.5 + 0.5) * 255.0) as u8;
            nrm[idx * 4 + 2] = ((n.z * 0.5 + 0.5) * 255.0) as u8;
        }
    }

    (alb, nrm)
}

/// Traza con supermuestreo `2×2` RGSS una capa 3D dimétrica (`layer >= 2`).
fn bake_3d_layer(layer: usize) -> (Vec<u8>, Vec<u8>) {
    let mut alb = vec![0u8; TILE * TILE * 4];
    let mut nrm = vec![0u8; TILE * TILE * 4];

    // Sub-muestras RGSS (Rotated Grid Super-Sampling 4×)
    let samples = [
        (0.125f32, 0.375f32),
        (0.625f32, 0.125f32),
        (0.375f32, 0.875f32),
        (0.875f32, 0.625f32),
    ];

    // Rayo dimétrico: al bajar `s` en Z desde `Z_MAX`, `(x, y, z) = (u_w, v_w + OBLIQUE_K * z, z)`
    let ray_step = v3(0.0, -OBLIQUE_K, -1.0);
    let ray_len = ray_step.len(); // sqrt(1 + 0.62^2) = 1.1766
    let ray_dir = ray_step.scale(1.0 / ray_len);
    let z_max = 1.15f32;

    for py in 0..TILE {
        for px in 0..TILE {
            let mut acc_r = 0.0f32;
            let mut acc_g = 0.0f32;
            let mut acc_b = 0.0f32;
            let mut acc_a = 0.0f32;
            let mut acc_nx = 0.0f32;
            let mut acc_ny = 0.0f32;
            let mut acc_nz = 0.0f32;
            let mut acc_mat = 0.0f32;
            let mut hits = 0usize;

            for &(ox, oy) in &samples {
                let u = (px as f32 + ox) / TILE as f32;
                let v = (py as f32 + oy) / TILE as f32;
                let uw = (u - ANCHOR_U) * QUAD_W;
                let vw = (v - ANCHOR_V) * QUAD_H;

                // Descarte rápido por banda horizontal
                if uw.abs() > 0.60 {
                    continue;
                }

                let start = v3(uw, vw + OBLIQUE_K * z_max, z_max);
                let max_t = (z_max + 0.03) * ray_len;

                // Intersección rápida con AABB Y ∈ [-0.60, +0.60]
                let mut t = 0.0f32;
                let mut hit_opt: Option<(V3, Mat)> = None;
                for _ in 0..56 {
                    if t > max_t {
                        break;
                    }
                    let pos = start.add(ray_dir.scale(t));
                    if pos.y > 0.62 {
                        let skip = ((pos.y - 0.60) / OBLIQUE_K) * ray_len;
                        t += skip.max(0.01);
                        continue;
                    }
                    if pos.y < -0.62 || pos.z < -0.01 {
                        break;
                    }
                    let h = eval_layer_sdf(layer, pos);
                    if h.d < 0.0018 {
                        hit_opt = Some((pos, h.mat));
                        break;
                    }
                    t += (h.d * 0.88).max(0.004);
                }

                if let Some((hp, mat)) = hit_opt {
                    let n = calc_normal(layer, hp);
                    let ao = calc_ao(layer, hp, n);
                    let edge = calc_edge_wear(layer, hp, n);
                    let (rgb, mb) = shade_material(mat, hp, ao, edge);
                    acc_r += rgb[0];
                    acc_g += rgb[1];
                    acc_b += rgb[2];
                    acc_a += 1.0;
                    acc_nx += n.x;
                    acc_ny += n.y;
                    acc_nz += n.z;
                    acc_mat += mb;
                    hits += 1;
                } else {
                    // Falda sutil de sombra de oclusión ambiental sobre el suelo z=0 alrededor de la base
                    let ground_p = v3(uw, vw, 0.005);
                    if ground_p.x.abs() < 0.56 && ground_p.y.abs() < 0.56 {
                        let base_d = eval_layer_sdf(layer, ground_p).d;
                        if base_d < 0.09 && layer != 59 && layer != 60 {
                            let ao_skirt = (1.0 - base_d / 0.09).powi(2) * 0.45;
                            acc_a += ao_skirt;
                            acc_nz += 1.0;
                            acc_mat += 0.10;
                            hits += 1;
                        }
                    }
                }
            }

            let idx = py * TILE + px;
            if hits > 0 {
                let inv_h = 1.0 / hits as f32;
                let alpha = (acc_a * 0.25).clamp(0.0, 1.0);
                let n = v3(acc_nx * inv_h, acc_ny * inv_h, acc_nz * inv_h).norm();
                alb[idx * 4] = ((acc_r * inv_h).clamp(0.0, 1.0) * 255.0) as u8;
                alb[idx * 4 + 1] = ((acc_g * inv_h).clamp(0.0, 1.0) * 255.0) as u8;
                alb[idx * 4 + 2] = ((acc_b * inv_h).clamp(0.0, 1.0) * 255.0) as u8;
                alb[idx * 4 + 3] = (alpha * 255.0) as u8;

                nrm[idx * 4] = ((n.x * 0.5 + 0.5) * 255.0) as u8;
                nrm[idx * 4 + 1] = ((n.y * 0.5 + 0.5) * 255.0) as u8;
                nrm[idx * 4 + 2] = ((n.z * 0.5 + 0.5) * 255.0) as u8;
                nrm[idx * 4 + 3] = ((acc_mat * inv_h).clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
    }

    (alb, nrm)
}

fn write_png(path: &PathBuf, w: u32, h: u32, rgba: &[u8]) {
    let file = File::create(path).expect("no se pudo crear archivo PNG");
    let bw = BufWriter::new(file);
    let mut enc = png::Encoder::new(bw, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Best);
    let mut writer = enc.write_header().expect("error cabecera PNG");
    writer.write_image_data(rgba).expect("error datos PNG");
}

fn main() {
    let t0 = std::time::Instant::now();
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    println!(
        "Horneando {} capas 3D dimétricas ({}×{} c/u) en {} hilos...",
        TOTAL_LAYERS, TILE, TILE, threads
    );

    let next_layer = AtomicUsize::new(0);
    let results: Vec<std::sync::Mutex<Option<(Vec<u8>, Vec<u8>)>>> = (0..TOTAL_LAYERS)
        .map(|_| std::sync::Mutex::new(None))
        .collect();

    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let layer = next_layer.fetch_add(1, Ordering::Relaxed);
                if layer >= TOTAL_LAYERS {
                    break;
                }
                let pair = match layer {
                    0 => bake_flat_ground_tile(false),
                    1 => bake_flat_ground_tile(true),
                    _ => bake_3d_layer(layer),
                };
                *results[layer].lock().unwrap() = Some(pair);
            });
        }
    });

    let mut atlas_alb = vec![0u8; ATLAS_W * ATLAS_H * 4];
    let mut atlas_nrm = vec![0u8; ATLAS_W * ATLAS_H * 4];

    for layer in 0..TOTAL_LAYERS {
        let (alb, nrm) = results[layer].lock().unwrap().take().unwrap();
        let col = layer % ATLAS_COLS;
        let row = layer / ATLAS_COLS;
        for y in 0..TILE {
            let dst_y = row * TILE + y;
            let dst_x0 = col * TILE;
            let src_off = y * TILE * 4;
            let dst_off = (dst_y * ATLAS_W + dst_x0) * 4;
            atlas_alb[dst_off..dst_off + TILE * 4]
                .copy_from_slice(&alb[src_off..src_off + TILE * 4]);
            atlas_nrm[dst_off..dst_off + TILE * 4]
                .copy_from_slice(&nrm[src_off..src_off + TILE * 4]);
        }
    }

    let sprites_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("sprites");
    let alb_path = sprites_dir.join("atlas3d_albedo.png");
    let nrm_path = sprites_dir.join("atlas3d_normal.png");
    write_png(&alb_path, ATLAS_W as u32, ATLAS_H as u32, &atlas_alb);
    write_png(&nrm_path, ATLAS_W as u32, ATLAS_H as u32, &atlas_nrm);

    println!(
        "Listo en {:.2}s -> {:?} y {:?}",
        t0.elapsed().as_secs_f32(),
        alb_path,
        nrm_path
    );
}
