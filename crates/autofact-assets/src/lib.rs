//! Definiciones de activos de Autofact.
//!
//! - `Palette`: colores de respaldo (data pura, sin deps).
//! - `Sprites`: texturas pixel art HD con canal Alpha RGBA real (`128×128`),
//!   embebidas en el binario con `include_bytes!` y acompañadas de:
//!   1. **Cadena de mipmaps** (`128 → 64 → 32 → 16 → 8`) prefiltrada con alpha
//!      premultiplicado para eliminar el parpadeo (*aliasing*) a cualquier zoom.
//!   2. **Variantes animadas de cinta** (recta + curvas de 90° izquierda/derecha)
//!      generadas en memoria a partir de `belt.png`: los rieles de acero quedan
//!      fijos al suelo mientras la banda de caucho central avanza.

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::io::Cursor;

/// Número de fotogramas de animación precalculados para las cintas transportadoras.
pub const BELT_ANIM_FRAMES: usize = 8;

/// Empaqueta `r, g, b` en `0xAARRGGBB` (formato de minifb / framebuffers).
pub fn rgb(r: u8, g: u8, b: u8) -> u32 {
    0xFF000000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// Paleta de respaldo (la usa el render para el fondo y acentos UI).
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: u32,
    pub miner: u32,
    pub belt: u32,
    pub item: u32,
    pub silo: u32,
}

impl Default for Palette {
    fn default() -> Self {
        Palette {
            bg: rgb(22, 27, 34),
            miner: rgb(60, 160, 230),
            belt: rgb(90, 98, 112),
            item: rgb(235, 165, 70),
            silo: rgb(44, 232, 245),
        }
    }
}

/// Atajo para `Palette::default()`.
pub fn default_palette() -> Palette {
    Palette::default()
}

/// Tipos de sprite estáticos disponibles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpriteKind {
    Miner,
    Belt,
    Item,
    Plate,
    Smelter,
    Splitter,
    Silo,
    Player,
    Ground,
    OreVein,
}

/// Geometría de un tramo de cinta (todas salen hacia el Este en pose canónica `rot = 0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BeltShape {
    /// Entra por el Oeste y sale por el Este.
    Straight,
    /// Entra por el Norte y gira 90° antihorario para salir por el Este.
    CornerFromNorth,
    /// Entra por el Sur y gira 90° horario para salir por el Este.
    CornerFromSouth,
}

/// Vista inmutable a un nivel de detalle (mipmap) de un `Sprite`.
#[derive(Clone, Copy)]
pub struct SpriteMip<'a> {
    pub w: u32,
    pub h: u32,
    pub pixels: &'a [u32],
}

#[derive(Clone)]
struct MipBuf {
    w: u32,
    h: u32,
    pixels: Vec<u32>,
}

/// Sprite decodificado con niveles de mipmap para muestreo limpio a cualquier escala.
#[derive(Clone)]
pub struct Sprite {
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u32>,
    mips: Vec<MipBuf>,
}

impl Sprite {
    pub fn from_rgba_pixels(w: u32, h: u32, pixels: Vec<u32>, crisp_cutout: bool) -> Self {
        let mut mips = Vec::new();
        let mut cw = w;
        let mut ch = h;
        let mut cur = pixels.clone();
        while cw >= 16 && ch >= 16 {
            let nw = cw / 2;
            let nh = ch / 2;
            let next = downsample_2x(&cur, cw as usize, ch as usize, crisp_cutout);
            mips.push(MipBuf {
                w: nw,
                h: nh,
                pixels: next.clone(),
            });
            cw = nw;
            ch = nh;
            cur = next;
        }
        Sprite { w, h, pixels, mips }
    }

    /// Devuelve el nivel de mipmap más cercano (mayor o igual) a `target_px` en pantalla.
    pub fn mip_for_size(&self, target_px: usize) -> SpriteMip<'_> {
        let mut best = SpriteMip {
            w: self.w,
            h: self.h,
            pixels: &self.pixels,
        };
        for mip in &self.mips {
            if mip.w as usize >= target_px {
                best = SpriteMip {
                    w: mip.w,
                    h: mip.h,
                    pixels: &mip.pixels,
                };
            } else {
                break;
            }
        }
        best
    }
}

/// Conjunto de sprites del juego (embebidos en el binario).
pub struct Sprites {
    map: HashMap<SpriteKind, Sprite>,
    belt_straight: Vec<Sprite>,
    belt_corner_north: Vec<Sprite>,
    belt_corner_south: Vec<Sprite>,
}

impl Sprites {
    /// Carga, decodifica los PNG embebidos y precalcula mipmaps suavizados + frames de cintas.
    pub fn load() -> Sprites {
        let miner = decode(MINER_PNG, false);
        let belt_base = decode(BELT_PNG, false);
        let item = decode(ITEM_PNG, false);
        let plate = decode(PLATE_PNG, false);
        let smelter = decode(SMELTER_PNG, false);
        let splitter = decode(SPLITTER_PNG, false);
        let silo = decode(SILO_PNG, false);
        let player = decode(PLAYER_PNG, false);
        let ground = decode(GROUND_PNG, false);
        let ore_vein = decode(ORE_VEIN_PNG, false);

        let (belt_straight, belt_corner_north, belt_corner_south) =
            build_animated_belts(&belt_base);

        let mut map = HashMap::new();
        map.insert(SpriteKind::Miner, miner);
        map.insert(SpriteKind::Belt, belt_base);
        map.insert(SpriteKind::Item, item);
        map.insert(SpriteKind::Plate, plate);
        map.insert(SpriteKind::Smelter, smelter);
        map.insert(SpriteKind::Splitter, splitter);
        map.insert(SpriteKind::Silo, silo);
        map.insert(SpriteKind::Player, player);
        map.insert(SpriteKind::Ground, ground);
        map.insert(SpriteKind::OreVein, ore_vein);

        Sprites {
            map,
            belt_straight,
            belt_corner_north,
            belt_corner_south,
        }
    }

    pub fn get(&self, k: SpriteKind) -> &Sprite {
        &self.map[&k]
    }

    /// Obtiene el sprite de cinta según su forma y fase de animación (`0.0 .. 1.0`).
    pub fn get_belt(&self, shape: BeltShape, phase: f32) -> &Sprite {
        let idx = ((phase.rem_euclid(1.0) * BELT_ANIM_FRAMES as f32) as usize) % BELT_ANIM_FRAMES;
        match shape {
            BeltShape::Straight => &self.belt_straight[idx],
            BeltShape::CornerFromNorth => &self.belt_corner_north[idx],
            BeltShape::CornerFromSouth => &self.belt_corner_south[idx],
        }
    }
}

// --- Sprites embebidos (ruta relativa al crate vía CARGO_MANIFEST_DIR) ---
const MINER_PNG: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/sprites/miner.png"));
const BELT_PNG: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/sprites/belt.png"));
const ITEM_PNG: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/sprites/item.png"));
const PLATE_PNG: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/sprites/plate.png"));
const SMELTER_PNG: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/sprites/smelter.png"));
const SPLITTER_PNG: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/sprites/splitter.png"));
const SILO_PNG: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/sprites/silo.png"));
const PLAYER_PNG: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/sprites/player.png"));
const GROUND_PNG: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/sprites/ground.png"));
const ORE_VEIN_PNG: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/sprites/ore_vein.png"));

/// Decodifica un PNG a `Sprite` (maneja RGBA8 y RGB8; transparencia en alpha).
fn decode(bytes: &[u8], crisp_cutout: bool) -> Sprite {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder
        .read_info()
        .unwrap_or_else(|e| panic!("No se pudo leer el PNG: {:?}", e));
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .unwrap_or_else(|e| panic!("No se pudo decodificar el PNG: {:?}", e));
    let raw = &buf[..info.buffer_size()];
    let (w, h) = (info.width, info.height);

    let mut pixels = Vec::with_capacity((w * h) as usize);
    match (info.color_type, info.bit_depth) {
        (png::ColorType::Rgba, png::BitDepth::Eight) => {
            for c in raw.chunks_exact(4) {
                let (r, g, b, a) = (c[0], c[1], c[2], c[3]);
                pixels
                    .push(((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32));
            }
        }
        (png::ColorType::Rgb, png::BitDepth::Eight) => {
            for c in raw.chunks_exact(3) {
                let (r, g, b) = (c[0], c[1], c[2]);
                pixels.push(0xFF000000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32));
            }
        }
        other => {
            eprintln!(
                "Sprite con formato no soportado {:?}; usando fallback.",
                other
            );
            for _ in 0..(w * h) {
                pixels.push(0xFFFF00FF);
            }
        }
    }
    Sprite::from_rgba_pixels(w, h, pixels, crisp_cutout)
}

/// Reduce una imagen 2× usando promedio ponderado por alpha (evita halos oscuros en siluetas).
fn downsample_2x(src: &[u32], w: usize, h: usize, crisp_cutout: bool) -> Vec<u32> {
    let nw = w / 2;
    let nh = h / 2;
    let mut out = vec![0u32; nw * nh];
    for ny in 0..nh {
        for nx in 0..nw {
            let mut sum_r = 0.0f32;
            let mut sum_g = 0.0f32;
            let mut sum_b = 0.0f32;
            let mut sum_a = 0.0f32;
            for dy in 0..2 {
                for dx in 0..2 {
                    let p = src[(ny * 2 + dy) * w + (nx * 2 + dx)];
                    let a = ((p >> 24) & 0xFF) as f32 / 255.0;
                    let r = ((p >> 16) & 0xFF) as f32;
                    let g = ((p >> 8) & 0xFF) as f32;
                    let b = (p & 0xFF) as f32;
                    sum_r += r * a;
                    sum_g += g * a;
                    sum_b += b * a;
                    sum_a += a;
                }
            }
            let avg_a = sum_a * 0.25;
            if crisp_cutout {
                if avg_a >= 0.45 {
                    let r = (sum_r / sum_a).round().clamp(0.0, 255.0) as u32;
                    let g = (sum_g / sum_a).round().clamp(0.0, 255.0) as u32;
                    let b = (sum_b / sum_a).round().clamp(0.0, 255.0) as u32;
                    out[ny * nw + nx] = 0xFF000000 | (r << 16) | (g << 8) | b;
                }
            } else if avg_a > 0.001 {
                let a = (avg_a * 255.0).round().clamp(0.0, 255.0) as u32;
                let r = (sum_r / sum_a).round().clamp(0.0, 255.0) as u32;
                let g = (sum_g / sum_a).round().clamp(0.0, 255.0) as u32;
                let b = (sum_b / sum_a).round().clamp(0.0, 255.0) as u32;
                out[ny * nw + nx] = (a << 24) | (r << 16) | (g << 8) | b;
            }
        }
    }
    out
}

/// Genera los fotogramas animados de cinta recta y curvas de 90° desplazando
/// únicamente la banda central de caucho (`0.35 <= v <= 0.64`) para mantener
/// estáticos los rieles laterales de acero.
fn build_animated_belts(base: &Sprite) -> (Vec<Sprite>, Vec<Sprite>, Vec<Sprite>) {
    let s = base.w as usize;
    let track_y0 = (s as f32 * 0.35) as usize;
    let track_y1 = (s as f32 * 0.64) as usize;

    let mut straight_frames = Vec::with_capacity(BELT_ANIM_FRAMES);
    let mut corner_n_frames = Vec::with_capacity(BELT_ANIM_FRAMES);
    let mut corner_s_frames = Vec::with_capacity(BELT_ANIM_FRAMES);

    for f in 0..BELT_ANIM_FRAMES {
        let shift = (f * s) / BELT_ANIM_FRAMES;

        // 1) Cinta recta con pista central desplazada hacia el Este (+x)
        let mut st_px = base.pixels.clone();
        for y in track_y0..=track_y1.min(s - 1) {
            for x in 0..s {
                let sx = (x + s - shift) % s;
                st_px[y * s + x] = base.pixels[y * s + sx];
            }
        }

        // 2) Curvas polares de 90° derivadas de `st_px` (conexión exacta sub-píxel)
        let mut cn_px = vec![0u32; s * s];
        let mut cs_px = vec![0u32; s * s];
        let sf = s as f32;

        for y in 0..s {
            for x in 0..s {
                // Desde Norte -> Este: pivote en esquina superior-derecha (s - 0.5, -0.5)
                let dx_n = (sf - 0.5) - x as f32;
                let dy_n = y as f32 + 0.5;
                let r_n = (dx_n.hypot(dy_n) - 0.5).round() as isize;
                if r_n >= 0 && (r_n as usize) < s {
                    let sy = r_n as usize;
                    let theta = dy_n.atan2(dx_n);
                    let sx = ((theta / FRAC_PI_2) * (sf - 1.0)) as usize % s;
                    cn_px[y * s + x] = st_px[sy * s + sx];
                }

                // Desde Sur -> Este: pivote en esquina inferior-derecha (s - 0.5, s - 0.5)
                let dx_s = (sf - 0.5) - x as f32;
                let dy_s = (sf - 0.5) - y as f32;
                let r_s = (dx_s.hypot(dy_s) - 0.5).round() as isize;
                let sy_s = (s as isize - 1) - r_s;
                if sy_s >= 0 && (sy_s as usize) < s {
                    let sy = sy_s as usize;
                    let theta = dy_s.atan2(dx_s);
                    let sx = ((theta / FRAC_PI_2) * (sf - 1.0)) as usize % s;
                    cs_px[y * s + x] = st_px[sy * s + sx];
                }
            }
        }

        straight_frames.push(Sprite::from_rgba_pixels(base.w, base.h, st_px, false));
        corner_n_frames.push(Sprite::from_rgba_pixels(base.w, base.h, cn_px, false));
        corner_s_frames.push(Sprite::from_rgba_pixels(base.w, base.h, cs_px, false));
    }

    (straight_frames, corner_n_frames, corner_s_frames)
}

// ============================================================================
// ATLAS 3D DIMÉTRICO (45°) UNIFICADO PARA GPU (ESCRITORIO OPENGL 3.3 + WEBGL2)
// ============================================================================

pub const ATLAS3D_TILE: usize = 192;
pub const ATLAS3D_COLS: usize = 8;
pub const ATLAS3D_ROWS: usize = 8;
pub const ATLAS3D_LAYERS: usize = 62;
pub const ATLAS3D_QUAD_W: f32 = 1.35;
pub const ATLAS3D_QUAD_H: f32 = 1.65;
pub const ATLAS3D_ANCHOR_V: f32 = 0.62;

#[cfg(not(target_arch = "wasm32"))]
pub const ATLAS3D_ALBEDO_PNG: &[u8] = include_bytes!("../sprites/atlas3d_albedo.png");
#[cfg(not(target_arch = "wasm32"))]
pub const ATLAS3D_NORMAL_PNG: &[u8] = include_bytes!("../sprites/atlas3d_normal.png");

/// Capas `RGBA8` contiguas (`192 × 192 × 62`) listas para subir a `GL_TEXTURE_2D_ARRAY` en Escritorio.
#[cfg(not(target_arch = "wasm32"))]
pub struct Atlas3dArrays {
    pub tile_size: u32,
    pub layers: u32,
    pub albedo_rgba: Vec<u8>,
    pub normal_rgba: Vec<u8>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Atlas3dArrays {
    pub fn load() -> Self {
        let albedo_rgba = unpack_atlas_to_layers(ATLAS3D_ALBEDO_PNG);
        let normal_rgba = unpack_atlas_to_layers(ATLAS3D_NORMAL_PNG);
        Self {
            tile_size: ATLAS3D_TILE as u32,
            layers: ATLAS3D_LAYERS as u32,
            albedo_rgba,
            normal_rgba,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn unpack_atlas_to_layers(png_bytes: &[u8]) -> Vec<u8> {
    let decoder = png::Decoder::new(Cursor::new(png_bytes));
    let mut reader = decoder.read_info().expect("PNG atlas3d embebido inválido");
    let mut sheet = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut sheet)
        .expect("Error decodificando atlas3d");
    assert_eq!(info.color_type, png::ColorType::Rgba);
    let sheet_w = info.width as usize;

    let layer_bytes = ATLAS3D_TILE * ATLAS3D_TILE * 4;
    let mut out = vec![0u8; layer_bytes * ATLAS3D_LAYERS];

    for layer in 0..ATLAS3D_LAYERS {
        let col = layer % ATLAS3D_COLS;
        let row = layer / ATLAS3D_COLS;
        let dst_layer_off = layer * layer_bytes;
        for y in 0..ATLAS3D_TILE {
            let src_y = row * ATLAS3D_TILE + y;
            let src_x = col * ATLAS3D_TILE;
            let src_off = (src_y * sheet_w + src_x) * 4;
            let dst_off = dst_layer_off + y * ATLAS3D_TILE * 4;
            out[dst_off..dst_off + ATLAS3D_TILE * 4]
                .copy_from_slice(&sheet[src_off..src_off + ATLAS3D_TILE * 4]);
        }
    }
    out
}
