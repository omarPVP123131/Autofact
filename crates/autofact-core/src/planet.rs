//! Planeta Abierto Procedural por Semilla (`Chunks 32×32`, `0` dependencias externas).
//!
//! - Particiona el mundo infinito en bloques de `32 × 32` celdas (`ChunkCoord`).
//! - Almacena la capa de **Losas Industriales FICSIT** pavimentadas en un bitset compacto
//!   de `128 bytes` (`[u64; 16]`) por chunk (`O(1)` en caché L1, sin ocupar `spatial`).
//! - Genera determinísticamente biomas geológicos, cuencas minerales orgánicas
//!   (`Hierro`, `Cobre` y `Carbón Mineral`) y afloramientos rocosos decorativos
//!   que se despejan automáticamente al pavimentar o construir encima.

use crate::components::{ItemBag, ItemType};
use std::collections::BTreeSet;

/// Lado de cada chunk planetario en celdas (`32 × 32 = 1024` celdas por chunk).
pub const CHUNK_SIZE: i32 = 32;
/// Total de celdas por chunk.
pub const CHUNK_CELLS: usize = (CHUNK_SIZE as usize) * (CHUNK_SIZE as usize);
/// Semilla planetaria por defecto (`"AUTOFACT"` en ASCII hexadecimal).
pub const DEFAULT_PLANET_SEED: u64 = 0x4155_544F_4641_4354;
/// Multiplicador de velocidad de marcha del Ingeniero sobre Losa Industrial FICSIT (`+35 %`).
pub const SLAB_SPEED_MULTIPLIER: f32 = 1.35;
/// Costo en Placas de Hierro (`ItemType::Plate`) por Losa Industrial FICSIT `1×1` en `Modo Costos`.
pub const SLAB_PLATE_COST: u32 = 1;

/// Coordenada entera de un chunk `32×32` en el planeta abierto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkCoord {
    pub cx: i32,
    pub cy: i32,
}

impl ChunkCoord {
    #[inline]
    pub const fn new(cx: i32, cy: i32) -> Self {
        Self { cx, cy }
    }

    /// Convierte una celda global `(gx, gy)` a su `ChunkCoord`.
    #[inline]
    pub const fn from_cell(gx: i32, gy: i32) -> Self {
        Self {
            cx: gx.div_euclid(CHUNK_SIZE),
            cy: gy.div_euclid(CHUNK_SIZE),
        }
    }

    /// Esquina superior-izquierda `(gx, gy)` del chunk en coordenadas globales de celda.
    #[inline]
    pub const fn origin_cell(self) -> (i32, i32) {
        (self.cx * CHUNK_SIZE, self.cy * CHUNK_SIZE)
    }
}

/// Convierte `(gx, gy)` globales en `(ChunkCoord, lx, ly)`.
#[inline]
pub const fn split_cell_coord(gx: i32, gy: i32) -> (ChunkCoord, usize, usize) {
    (
        ChunkCoord::from_cell(gx, gy),
        gx.rem_euclid(CHUNK_SIZE) as usize,
        gy.rem_euclid(CHUNK_SIZE) as usize,
    )
}

/// Biomas geológicos deterministas del planeta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BiomeKind {
    /// Estepa Basáltica fría (equilibrio de Hierro, Cobre y Carbón).
    BasaltSteppe = 0,
    /// Tierras Áridas Ocres (ricas en Magnetita de Hierro y Malaquita de Cobre).
    OchreBadlands = 1,
    /// Cuenca Carbonífera oscura (rica en vetas estratificadas de Antracita/Carbón).
    CarbonBasin = 2,
}

impl BiomeKind {
    #[inline]
    pub const fn label_es(self) -> &'static str {
        match self {
            BiomeKind::BasaltSteppe => "Estepa Basáltica",
            BiomeKind::OchreBadlands => "Meseta Ocre",
            BiomeKind::CarbonBasin => "Cuenca Carbonífera",
        }
    }
}

/// Tipo de elemento natural o resto orbital sobre la superficie del planeta (Fase 3.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PropKind {
    /// Afloramiento rocoso basáltico bajo (se despeja al construir o con láser -> `+1 Mena Fe`).
    RockOutcrop = 0,
    /// Árbol Xeno-Leñoso alienígena (`0.65 s` láser -> `+4 Xeno-Madera`).
    XenoTree = 1,
    /// Mata Bioluminiscente nocturna (`0.30 s` láser -> `+2 Xeno-Madera`, auto-despejable).
    BioShrub = 2,
    /// Peñasco Mineral Rico (`0.85 s` láser -> `+3 Mena Fe + 2 Mena Cu + 2 Carbón`).
    MineralBoulder = 3,
    /// Resto Orbital Siniestrado (`1.15 s` láser -> Placas, Engranajes, Bobinas y Módulos).
    OrbitalWreck = 4,
}

impl PropKind {
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(PropKind::RockOutcrop),
            1 => Some(PropKind::XenoTree),
            2 => Some(PropKind::BioShrub),
            3 => Some(PropKind::MineralBoulder),
            4 => Some(PropKind::OrbitalWreck),
            _ => None,
        }
    }

    #[inline]
    pub const fn label_es(self) -> &'static str {
        match self {
            PropKind::RockOutcrop => "Afloramiento Basáltico",
            PropKind::XenoTree => "Árbol Xeno-Leñoso",
            PropKind::BioShrub => "Flora Bioluminiscente",
            PropKind::MineralBoulder => "Peñasco Mineral Rico",
            PropKind::OrbitalWreck => "Resto Orbital FICSIT",
        }
    }

    /// Duración de corte con el Láser Extractor del Pionero (`segundos`).
    #[inline]
    pub const fn laser_time(self) -> f32 {
        match self {
            PropKind::BioShrub => 0.30,
            PropKind::RockOutcrop => 0.36,
            PropKind::XenoTree => 0.62,
            PropKind::MineralBoulder => 0.82,
            PropKind::OrbitalWreck => 1.10,
        }
    }

    /// `true` si es vegetación baja o piedrita que se despeja sola al trazar cintas o losas encima.
    #[inline]
    pub const fn auto_clears_on_build(self) -> bool {
        matches!(self, PropKind::RockOutcrop | PropKind::BioShrub)
    }

    /// Recompensa entregada a la Mochila al cosechar/desmantelar este elemento con el Láser.
    pub fn harvest_loot(self, chunk: ChunkCoord) -> ItemBag {
        let mut bag = ItemBag::new();
        match self {
            PropKind::RockOutcrop => {
                bag.add(ItemType::Ore, 1);
            }
            PropKind::BioShrub => {
                bag.add(ItemType::Wood, 2);
            }
            PropKind::XenoTree => {
                bag.add(ItemType::Wood, 4);
            }
            PropKind::MineralBoulder => {
                bag.add(ItemType::Ore, 3);
                bag.add(ItemType::CopperOre, 2);
                bag.add(ItemType::Coal, 2);
            }
            PropKind::OrbitalWreck => {
                bag.add(ItemType::Plate, 4);
                bag.add(ItemType::CopperPlate, 3);
                bag.add(ItemType::IronGear, 2);
                bag.add(ItemType::CopperWire, 2);
                if chunk.cx != 0 || chunk.cy != 0 {
                    bag.add(ItemType::Circuit, 1);
                }
            }
        }
        bag
    }
}

/// Instancia compacta de flora, roca o resto orbital dentro de un `ChunkData`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceProp {
    pub lx: u8,
    pub ly: u8,
    pub kind: PropKind,
    pub variant: u8,
}

/// Datos persistentes y procedurales de un chunk `32×32`.
#[derive(Clone, Debug)]
pub struct ChunkData {
    pub coord: ChunkCoord,
    pub biome: BiomeKind,
    /// Bitset `32×32` (`1024` bits = `16 × u64`) de **Losas Industriales FICSIT** pavimentadas.
    pub slabs: [u64; 16],
    /// Flora xeno-botánica, rocas y restos orbitales presentes en este chunk.
    pub props: Vec<SurfaceProp>,
    /// Coordenadas locales `(lx, ly)` cosechadas/despejadas por el jugador (persistidas por delta en `.map` v9).
    pub cleared_props: BTreeSet<(u8, u8)>,
}

impl ChunkData {
    pub fn new_empty(coord: ChunkCoord, biome: BiomeKind) -> Self {
        Self {
            coord,
            biome,
            slabs: [0u64; 16],
            props: Vec::new(),
            cleared_props: BTreeSet::new(),
        }
    }

    /// Busca un elemento natural activo (no cosechado) en `(lx, ly)`.
    #[inline]
    pub fn prop_at(&self, lx: u8, ly: u8) -> Option<SurfaceProp> {
        if self.cleared_props.contains(&(lx, ly)) {
            return None;
        }
        self.props
            .iter()
            .copied()
            .find(|p| p.lx == lx && p.ly == ly)
    }

    /// Marca `(lx, ly)` como cosechado/despejado y devuelve el `SurfaceProp` si existía activo.
    pub fn clear_prop_at(&mut self, lx: u8, ly: u8) -> Option<SurfaceProp> {
        let found = self.prop_at(lx, ly)?;
        self.cleared_props.insert((lx, ly));
        Some(found)
    }

    #[inline]
    pub const fn has_slab(&self, lx: usize, ly: usize) -> bool {
        let bit_idx = ly * 32 + lx;
        let word = bit_idx >> 6;
        let bit = bit_idx & 63;
        ((self.slabs[word] >> bit) & 1) != 0
    }

    /// Activa o desactiva la losa en `(lx, ly)`. Devuelve `true` si el estado cambió.
    #[inline]
    pub fn set_slab(&mut self, lx: usize, ly: usize, paved: bool) -> bool {
        let bit_idx = ly * 32 + lx;
        let word = bit_idx >> 6;
        let mask = 1u64 << (bit_idx & 63);
        let was = (self.slabs[word] & mask) != 0;
        if was == paved {
            return false;
        }
        if paved {
            self.slabs[word] |= mask;
        } else {
            self.slabs[word] &= !mask;
        }
        true
    }

    #[inline]
    pub fn any_slab(&self) -> bool {
        self.slabs.iter().any(|&w| w != 0)
    }

    #[inline]
    pub fn slab_count(&self) -> u32 {
        self.slabs.iter().map(|w| w.count_ones()).sum()
    }
}

/// Mezclador determinista `SplitMix64` puro (idéntico en x86_64, ARM64 y WASM32).
#[inline]
pub const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[inline]
pub const fn hash_coords(seed: u64, x: i32, y: i32, salt: u64) -> u64 {
    let ux = (x as i64 as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    let uy = (y as i64 as u64).wrapping_mul(0xA5A3_564E_27F8_865B);
    splitmix64(seed ^ ux ^ uy ^ salt)
}

/// Ruido escalar suave `0.0 ..= 1.0` determinista sobre coordenadas continuas.
fn value_noise_2d(seed: u64, x: f32, y: f32, salt: u64) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);

    let sample = |gx: i32, gy: i32| -> f32 {
        let h = hash_coords(seed, gx, gy, salt);
        ((h >> 40) as u32 as f32) * (1.0 / 16_777_216.0)
    };
    let a = sample(ix, iy);
    let b = sample(ix + 1, iy);
    let c = sample(ix, iy + 1);
    let d = sample(ix + 1, iy + 1);
    let ab = a + (b - a) * ux;
    let cd = c + (d - c) * ux;
    ab + (cd - ab) * uy
}

/// Evalúa el bioma predominante de una celda global `(gx, gy)` de forma continua y determinista.
pub fn biome_at_cell(seed: u64, gx: i32, gy: i32) -> BiomeKind {
    // La Zona Cero inmediata alrededor de EV-07 es siempre Estepa Basáltica firme
    if (-8..34).contains(&gx) && (-4..24).contains(&gy) {
        return BiomeKind::BasaltSteppe;
    }
    let nx = gx as f32 * 0.022;
    let ny = gy as f32 * 0.022;
    let geo = value_noise_2d(seed, nx, ny, 0xB10E_0001) * 0.70
        + value_noise_2d(seed, nx * 2.3 + 11.7, ny * 2.3 - 5.3, 0xB10E_0002) * 0.30;
    let carb = value_noise_2d(seed, nx * 1.15 - 19.4, ny * 1.15 + 8.9, 0xCA4B_0003);

    if carb > 0.56 {
        BiomeKind::CarbonBasin
    } else if geo > 0.54 {
        BiomeKind::OchreBadlands
    } else {
        BiomeKind::BasaltSteppe
    }
}

/// Evalúa el bioma representativo del centro de un `ChunkCoord`.
#[inline]
pub fn biome_at_chunk(seed: u64, coord: ChunkCoord) -> BiomeKind {
    let (ox, oy) = coord.origin_cell();
    biome_at_cell(seed, ox + 16, oy + 16)
}

/// Santuario de la Zona Cero de Impacto (`EV-07` + plataforma inicial `0..30 × 0..20`),
/// donde las vetas iniciales son fijadas por `World::demo()` / `World::starter()`.
#[inline]
pub const fn is_landing_sanctuary(gx: i32, gy: i32) -> bool {
    gx >= -7 && gx <= 32 && gy >= -3 && gy <= 22
}

/// Genera determinísticamente tanto los datos de `ChunkData` (afloramientos rocosos)
/// como la lista de celdas de vetas minerales `(gx, gy, ItemType)` de ese chunk.
pub fn generate_chunk(seed: u64, coord: ChunkCoord) -> (ChunkData, Vec<(i32, i32, ItemType)>) {
    let biome = biome_at_chunk(seed, coord);
    let mut chunk = ChunkData::new_empty(coord, biome);
    let mut veins: Vec<(i32, i32, ItemType)> = Vec::new();
    let (ox, oy) = coord.origin_cell();

    let mut push_cluster =
        |center_x: i32, center_y: i32, rx: f32, ry: f32, kind: ItemType, cluster_salt: u64| {
            let min_x = (center_x - rx.ceil() as i32 - 1).max(ox);
            let max_x = (center_x + rx.ceil() as i32 + 1).min(ox + CHUNK_SIZE - 1);
            let min_y = (center_y - ry.ceil() as i32 - 1).max(oy);
            let max_y = (center_y + ry.ceil() as i32 + 1).min(oy + CHUNK_SIZE - 1);
            for gy in min_y..=max_y {
                for gx in min_x..=max_x {
                    if is_landing_sanctuary(gx, gy) {
                        continue;
                    }
                    let dx = (gx - center_x) as f32 / rx.max(1.0);
                    let dy = (gy - center_y) as f32 / ry.max(1.0);
                    let h = hash_coords(seed, gx, gy, cluster_salt);
                    let jitter = (((h >> 32) & 0xFFFF) as f32 / 65535.0 - 0.5) * 0.42;
                    if dx * dx + dy * dy + jitter <= 1.0 {
                        if !veins.iter().any(|&(vx, vy, _)| vx == gx && vy == gy) {
                            veins.push((gx, gy, kind));
                        }
                    }
                }
            }
        };

    // Garantía de jugabilidad para Fase 3: en el anillo inmediato a la Zona Cero siempre existen
    // cuencas cercanas de Carbón Antracita, Hierro y Cobre posicionadas por la semilla (`seed`),
    // listas para explorar apenas sales de la explanada inicial!
    if coord.cx == 1 && coord.cy == 0 {
        let h = hash_coords(seed, 1, 0, 0xC0A1_BA5E);
        let cx_coal = 38 + ((h & 7) as i32); // gx = 38..=45
        let cy_coal = 5 + (((h >> 8) % 10) as i32); // gy = 5..=14
        push_cluster(cx_coal, cy_coal, 3.1, 2.5, ItemType::Coal, 0xC0A1_0001);

        let cx_fe = 50 + (((h >> 16) & 7) as i32);
        let cy_fe = 18 + (((h >> 24) & 7) as i32);
        push_cluster(cx_fe, cy_fe, 2.9, 2.4, ItemType::Ore, 0xFE00_0002);
    } else if coord.cx == 0 && coord.cy == -1 {
        let h = hash_coords(seed, 0, -1, 0xC0A1_BA5F);
        let cx_coal = 11 + ((h % 12) as i32); // gx = 11..=22, al Norte de la base (gy < -3)
        let cy_coal = -9 - (((h >> 8) & 5) as i32); // gy = -14..=-9
        push_cluster(cx_coal, cy_coal, 2.8, 2.3, ItemType::Coal, 0xC0A1_0003);

        let cx_cu = 22 + (((h >> 16) & 7) as i32);
        let cy_cu = -22 + (((h >> 24) & 5) as i32);
        push_cluster(cx_cu, cy_cu, 2.7, 2.3, ItemType::CopperOre, 0xC099_0004);
    } else if coord.cx == 0 && coord.cy == 1 {
        // Chunk `(0, 1)` abarca `gy = 32..63`, justo al Sur de la explanada inicial
        let h = hash_coords(seed, 0, 1, 0xFE00_BA60);
        let cx_a = 8 + ((h % 14) as i32);
        let cy_a = 37 + (((h >> 8) & 7) as i32);
        push_cluster(cx_a, cy_a, 3.2, 2.6, ItemType::Ore, 0xFE00_0005);

        let cx_b = 21 + (((h >> 16) & 7) as i32);
        let cy_b = 48 + (((h >> 24) & 7) as i32);
        push_cluster(cx_b, cy_b, 2.9, 2.4, ItemType::Coal, 0xC0A1_0006);
    } else if coord.cx == 0 && coord.cy == 0 {
        // En la franja Sur de `(0, 0)` (`gy = 25..30`, fuera del santuario `0..20`) aflora una veta secundaria
        let h = hash_coords(seed, 0, 0, 0x5007_BA61);
        let cx_s = 12 + ((h % 10) as i32);
        push_cluster(cx_s, 27, 2.4, 1.8, ItemType::CopperOre, 0xC099_0007);
    } else {
        // Regla general para cualquier sector lejano del planeta abierto `(cx, cy)`
        let h0 = hash_coords(seed, coord.cx, coord.cy, 0x9E37_0011);
        let patch_count = 1 + ((h0 & 3) == 0) as usize + (((h0 >> 4) & 3) == 1) as usize; // 1..=3 vetas por chunk
        let dist_chunks = (coord.cx.abs().max(coord.cy.abs()) as f32).min(12.0);
        let size_scale = 1.0 + dist_chunks * 0.06; // Vetas más ricas cuanto más exploras!

        for p in 0..patch_count {
            let hp = hash_coords(seed, coord.cx, coord.cy, 0x7700_0100 + p as u64);
            let lx = 5 + ((hp % 22) as i32);
            let ly = 5 + (((hp >> 12) % 22) as i32);
            let gx_c = ox + lx;
            let gy_c = oy + ly;
            if is_landing_sanctuary(gx_c, gy_c) {
                continue;
            }
            let local_biome = biome_at_cell(seed, gx_c, gy_c);
            let roll = ((hp >> 24) % 100) as u32;
            let kind = match local_biome {
                BiomeKind::CarbonBasin => {
                    if roll < 56 {
                        ItemType::Coal
                    } else if roll < 80 {
                        ItemType::Ore
                    } else {
                        ItemType::CopperOre
                    }
                }
                BiomeKind::OchreBadlands => {
                    if roll < 46 {
                        ItemType::Ore
                    } else if roll < 86 {
                        ItemType::CopperOre
                    } else {
                        ItemType::Coal
                    }
                }
                BiomeKind::BasaltSteppe => {
                    if roll < 38 {
                        ItemType::Ore
                    } else if roll < 70 {
                        ItemType::CopperOre
                    } else {
                        ItemType::Coal
                    }
                }
            };
            let rx = (2.3 + (((hp >> 34) & 7) as f32) * 0.24) * size_scale;
            let ry = (2.0 + (((hp >> 40) & 7) as f32) * 0.22) * size_scale;
            push_cluster(
                gx_c,
                gy_c,
                rx.min(4.8),
                ry.min(4.4),
                kind,
                0xAA00_0000 + p as u64,
            );
        }
    }

    // Zona de trabajo inmediata de la explanada inicial (`-5..=29, 0..=19`) despejada para estructuras demo/tests;
    // justo en el perímetro exterior (`x <= -6`, `x >= 30`, `y <= -1`, `y >= 20`) crecen xeno-bosques, peñascos y restos orbitales!
    let is_factory_pad = |gx: i32, gy: i32| -> bool { gx >= -5 && gx <= 29 && gy >= 0 && gy <= 19 };
    let can_place_prop = |chunk: &ChunkData, lx: usize, ly: usize, gx: i32, gy: i32| -> bool {
        if is_factory_pad(gx, gy) {
            return false;
        }
        let near_vein = veins
            .iter()
            .any(|&(vx, vy, _)| (vx - gx).abs() <= 1 && (vy - gy).abs() <= 1);
        if near_vein {
            return false;
        }
        !chunk
            .props
            .iter()
            .any(|p| p.lx == lx as u8 && p.ly == ly as u8)
    };

    // 1) Restos Orbitales del siniestro de la flota EV (`OrbitalWreck`): garantizados cerca del impacto y en sectores lejanos
    if coord.cx == -1 && coord.cy == 0 {
        // Detrás/Oeste de EV-07 (`gx = -6, gy = 6` y `gx = -7, gy = 13`)
        for &(gx_w, gy_w, var) in &[(-6, 6, 1u8), (-7, 13, 3u8)] {
            let (_, lx, ly) = split_cell_coord(gx_w, gy_w);
            if can_place_prop(&chunk, lx, ly, gx_w, gy_w) {
                chunk.props.push(SurfaceProp {
                    lx: lx as u8,
                    ly: ly as u8,
                    kind: PropKind::OrbitalWreck,
                    variant: var,
                });
            }
        }
    } else if coord.cx == 0 && coord.cy == 0 {
        // Borde Sur de la explanada (`gx = 5, gy = 21`) — visible desde el primer segundo para rescatar piezas con el Láser!
        if can_place_prop(&chunk, 5, 21, 5, 21) {
            chunk.props.push(SurfaceProp {
                lx: 5,
                ly: 21,
                kind: PropKind::OrbitalWreck,
                variant: 0,
            });
        }
    } else {
        let hw = hash_coords(seed, coord.cx, coord.cy, 0xDEB4_1507);
        let wreck_count = if (coord.cx.abs() + coord.cy.abs()) == 1 {
            1usize
        } else if (hw % 100) < 42 {
            1 + ((hw >> 8) % 2 == 0) as usize
        } else {
            0
        };
        for w_i in 0..wreck_count {
            let h = hash_coords(seed, coord.cx, coord.cy, 0xDEB4_2000 + w_i as u64);
            let lx = 3 + ((h % 26) as usize);
            let ly = 3 + (((h >> 10) % 26) as usize);
            let gx = ox + lx as i32;
            let gy = oy + ly as i32;
            if can_place_prop(&chunk, lx, ly, gx, gy) {
                chunk.props.push(SurfaceProp {
                    lx: lx as u8,
                    ly: ly as u8,
                    kind: PropKind::OrbitalWreck,
                    variant: ((h >> 20) & 7) as u8,
                });
            }
        }
    }

    // 2) Xeno-Bosques agrupados (`XenoTree`) + Sotobosque Bioluminiscente (`BioShrub`) usando ruido coherente
    for ly in 0..(CHUNK_SIZE as usize) {
        for lx in 0..(CHUNK_SIZE as usize) {
            let gx = ox + lx as i32;
            let gy = oy + ly as i32;
            if !can_place_prop(&chunk, lx, ly, gx, gy) {
                continue;
            }
            let grove = value_noise_2d(seed, gx as f32 * 0.085, gy as f32 * 0.085, 0xF04E_5701);
            let hc = hash_coords(seed, gx, gy, 0x74EE_9911);
            let roll = (hc % 1000) as u32;
            let variant = ((hc >> 16) & 7) as u8;
            let local_biome = biome_at_cell(seed, gx, gy);
            let grove_thresh = match local_biome {
                BiomeKind::BasaltSteppe => 0.49,
                BiomeKind::CarbonBasin => 0.46,
                BiomeKind::OchreBadlands => 0.58,
            };
            if grove > grove_thresh {
                let density = ((grove - grove_thresh) * 380.0) as u32;
                if roll < (48 + density).min(165) {
                    chunk.props.push(SurfaceProp {
                        lx: lx as u8,
                        ly: ly as u8,
                        kind: PropKind::XenoTree,
                        variant,
                    });
                } else if roll < (95 + density).min(235) {
                    chunk.props.push(SurfaceProp {
                        lx: lx as u8,
                        ly: ly as u8,
                        kind: PropKind::BioShrub,
                        variant,
                    });
                }
            } else if roll < 14 {
                chunk.props.push(SurfaceProp {
                    lx: lx as u8,
                    ly: ly as u8,
                    kind: PropKind::BioShrub,
                    variant,
                });
            }
        }
    }

    // 3) Peñascos Minerales Ricos (`MineralBoulder`) + Afloramientos Basálticos (`RockOutcrop`)
    let boulder_budget = 4usize;
    for b in 0..boulder_budget {
        let hb = hash_coords(seed, coord.cx, coord.cy, 0xB001_DE40 + b as u64);
        let lx = (hb % 32) as usize;
        let ly = ((hb >> 8) % 32) as usize;
        let gx = ox + lx as i32;
        let gy = oy + ly as i32;
        if can_place_prop(&chunk, lx, ly, gx, gy) {
            chunk.props.push(SurfaceProp {
                lx: lx as u8,
                ly: ly as u8,
                kind: PropKind::MineralBoulder,
                variant: ((hb >> 16) & 7) as u8,
            });
        }
    }

    let rock_budget = 12usize;
    for r in 0..rock_budget {
        let hr = hash_coords(seed, coord.cx, coord.cy, 0x570E_1000 + r as u64);
        let lx = (hr % 32) as usize;
        let ly = ((hr >> 8) % 32) as usize;
        let gx = ox + lx as i32;
        let gy = oy + ly as i32;
        if can_place_prop(&chunk, lx, ly, gx, gy) {
            chunk.props.push(SurfaceProp {
                lx: lx as u8,
                ly: ly as u8,
                kind: PropKind::RockOutcrop,
                variant: ((hr >> 16) & 7) as u8,
            });
        }
    }

    (chunk, veins)
}
