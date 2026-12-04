//! Generador CAD procedimental de Mallas 3D Hard-Surface (`pos3, normal3, color3, mat1`)
//! compartido al 100% entre el ejecutable nativo de escritorio (OpenGL 3.3 Core) y WebGL 2.0.
//!
//! Filosofía visual ("cero aspecto IA / juguete"):
//! - Geometría poligonal con aristas vivas, biseles duros (*flat normals* por cara), vigas I-beam
//!   abiertas, celosías estructurales, lámina acanalada, engranajes con dientes reales y remaches.
//! - Cintas transportadoras mecánicas 3D reales: largueros en C, patas de ángulo, rodillos cilíndricos
//!   giratorios y tablillas articuladas 3D individuales que viajan por rectas y curvas de 90°.
//! - Ingeniero Pionero HUMANO (superviviente de la cápsula EV-07): botas de cuero, pantalón cargo,
//!   chaqueta de lona, mochila de campaña, rostro/piel humana, cabello y casco amarillo de ingeniero
//!   con gafas protectoras en la frente.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Identificadores de las sub-mallas 3D instanciadas en GPU (`0..MESH_COUNT`).
#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshId {
    FoundationPad = 0,
    AlienTerrain = 1,
    OreVein = 2,
    BeltStraightFrame = 3,
    BeltCurveCCWFrame = 4,
    BeltCurveCWFrame = 5,
    BeltSlat = 6,
    BeltRoller = 7,
    MinerBase = 8,
    MinerAuger = 9,
    MinerRam = 10,
    MinerGear = 11,
    SmelterHall = 12,
    SmelterCrucible = 13,
    SmelterFan = 14,
    SplitterFrame = 15,
    SplitterGate = 16,
    SiloBase = 17,
    SiloDish = 18,
    ItemOre = 19,
    ItemIngot = 20,
    EscapePod = 21,
    EngTorsoHead = 22,
    EngLeg = 23,
    EngArmL = 24,
    EngArmR = 25,
    BeltEndStop = 26,
    StatusBeacon = 27,
    UndergroundHood = 28,
    InserterBase = 29,
    InserterArm = 30,
    CopperVein = 31,
    ItemCopperOre = 32,
    ItemCopperPlate = 33,
    ItemWire = 34,
    ItemGear = 35,
    ItemCircuit = 36,
    AssemblerBody = 37,
    AssemblerWelder = 38,
    LabBody = 39,
    LabCore = 40,
    PodDockBay = 41,
    SlabTile = 42,
    CoalVein = 43,
    ItemCoal = 44,
    RockOutcrop = 45,
    PowerPole = 46,
    CoalGenBody = 47,
    CoalGenRotor = 48,
    PowerCable = 49,
    ItemWood = 50,
    XenoTree = 51,
    BioShrub = 52,
    MineralBoulder = 53,
    OrbitalWreck = 54,
    DepotBase = 55,
    TruckChassis = 56,
    AssemblerBodyMk2 = 57,
    AssemblerBodyMk3 = 58,
    GhostBox = 59,
    PortChevron = 60,
    LaserBeam = 61,
}

pub const MESH_COUNT: usize = 62;
/// Primer `MeshId` translúcido (`GhostBox`, `PortChevron`, `LaserBeam`) dibujado con `BLEND` y excluido de sombras solares.
pub const FIRST_TRANSLUCENT_MESH: usize = MeshId::GhostBox as usize;
/// `10` floats por vértice: `px, py, pz, nx, ny, nz, r, g, b, mat`.
pub const VERT_FLOATS: usize = 10;

#[derive(Clone, Copy, Debug, Default)]
pub struct SubMeshRange {
    pub index_offset: u32,
    pub index_count: u32,
}

pub struct MeshLibrary {
    pub verts: Vec<f32>,
    pub indices: Vec<u32>,
    pub ranges: [SubMeshRange; MESH_COUNT],
}

// ---- Paleta industrial sobria y realista (lineal, calibrada para sol + ACES) ----
const IRON_DARK: [f32; 3] = [0.072, 0.078, 0.088];
const STEEL_MID: [f32; 3] = [0.105, 0.113, 0.116];
const STEEL_LIGHT: [f32; 3] = [0.24, 0.25, 0.25];
const CHROME_ROD: [f32; 3] = [0.52, 0.56, 0.60];
const OCHRE_PAINT: [f32; 3] = [0.30, 0.145, 0.035];
const OLIVE_HOUSING: [f32; 3] = [0.145, 0.165, 0.135];
const AERO_BONE: [f32; 3] = [0.32, 0.30, 0.25];
const AGED_COPPER: [f32; 3] = [0.46, 0.205, 0.095];
const BRASS_WARM: [f32; 3] = [0.50, 0.35, 0.13];
const FIREBRICK: [f32; 3] = [0.23, 0.098, 0.068];
const CONCRETE_TOP: [f32; 3] = [0.155, 0.168, 0.185];
const CONCRETE_DARK: [f32; 3] = [0.095, 0.104, 0.118];
const SLAT_BASE: [f32; 3] = [0.065, 0.072, 0.082];
const SLAT_CLEAT: [f32; 3] = [0.135, 0.148, 0.168];
const CHARRED_BLACK: [f32; 3] = [0.042, 0.040, 0.044];
const BASALT_DARK: [f32; 3] = [0.068, 0.066, 0.076];
const EMIT_FORGE: [f32; 3] = [1.00, 0.38, 0.06];
const EMIT_TUNGSTEN: [f32; 3] = [1.00, 0.74, 0.34];

// Paleta humana y textil para el Ingeniero Pionero
const SKIN_HUMAN: [f32; 3] = [0.52, 0.32, 0.21];
const HAIR_DARK: [f32; 3] = [0.055, 0.040, 0.030];
const JACKET_CANVAS: [f32; 3] = [0.33, 0.24, 0.14];
const SHIRT_DARK: [f32; 3] = [0.10, 0.11, 0.13];
const PANTS_CARGO: [f32; 3] = [0.095, 0.13, 0.175];
const LEATHER_DARK: [f32; 3] = [0.15, 0.082, 0.045];
const PACK_OLIVE: [f32; 3] = [0.16, 0.19, 0.125];
const HARDHAT_YEL: [f32; 3] = [0.64, 0.43, 0.065];
const GOGGLE_LENS: [f32; 3] = [0.08, 0.12, 0.16];

// Materiales: < 0.50 = dieléctrico mate/satinado; 0.55..0.90 = metálico; >= 0.95 = incandescente
const MAT_FABRIC: f32 = 0.08;
const MAT_ROCK: f32 = 0.14;
const MAT_PAINT: f32 = 0.24;
const MAT_LEATHER: f32 = 0.20;
const MAT_IRON: f32 = 0.68;
const MAT_STEEL: f32 = 0.78;
const MAT_CHROME: f32 = 0.88;
const MAT_COPPER: f32 = 0.82;
const MAT_EMISSIVE: f32 = 0.98;

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}

#[inline]
fn mul_col(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

struct MeshBuilder {
    verts: Vec<f32>,
    indices: Vec<u32>,
    ground_grime: bool,
}

impl MeshBuilder {
    fn new() -> Self {
        Self {
            verts: Vec::with_capacity(65536),
            indices: Vec::with_capacity(98304),
            ground_grime: true,
        }
    }

    fn push_vert(&mut self, p: [f32; 3], n: [f32; 3], col: [f32; 3], mat: f32) -> u32 {
        let idx = (self.verts.len() / VERT_FLOATS) as u32;
        // Sutil pátina/hollín industrial cerca del suelo (z=0) salvo en materiales emisivos
        let grime = if self.ground_grime && mat < 0.92 {
            0.78 + 0.22 * (p[2] / 0.35).clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.verts.extend_from_slice(&[
            p[0],
            p[1],
            p[2],
            n[0],
            n[1],
            n[2],
            col[0] * grime,
            col[1] * grime,
            col[2] * grime,
            mat,
        ]);
        idx
    }

    /// Triángulo con normal plana exacta (*hard-edge CAD shading*).
    fn tri(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], col: [f32; 3], mat: f32) {
        let n = norm3(cross3(sub3(b, a), sub3(c, a)));
        let i0 = self.push_vert(a, n, col, mat);
        let i1 = self.push_vert(b, n, col, mat);
        let i2 = self.push_vert(c, n, col, mat);
        // En `(X=Este, Y=Sur, Z=Arriba)` invertir `(i1, i2)` produce orientación frontal `GL_CCW` en OpenGL/WebGL2.
        self.indices.extend_from_slice(&[i0, i2, i1]);
    }

    /// Cuadrilátero convexo visto desde fuera (`a -> b -> c -> d`).
    fn quad(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        d: [f32; 3],
        col: [f32; 3],
        mat: f32,
    ) {
        let n = norm3(cross3(sub3(b, a), sub3(c, a)));
        let i0 = self.push_vert(a, n, col, mat);
        let i1 = self.push_vert(b, n, col, mat);
        let i2 = self.push_vert(c, n, col, mat);
        let i3 = self.push_vert(d, n, col, mat);
        self.indices.extend_from_slice(&[i0, i2, i1, i0, i3, i2]);
    }

    /// Caja ortogonal alineada `[x0..x1] × [y0..y1] × [z0..z1]`.
    fn add_box(
        &mut self,
        x0: f32,
        y0: f32,
        z0: f32,
        x1: f32,
        y1: f32,
        z1: f32,
        col: [f32; 3],
        mat: f32,
    ) {
        // +Z (arriba), -Z (abajo)
        self.quad(
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
            col,
            mat,
        );
        self.quad(
            [x0, y1, z0],
            [x1, y1, z0],
            [x1, y0, z0],
            [x0, y0, z0],
            mul_col(col, 0.75),
            mat,
        );
        // +Y (Sur), -Y (Norte)
        self.quad(
            [x1, y1, z0],
            [x0, y1, z0],
            [x0, y1, z1],
            [x1, y1, z1],
            col,
            mat,
        );
        self.quad(
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y0, z1],
            [x0, y0, z1],
            col,
            mat,
        );
        // +X (Este), -X (Oeste)
        self.quad(
            [x1, y0, z0],
            [x1, y1, z0],
            [x1, y1, z1],
            [x1, y0, z1],
            col,
            mat,
        );
        self.quad(
            [x0, y1, z0],
            [x0, y0, z0],
            [x0, y0, z1],
            [x0, y1, z1],
            col,
            mat,
        );
    }

    /// Caja con tapa superior biselada (*chamfered industrial block*) — aristas afiladas reales.
    #[allow(clippy::too_many_arguments)]
    fn add_chamfer_box(
        &mut self,
        cx: f32,
        cy: f32,
        z0: f32,
        z1: f32,
        hx: f32,
        hy: f32,
        ch: f32,
        col: [f32; 3],
        mat: f32,
    ) {
        let c = ch.min(hx * 0.45).min(hy * 0.45).min((z1 - z0) * 0.45);
        let zm = z1 - c;
        let x0 = cx - hx;
        let x1 = cx + hx;
        let y0 = cy - hy;
        let y1 = cy + hy;
        let xi0 = x0 + c;
        let xi1 = x1 - c;
        let yi0 = y0 + c;
        let yi1 = y1 - c;

        // Paredes verticales inferiores
        self.quad(
            [x1, y1, z0],
            [x0, y1, z0],
            [x0, y1, zm],
            [x1, y1, zm],
            col,
            mat,
        );
        self.quad(
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y0, zm],
            [x0, y0, zm],
            col,
            mat,
        );
        self.quad(
            [x1, y0, z0],
            [x1, y1, z0],
            [x1, y1, zm],
            [x1, y0, zm],
            col,
            mat,
        );
        self.quad(
            [x0, y1, z0],
            [x0, y0, z0],
            [x0, y0, zm],
            [x0, y1, zm],
            col,
            mat,
        );

        // 4 biseles superiores a 45° (capturan brillos metálicos nítidos!)
        let edge_col = mul_col(col, 1.08);
        self.quad(
            [x1, y1, zm],
            [x0, y1, zm],
            [xi0, yi1, z1],
            [xi1, yi1, z1],
            edge_col,
            mat,
        );
        self.quad(
            [x0, y0, zm],
            [x1, y0, zm],
            [xi1, yi0, z1],
            [xi0, yi0, z1],
            edge_col,
            mat,
        );
        self.quad(
            [x1, y0, zm],
            [x1, y1, zm],
            [xi1, yi1, z1],
            [xi1, yi0, z1],
            edge_col,
            mat,
        );
        self.quad(
            [x0, y1, zm],
            [x0, y0, zm],
            [xi0, yi0, z1],
            [xi0, yi1, z1],
            edge_col,
            mat,
        );

        // Tapa superior
        self.quad(
            [xi0, yi0, z1],
            [xi1, yi0, z1],
            [xi1, yi1, z1],
            [xi0, yi1, z1],
            col,
            mat,
        );
    }

    /// Tronco piramidal / tolva / lingote trapezoidal `[z0..z1]` con semianchos inferiores y superiores.
    #[allow(clippy::too_many_arguments)]
    fn add_frustum_box(
        &mut self,
        cx: f32,
        cy: f32,
        z0: f32,
        z1: f32,
        hx0: f32,
        hy0: f32,
        hx1: f32,
        hy1: f32,
        col: [f32; 3],
        mat: f32,
    ) {
        let b00 = [cx - hx0, cy - hy0, z0];
        let b10 = [cx + hx0, cy - hy0, z0];
        let b11 = [cx + hx0, cy + hy0, z0];
        let b01 = [cx - hx0, cy + hy0, z0];
        let t00 = [cx - hx1, cy - hy1, z1];
        let t10 = [cx + hx1, cy - hy1, z1];
        let t11 = [cx + hx1, cy + hy1, z1];
        let t01 = [cx - hx1, cy + hy1, z1];

        self.quad(t00, t10, t11, t01, col, mat);
        self.quad(b01, b11, b10, b00, mul_col(col, 0.72), mat);
        self.quad(b11, b01, t01, t11, col, mat);
        self.quad(b00, b10, t10, t00, col, mat);
        self.quad(b10, b11, t11, t10, col, mat);
        self.quad(b01, b00, t00, t01, col, mat);
    }

    /// Viga estructural abierta entre dos puntos `a -> b` (sección cuadrada rígida).
    fn add_strut(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        radius: f32,
        sides: usize,
        col: [f32; 3],
        mat: f32,
    ) {
        let axis = norm3(sub3(b, a));
        let ref_up = if axis[2].abs() < 0.85 {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let u = norm3(cross3(axis, ref_up));
        let v = norm3(cross3(axis, u));

        let pt = |base: [f32; 3], ang: f32, r: f32| -> [f32; 3] {
            let (s, c) = ang.sin_cos();
            [
                base[0] + (u[0] * c + v[0] * s) * r,
                base[1] + (u[1] * c + v[1] * s) * r,
                base[2] + (u[2] * c + v[2] * s) * r,
            ]
        };

        for i in 0..sides {
            let a0 = (i as f32 / sides as f32) * TAU + PI * 0.25;
            let a1 = ((i + 1) as f32 / sides as f32) * TAU + PI * 0.25;
            let p00 = pt(a, a0, radius);
            let p10 = pt(a, a1, radius);
            let p11 = pt(b, a1, radius);
            let p01 = pt(b, a0, radius);
            self.quad(p00, p10, p11, p01, col, mat);
            // Tapas
            self.tri(b, p01, p11, col, mat);
            self.tri(a, p10, p00, mul_col(col, 0.8), mat);
        }
    }

    /// Viga vertical con perfil `I-Beam` real (dos alas + alma central hundida).
    #[allow(clippy::too_many_arguments)]
    fn add_ibeam_z(
        &mut self,
        cx: f32,
        cy: f32,
        z0: f32,
        z1: f32,
        hw: f32,
        flange_t: f32,
        web_t: f32,
        col: [f32; 3],
        mat: f32,
    ) {
        self.add_box(
            cx - hw,
            cy - hw,
            z0,
            cx + hw,
            cy - hw + flange_t,
            z1,
            col,
            mat,
        );
        self.add_box(
            cx - hw,
            cy + hw - flange_t,
            z0,
            cx + hw,
            cy + hw,
            z1,
            col,
            mat,
        );
        self.add_box(
            cx - web_t,
            cy - hw + flange_t,
            z0,
            cx + web_t,
            cy + hw - flange_t,
            z1,
            mul_col(col, 0.82),
            mat,
        );
    }

    /// Cilindro o cono facetado vertical a lo largo del eje Z.
    #[allow(clippy::too_many_arguments)]
    fn add_cyl_z(
        &mut self,
        cx: f32,
        cy: f32,
        z0: f32,
        z1: f32,
        r0: f32,
        r1: f32,
        sides: usize,
        cap_top: bool,
        col: [f32; 3],
        mat: f32,
    ) {
        for i in 0..sides {
            let a0 = (i as f32 / sides as f32) * TAU;
            let a1 = ((i + 1) as f32 / sides as f32) * TAU;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();
            let b0 = [cx + c0 * r0, cy + s0 * r0, z0];
            let b1 = [cx + c1 * r0, cy + s1 * r0, z0];
            let t1 = [cx + c1 * r1, cy + s1 * r1, z1];
            let t0 = [cx + c0 * r1, cy + s0 * r1, z1];
            self.quad(b0, b1, t1, t0, col, mat);
            if cap_top && r1 > 1e-4 {
                self.tri([cx, cy, z1], t0, t1, mul_col(col, 1.04), mat);
            }
        }
    }

    /// Tubo hueco vertical con grosor real de pared (chimeneas, crisoles, bocas).
    #[allow(clippy::too_many_arguments)]
    fn add_hollow_tube_z(
        &mut self,
        cx: f32,
        cy: f32,
        z0: f32,
        z1: f32,
        r_inner: f32,
        r_outer: f32,
        sides: usize,
        col: [f32; 3],
        inner_col: [f32; 3],
        mat: f32,
    ) {
        for i in 0..sides {
            let a0 = (i as f32 / sides as f32) * TAU;
            let a1 = ((i + 1) as f32 / sides as f32) * TAU;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();

            let ob0 = [cx + c0 * r_outer, cy + s0 * r_outer, z0];
            let ob1 = [cx + c1 * r_outer, cy + s1 * r_outer, z0];
            let ot1 = [cx + c1 * r_outer, cy + s1 * r_outer, z1];
            let ot0 = [cx + c0 * r_outer, cy + s0 * r_outer, z1];

            let ib0 = [cx + c0 * r_inner, cy + s0 * r_inner, z0];
            let ib1 = [cx + c1 * r_inner, cy + s1 * r_inner, z0];
            let it1 = [cx + c1 * r_inner, cy + s1 * r_inner, z1];
            let it0 = [cx + c0 * r_inner, cy + s0 * r_inner, z1];

            // Pared exterior
            self.quad(ob0, ob1, ot1, ot0, col, mat);
            // Pared interior oscurecida por hollín
            self.quad(ib1, ib0, it0, it1, inner_col, mat * 0.5);
            // Labio superior
            self.quad(it0, ot0, ot1, it1, mul_col(col, 1.06), mat);
        }
    }

    /// Rueda dentada 3D real con dientes trapezoidales y radios abiertos (eje Y).
    #[allow(clippy::too_many_arguments)]
    fn add_gear_y(
        &mut self,
        cx: f32,
        y0: f32,
        y1: f32,
        cz: f32,
        r_hub: f32,
        r_rim: f32,
        r_tooth: f32,
        teeth: usize,
        col: [f32; 3],
        mat: f32,
    ) {
        // Cubo central + aro + dientes reales
        for i in 0..teeth {
            let step = TAU / teeth as f32;
            let a0 = i as f32 * step;
            let a1 = a0 + step * 0.35;
            let a2 = a0 + step * 0.50;
            let a3 = a0 + step * 0.85;
            let a4 = a0 + step;

            // Segmento de llanta
            let rim_pts = |a: f32, r: f32, y: f32| [cx + a.cos() * r, y, cz + a.sin() * r];
            self.quad(
                rim_pts(a0, r_hub, y1),
                rim_pts(a4, r_hub, y1),
                rim_pts(a4, r_rim, y1),
                rim_pts(a0, r_rim, y1),
                col,
                mat,
            );
            self.quad(
                rim_pts(a4, r_hub, y0),
                rim_pts(a0, r_hub, y0),
                rim_pts(a0, r_rim, y0),
                rim_pts(a4, r_rim, y0),
                col,
                mat,
            );
            self.quad(
                rim_pts(a0, r_rim, y0),
                rim_pts(a4, r_rim, y0),
                rim_pts(a4, r_rim, y1),
                rim_pts(a0, r_rim, y1),
                mul_col(col, 0.9),
                mat,
            );

            // Diente trapezoidal sobresaliendo de `r_rim` a `r_tooth`
            let b0 = rim_pts(a0, r_rim, y0);
            let b1 = rim_pts(a1, r_tooth, y0);
            let b2 = rim_pts(a2, r_tooth, y0);
            let b3 = rim_pts(a3, r_rim, y0);
            let f0 = rim_pts(a0, r_rim, y1);
            let f1 = rim_pts(a1, r_tooth, y1);
            let f2 = rim_pts(a2, r_tooth, y1);
            let f3 = rim_pts(a3, r_rim, y1);

            let tcol = mul_col(col, 1.12);
            self.quad(f0, f3, f2, f1, tcol, mat);
            self.quad(b3, b0, b1, b2, tcol, mat);
            self.quad(b0, f0, f1, b1, tcol, mat);
            self.quad(b1, f1, f2, b2, tcol, mat);
            self.quad(b2, f2, f3, b3, tcol, mat);
        }
    }

    /// Roca poliédrica natural de 2 niveles + cumbre desplazada (cero tapas planas artificiales).
    #[allow(clippy::too_many_arguments)]
    fn add_rock_polyhedron(
        &mut self,
        cx: f32,
        cy: f32,
        z0: f32,
        rx: f32,
        ry: f32,
        h: f32,
        seed: u32,
        col: [f32; 3],
        mat: f32,
    ) {
        let sides = 7usize;
        let hash_f = |k: u32| -> f32 {
            let mut x = seed
                .wrapping_mul(747796405)
                .wrapping_add(k.wrapping_mul(2891336453));
            x = ((x >> ((x >> 28).wrapping_add(4))) ^ x).wrapping_mul(277803737);
            x ^= x >> 22;
            (x & 0xFFFF) as f32 / 65535.0
        };

        let mut ring0 = [[0.0f32; 3]; 7];
        let mut ring1 = [[0.0f32; 3]; 7];
        let yaw0 = hash_f(0) * TAU;
        for i in 0..sides {
            let base_a = yaw0 + (i as f32 / sides as f32) * TAU;
            let a0 = base_a + (hash_f(1 + i as u32) - 0.5) * 0.28;
            let r_jit0 = 0.78 + 0.40 * hash_f(11 + i as u32);
            ring0[i] = [cx + a0.cos() * rx * r_jit0, cy + a0.sin() * ry * r_jit0, z0];

            let a1 = base_a + 0.18 + (hash_f(21 + i as u32) - 0.5) * 0.26;
            let r_jit1 = 0.44 + 0.28 * hash_f(31 + i as u32);
            let z_jit1 = z0 + h * (0.50 + 0.26 * hash_f(41 + i as u32));
            ring1[i] = [
                cx + a1.cos() * rx * r_jit1,
                cy + a1.sin() * ry * r_jit1,
                z_jit1,
            ];
        }

        let apex = [
            cx + (hash_f(51) - 0.5) * rx * 0.34,
            cy + (hash_f(52) - 0.5) * ry * 0.34,
            z0 + h * (0.92 + 0.16 * hash_f(53)),
        ];

        for i in 0..sides {
            let ni = (i + 1) % sides;
            let shade_lo = 0.86 + 0.24 * hash_f(61 + i as u32);
            let shade_hi = 0.94 + 0.22 * hash_f(71 + i as u32);
            self.quad(
                ring0[i],
                ring0[ni],
                ring1[ni],
                ring1[i],
                mul_col(col, shade_lo),
                mat,
            );
            self.tri(ring1[i], ring1[ni], apex, mul_col(col, shade_hi), mat);
        }
    }

    /// Cristal / prisma mineral inclinado terminado en punta piramidal facetada real (magnetita, mena, cuarzo).
    #[allow(clippy::too_many_arguments)]
    fn add_mineral_crystal(
        &mut self,
        cx: f32,
        cy: f32,
        z0: f32,
        dir_x: f32,
        dir_y: f32,
        dir_z: f32,
        r_base: f32,
        len: f32,
        sides: usize,
        yaw: f32,
        col_body: [f32; 3],
        col_tip: [f32; 3],
        mat: f32,
    ) {
        let axis = norm3([dir_x, dir_y, dir_z.max(0.25)]);
        let helper = if axis[2].abs() < 0.85 {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let u = norm3(cross3(helper, axis));
        let v = norm3(cross3(axis, u));

        let n = sides.clamp(4, 7);
        let shoulder_len = len * 0.64;
        let r_shoulder = r_base * 0.76;
        let tip = [cx + axis[0] * len, cy + axis[1] * len, z0 + axis[2] * len];

        let pt_at = |ang: f32, rad: f32, along: f32| -> [f32; 3] {
            let (s, c) = ang.sin_cos();
            let rx = u[0] * c + v[0] * s;
            let ry = u[1] * c + v[1] * s;
            let rz = u[2] * c + v[2] * s;
            [
                cx + axis[0] * along + rx * rad,
                cy + axis[1] * along + ry * rad,
                z0 + axis[2] * along + rz * rad,
            ]
        };

        for i in 0..n {
            let a0 = yaw + (i as f32 / n as f32) * TAU;
            let a1 = yaw + ((i + 1) as f32 / n as f32) * TAU;
            let b0 = pt_at(a0, r_base, 0.0);
            let b1 = pt_at(a1, r_base, 0.0);
            let m0 = pt_at(a0 + 0.06, r_shoulder, shoulder_len);
            let m1 = pt_at(a1 + 0.06, r_shoulder, shoulder_len);
            let facet_k = if i % 2 == 0 { 1.08 } else { 0.88 };
            self.quad(b0, b1, m1, m0, mul_col(col_body, facet_k), mat);
            self.tri(m0, m1, tip, mul_col(col_tip, facet_k), mat);
        }
    }
}

// Physical transfer throats, cut ONCE during mesh construction. Same opaque
// geometry is shared by world and shadow passes: no extra shader discard or VFX.
// Only the low perimeter is cut; all upper heavy industrial structure is retained.
type CadVertex = [f32; VERT_FLOATS];
fn split_polygon(
    poly: &[CadVertex],
    axis: usize,
    plane: f32,
    positive: bool,
) -> (Vec<CadVertex>, Vec<CadVertex>) {
    let mut inside = Vec::new();
    let mut outside = Vec::new();
    if poly.is_empty() {
        return (inside, outside);
    }
    let distance = |v: &CadVertex| {
        if positive {
            v[axis] - plane
        } else {
            plane - v[axis]
        }
    };
    for i in 0..poly.len() {
        let a = poly[i];
        let c = poly[(i + 1) % poly.len()];
        let da = distance(&a);
        let dc = distance(&c);
        if da >= 0. {
            inside.push(a);
        } else {
            outside.push(a);
        }
        if (da >= 0.) != (dc >= 0.) {
            let t = da / (da - dc);
            let mut v = [0.; VERT_FLOATS];
            for k in 0..VERT_FLOATS {
                v[k] = a[k] + t * (c[k] - a[k]);
            }
            v[axis] = plane;
            inside.push(v);
            outside.push(v);
        }
    }
    (inside, outside)
}
fn subtract_throat(
    triangles: Vec<Vec<CadVertex>>,
    lo: [f32; 3],
    hi: [f32; 3],
) -> Vec<Vec<CadVertex>> {
    let mut result = Vec::new();
    for poly in triangles {
        if (0..3).any(|k| poly.iter().all(|v| v[k] <= lo[k]) || poly.iter().all(|v| v[k] >= hi[k]))
        {
            result.push(poly);
            continue;
        }
        let mut pending = poly;
        for (axis, plane, positive) in [
            (0, lo[0], true),
            (0, hi[0], false),
            (1, lo[1], true),
            (1, hi[1], false),
            (2, lo[2], true),
            (2, hi[2], false),
        ] {
            let (i, o) = split_polygon(&pending, axis, plane, positive);
            if o.len() >= 3 {
                result.push(o);
            }
            pending = i;
            if pending.len() < 3 {
                break;
            }
        }
        // Remaining polygon is INSIDE the cargo throat and must not be drawn.
    }
    result
}
fn port_box(
    b: &mut MeshBuilder,
    axis: usize,
    sign: f32,
    radial: [f32; 2],
    tangent: [f32; 2],
    z: [f32; 2],
    col: [f32; 3],
) {
    let mut lo = [0.; 3];
    let mut hi = [0.; 3];
    lo[axis] = (radial[0] * sign).min(radial[1] * sign);
    hi[axis] = (radial[0] * sign).max(radial[1] * sign);
    lo[1 - axis] = tangent[0];
    hi[1 - axis] = tangent[1];
    lo[2] = z[0];
    hi[2] = z[1];
    b.add_box(lo[0], lo[1], lo[2], hi[0], hi[1], hi[2], col, MAT_STEEL);
}
fn build_ported_machine(
    b: &mut MeshBuilder,
    build: fn(&mut MeshBuilder),
    size: usize,
    miner: bool,
) {
    let mut raw = MeshBuilder::new();
    build(&mut raw);
    let scale = if miner { 1. } else { size as f32 / 2. };
    for v in raw.verts.chunks_exact_mut(VERT_FLOATS) {
        for x in &mut v[..3] {
            *x *= scale;
        }
    }
    let h = size as f32 * 0.5;
    let faces: &[(usize, f32)] = if miner {
        &[(0, 1.)]
    } else {
        &[(0, 1.), (0, -1.), (1, 1.), (1, -1.)]
    };
    // Lined floor, jambs and lintel hide cut edges, with actual hollow center.
    // Fixed cell spacing and belt height on Mk.1/2/3; never scaled fake ports.
    for &(axis, sign) in faces {
        for k in 0..size {
            let t = k as f32 + 0.5 - h;
            port_box(
                &mut raw,
                axis,
                sign,
                [h - 0.40, h],
                [t - 0.31, t + 0.31],
                [0.12, 0.17],
                IRON_DARK,
            );
            for side in [-1.0f32, 1.] {
                let y = t + side * 0.295;
                port_box(
                    &mut raw,
                    axis,
                    sign,
                    [h - 0.40, h],
                    [y - 0.025, y + 0.025],
                    [0.17, 0.50],
                    STEEL_MID,
                );
                port_box(
                    &mut raw,
                    axis,
                    sign,
                    [h - 0.09, h - 0.025],
                    [y - 0.027, y + 0.027],
                    [0.30, 0.40],
                    OCHRE_PAINT,
                );
            }
            port_box(
                &mut raw,
                axis,
                sign,
                [h - 0.40, h],
                [t - 0.32, t + 0.32],
                [0.45, 0.51],
                IRON_DARK,
            );
        }
    }
    let mut polygons: Vec<Vec<CadVertex>> = raw
        .indices
        .chunks_exact(3)
        .map(|t| {
            t.iter()
                .map(|&i| {
                    raw.verts[i as usize * VERT_FLOATS..][..VERT_FLOATS]
                        .try_into()
                        .unwrap()
                })
                .collect()
        })
        .collect();
    for &(axis, sign) in faces {
        for k in 0..size {
            let t = k as f32 + 0.5 - h;
            let mut lo = [0.; 3];
            let mut hi = [0.; 3];
            lo[axis] = ((h - 0.42) * sign).min((h + 0.005) * sign);
            hi[axis] = ((h - 0.42) * sign).max((h + 0.005) * sign);
            lo[1 - axis] = t - 0.27;
            hi[1 - axis] = t + 0.27;
            lo[2] = 0.175;
            hi[2] = 0.445;
            polygons = subtract_throat(polygons, lo, hi);
        }
    }
    // Re-triangulate clipped original surfaces without reapplying patina/colors.
    for poly in polygons {
        for i in 1..poly.len() - 1 {
            let a = poly[0];
            let c = poly[i];
            let d = poly[i + 1];
            let n = cross3(
                sub3([c[0], c[1], c[2]], [a[0], a[1], a[2]]),
                sub3([d[0], d[1], d[2]], [a[0], a[1], a[2]]),
            );
            if n.iter().map(|v| v * v).sum::<f32>() < 1e-16 {
                continue;
            }
            for v in [a, c, d] {
                let idx = (b.verts.len() / VERT_FLOATS) as u32;
                b.verts.extend_from_slice(&v);
                b.indices.push(idx);
            }
        }
    }
}

impl MeshLibrary {
    pub fn build() -> Self {
        let mut b = MeshBuilder::new();
        let mut ranges = [SubMeshRange::default(); MESH_COUNT];

        let mut record = |id: MeshId, b: &mut MeshBuilder, f: fn(&mut MeshBuilder)| {
            let start = b.indices.len() as u32;
            f(b);
            let count = b.indices.len() as u32 - start;
            ranges[id as usize] = SubMeshRange {
                index_offset: start,
                index_count: count,
            };
        };

        record(MeshId::FoundationPad, &mut b, build_foundation_pad);
        record(MeshId::AlienTerrain, &mut b, build_alien_terrain);
        record(MeshId::OreVein, &mut b, build_ore_vein);
        record(MeshId::BeltStraightFrame, &mut b, build_belt_straight_frame);
        record(MeshId::BeltCurveCCWFrame, &mut b, |b| {
            build_belt_curve_frame(b, true)
        });
        record(MeshId::BeltCurveCWFrame, &mut b, |b| {
            build_belt_curve_frame(b, false)
        });
        record(MeshId::BeltSlat, &mut b, build_belt_slat);
        record(MeshId::BeltRoller, &mut b, build_belt_roller);
        record(MeshId::MinerBase, &mut b, |b| {
            build_ported_machine(b, build_miner_base, 1, true)
        });
        record(MeshId::MinerAuger, &mut b, build_miner_auger);
        record(MeshId::MinerRam, &mut b, build_miner_ram);
        record(MeshId::MinerGear, &mut b, build_miner_gear);
        record(MeshId::SmelterHall, &mut b, |b| {
            build_ported_machine(b, build_smelter_hall, 2, false)
        });
        record(MeshId::SmelterCrucible, &mut b, build_smelter_crucible);
        record(MeshId::SmelterFan, &mut b, build_smelter_fan);
        record(MeshId::SplitterFrame, &mut b, build_splitter_frame);
        record(MeshId::SplitterGate, &mut b, build_splitter_gate);
        record(MeshId::SiloBase, &mut b, build_silo_base);
        record(MeshId::SiloDish, &mut b, build_silo_dish);
        record(MeshId::ItemOre, &mut b, build_item_ore);
        record(MeshId::ItemIngot, &mut b, build_item_ingot);
        record(MeshId::EscapePod, &mut b, build_escape_pod);
        record(MeshId::EngTorsoHead, &mut b, build_eng_torso_head);
        record(MeshId::EngLeg, &mut b, build_eng_leg);
        record(MeshId::EngArmL, &mut b, build_eng_arm_l);
        record(MeshId::EngArmR, &mut b, build_eng_arm_r);
        record(MeshId::BeltEndStop, &mut b, build_belt_end_stop);
        record(MeshId::StatusBeacon, &mut b, build_status_beacon);
        record(MeshId::UndergroundHood, &mut b, build_underground_hood);
        record(MeshId::InserterBase, &mut b, build_inserter_base);
        record(MeshId::InserterArm, &mut b, build_inserter_arm);
        record(MeshId::CopperVein, &mut b, build_copper_vein);
        record(MeshId::ItemCopperOre, &mut b, build_item_copper_ore);
        record(MeshId::ItemCopperPlate, &mut b, build_item_copper_plate);
        record(MeshId::ItemWire, &mut b, build_item_wire);
        record(MeshId::ItemGear, &mut b, build_item_gear);
        record(MeshId::ItemCircuit, &mut b, build_item_circuit);
        record(MeshId::AssemblerBody, &mut b, |b| {
            build_ported_machine(b, build_assembler_body, 2, false)
        });
        record(MeshId::AssemblerBodyMk2, &mut b, |b| {
            build_ported_machine(b, build_assembler_body, 3, false)
        });
        record(MeshId::AssemblerBodyMk3, &mut b, |b| {
            build_ported_machine(b, build_assembler_body, 4, false)
        });
        record(MeshId::AssemblerWelder, &mut b, build_assembler_welder);
        record(MeshId::LabBody, &mut b, build_lab_body);
        record(MeshId::LabCore, &mut b, build_lab_core);
        record(MeshId::PodDockBay, &mut b, build_pod_dock_bay);
        record(MeshId::SlabTile, &mut b, build_slab_tile);
        record(MeshId::CoalVein, &mut b, build_coal_vein);
        record(MeshId::ItemCoal, &mut b, build_item_coal);
        record(MeshId::RockOutcrop, &mut b, build_rock_outcrop);
        record(MeshId::PowerPole, &mut b, build_power_pole);
        record(MeshId::CoalGenBody, &mut b, build_coal_gen_body);
        record(MeshId::CoalGenRotor, &mut b, build_coal_gen_rotor);
        record(MeshId::PowerCable, &mut b, build_power_cable);
        record(MeshId::ItemWood, &mut b, build_item_wood);
        record(MeshId::XenoTree, &mut b, build_xeno_tree);
        record(MeshId::BioShrub, &mut b, build_bio_shrub);
        record(MeshId::MineralBoulder, &mut b, build_mineral_boulder);
        record(MeshId::OrbitalWreck, &mut b, build_orbital_wreck);
        record(MeshId::DepotBase, &mut b, build_depot_base);
        record(MeshId::TruckChassis, &mut b, build_truck_chassis);
        record(MeshId::GhostBox, &mut b, build_ghost_box);
        record(MeshId::PortChevron, &mut b, build_port_chevron);
        record(MeshId::LaserBeam, &mut b, build_laser_beam);

        Self {
            verts: b.verts,
            indices: b.indices,
            ranges,
        }
    }
}

// ============================================================================
// 1. BALIZAS DE ZONA CERO `EV-07` Y CHUNK PLANETARIO CONTINUO `32×32`
// ============================================================================

fn build_foundation_pad(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let w = 30.0f32;
    let h = 20.0f32;

    // Plataforma de acoplamiento al nivel del suelo junto a EV-07 (`x = -1.15..0.0, y = 8.35..10.75`)
    b.add_box(-1.20, 8.35, -0.05, 0.04, 10.75, 0.002, CONCRETE_DARK, 0.160);
    for &ry in &[8.32f32, 10.78f32] {
        b.add_chamfer_box(
            -0.06, ry, 0.0, 0.38, 0.065, 0.065, 0.016, IRON_DARK, MAT_IRON,
        );
        b.add_box(
            -0.10,
            ry - 0.04,
            0.32,
            -0.02,
            ry + 0.04,
            0.40,
            EMIT_TUNGSTEN,
            MAT_EMISSIVE,
        );
    }

    // 4 torres esquineras abiertas de iluminación/telemetría delimitando visualmente la Zona Cero
    // sin ningún muro ni bolardo cerrado (expansión 360° libre hacia todo el planeta abierto!)
    for &(tx, ty) in &[
        (-0.42f32, -0.42f32),
        (w + 0.42, -0.42),
        (w + 0.42, h + 0.42),
        (-0.42, h + 0.42),
    ] {
        b.add_chamfer_box(
            tx,
            ty,
            -0.04,
            0.10,
            0.18,
            0.18,
            0.02,
            CONCRETE_DARK,
            MAT_ROCK,
        );
        b.add_ibeam_z(tx, ty, 0.08, 2.15, 0.11, 0.028, 0.022, IRON_DARK, MAT_IRON);
        b.add_chamfer_box(tx, ty, 2.10, 2.26, 0.18, 0.18, 0.025, STEEL_MID, MAT_STEEL);
        let dir_x = if tx < 15.0 { 0.14 } else { -0.14 };
        let dir_y = if ty < 10.0 { 0.14 } else { -0.14 };
        b.add_box(
            tx + dir_x - 0.06,
            ty + dir_y - 0.06,
            2.12,
            tx + dir_x + 0.06,
            ty + dir_y + 0.06,
            2.22,
            EMIT_TUNGSTEN,
            MAT_EMISSIVE,
        );
    }
    b.ground_grime = true;
}

#[inline]
fn chunk_tile_h(lx: f32, ly: f32) -> f32 {
    // Ondulación periódica exacta en módulo 32 (`h(0, y) == h(32, y)` y `h(x, 0) == h(x, 32)`):
    // garantiza costuras 0.0000m entre chunks `32×32` contiguos en cualquier coordenada del planeta!
    let k1 = TAU / 32.0;
    let k2 = 2.0 * TAU / 32.0;
    let k3 = 3.0 * TAU / 32.0;
    let wave = (lx * k1).sin() * (ly * k1).cos() * 0.007
        + (lx * k2 - ly * k1).cos() * 0.004
        + (lx * k3 + ly * k2).sin() * 0.0025;
    -0.016 + wave
}

/// Malla instanciable `32×32` de Suelo Planetario (`MeshId::AlienTerrain`):
/// Se instancia únicamente para los chunks visibles en el *frustum* de cámara (`60 FPS` a cualquier distancia).
fn build_alien_terrain(b: &mut MeshBuilder) {
    b.ground_grime = false;
    for gy in 0..32i32 {
        let y0 = gy as f32;
        let y1 = y0 + 1.0;
        for gx in 0..32i32 {
            let x0 = gx as f32;
            let x1 = x0 + 1.0;
            let p00 = [x0, y0, chunk_tile_h(x0, y0)];
            let p10 = [x1, y0, chunk_tile_h(x1, y0)];
            let p11 = [x1, y1, chunk_tile_h(x1, y1)];
            let p01 = [x0, y1, chunk_tile_h(x0, y1)];
            let v = (((gx.wrapping_mul(17) ^ gy.wrapping_mul(31)) & 7) as f32) * 0.0028;
            let base = [
                BASALT_DARK[0] + v * 1.05,
                BASALT_DARK[1] + v,
                BASALT_DARK[2] + v * 0.95,
            ];
            if ((gx + gy) & 1) == 0 {
                b.tri(p00, p10, p11, base, 0.130);
                b.tri(p00, p11, p01, mul_col(base, 0.97), 0.130);
            } else {
                b.tri(p00, p10, p01, base, 0.130);
                b.tri(p10, p11, p01, mul_col(base, 0.97), 0.130);
            }
        }
    }
    b.ground_grime = true;
}

// Menas como afloramientos: masas de roca con mineral expuesto, no confeti cristalino.
// Misma instancia y mismo material compartido; menos geometría que los racimos anteriores.
fn build_ore_vein(b: &mut MeshBuilder) {
    build_geological_vein(
        b,
        701,
        [0.047, 0.041, 0.033],
        [0.10, 0.12, 0.14],
        [0.19, 0.125, 0.068],
        MAT_STEEL,
    );
}
fn build_geological_vein(
    b: &mut MeshBuilder,
    seed: u32,
    host: [f32; 3],
    ore: [f32; 3],
    seam: [f32; 3],
    material: f32,
) {
    b.ground_grime = false;
    b.add_rock_polyhedron(0.0, 0.0, -0.018, 0.445, 0.425, 0.075, seed, host, MAT_ROCK);
    for (i, (x, y, rx, ry, h)) in [
        (-0.15f32, -0.10f32, 0.26f32, 0.22f32, 0.25f32),
        (0.19, -0.07, 0.21, 0.25, 0.19),
        (-0.06, 0.20, 0.28, 0.17, 0.16),
    ]
    .into_iter()
    .enumerate()
    {
        b.add_rock_polyhedron(
            x,
            y,
            0.005,
            rx,
            ry,
            h,
            seed + 17 + i as u32 * 13,
            ore,
            material,
        );
        // Veta integrada en la roca, no pepitas flotantes ni recursos adicionales.
        b.add_rock_polyhedron(
            x + 0.025,
            y - 0.035,
            h * 0.34,
            rx * 0.74,
            ry * 0.25,
            h * 0.35,
            seed + 67 + i as u32 * 19,
            seam,
            MAT_ROCK,
        );
    }
    b.ground_grime = true;
}

// ============================================================================
// 2. CINTAS TRANSPORTADORAS MECÁNICAS 3D REALES (RIELES C + RODILLOS + TABLILLAS)
// ============================================================================

fn build_belt_straight_frame(b: &mut MeshBuilder) {
    // Largueros laterales con perfil en C real (`y = ±0.33`), patas de ángulo y travesaños
    for &sy in &[-1.0f32, 1.0f32] {
        let yc = sy * 0.33;
        // Alma vertical del larguero
        b.add_box(
            -0.50,
            yc - 0.022,
            0.07,
            0.50,
            yc + 0.022,
            0.19,
            STEEL_MID,
            MAT_IRON,
        );
        // Pestaña superior protectora ocre desgastada + pestaña inferior
        b.add_box(
            -0.50,
            yc - 0.042,
            0.185,
            0.50,
            yc + 0.042,
            0.212,
            OCHRE_PAINT,
            MAT_PAINT,
        );
        b.add_box(
            -0.50,
            yc - 0.038,
            0.062,
            0.50,
            yc + 0.038,
            0.080,
            IRON_DARK,
            MAT_IRON,
        );

        // 2 patas estructurales por lado con zapata empernada al suelo
        for &sx in &[-0.34f32, 0.34f32] {
            b.add_box(
                sx - 0.042,
                yc - 0.035,
                0.0,
                sx + 0.042,
                yc + 0.035,
                0.075,
                IRON_DARK,
                MAT_IRON,
            );
            b.add_box(
                sx - 0.065,
                yc - 0.055,
                0.0,
                sx + 0.065,
                yc + 0.055,
                0.018,
                STEEL_MID,
                MAT_STEEL,
            );
        }
    }
    // Travesaños inferiores abiertos (se ve el mecanismo por debajo al inclinar la cámara!)
    for &tx in &[-0.34f32, 0.0f32, 0.34f32] {
        b.add_box(
            tx - 0.028,
            -0.33,
            0.075,
            tx + 0.028,
            0.33,
            0.105,
            IRON_DARK,
            MAT_IRON,
        );
    }
    // Lechos de empalme laterales. Material reservado 0.186 para plegado GPU según entradas reales.
    for side in [-1.0f32, 1.0] {
        b.quad(
            [-0.275, side * 0.27, 0.171],
            [0.275, side * 0.27, 0.171],
            [0.275, side * 0.50, 0.171],
            [-0.275, side * 0.50, 0.171],
            SLAT_BASE,
            0.186,
        );
    }
}

fn build_belt_curve_frame(b: &mut MeshBuilder, from_north: bool) {
    // `from_north = true`: entra por Norte (-Y) y sale por Este (+X), centro de giro en `(+0.5, -0.5)`
    // `from_north = false`: entra por Sur (+Y) y sale por Este (+X), centro de giro en `(+0.5, +0.5)`
    let py = if from_north { -0.5f32 } else { 0.5f32 };
    let segs = 8usize;

    let arc_pt = |r: f32, theta: f32, z: f32| -> [f32; 3] {
        let x = 0.5 - r * theta.cos();
        let y = if from_north {
            py + r * theta.sin()
        } else {
            py - r * theta.sin()
        };
        [x, y, z]
    };

    for &(r_mid, half_w) in &[(0.17f32, 0.036f32), (0.83f32, 0.036f32)] {
        let r_in = r_mid - half_w;
        let r_out = r_mid + half_w;
        for i in 0..segs {
            let t0 = (i as f32 / segs as f32) * FRAC_PI_2;
            let t1 = ((i + 1) as f32 / segs as f32) * FRAC_PI_2;
            let (t_lo, t_hi) = if from_north { (t0, t1) } else { (t1, t0) };

            // Tapa superior ocre del riel curvo
            b.quad(
                arc_pt(r_in, t_lo, 0.212),
                arc_pt(r_out, t_lo, 0.212),
                arc_pt(r_out, t_hi, 0.212),
                arc_pt(r_in, t_hi, 0.212),
                OCHRE_PAINT,
                MAT_PAINT,
            );
            // Paredes exterior e interior de acero del riel curvo
            b.quad(
                arc_pt(r_out, t_lo, 0.07),
                arc_pt(r_out, t_hi, 0.07),
                arc_pt(r_out, t_hi, 0.212),
                arc_pt(r_out, t_lo, 0.212),
                STEEL_MID,
                MAT_IRON,
            );
            b.quad(
                arc_pt(r_in, t_hi, 0.07),
                arc_pt(r_in, t_lo, 0.07),
                arc_pt(r_in, t_lo, 0.212),
                arc_pt(r_in, t_hi, 0.212),
                STEEL_MID,
                MAT_IRON,
            );
        }
    }

    // Patas y rodillos cónicos fijos bajo el arco
    for &ang in &[0.32f32, 0.785f32, 1.25f32] {
        let p_in = arc_pt(0.18, ang, 0.11);
        let p_out = arc_pt(0.82, ang, 0.11);
        b.add_strut(p_in, p_out, 0.032, 6, STEEL_LIGHT, MAT_STEEL);
        if (ang - 0.785).abs() > 0.2 {
            b.add_box(
                p_out[0] - 0.04,
                p_out[1] - 0.04,
                0.0,
                p_out[0] + 0.04,
                p_out[1] + 0.04,
                0.10,
                IRON_DARK,
                MAT_IRON,
            );
            b.add_box(
                p_in[0] - 0.04,
                p_in[1] - 0.04,
                0.0,
                p_in[0] + 0.04,
                p_in[1] + 0.04,
                0.10,
                IRON_DARK,
                MAT_IRON,
            );
        }
    }
}

/// Tablilla mecánica individual 3D (`BeltSlat`) con nervadura en V que viaja físicamente por la cinta!
fn build_belt_slat(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Placa articulada de caucho/acero vulcanizado (`ancho Y = 0.56`, `largo X = 0.135`)
    b.add_chamfer_box(
        0.0, 0.0, -0.014, 0.016, 0.064, 0.282, 0.008, SLAT_BASE, MAT_ROCK,
    );
    // Dos brazos en chevron (`>`) en relieve 3D real apuntando hacia `+X`
    b.add_strut(
        [-0.028, -0.22, 0.020],
        [0.032, 0.0, 0.020],
        0.014,
        4,
        SLAT_CLEAT,
        MAT_IRON,
    );
    b.add_strut(
        [-0.028, 0.22, 0.020],
        [0.032, 0.0, 0.020],
        0.014,
        4,
        SLAT_CLEAT,
        MAT_IRON,
    );
    // Eslabones laterales de cadena metálica
    b.add_box(
        -0.045, -0.295, -0.010, 0.045, -0.265, 0.020, STEEL_MID, MAT_STEEL,
    );
    b.add_box(
        -0.045, 0.265, -0.010, 0.045, 0.295, 0.020, STEEL_MID, MAT_STEEL,
    );
    b.ground_grime = true;
}

/// Rodillo cilíndrico de acero (`BeltRoller`) que gira alrededor de su eje Y (`pitch`).
fn build_belt_roller(b: &mut MeshBuilder) {
    b.ground_grime = false;
    b.add_strut(
        [0.0, -0.31, 0.0],
        [0.0, 0.31, 0.0],
        0.040,
        6,
        STEEL_LIGHT,
        MAT_CHROME,
    );
    // Estrías longitudinales para que el giro 3D sea claramente visible al acercar la cámara
    b.add_box(
        -0.044, -0.26, -0.010, 0.044, 0.26, 0.010, IRON_DARK, MAT_IRON,
    );
    b.ground_grime = true;
}

// ============================================================================
// 3. MINERO PESADO DE CELOSÍA ABIERTA (`MinerBase + Auger + Ram + Gear`)
// ============================================================================

fn build_miner_base(b: &mut MeshBuilder) {
    // 1) 4 zapatas empernadas + cartelas triangulares + columnas I-beam abiertas con arriostramiento en X
    for &sx in &[-0.39f32, 0.39f32] {
        for &sy in &[-0.39f32, 0.39f32] {
            b.add_chamfer_box(sx, sy, 0.0, 0.075, 0.095, 0.095, 0.015, IRON_DARK, MAT_IRON);
            b.add_ibeam_z(
                sx * 0.86,
                sy * 0.86,
                0.06,
                0.72,
                0.044,
                0.015,
                0.012,
                STEEL_MID,
                MAT_STEEL,
            );
            // Pernos de anclaje superiores en cada zapata
            b.add_box(
                sx - 0.025,
                sy - 0.025,
                0.075,
                sx + 0.025,
                sy + 0.025,
                0.098,
                STEEL_LIGHT,
                MAT_CHROME,
            );
        }
    }
    // Celosía diagonal + jaula perimetral de seguridad alrededor del pozo de barrena
    for &sy in &[-0.34f32, 0.34f32] {
        b.add_strut(
            [-0.34, sy, 0.10],
            [0.34, sy, 0.56],
            0.018,
            4,
            STEEL_MID,
            MAT_IRON,
        );
        b.add_strut(
            [0.34, sy, 0.10],
            [-0.34, sy, 0.56],
            0.018,
            4,
            STEEL_MID,
            MAT_IRON,
        );
        b.add_box(
            -0.35,
            sy - 0.015,
            0.34,
            0.35,
            sy + 0.015,
            0.37,
            OCHRE_PAINT,
            MAT_PAINT,
        );
    }
    b.add_strut(
        [-0.34, -0.34, 0.12],
        [-0.34, 0.34, 0.56],
        0.018,
        4,
        STEEL_MID,
        MAT_IRON,
    );
    b.add_box(
        -0.37,
        -0.35,
        0.34,
        -0.34,
        0.35,
        0.37,
        OCHRE_PAINT,
        MAT_PAINT,
    );

    // 2) Collar pesado del pozo perforador con brida dentada sobre la veta
    b.add_hollow_tube_z(
        -0.04,
        0.0,
        0.0,
        0.13,
        0.16,
        0.26,
        10,
        IRON_DARK,
        CHARRED_BLACK,
        MAT_IRON,
    );
    b.add_cyl_z(
        -0.04, 0.0, 0.10, 0.145, 0.285, 0.275, 10, true, STEEL_MID, MAT_STEEL,
    );

    // 3) Bastidor reductor escalonado (`z = 0.54..0.74`) + torreta cónica del eje Kelly (adiós caja amarilla plana!)
    b.add_chamfer_box(
        -0.04, 0.0, 0.54, 0.72, 0.36, 0.36, 0.026, IRON_DARK, MAT_IRON,
    );
    b.add_cyl_z(
        0.0, 0.0, 0.72, 0.90, 0.165, 0.125, 8, true, STEEL_MID, MAT_STEEL,
    );
    b.add_cyl_z(
        0.0, 0.0, 0.90, 0.96, 0.135, 0.095, 8, true, IRON_DARK, MAT_IRON,
    );

    // Motor eléctrico/diésel industrial cilíndrico acanalado en `-X` + capó biselado ocre FICSIT
    b.add_chamfer_box(
        -0.22,
        -0.08,
        0.70,
        0.93,
        0.16,
        0.21,
        0.024,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    b.add_box(-0.38, -0.26, 0.92, -0.08, 0.10, 0.955, IRON_DARK, MAT_IRON);
    // Aletas de refrigeración metálicas verticales y rejillas oscuras en el motor
    for i in 0..5 {
        let rib_z = 0.72 + i as f32 * 0.042;
        b.add_box(
            -0.40,
            -0.26,
            rib_z,
            -0.37,
            0.09,
            rib_z + 0.020,
            IRON_DARK,
            MAT_IRON,
        );
    }
    for i in 0..4 {
        let fx = -0.34 + i as f32 * 0.065;
        b.add_box(
            fx,
            -0.30,
            0.72,
            fx + 0.024,
            -0.27,
            0.91,
            STEEL_LIGHT,
            MAT_STEEL,
        );
    }

    // Gabinete de control con disipador + colector hidráulico de cobre envejecido
    b.add_chamfer_box(
        0.17,
        -0.19,
        0.70,
        0.90,
        0.11,
        0.12,
        0.016,
        OLIVE_HOUSING,
        MAT_PAINT,
    );
    b.add_box(0.27, -0.25, 0.75, 0.29, -0.13, 0.85, IRON_DARK, MAT_IRON);
    for i in 0..3 {
        let py = -0.17 + i as f32 * 0.085;
        b.add_strut(
            [-0.24, py, 0.955],
            [0.06, py, 0.955],
            0.020,
            6,
            AGED_COPPER,
            MAT_COPPER,
        );
    }

    // 4) Chimenea de escape con jaula térmica perforada y sombrerete
    b.add_cyl_z(
        -0.29, -0.24, 0.70, 1.20, 0.035, 0.035, 8, false, IRON_DARK, MAT_IRON,
    );
    b.add_cyl_z(
        -0.29,
        -0.24,
        0.84,
        1.08,
        0.060,
        0.060,
        8,
        true,
        CHARRED_BLACK,
        MAT_IRON,
    );
    b.add_cyl_z(
        -0.29, -0.24, 0.86, 0.89, 0.066, 0.066, 8, true, BRASS_WARM, MAT_COPPER,
    );
    b.add_cyl_z(
        -0.29, -0.24, 1.03, 1.06, 0.066, 0.066, 8, true, BRASS_WARM, MAT_COPPER,
    );
    b.add_hollow_tube_z(
        -0.29,
        -0.24,
        1.17,
        1.23,
        0.024,
        0.044,
        8,
        STEEL_MID,
        CHARRED_BLACK,
        MAT_STEEL,
    );

    // 5) Cilindros hidráulicos de bronce/cobre en ambos flancos (`y = ±0.29`)
    for &sy in &[-0.29f32, 0.29f32] {
        b.add_cyl_z(
            -0.04,
            sy,
            0.15,
            0.52,
            0.058,
            0.058,
            8,
            true,
            AGED_COPPER,
            MAT_COPPER,
        );
        b.add_cyl_z(
            -0.04, sy, 0.48, 0.53, 0.068, 0.068, 8, true, IRON_DARK, MAT_IRON,
        );
    }

    // 6) Tolva trituradora + canaleta vibratoria escalonada hacia `+X` (`x = 0.12..0.50`)
    b.add_frustum_box(
        0.18, 0.0, 0.20, 0.38, 0.12, 0.20, 0.16, 0.24, IRON_DARK, MAT_IRON,
    );
    b.quad(
        [0.10, -0.21, 0.25],
        [0.50, -0.21, 0.165],
        [0.50, 0.21, 0.165],
        [0.10, 0.21, 0.25],
        SLAT_BASE,
        MAT_IRON,
    );
    b.add_box(
        0.12,
        -0.24,
        0.16,
        0.50,
        -0.195,
        0.32,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    b.add_box(0.12, 0.195, 0.16, 0.50, 0.24, 0.32, OCHRE_PAINT, MAT_PAINT);
    b.add_box(0.34, -0.245, 0.30, 0.48, 0.245, 0.34, IRON_DARK, MAT_IRON);

    // Tapa de mantenimiento atornillada sobre el reductor: espesor real, no una caja nueva.
    for &side in &[-1.0f32, 1.0f32] {
        let y = side * 0.368;
        b.add_box(
            -0.30,
            y - 0.012,
            0.555,
            0.22,
            y + 0.012,
            0.705,
            OLIVE_HOUSING,
            MAT_PAINT,
        );
        for &x in &[-0.255f32, 0.175f32] {
            for &z in &[0.581f32, 0.678f32] {
                b.add_box(
                    x - 0.017,
                    y - 0.021,
                    z - 0.014,
                    x + 0.017,
                    y + 0.021,
                    z + 0.014,
                    IRON_DARK,
                    MAT_IRON,
                );
            }
        }
        b.add_box(
            -0.14,
            y - 0.018,
            0.615,
            0.06,
            y + 0.018,
            0.642,
            CHARRED_BLACK,
            MAT_IRON,
        );
    }

    // Faro industrial encastrado con visera metálica
    b.add_box(0.23, 0.15, 0.72, 0.32, 0.25, 0.80, IRON_DARK, MAT_IRON);
    b.add_box(
        0.305,
        0.165,
        0.735,
        0.325,
        0.235,
        0.785,
        EMIT_TUNGSTEN,
        MAT_EMISSIVE,
    );
}

fn build_miner_auger(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Barra hexagonal Kelly + cabezal tricono con aletas helicoidales de carburo
    b.add_cyl_z(
        0.0,
        0.0,
        0.02,
        0.62,
        0.055,
        0.055,
        6,
        true,
        STEEL_LIGHT,
        MAT_CHROME,
    );
    let turns = 12usize;
    for i in 0..turns {
        let t0 = i as f32 / turns as f32;
        let t1 = (i + 1) as f32 / turns as f32;
        let z0 = 0.03 + t0 * 0.44;
        let z1 = 0.03 + t1 * 0.44;
        let a0 = t0 * TAU * 2.5;
        let a1 = t1 * TAU * 2.5;
        // r7: keep the rotating helix inside the aligned shaft envelope,
        // clear of the low outlet throat in every spin angle.
        let r = 0.065 + 0.045 * t0;
        for wing in 0..2 {
            let off = wing as f32 * PI;
            let p0 = [(a0 + off).cos() * r, (a0 + off).sin() * r, z0];
            let p1 = [(a1 + off).cos() * r, (a1 + off).sin() * r, z1];
            b.add_strut(p0, p1, 0.024, 4, CHROME_ROD, MAT_CHROME);
        }
    }
    b.ground_grime = true;
}

fn build_miner_ram(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Dos vástagos de cromo + cruceta superior que bombean verticalmente
    for &sy in &[-0.29f32, 0.29f32] {
        b.add_cyl_z(
            0.0, sy, 0.36, 0.80, 0.032, 0.032, 8, true, CHROME_ROD, MAT_CHROME,
        );
        b.add_chamfer_box(
            0.0,
            sy,
            0.78,
            0.84,
            0.055,
            0.055,
            0.012,
            OCHRE_PAINT,
            MAT_PAINT,
        );
    }
    b.ground_grime = true;
}

fn build_miner_gear(b: &mut MeshBuilder) {
    b.ground_grime = false;
    b.add_gear_y(
        0.0,
        -0.03,
        0.03,
        0.0,
        0.045,
        0.135,
        0.175,
        10,
        STEEL_LIGHT,
        MAT_STEEL,
    );
    b.add_strut(
        [0.0, -0.045, 0.0],
        [0.0, 0.045, 0.0],
        0.048,
        6,
        BRASS_WARM,
        MAT_COPPER,
    );
    b.ground_grime = true;
}

// ============================================================================
// 4. ALTO HORNO / FUNDICIÓN `2×2` (`SmelterHall + Crucible + Fan`)
// ============================================================================

fn build_smelter_hall(b: &mut MeshBuilder) {
    // En coordenadas de mundo de celdas alrededor del centro del `2×2`: `[-1.0..+1.0] × [-1.0..+1.0]`
    // 1) Losa escalonada de acero fundido con 6 columnas I-beam perimetrales + arriostramiento lateral
    b.add_chamfer_box(0.0, 0.0, 0.0, 0.11, 0.97, 0.97, 0.028, IRON_DARK, MAT_IRON);

    for &cx in &[-0.86f32, 0.0f32, 0.86f32] {
        for &cy in &[-0.86f32, 0.86f32] {
            b.add_ibeam_z(cx, cy, 0.10, 1.20, 0.068, 0.022, 0.018, STEEL_MID, MAT_IRON);
        }
    }
    // Vigas testeras superiores uniendo los pórticos delantero y trasero
    b.add_box(-0.92, -0.90, 1.12, 0.90, -0.82, 1.20, IRON_DARK, MAT_IRON);
    b.add_box(-0.92, 0.82, 1.12, 0.90, 0.90, 1.20, IRON_DARK, MAT_IRON);

    // 2) Dos tolvas traseras (`-X`, `y = ±0.50`) con cortinas metálicas y dos trenes de colada frontales (`+X`, `y = ±0.50`)
    for &ly in &[-0.50f32, 0.50f32] {
        b.add_frustum_box(
            -0.78, ly, 0.11, 0.40, 0.16, 0.23, 0.23, 0.29, STEEL_MID, MAT_STEEL,
        );
        b.add_box(
            -1.00,
            ly - 0.23,
            0.11,
            -0.73,
            ly + 0.23,
            0.24,
            IRON_DARK,
            MAT_IRON,
        );
        b.add_box(
            -0.99,
            ly - 0.24,
            0.24,
            -0.82,
            ly + 0.24,
            0.31,
            OCHRE_PAINT,
            MAT_PAINT,
        );

        // Hollow steel outlet: clear cross-section |y-ly|<.25, z=.18..42.
        // Keep the shell inside the existing 2x2 footprint; no new building.
        for side in [-1.0f32, 1.0] {
            let y = ly + side * 0.285;
            b.add_box(
                0.88,
                y - 0.025,
                0.17,
                1.0,
                y + 0.025,
                0.48,
                STEEL_MID,
                MAT_STEEL,
            );
            b.add_box(
                0.91,
                y - 0.033,
                0.40,
                0.98,
                y + 0.033,
                0.44,
                OCHRE_PAINT,
                MAT_PAINT,
            );
        }
        b.add_box(
            0.88,
            ly - 0.31,
            0.43,
            1.0,
            ly + 0.31,
            0.49,
            IRON_DARK,
            MAT_IRON,
        );

        // Canaleta frontal de lingotes con pórtico de enfriamiento sobre las 2 salidas (`x = +1.00`)
        b.add_box(
            0.54,
            ly - 0.22,
            0.11,
            1.00,
            ly + 0.22,
            0.17,
            IRON_DARK,
            MAT_IRON,
        );
        b.add_box(
            0.58,
            ly - 0.32,
            0.18,
            0.98,
            ly - 0.26,
            0.30,
            OCHRE_PAINT,
            MAT_PAINT,
        );
        b.add_box(
            0.58,
            ly + 0.26,
            0.18,
            0.98,
            ly + 0.32,
            0.30,
            OCHRE_PAINT,
            MAT_PAINT,
        );
    }
    // Puente grúa / pórtico frontal de colada uniendo ambas bocas de salida
    b.add_box(0.80, -0.88, 0.56, 0.90, 0.88, 0.66, IRON_DARK, MAT_IRON);
    b.add_box(0.82, -0.78, 0.66, 0.88, 0.78, 0.71, OCHRE_PAINT, MAT_PAINT);

    // 3) Horno central de ladrillo refractario con contrafuertes verticales y zunchos remachados
    b.add_chamfer_box(
        -0.08, 0.0, 0.11, 1.06, 0.63, 0.68, 0.04, FIREBRICK, MAT_ROCK,
    );
    for &bz in &[0.32f32, 0.64f32, 0.95f32] {
        b.add_box(
            -0.73,
            -0.71,
            bz,
            0.57,
            0.71,
            bz + 0.045,
            IRON_DARK,
            MAT_IRON,
        );
    }
    for &bx in &[-0.58f32, -0.22f32, 0.14f32] {
        b.add_box(
            bx - 0.03,
            -0.73,
            0.12,
            bx + 0.03,
            0.73,
            1.04,
            STEEL_MID,
            MAT_IRON,
        );
    }

    // Blindaje inferior por módulos: conserva bocas, crisol y estructura abiertos.
    for &side in &[-1.0f32, 1.0f32] {
        let y = side * 0.746;
        for &x in &[-0.49f32, -0.08f32, 0.33f32] {
            b.add_box(
                x - 0.185,
                y - 0.016,
                0.15,
                x + 0.185,
                y + 0.016,
                0.57,
                OLIVE_HOUSING,
                MAT_PAINT,
            );
            b.add_box(
                x - 0.15,
                y - 0.023,
                0.18,
                x + 0.15,
                y + 0.023,
                0.215,
                IRON_DARK,
                MAT_IRON,
            );
            for &dx in &[-0.14f32, 0.14f32] {
                for &z in &[0.25f32, 0.525f32] {
                    b.add_box(
                        x + dx - 0.018,
                        y - 0.026,
                        z - 0.018,
                        x + dx + 0.018,
                        y + 0.026,
                        z + 0.018,
                        STEEL_MID,
                        MAT_IRON,
                    );
                }
            }
        }
    }

    // 4) Nave industrial con tejado acanalado + linterna superior de ventilación (*clerestory monitor*)
    let roof_x0 = -0.90f32;
    let roof_x1 = 0.12f32;
    // Tímpanos triangulares delantero y trasero para cerrar el volumen bajo la cubierta
    b.tri(
        [roof_x0, -0.92, 1.16],
        [roof_x0, 0.92, 1.16],
        [roof_x0, 0.0, 1.40],
        IRON_DARK,
        MAT_IRON,
    );
    b.tri(
        [roof_x1, 0.92, 1.16],
        [roof_x1, -0.92, 1.16],
        [roof_x1, 0.0, 1.40],
        IRON_DARK,
        MAT_IRON,
    );
    b.quad(
        [roof_x0, -0.93, 1.16],
        [roof_x1, -0.93, 1.16],
        [roof_x1, 0.0, 1.40],
        [roof_x0, 0.0, 1.40],
        STEEL_MID,
        MAT_STEEL,
    );
    b.quad(
        [roof_x1, 0.93, 1.16],
        [roof_x0, 0.93, 1.16],
        [roof_x0, 0.0, 1.40],
        [roof_x1, 0.0, 1.40],
        STEEL_MID,
        MAT_STEEL,
    );
    for i in 0..6 {
        let rx = roof_x0 + 0.06 + i as f32 * 0.18;
        b.add_strut(
            [rx, -0.93, 1.175],
            [rx, 0.0, 1.415],
            0.016,
            4,
            IRON_DARK,
            MAT_IRON,
        );
        b.add_strut(
            [rx, 0.93, 1.175],
            [rx, 0.0, 1.415],
            0.016,
            4,
            IRON_DARK,
            MAT_IRON,
        );
    }
    // Linterna longitudinal de extracción térmica en la cumbrera (`y = -0.20..+0.20, z = 1.36..1.53`)
    b.add_chamfer_box(
        -0.38, 0.0, 1.34, 1.50, 0.42, 0.19, 0.02, IRON_DARK, MAT_IRON,
    );
    b.add_box(-0.83, -0.22, 1.50, 0.07, 0.22, 1.54, STEEL_LIGHT, MAT_STEEL);

    // 5) Crisol abierto frontal (`x = 0.24, y = 0.0`) + campana cónica guardacalor
    b.add_hollow_tube_z(
        0.24,
        0.0,
        0.56,
        1.15,
        0.26,
        0.37,
        10,
        IRON_DARK,
        CHARRED_BLACK,
        MAT_IRON,
    );
    b.add_cyl_z(
        0.24,
        0.0,
        1.10,
        1.17,
        0.395,
        0.375,
        10,
        true,
        OCHRE_PAINT,
        MAT_PAINT,
    );

    // 6) Dos altas chimeneas remachadas con bridas y aros de seguridad (`z` hasta `2.10` celdas)
    for &sy in &[-0.46f32, 0.46f32] {
        b.add_cyl_z(
            -0.46, sy, 1.18, 2.06, 0.155, 0.128, 10, false, IRON_DARK, MAT_IRON,
        );
        for &fz in &[1.38f32, 1.66f32, 1.94f32] {
            b.add_cyl_z(
                -0.46,
                sy,
                fz,
                fz + 0.045,
                0.174,
                0.174,
                10,
                true,
                STEEL_MID,
                MAT_STEEL,
            );
        }
        b.add_hollow_tube_z(
            -0.46,
            sy,
            2.02,
            2.12,
            0.092,
            0.148,
            10,
            CHARRED_BLACK,
            EMIT_FORGE,
            MAT_IRON,
        );
    }
    // Pasarela puente entre las dos chimeneas
    b.add_box(-0.56, -0.46, 1.67, -0.36, 0.46, 1.71, IRON_DARK, MAT_IRON);

    // 7) Ciclón recuperador de gases en el flanco Norte (`-Y`) + colectores de aire caliente en cobre envejecido
    b.add_cyl_z(
        -0.18,
        -0.80,
        0.18,
        0.92,
        0.14,
        0.14,
        8,
        true,
        OLIVE_HOUSING,
        MAT_PAINT,
    );
    b.add_cyl_z(
        -0.18, -0.80, 0.11, 0.20, 0.06, 0.14, 8, true, IRON_DARK, MAT_IRON,
    );
    b.add_strut(
        [-0.18, -0.80, 0.88],
        [-0.46, -0.46, 1.34],
        0.046,
        8,
        AGED_COPPER,
        MAT_COPPER,
    );
    b.add_strut(
        [-0.68, 0.76, 0.48],
        [0.40, 0.76, 0.48],
        0.058,
        8,
        AGED_COPPER,
        MAT_COPPER,
    );
    b.add_strut(
        [-0.68, -0.76, 0.48],
        [0.40, -0.76, 0.48],
        0.058,
        8,
        AGED_COPPER,
        MAT_COPPER,
    );
    b.add_strut(
        [-0.46, 0.76, 0.48],
        [-0.46, 0.48, 1.28],
        0.048,
        8,
        AGED_COPPER,
        MAT_COPPER,
    );

    // r7: external fan shaft/bracket above the belt envelope, outside the
    // walkway/railing. Keep the full-size six-blade rotor, not a fake empty port.
    b.add_strut(
        [0.15, 0.76, 0.78],
        [0.15, 0.96, 0.78],
        0.045,
        6,
        BRASS_WARM,
        MAT_COPPER,
    );

    // Pasarela metálica y barandilla ocre en el flanco Sur (`+Y`) + escalerilla
    b.add_box(-0.84, 0.70, 0.74, 0.52, 0.92, 0.78, STEEL_MID, MAT_STEEL);
    b.add_box(-0.84, 0.90, 0.96, 0.52, 0.93, 0.99, OCHRE_PAINT, MAT_PAINT);
    b.add_box(-0.84, 0.90, 0.86, 0.52, 0.925, 0.88, STEEL_LIGHT, MAT_STEEL);
    for &px in &[-0.82f32, -0.38f32, 0.06f32, 0.50f32] {
        b.add_box(
            px - 0.015,
            0.90,
            0.78,
            px + 0.015,
            0.93,
            0.98,
            OCHRE_PAINT,
            MAT_PAINT,
        );
    }
    for i in 0..5 {
        let rz = 0.16 + i as f32 * 0.13;
        b.add_box(
            -0.88,
            0.92,
            rz,
            -0.74,
            0.95,
            rz + 0.02,
            STEEL_LIGHT,
            MAT_STEEL,
        );
    }
}

fn build_smelter_crucible(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Baño de arrabio fundido dentro del crisol + boca de sangrado frontal + resplandor de canales
    b.add_cyl_z(
        0.24, 0.0, 0.80, 1.05, 0.255, 0.255, 10, true, EMIT_FORGE, 0.955,
    );
    b.add_box(0.52, -0.22, 0.26, 0.58, 0.22, 0.56, EMIT_FORGE, 0.955);
    for &ly in &[-0.50f32, 0.50f32] {
        b.add_box(
            0.56,
            ly - 0.10,
            0.52,
            0.94,
            ly + 0.10,
            0.545,
            EMIT_FORGE,
            0.955,
        );
    }
    b.ground_grime = true;
}

fn build_smelter_fan(b: &mut MeshBuilder) {
    b.ground_grime = false;
    b.add_strut(
        [0.0, -0.04, 0.0],
        [0.0, 0.04, 0.0],
        0.055,
        6,
        BRASS_WARM,
        MAT_COPPER,
    );
    for i in 0..6 {
        let a = (i as f32 / 6.0) * TAU;
        let tip = [a.cos() * 0.21, 0.0, a.sin() * 0.21];
        b.add_strut([0.0, 0.0, 0.0], tip, 0.028, 4, STEEL_LIGHT, MAT_CHROME);
    }
    b.ground_grime = true;
}

// ============================================================================
// 5. SPLITTER MECÁNICO ABIERTO (`SplitterFrame + SplitterGate`)
// ============================================================================

fn build_splitter_frame(b: &mut MeshBuilder) {
    // Bastidor clasificador blindado con arcos de entrada/salida y compuerta visible en el centro
    b.add_chamfer_box(0.0, 0.0, 0.0, 0.12, 0.47, 0.47, 0.022, IRON_DARK, MAT_IRON);
    // Pista interior oscura de rodillos alineada a `z = 0.16`
    b.add_box(-0.48, -0.30, 0.12, 0.48, 0.30, 0.165, SLAT_BASE, MAT_ROCK);
    b.add_box(-0.28, -0.48, 0.12, 0.28, 0.48, 0.165, SLAT_BASE, MAT_ROCK);
    for &rx in &[-0.30f32, 0.0f32, 0.30f32] {
        b.add_strut(
            [rx, -0.29, 0.162],
            [rx, 0.29, 0.162],
            0.018,
            5,
            SLAT_CLEAT,
            MAT_IRON,
        );
    }

    // 4 pilares esquineros blindados dejando libres las 4 bocas cardinales (`-X` entrada; `+X, -Y, +Y` salidas)
    for &sx in &[-0.38f32, 0.38f32] {
        for &sy in &[-0.38f32, 0.38f32] {
            b.add_chamfer_box(
                sx, sy, 0.12, 0.54, 0.095, 0.095, 0.018, STEEL_MID, MAT_STEEL,
            );
            b.add_box(
                sx - 0.08,
                sy - 0.08,
                0.52,
                sx + 0.08,
                sy + 0.08,
                0.56,
                IRON_DARK,
                MAT_IRON,
            );
        }
    }
    // Pórticos superiores biselados sobre cada boca + puente central del servo-desviador
    b.add_chamfer_box(
        -0.38, 0.0, 0.44, 0.54, 0.08, 0.32, 0.015, IRON_DARK, MAT_IRON,
    );
    b.add_chamfer_box(
        0.38,
        0.0,
        0.44,
        0.54,
        0.08,
        0.32,
        0.015,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    b.add_chamfer_box(
        0.0, -0.38, 0.44, 0.54, 0.30, 0.075, 0.015, STEEL_MID, MAT_STEEL,
    );
    b.add_chamfer_box(
        0.0, 0.38, 0.44, 0.54, 0.30, 0.075, 0.015, STEEL_MID, MAT_STEEL,
    );

    // Puente transversal + caja reductora cónica de bronce/acero en el centro
    b.add_chamfer_box(
        -0.10, 0.0, 0.50, 0.60, 0.13, 0.46, 0.018, IRON_DARK, MAT_IRON,
    );
    b.add_cyl_z(
        -0.10,
        0.0,
        0.58,
        0.66,
        0.105,
        0.085,
        8,
        true,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    b.add_cyl_z(
        -0.10, 0.0, 0.14, 0.68, 0.052, 0.052, 8, true, BRASS_WARM, MAT_COPPER,
    );

    // Rodillos de entrada y salida visibles
    b.add_strut(
        [-0.43, -0.28, 0.16],
        [-0.43, 0.28, 0.16],
        0.036,
        6,
        STEEL_LIGHT,
        MAT_CHROME,
    );
    b.add_strut(
        [0.43, -0.28, 0.16],
        [0.43, 0.28, 0.16],
        0.036,
        6,
        STEEL_LIGHT,
        MAT_CHROME,
    );
}

fn build_splitter_gate(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Compuerta metálica pivotante desde `(0,0)` hacia `+X` + brazo indicador superior
    b.add_chamfer_box(
        0.18, 0.0, 0.15, 0.42, 0.19, 0.028, 0.01, CHROME_ROD, MAT_CHROME,
    );
    b.add_strut(
        [0.0, 0.0, 0.67],
        [0.28, 0.0, 0.67],
        0.028,
        4,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    b.ground_grime = true;
}

// ============================================================================
// 6. SILO INDUSTRIAL Y RADIOTELESCOPIO ORBITAL (`SiloBase + SiloDish`)
// ============================================================================

fn build_silo_base(b: &mut MeshBuilder) {
    // 1) Base octogonal pesada de hormigón y acero + 4 bocas de admisión con capó biselado en N/S/E/W
    b.add_cyl_z(
        0.0,
        0.0,
        0.0,
        0.18,
        0.49,
        0.46,
        8,
        true,
        CONCRETE_DARK,
        MAT_ROCK,
    );
    for &(rx, ry, hx, hy) in &[
        (0.42, 0.0, 0.095, 0.22),
        (-0.42, 0.0, 0.095, 0.22),
        (0.0, 0.42, 0.22, 0.095),
        (0.0, -0.42, 0.22, 0.095),
    ] {
        b.add_chamfer_box(rx, ry, 0.06, 0.26, hx, hy, 0.016, IRON_DARK, MAT_IRON);
        b.add_box(
            rx - hx * 0.82,
            ry - hy * 0.82,
            0.25,
            rx + hx * 0.82,
            ry + hy * 0.82,
            0.285,
            OCHRE_PAINT,
            MAT_PAINT,
        );
    }

    // 2) Tambor cilíndrico de acero (`z = 0.18..0.94`) con 4 aros tensores + 8 montantes verticales exteriores
    b.add_cyl_z(
        0.0, 0.0, 0.18, 0.94, 0.34, 0.34, 20, true, STEEL_MID, MAT_STEEL,
    );
    for &rz in &[0.34f32, 0.54f32, 0.74f32, 0.89f32] {
        b.add_cyl_z(
            0.0,
            0.0,
            rz,
            rz + 0.032,
            0.360,
            0.360,
            20,
            true,
            IRON_DARK,
            MAT_IRON,
        );
    }
    for i in 0..8 {
        let a = (i as f32 / 8.0) * TAU + PI * 0.125;
        b.add_strut(
            [a.cos() * 0.352, a.sin() * 0.352, 0.18],
            [a.cos() * 0.352, a.sin() * 0.352, 0.91],
            0.016,
            4,
            IRON_DARK,
            MAT_IRON,
        );
    }

    // Pasarela anular superior + barandilla perimetral continua + escalerilla con aros guardahombres
    b.add_cyl_z(
        0.0, 0.0, 0.91, 0.95, 0.42, 0.42, 20, true, IRON_DARK, MAT_IRON,
    );
    for i in 0..8 {
        let a0 = (i as f32 / 8.0) * TAU;
        let a1 = ((i + 1) as f32 / 8.0) * TAU;
        let p0 = [a0.cos() * 0.40, a0.sin() * 0.40, 1.09];
        let p1 = [a1.cos() * 0.40, a1.sin() * 0.40, 1.09];
        b.add_strut([p0[0], p0[1], 0.95], p0, 0.013, 4, OCHRE_PAINT, MAT_PAINT);
        b.add_strut(p0, p1, 0.013, 4, OCHRE_PAINT, MAT_PAINT);
    }
    for i in 0..6 {
        let lz = 0.22 + i as f32 * 0.11;
        b.add_box(
            -0.07,
            0.35,
            lz,
            0.07,
            0.395,
            lz + 0.02,
            STEEL_LIGHT,
            MAT_STEEL,
        );
    }
    // Mirilla vertical oscura para barras dinámicas individuales de nivel de inventario (`0..4`)
    b.add_box(
        -0.078,
        0.33,
        0.26,
        0.078,
        0.378,
        0.85,
        CHARRED_BLACK,
        MAT_IRON,
    );

    // 3) Torreta abierta en celosía que sostiene el cardán de la antena orbital
    for i in 0..4 {
        let a = (i as f32 / 4.0) * TAU + PI * 0.25;
        b.add_strut(
            [a.cos() * 0.16, a.sin() * 0.16, 0.94],
            [a.cos() * 0.065, a.sin() * 0.065, 1.25],
            0.019,
            4,
            STEEL_LIGHT,
            MAT_STEEL,
        );
    }
}

fn build_silo_dish(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Antena parabólica facetada estilo NASA Deep Space Network inclinada hacia el cielo
    let tilt = 0.62f32; // ~35°
    let rot_dish = |x: f32, y: f32, z: f32| -> [f32; 3] {
        let (s, c) = tilt.sin_cos();
        [x * c - z * s, y, x * s + z * c]
    };

    let segs = 10usize;
    let r_in = 0.05f32;
    let r_out = 0.34f32;
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * TAU;
        let p_in0 = rot_dish(a0.cos() * r_in, a0.sin() * r_in, 0.015);
        let p_in1 = rot_dish(a1.cos() * r_in, a1.sin() * r_in, 0.015);
        let p_out1 = rot_dish(a1.cos() * r_out, a1.sin() * r_out, 0.135);
        let p_out0 = rot_dish(a0.cos() * r_out, a0.sin() * r_out, 0.135);

        let b_in0 = rot_dish(a0.cos() * r_in, a0.sin() * r_in, -0.012);
        let b_in1 = rot_dish(a1.cos() * r_in, a1.sin() * r_in, -0.012);
        let b_out1 = rot_dish(a1.cos() * r_out, a1.sin() * r_out, 0.108);
        let b_out0 = rot_dish(a0.cos() * r_out, a0.sin() * r_out, 0.108);

        // Cara reflectora cóncava blanco-hueso mate + dorso estructural separado sin Z-fighting
        b.quad(p_in0, p_out0, p_out1, p_in1, AERO_BONE, MAT_PAINT);
        b.quad(b_in1, b_out1, b_out0, b_in0, STEEL_MID, MAT_IRON);
        b.quad(b_out0, b_out1, p_out1, p_out0, OCHRE_PAINT, MAT_PAINT);
        // Costilla radial trasera
        b.add_strut(
            rot_dish(0.0, 0.0, -0.045),
            b_out0,
            0.014,
            4,
            IRON_DARK,
            MAT_IRON,
        );
    }
    // Trípode focal + receptor de cobre/latón
    let focus = rot_dish(0.0, 0.0, 0.27);
    for i in 0..3 {
        let a = (i as f32 / 3.0) * TAU;
        let base = rot_dish(a.cos() * 0.28, a.sin() * 0.28, 0.10);
        b.add_strut(base, focus, 0.012, 4, STEEL_LIGHT, MAT_STEEL);
    }
    b.add_strut(
        rot_dish(0.0, 0.0, 0.22),
        rot_dish(0.0, 0.0, 0.30),
        0.036,
        6,
        AGED_COPPER,
        MAT_COPPER,
    );
    b.ground_grime = true;
}

// ============================================================================
// 7. ÍTEMS 3D SOBRE CINTAS Y CÁPSULA ESTRELLADA `EV-07`
// ============================================================================

fn build_item_ore(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Montículo irregular de mena bruta de hierro/magnetita con ganga de hematita oxidada
    // (100% mineral facetado sobre la cinta, cero conos lisos artificiales)
    let slag_base = [0.048, 0.050, 0.058];
    let rust_rock = [0.220, 0.095, 0.042];
    let mag_dark = [0.082, 0.120, 0.175];
    let iron_glint = [0.280, 0.370, 0.480];

    b.add_rock_polyhedron(0.0, 0.0, 0.0, 0.21, 0.19, 0.085, 901, slag_base, MAT_ROCK);
    b.add_rock_polyhedron(
        -0.07, -0.05, 0.015, 0.12, 0.11, 0.105, 902, rust_rock, MAT_ROCK,
    );
    b.add_rock_polyhedron(
        0.08, 0.05, 0.015, 0.11, 0.10, 0.098, 903, mag_dark, MAT_IRON,
    );
    b.add_mineral_crystal(
        -0.03, 0.02, 0.03, -0.22, 0.18, 0.94, 0.078, 0.155, 5, 0.4, mag_dark, iron_glint, MAT_STEEL,
    );
    b.add_mineral_crystal(
        0.06, -0.04, 0.03, 0.35, -0.20, 0.90, 0.070, 0.140, 6, 1.8, mag_dark, iron_glint,
        MAT_CHROME,
    );
    b.add_mineral_crystal(
        0.01,
        0.07,
        0.02,
        0.10,
        0.42,
        0.86,
        0.062,
        0.118,
        5,
        2.5,
        rust_rock,
        [0.34, 0.15, 0.06],
        MAT_ROCK,
    );
    b.ground_grime = true;
}

fn build_item_ingot(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Estiba de 3 lingotes/placas de acero cepillado brillante de alto contraste sobre la cinta oscura
    let bright_steel = [0.74, 0.78, 0.84];
    b.add_box(-0.22, -0.19, 0.0, 0.22, 0.19, 0.024, OCHRE_PAINT, MAT_PAINT);
    for &sy in &[-0.095f32, 0.095f32] {
        b.add_frustum_box(
            0.0,
            sy,
            0.024,
            0.098,
            0.22,
            0.086,
            0.185,
            0.066,
            bright_steel,
            MAT_CHROME,
        );
    }
    b.add_frustum_box(
        0.0,
        0.0,
        0.098,
        0.176,
        0.20,
        0.115,
        0.165,
        0.088,
        bright_steel,
        MAT_CHROME,
    );
    // Doble fleje cobrizo sujetando la estiba
    for &sx in &[-0.085f32, 0.085f32] {
        b.add_box(
            sx - 0.020,
            -0.192,
            0.01,
            sx + 0.020,
            0.192,
            0.182,
            BRASS_WARM,
            MAT_COPPER,
        );
    }
    b.ground_grime = true;
}

fn build_escape_pod(b: &mut MeshBuilder) {
    // Cápsula de reentrada tipo Apollo/Soyuz industrial `EV-07` clavada en cráter rocoso
    // Cráter basáltico levantado alrededor de la proa
    let segs = 10usize;
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * TAU;
        let r0 = 0.72f32;
        let r1 = 1.15f32;
        b.quad(
            [a0.cos() * r0 + 0.15, a0.sin() * r0, 0.22],
            [a0.cos() * r1 + 0.15, a0.sin() * r1, -0.04],
            [a1.cos() * r1 + 0.15, a1.sin() * r1, -0.04],
            [a1.cos() * r0 + 0.15, a1.sin() * r0, 0.22],
            CHARRED_BLACK,
            MAT_ROCK,
        );
    }

    // Eje inclinado 26° proa abajo hacia el Este-Sureste
    let pitch = 0.45f32;
    let yaw = 0.25f32;
    let xform = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
        let (sp, cp) = pitch.sin_cos();
        let px = lx * cp + lz * sp;
        let pz = -lx * sp + lz * cp + 0.46;
        let (sy, cy) = yaw.sin_cos();
        [px * cy - ly * sy, px * sy + ly * cy, pz]
    };

    // Fuselaje cónico-octogonal de 3 anillos: escudo térmico quemado + sección tripulación hueso/ocre + morro
    let rings = [
        (-0.82f32, 0.62f32),
        (-0.55f32, 0.64f32),
        (0.15f32, 0.44f32),
        (0.68f32, 0.22f32),
    ];
    let oct = 8usize;
    for r_idx in 0..3 {
        let (x0, rad0) = rings[r_idx];
        let (x1, rad1) = rings[r_idx + 1];
        for i in 0..oct {
            let a0 = (i as f32 / oct as f32) * TAU;
            let a1 = ((i + 1) as f32 / oct as f32) * TAU;
            let p00 = xform(x0, a0.cos() * rad0, a0.sin() * rad0);
            let p10 = xform(x1, a0.cos() * rad1, a0.sin() * rad1);
            let p11 = xform(x1, a1.cos() * rad1, a1.sin() * rad1);
            let p01 = xform(x0, a1.cos() * rad0, a1.sin() * rad0);

            let col = if r_idx == 0 || a0.sin() < -0.35 {
                CHARRED_BLACK
            } else if r_idx == 1 && (i == 1 || i == 2 || i == 5 || i == 6) {
                OCHRE_PAINT
            } else {
                AERO_BONE
            };
            b.quad(p00, p10, p11, p01, col, MAT_PAINT);
        }
    }
    // Tapa trasera con 3 toberas quemadas de frenado orbital + aletas aerofreno desplegadas
    for i in 0..oct {
        let a0 = (i as f32 / oct as f32) * TAU;
        let a1 = ((i + 1) as f32 / oct as f32) * TAU;
        b.tri(
            xform(-0.84, 0.0, 0.0),
            xform(-0.82, a1.cos() * 0.62, a1.sin() * 0.62),
            xform(-0.82, a0.cos() * 0.62, a0.sin() * 0.62),
            IRON_DARK,
            MAT_IRON,
        );
    }
    for i in 0..3 {
        let a = (i as f32 / 3.0) * TAU;
        b.add_strut(
            xform(-0.78, a.cos() * 0.28, a.sin() * 0.28),
            xform(-1.02, a.cos() * 0.34, a.sin() * 0.34),
            0.13,
            6,
            CHARRED_BLACK,
            MAT_IRON,
        );
    }
    // Aletas estabilizadoras abiertas + antena doblada + baliza SOS cálida
    b.add_strut(
        xform(-0.62, 0.52, 0.22),
        xform(-0.92, 0.88, 0.42),
        0.055,
        4,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    b.add_strut(
        xform(-0.62, -0.52, 0.22),
        xform(-0.92, -0.88, 0.42),
        0.055,
        4,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    b.add_strut(
        xform(-0.20, -0.18, 0.52),
        xform(-0.34, -0.28, 0.96),
        0.018,
        4,
        STEEL_LIGHT,
        MAT_STEEL,
    );
    b.add_chamfer_box(
        -0.14,
        0.06,
        0.86,
        0.98,
        0.075,
        0.075,
        0.02,
        EMIT_TUNGSTEN,
        MAT_EMISSIVE,
    );
}

// ============================================================================
// 8. INGENIERO PIONERO HUMANO ARTICULADO (`TorsoHead + Leg + ArmL + ArmR`)
// ============================================================================

fn build_eng_torso_head(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Origen local `(0, 0, 0)` en la cintura (`z_world ≈ 0.44` celdas):
    // 1) Cinturón de cuero marrón con hebilla de latón y cartucheras laterales
    b.add_chamfer_box(
        0.0,
        0.0,
        -0.04,
        0.05,
        0.125,
        0.165,
        0.015,
        LEATHER_DARK,
        MAT_LEATHER,
    );
    b.add_box(
        0.115, -0.035, -0.025, 0.138, 0.035, 0.035, BRASS_WARM, MAT_COPPER,
    );
    b.add_chamfer_box(
        0.0,
        0.175,
        -0.05,
        0.04,
        0.065,
        0.040,
        0.01,
        LEATHER_DARK,
        MAT_LEATHER,
    );

    // 2) Chaqueta de ingeniero en lona color arena/caqui sobre camisa térmica carbón + cuello abierto
    b.add_frustum_box(
        0.0,
        0.0,
        0.04,
        0.34,
        0.118,
        0.158,
        0.132,
        0.192,
        JACKET_CANVAS,
        MAT_FABRIC,
    );
    // Pechera interior de camisa oscura visible en el frente (`+X`)
    b.add_box(
        0.115, -0.055, 0.10, 0.136, 0.055, 0.34, SHIRT_DARK, MAT_FABRIC,
    );
    // Solapas del cuello de la chaqueta
    b.add_box(
        -0.08,
        -0.13,
        0.33,
        0.09,
        0.13,
        0.375,
        LEATHER_DARK,
        MAT_LEATHER,
    );

    // 3) Mochila de campaña de lona verde oliva (¡NO tanques robóticos!) con rollo de planos y llave inglesa
    b.add_chamfer_box(
        -0.185, 0.0, 0.06, 0.33, 0.075, 0.135, 0.022, PACK_OLIVE, MAT_FABRIC,
    );
    // Solapa superior de cuero y correas sobre los hombros
    b.add_chamfer_box(
        -0.185,
        0.0,
        0.28,
        0.345,
        0.080,
        0.140,
        0.02,
        LEATHER_DARK,
        MAT_LEATHER,
    );
    for &sy in &[-0.095f32, 0.095f32] {
        b.add_box(
            -0.13,
            sy - 0.022,
            0.08,
            0.135,
            sy + 0.022,
            0.355,
            LEATHER_DARK,
            MAT_LEATHER,
        );
    }
    // Tubo enrollado de planos blancos atado arriba de la mochila
    b.add_strut(
        [-0.20, -0.16, 0.365],
        [-0.20, 0.16, 0.365],
        0.036,
        8,
        AERO_BONE,
        MAT_FABRIC,
    );

    // 4) Cuello humano + Rostro humano esculpido (mandíbula, nariz, orejas, cabello castaño oscuro)
    b.add_cyl_z(
        0.01, 0.0, 0.34, 0.41, 0.058, 0.054, 8, true, SKIN_HUMAN, MAT_FABRIC,
    );
    // Cráneo / rostro con facetas suaves humanas
    b.add_chamfer_box(
        0.02, 0.0, 0.40, 0.58, 0.098, 0.092, 0.032, SKIN_HUMAN, MAT_FABRIC,
    );
    // Puente de la nariz humano hacia `+X` y orejas laterales
    b.add_chamfer_box(
        0.118, 0.0, 0.455, 0.515, 0.024, 0.020, 0.008, SKIN_HUMAN, MAT_FABRIC,
    );
    for &ey in &[-0.096f32, 0.096f32] {
        b.add_box(
            0.0,
            ey - 0.012,
            0.45,
            0.035,
            ey + 0.012,
            0.51,
            SKIN_HUMAN,
            MAT_FABRIC,
        );
    }
    // Cabello castaño oscuro asomando en la nuca, patillas y cejas (cero aspecto robot!)
    b.add_chamfer_box(
        -0.025, 0.0, 0.42, 0.57, 0.088, 0.098, 0.02, HAIR_DARK, MAT_FABRIC,
    );
    b.add_box(
        0.112, -0.062, 0.518, 0.124, -0.020, 0.532, HAIR_DARK, MAT_FABRIC,
    );
    b.add_box(
        0.112, 0.020, 0.518, 0.124, 0.062, 0.532, HAIR_DARK, MAT_FABRIC,
    );
    // Ojos oscuros expresivos
    b.add_box(
        0.114,
        -0.050,
        0.492,
        0.123,
        -0.026,
        0.512,
        CHARRED_BLACK,
        MAT_ROCK,
    );
    b.add_box(
        0.114,
        0.026,
        0.492,
        0.123,
        0.050,
        0.512,
        CHARRED_BLACK,
        MAT_ROCK,
    );

    // 5) Casco amarillo clásico de Ingeniero de Obra/Campo con visera frontal, cresta y gafas protectoras!
    // Ala/visera del casco proyectándose sobre la frente (`+X`)
    b.add_chamfer_box(
        0.035,
        0.0,
        0.545,
        0.572,
        0.145,
        0.122,
        0.025,
        HARDHAT_YEL,
        MAT_PAINT,
    );
    // Copa redondeada del casco + nervadura central anti-impacto
    b.add_frustum_box(
        0.01,
        0.0,
        0.565,
        0.665,
        0.122,
        0.112,
        0.082,
        0.075,
        HARDHAT_YEL,
        MAT_PAINT,
    );
    b.add_chamfer_box(
        0.01,
        0.0,
        0.655,
        0.688,
        0.095,
        0.026,
        0.01,
        HARDHAT_YEL,
        MAT_PAINT,
    );

    // Gafas de ingeniero descansando sobre la frente del casco + correa elástica oscura + pequeña linterna
    b.add_box(
        -0.115,
        -0.118,
        0.568,
        0.128,
        0.118,
        0.595,
        LEATHER_DARK,
        MAT_LEATHER,
    );
    for &gy in &[-0.048f32, 0.048f32] {
        b.add_chamfer_box(
            0.122, gy, 0.565, 0.612, 0.022, 0.038, 0.008, BRASS_WARM, MAT_COPPER,
        );
        b.add_box(
            0.138,
            gy - 0.028,
            0.572,
            0.148,
            gy + 0.028,
            0.605,
            GOGGLE_LENS,
            MAT_CHROME,
        );
    }
    b.add_box(
        0.095,
        -0.025,
        0.665,
        0.135,
        0.025,
        0.700,
        EMIT_TUNGSTEN,
        MAT_EMISSIVE,
    );
    b.ground_grime = true;
}

/// Pierna articulada desde el pivote de cadera `(0, 0, 0)` hacia la suela en `z = -0.44`.
fn build_eng_leg(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Muslo de pantalón cargo azul pizarra + bolsillo lateral
    b.add_frustum_box(
        0.0,
        0.0,
        -0.22,
        0.02,
        0.064,
        0.064,
        0.074,
        0.074,
        PANTS_CARGO,
        MAT_FABRIC,
    );
    // Rodillera de cuero marrón + pantorrilla
    b.add_chamfer_box(
        0.012,
        0.0,
        -0.25,
        -0.18,
        0.068,
        0.068,
        0.015,
        LEATHER_DARK,
        MAT_LEATHER,
    );
    b.add_frustum_box(
        0.0,
        0.0,
        -0.36,
        -0.23,
        0.058,
        0.058,
        0.064,
        0.064,
        PANTS_CARGO,
        MAT_FABRIC,
    );
    // Bota robusta de cuero con puntera reforzada y suela gruesa hacia `+X`
    b.add_chamfer_box(
        0.032,
        0.0,
        -0.44,
        -0.35,
        0.105,
        0.066,
        0.020,
        LEATHER_DARK,
        MAT_LEATHER,
    );
    b.add_box(
        -0.075,
        -0.070,
        -0.45,
        0.140,
        0.070,
        -0.422,
        CHARRED_BLACK,
        MAT_ROCK,
    );
    b.ground_grime = true;
}

/// Brazo izquierdo humano desde el hombro `(0, 0, 0)`: manga arremangada + antebrazo de piel + guante de cuero.
fn build_eng_arm_l(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Manga de chaqueta de lona hasta el codo
    b.add_strut(
        [0.0, 0.0, 0.0],
        [0.06, 0.02, -0.16],
        0.054,
        6,
        JACKET_CANVAS,
        MAT_FABRIC,
    );
    // Doblez de camisa oscura en el codo
    b.add_strut(
        [0.05, 0.02, -0.14],
        [0.08, 0.01, -0.18],
        0.058,
        6,
        SHIRT_DARK,
        MAT_FABRIC,
    );
    // Antebrazo de piel humana descubierto!
    b.add_strut(
        [0.07, 0.01, -0.17],
        [0.18, -0.02, -0.27],
        0.044,
        6,
        SKIN_HUMAN,
        MAT_FABRIC,
    );
    // Guante de cuero de trabajo
    b.add_chamfer_box(
        0.20,
        -0.02,
        -0.31,
        -0.24,
        0.046,
        0.044,
        0.012,
        LEATHER_DARK,
        MAT_LEATHER,
    );
    b.ground_grime = true;
}

/// Brazo derecho humano sosteniendo una soldadora/remachadora compacta de campo (no un rifle láser sci-fi).
fn build_eng_arm_r(b: &mut MeshBuilder) {
    b.ground_grime = false;
    b.add_strut(
        [0.0, 0.0, 0.0],
        [0.08, -0.01, -0.15],
        0.054,
        6,
        JACKET_CANVAS,
        MAT_FABRIC,
    );
    b.add_strut(
        [0.07, -0.01, -0.14],
        [0.10, -0.01, -0.18],
        0.058,
        6,
        SHIRT_DARK,
        MAT_FABRIC,
    );
    b.add_strut(
        [0.09, -0.01, -0.17],
        [0.22, -0.03, -0.24],
        0.044,
        6,
        SKIN_HUMAN,
        MAT_FABRIC,
    );
    b.add_chamfer_box(
        0.24,
        -0.03,
        -0.27,
        -0.20,
        0.046,
        0.044,
        0.012,
        LEATHER_DARK,
        MAT_LEATHER,
    );

    // Herramienta industrial pesada de mano (remachadora/soldadora de arco con bobina de cobre)
    b.add_chamfer_box(
        0.32, -0.03, -0.25, -0.15, 0.11, 0.048, 0.014, IRON_DARK, MAT_IRON,
    );
    b.add_strut(
        [0.38, -0.03, -0.19],
        [0.52, -0.03, -0.19],
        0.038,
        6,
        AGED_COPPER,
        MAT_COPPER,
    );
    b.add_strut(
        [0.50, -0.03, -0.19],
        [0.57, -0.03, -0.19],
        0.022,
        6,
        STEEL_LIGHT,
        MAT_CHROME,
    );
    b.ground_grime = true;
}

/// Tope físico mecánico (`BeltEndStop`) montado al final de cintas sin salida conectada.
fn build_belt_end_stop(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Dos montantes verticales de acero en `x = +0.45, y = ±0.30` + travesaño amortiguador amarillo/negro
    for &sy in &[-0.30f32, 0.30f32] {
        b.add_box(
            0.41,
            sy - 0.045,
            0.08,
            0.49,
            sy + 0.045,
            0.34,
            IRON_DARK,
            MAT_IRON,
        );
    }
    b.add_chamfer_box(
        0.44,
        0.0,
        0.21,
        0.33,
        0.048,
        0.34,
        0.015,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    for &sy in &[-0.18f32, 0.0f32, 0.18f32] {
        b.add_box(
            0.39,
            sy - 0.035,
            0.215,
            0.495,
            sy + 0.035,
            0.325,
            CHARRED_BLACK,
            MAT_ROCK,
        );
    }
    b.ground_grime = true;
}

/// Baliza industrial blindada de estado (`StatusBeacon`): cúpula emisiva coloreada por `aInst2.rgb`
/// (Verde = Operando, Ámbar = En espera, Rojo = Bloqueada/Sin veta) + casquillo de hierro.
fn build_status_beacon(b: &mut MeshBuilder) {
    b.ground_grime = false;
    b.add_cyl_z(
        0.0, 0.0, 0.0, 0.045, 0.085, 0.078, 8, true, IRON_DARK, MAT_IRON,
    );
    b.add_cyl_z(
        0.0,
        0.0,
        0.045,
        0.165,
        0.068,
        0.048,
        8,
        true,
        [1.0, 1.0, 1.0],
        MAT_EMISSIVE,
    );
    b.ground_grime = true;
}

fn build_ghost_box(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Marco esquinero CAD limpio sobre el suelo + volumen esquelético sutil
    let r = 0.024f32;
    let corners = [
        [-0.485, -0.485],
        [0.485, -0.485],
        [0.485, 0.485],
        [-0.485, 0.485],
    ];
    for i in 0..4 {
        let c0 = corners[i];
        let c1 = corners[(i + 1) % 4];
        b.add_strut(
            [c0[0], c0[1], 0.025],
            [c1[0], c1[1], 0.025],
            r,
            4,
            [0.92, 0.95, 0.98],
            MAT_EMISSIVE,
        );
        b.add_strut(
            [c0[0], c0[1], 0.025],
            [c0[0], c0[1], 0.34],
            r * 0.85,
            4,
            [0.92, 0.95, 0.98],
            MAT_EMISSIVE,
        );
    }
    b.ground_grime = true;
}

/// Chevron direccional 3D (`>`) sobre la cubierta para señalar puertos de ENTRADA y SALIDA.
fn build_port_chevron(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let col = [0.95, 0.97, 1.0];
    // Dos brazos en V apuntando con precisión hacia `+X`
    b.add_strut(
        [-0.14, -0.20, 0.055],
        [0.16, 0.0, 0.065],
        0.042,
        4,
        col,
        MAT_EMISSIVE,
    );
    b.add_strut(
        [-0.14, 0.20, 0.055],
        [0.16, 0.0, 0.065],
        0.042,
        4,
        col,
        MAT_EMISSIVE,
    );
    b.ground_grime = true;
}

// ============================================================================
// 9. FASE 2A — LOGÍSTICA HÍBRIDA 3D (`UndergroundHood`, `InserterBase`, `InserterArm`)
// ============================================================================

/// Boca blindada de Cinta Subterránea (`UndergroundHood`):
/// - En `-X` (`-0.50 .. +0.02`): rampa descendente de largueros en C y banda estriada que se hunde bajo cubierta.
/// - En `+X` (`-0.04 .. +0.46`): capota acorazada inclinada con boca oscura de túnel mirando hacia `-X`,
///   costillas de refuerzo en acero fundido, brida pernada y franjas de seguridad ocre/carbón.
fn build_underground_hood(b: &mut MeshBuilder) {
    // 1. Zócalo perimetral apernado + foso oscuro central donde la cinta se sumerge
    b.add_box(-0.48, -0.42, 0.0, 0.48, 0.42, 0.055, IRON_DARK, MAT_IRON);
    b.add_box(
        -0.34,
        -0.28,
        0.056,
        0.36,
        0.28,
        0.072,
        CHARRED_BLACK,
        MAT_ROCK,
    );

    // Cuatro orejetas de anclaje con pernos cromados en las esquinas
    for &sx in &[-0.41f32, 0.41f32] {
        for &sy in &[-0.36f32, 0.36f32] {
            b.add_cyl_z(
                sx,
                sy,
                0.055,
                0.095,
                0.036,
                0.032,
                6,
                true,
                STEEL_LIGHT,
                MAT_CHROME,
            );
        }
    }

    // 2. Rampa de cinta inclinada desde el borde `-X` (`z = 0.20`, nivel exacto de cinta estándar)
    //    bajando hacia el interior del túnel (`x = +0.16, z = 0.05`)
    for &sy in &[-0.31f32, 0.31f32] {
        b.add_strut(
            [-0.50, sy, 0.20],
            [0.14, sy, 0.07],
            0.042,
            4,
            STEEL_MID,
            MAT_STEEL,
        );
        // Pata corta de empalme en la boca `-X`
        b.add_box(
            -0.48,
            sy - 0.035,
            0.04,
            -0.40,
            sy + 0.035,
            0.21,
            IRON_DARK,
            MAT_IRON,
        );
    }
    // Lecho inclinado de tablillas oscuras y listones metálicos en la rampa
    b.add_strut(
        [-0.49, 0.0, 0.185],
        [0.14, 0.0, 0.062],
        0.24,
        4,
        SLAT_BASE,
        MAT_ROCK,
    );
    for i in 0..4 {
        let t = i as f32 / 3.0;
        let rx = -0.44 + t * 0.46;
        let rz = 0.205 - t * 0.105;
        b.add_box(
            rx - 0.024,
            -0.25,
            rz - 0.015,
            rx + 0.024,
            0.25,
            rz + 0.015,
            SLAT_CLEAT,
            MAT_STEEL,
        );
    }

    // 3. Pórtico frontal blindado en `x = -0.05` (pilares laterales + dintel biselado + cortina interior oscura)
    for &sy in &[-0.35f32, 0.35f32] {
        b.add_chamfer_box(
            -0.04, sy, 0.05, 0.62, 0.065, 0.055, 0.014, STEEL_MID, MAT_STEEL,
        );
    }
    // Dintel superior ocre industrial con franjas de precaución sobre la boca del túnel
    b.add_chamfer_box(
        -0.05,
        0.0,
        0.50,
        0.66,
        0.075,
        0.40,
        0.018,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    for &sy in &[-0.22f32, 0.0f32, 0.22f32] {
        b.add_box(
            -0.13,
            sy - 0.042,
            0.515,
            -0.04,
            sy + 0.042,
            0.645,
            CHARRED_BLACK,
            MAT_ROCK,
        );
    }
    // Sombra profunda de la garganta subterránea
    b.add_box(0.02, -0.29, 0.06, 0.12, 0.29, 0.50, CHARRED_BLACK, MAT_ROCK);

    // 4. Capota trasera acorazada inclinada (`x = -0.02 .. +0.46`) con costillas estructurales y respiradero
    b.add_frustum_box(
        0.21,
        0.0,
        0.055,
        0.44,
        0.24,
        0.39,
        0.21,
        0.33,
        OLIVE_HOUSING,
        MAT_PAINT,
    );
    // Techo inclinado desde el dintel (`x = -0.02, z = 0.64`) hasta el contrafuerte trasero (`x = +0.44, z = 0.34`)
    let roof_pts = [(
        [-0.02, -0.37, 0.63],
        [0.44, -0.32, 0.35],
        [0.44, 0.32, 0.35],
        [-0.02, 0.37, 0.63],
    )];
    for &(p0, p1, p2, p3) in &roof_pts {
        b.quad(p0, p1, p2, p3, OCHRE_PAINT, MAT_PAINT);
    }
    // Pared trasera cerrada y 3 nervaduras de acero a lo largo del capó
    b.add_chamfer_box(
        0.41, 0.0, 0.055, 0.36, 0.055, 0.33, 0.015, IRON_DARK, MAT_IRON,
    );
    for &sy in &[-0.26f32, 0.0f32, 0.26f32] {
        b.add_strut(
            [-0.02, sy, 0.645],
            [0.44, sy * 0.86, 0.365],
            0.028,
            4,
            STEEL_LIGHT,
            MAT_STEEL,
        );
    }
}

/// Pedestal fijo 1×1 del Brazo Insertador Robótico (`InserterBase`):
/// Base octogonal empernada con corona dentada, servomotor lateral de cobre y marcas de carga/descarga.
fn build_inserter_base(b: &mut MeshBuilder) {
    // Placa base pesada con orejetas esquineras y pernos
    b.add_chamfer_box(0.0, 0.0, 0.0, 0.065, 0.38, 0.38, 0.025, IRON_DARK, MAT_IRON);
    for &sx in &[-0.30f32, 0.30f32] {
        for &sy in &[-0.30f32, 0.30f32] {
            b.add_cyl_z(
                sx,
                sy,
                0.065,
                0.105,
                0.034,
                0.030,
                6,
                true,
                STEEL_LIGHT,
                MAT_CHROME,
            );
        }
    }

    // Marcadores mecánicos en el zócalo: corchete ámbar en `-X` (toma) y punta acero/verde en `+X` (entrega)
    b.add_box(
        -0.44, -0.16, 0.02, -0.37, 0.16, 0.078, BRASS_WARM, MAT_COPPER,
    );
    b.add_box(0.37, -0.12, 0.02, 0.45, 0.12, 0.082, OCHRE_PAINT, MAT_PAINT);

    // Tambor octogonal fijo + corona dentada de rotación azimutal
    b.add_cyl_z(
        0.0, 0.0, 0.065, 0.19, 0.28, 0.24, 8, true, STEEL_MID, MAT_STEEL,
    );
    b.add_cyl_z(
        0.0, 0.0, 0.19, 0.245, 0.255, 0.255, 12, true, IRON_DARK, MAT_IRON,
    );
    // Carcasa lateral de motor reductor con bobinado de cobre envejecido
    b.add_chamfer_box(
        -0.04,
        0.24,
        0.08,
        0.21,
        0.11,
        0.085,
        0.014,
        AGED_COPPER,
        MAT_COPPER,
    );
    b.add_cyl_z(
        0.0, 0.0, 0.245, 0.285, 0.16, 0.14, 8, true, CHROME_ROD, MAT_CHROME,
    );
}

/// Brazo robótico articulado (`InserterArm`) que gira 180° alrededor de `(0, 0, Z)`:
/// - Contrapeso trasero en `-X` (`x = -0.24`).
/// - Pluma articulada doble (hombro -> codo elevado -> muñeca) proyectándose hacia `+X` hasta `x = +0.76`
///   para alcanzar con precisión el centro de las cintas/máquinas adyacentes sin recortar geometría!
fn build_inserter_arm(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Torreta giratoria central sobre el rodamiento (`z = 0.26 .. 0.42`)
    b.add_cyl_z(
        0.0,
        0.0,
        0.26,
        0.40,
        0.155,
        0.135,
        8,
        true,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    // Contrapeso macizo de fundición detrás de la torreta (`-X`)
    b.add_chamfer_box(
        -0.19, 0.0, 0.29, 0.43, 0.105, 0.135, 0.018, IRON_DARK, MAT_IRON,
    );
    b.add_box(
        -0.295, -0.11, 0.31, -0.26, 0.11, 0.41, BRASS_WARM, MAT_COPPER,
    );

    // Doble larguero de hombro (`(0.0, ±0.075, 0.37)` -> codo elevado `(0.30, ±0.075, 0.64)`)
    for &sy in &[-0.072f32, 0.072f32] {
        b.add_strut(
            [0.0, sy, 0.37],
            [0.30, sy, 0.64],
            0.032,
            4,
            OCHRE_PAINT,
            MAT_PAINT,
        );
    }
    // Cilindro hidráulico cromado bajo la pluma principal
    b.add_strut(
        [-0.04, 0.0, 0.30],
        [0.16, 0.0, 0.47],
        0.030,
        6,
        STEEL_MID,
        MAT_STEEL,
    );
    b.add_strut(
        [0.14, 0.0, 0.45],
        [0.28, 0.0, 0.58],
        0.018,
        6,
        CHROME_ROD,
        MAT_CHROME,
    );

    // Eje transversal del codo en `(0.30, y, 0.64)`
    b.add_strut(
        [0.30, -0.105, 0.64],
        [0.30, 0.105, 0.64],
        0.038,
        8,
        IRON_DARK,
        MAT_IRON,
    );

    // Antebrazo telescópico descendente desde el codo `(0.30, 0, 0.64)` hasta la muñeca `(0.66, 0, 0.36)`
    b.add_strut(
        [0.30, 0.0, 0.64],
        [0.56, 0.0, 0.43],
        0.038,
        6,
        STEEL_LIGHT,
        MAT_STEEL,
    );
    b.add_strut(
        [0.52, 0.0, 0.46],
        [0.68, 0.0, 0.34],
        0.026,
        6,
        CHROME_ROD,
        MAT_CHROME,
    );

    // Cabezal de muñeca + pinza mecánica de 2 mordazas abiertas abrazando `x = 0.76, z = 0.27`
    b.add_chamfer_box(
        0.69, 0.0, 0.29, 0.39, 0.045, 0.095, 0.012, IRON_DARK, MAT_IRON,
    );
    for &sy in &[-0.105f32, 0.105f32] {
        let sgn = if sy < 0.0 { -1.0 } else { 1.0 };
        b.add_strut(
            [0.70, sy, 0.33],
            [0.79, sy * 1.12, 0.27],
            0.020,
            4,
            OCHRE_PAINT,
            MAT_PAINT,
        );
        b.add_strut(
            [0.79, sy * 1.12, 0.27],
            [0.84, sgn * 0.075, 0.24],
            0.017,
            4,
            CHROME_ROD,
            MAT_CHROME,
        );
    }
    b.ground_grime = true;
}

// ============================================================================
// 10. FASE 2B.1 — METALURGIA DEL COBRE, ÍTEMS MULTI-RECURSO Y ENSAMBLADORA CNC
// ============================================================================

/// Veta 3D de Malaquita Oxidada + Cobre Nativo (`CopperVein`):
/// Lecho rocoso con pátina cardenillo/malaquita verde esmeralda y racimo de cristales
/// metálicos cobrizos rojizos que reflejan el sol y el haz de la linterna nocturna.
fn build_copper_vein(b: &mut MeshBuilder) {
    build_geological_vein(
        b,
        811,
        [0.050, 0.047, 0.034],
        [0.24, 0.105, 0.038],
        [0.040, 0.115, 0.076],
        MAT_COPPER,
    );
}

fn build_item_copper_ore(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let slate_base = [0.042, 0.052, 0.054];
    let malachite = [0.052, 0.255, 0.170];
    let verdigris_tip = [0.095, 0.420, 0.280];
    let copper_raw = [0.720, 0.280, 0.100];
    let copper_shine = [0.940, 0.490, 0.200];

    b.add_rock_polyhedron(0.0, 0.0, 0.0, 0.21, 0.19, 0.082, 951, slate_base, MAT_ROCK);
    b.add_rock_polyhedron(
        -0.07, -0.05, 0.015, 0.12, 0.11, 0.105, 952, malachite, MAT_ROCK,
    );
    b.add_rock_polyhedron(
        0.08, 0.05, 0.015, 0.11, 0.10, 0.100, 953, copper_raw, MAT_COPPER,
    );
    b.add_mineral_crystal(
        -0.03,
        0.02,
        0.03,
        -0.20,
        0.16,
        0.94,
        0.078,
        0.158,
        6,
        0.6,
        copper_raw,
        copper_shine,
        MAT_COPPER,
    );
    b.add_mineral_crystal(
        0.06,
        -0.04,
        0.03,
        0.34,
        -0.18,
        0.90,
        0.070,
        0.142,
        5,
        1.9,
        malachite,
        verdigris_tip,
        MAT_ROCK,
    );
    b.add_mineral_crystal(
        0.01,
        0.07,
        0.02,
        0.10,
        0.40,
        0.86,
        0.064,
        0.122,
        6,
        2.7,
        copper_raw,
        copper_shine,
        MAT_COPPER,
    );
    b.ground_grime = true;
}

/// Paquete de 4 láminas anchas biseladas de Cobre Electrolítico Pulido (`ItemCopperPlate`).
fn build_item_copper_plate(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let cu_sheet = [0.80, 0.33, 0.115];
    let cu_top = [0.90, 0.42, 0.165];
    // Cuna inferior de acero oscuro
    b.add_box(-0.22, -0.20, 0.0, 0.22, 0.20, 0.022, IRON_DARK, MAT_IRON);
    // 4 planchas anchas escalonadas (silueta laminar distinta de los 3 lingotes de Fe)
    for i in 0..4 {
        let z0 = 0.022 + i as f32 * 0.036;
        let col = if i == 3 { cu_top } else { cu_sheet };
        let off = if i % 2 == 0 { -0.008 } else { 0.008 };
        b.add_chamfer_box(
            off,
            0.0,
            z0,
            z0 + 0.032,
            0.205,
            0.175,
            0.008,
            col,
            MAT_COPPER,
        );
    }
    // Flejes transversales de acero pavonado
    for &sx in &[-0.095f32, 0.095f32] {
        b.add_box(
            sx - 0.018,
            -0.182,
            0.012,
            sx + 0.018,
            0.182,
            0.172,
            STEEL_MID,
            MAT_STEEL,
        );
    }
    b.ground_grime = true;
}

/// Par de Bobinas Industriales de Alambre de Cobre (`ItemWire`) sobre cuna metálica.
fn build_item_wire(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let cu_coil = [0.84, 0.36, 0.115];
    let flange_col = [0.16, 0.18, 0.21];
    b.add_box(-0.20, -0.18, 0.0, 0.20, 0.18, 0.022, IRON_DARK, MAT_IRON);
    for &sy in &[-0.088f32, 0.088f32] {
        // Brida inferior + núcleo + devanado grueso de cobre + brida superior + eje central cromado
        b.add_cyl_z(
            0.0, sy, 0.022, 0.040, 0.088, 0.088, 8, true, flange_col, MAT_STEEL,
        );
        b.add_cyl_z(
            0.0, sy, 0.040, 0.156, 0.080, 0.080, 10, true, cu_coil, MAT_COPPER,
        );
        b.add_cyl_z(
            0.0, sy, 0.156, 0.174, 0.088, 0.088, 8, true, flange_col, MAT_STEEL,
        );
        b.add_cyl_z(
            0.0, sy, 0.020, 0.184, 0.026, 0.026, 6, true, CHROME_ROD, MAT_CHROME,
        );
    }
    b.ground_grime = true;
}

/// Engranaje Mecanizado de Precisión de 8 dientes reales (`ItemGear`) acostado sobre la cinta.
fn build_item_gear(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let gear_steel = [0.56, 0.61, 0.67];
    let hub_dark = [0.14, 0.16, 0.19];
    // Corona principal + rebaje central + cubo + 8 dientes radiales tallados
    b.add_cyl_z(
        0.0, 0.0, 0.015, 0.105, 0.155, 0.155, 12, true, gear_steel, MAT_CHROME,
    );
    b.add_cyl_z(
        0.0, 0.0, 0.012, 0.112, 0.095, 0.095, 10, true, hub_dark, MAT_IRON,
    );
    b.add_cyl_z(
        0.0, 0.0, 0.010, 0.126, 0.056, 0.056, 8, true, CHROME_ROD, MAT_CHROME,
    );
    b.add_cyl_z(
        0.0,
        0.0,
        0.008,
        0.130,
        0.024,
        0.024,
        6,
        true,
        CHARRED_BLACK,
        MAT_ROCK,
    );
    let teeth = 8usize;
    for i in 0..teeth {
        let a = (i as f32 / teeth as f32) * TAU;
        let p0 = [a.cos() * 0.135, a.sin() * 0.135, 0.060];
        let p1 = [a.cos() * 0.215, a.sin() * 0.215, 0.060];
        b.add_strut(p0, p1, 0.040, 4, gear_steel, MAT_CHROME);
    }
    b.ground_grime = true;
}

/// Módulo de Telemetría Mk.1 (`ItemCircuit`): PCB verde esmeralda con pistas de cobre/oro, chip IC negro y LED cian.
fn build_item_circuit(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let pcb_green = [0.038, 0.245, 0.145];
    let gold_pin = [0.82, 0.58, 0.16];
    // Placa base FR-4 biselada con borde conector dorado en `+X`
    b.add_chamfer_box(
        0.0, 0.0, 0.012, 0.052, 0.205, 0.165, 0.010, pcb_green, MAT_PAINT,
    );
    b.add_box(
        0.165, -0.135, 0.014, 0.208, 0.135, 0.055, gold_pin, MAT_COPPER,
    );
    // Pistas de cobre sobre la placa
    for &sy in &[-0.095f32, 0.0f32, 0.095f32] {
        b.add_box(
            -0.16,
            sy - 0.012,
            0.048,
            0.17,
            sy + 0.012,
            0.058,
            AGED_COPPER,
            MAT_COPPER,
        );
    }
    // Microprocesador central de silicio negro + patas metálicas
    b.add_chamfer_box(
        -0.02,
        0.0,
        0.050,
        0.105,
        0.088,
        0.078,
        0.010,
        CHARRED_BLACK,
        MAT_ROCK,
    );
    // 2 condensadores electrolíticos de cobre/latón + LED cian de telemetría
    b.add_cyl_z(
        -0.145, -0.085, 0.050, 0.128, 0.032, 0.030, 6, true, BRASS_WARM, MAT_COPPER,
    );
    b.add_cyl_z(
        -0.145,
        0.085,
        0.050,
        0.128,
        0.032,
        0.030,
        6,
        true,
        STEEL_LIGHT,
        MAT_CHROME,
    );
    b.add_box(
        0.10,
        0.085,
        0.050,
        0.145,
        0.125,
        0.092,
        [0.22, 0.95, 1.00],
        MAT_EMISSIVE,
    );
    b.ground_grime = true;
}

/// Ensambladora Industrial Mk.1 (`2×2`, `AssemblerBody`):
/// Celda CNC de pórtico abierto (`[-0.95..+0.95] × [-0.95..+0.95]`) en azul petróleo industrial y acero,
/// con 2 tolvas traseras (`-X`), 2 bocas frontales (`+X`), guías lineales cromadas X-Y y mesa iluminada.
/// Silueta 100% inconfundible respecto al alto horno refractario de doble chimenea (`SmelterHall`).
fn build_assembler_body(b: &mut MeshBuilder) {
    let petrol_teal = [0.068, 0.185, 0.235];
    let petrol_light = [0.110, 0.275, 0.340];

    // 1. Plataforma estructural 2×2 con parachoques esquineros amarillo/carbón
    b.add_chamfer_box(
        0.0,
        0.0,
        0.0,
        0.12,
        0.95,
        0.95,
        0.035,
        CONCRETE_DARK,
        MAT_ROCK,
    );
    b.add_chamfer_box(0.0, 0.0, 0.12, 0.22, 0.88, 0.88, 0.025, IRON_DARK, MAT_IRON);
    for &sx in &[-0.86f32, 0.86f32] {
        for &sy in &[-0.86f32, 0.86f32] {
            b.add_chamfer_box(
                sx,
                sy,
                0.02,
                0.24,
                0.095,
                0.095,
                0.018,
                OCHRE_PAINT,
                MAT_PAINT,
            );
        }
    }

    // 2. Dos puertos traseros de admisión (`x = -0.90, y = ±0.50`) + dos bocas frontales (`x = +0.90, y = ±0.50`)
    for &py in &[-0.50f32, 0.50f32] {
        // Admisión trasera con marco ámbar/latón
        b.add_chamfer_box(
            -0.88, py, 0.08, 0.36, 0.10, 0.24, 0.016, IRON_DARK, MAT_IRON,
        );
        b.add_box(
            -0.97,
            py - 0.19,
            0.33,
            -0.80,
            py + 0.19,
            0.39,
            BRASS_WARM,
            MAT_COPPER,
        );
        b.add_box(
            -0.96,
            py - 0.16,
            0.12,
            -0.82,
            py + 0.16,
            0.32,
            CHARRED_BLACK,
            MAT_ROCK,
        );

        // Salida frontal con capota azul petróleo y rodillo de descarga
        b.add_chamfer_box(
            0.88, py, 0.08, 0.36, 0.10, 0.24, 0.016, STEEL_MID, MAT_STEEL,
        );
        b.add_box(
            0.80,
            py - 0.19,
            0.33,
            0.97,
            py + 0.19,
            0.39,
            petrol_light,
            MAT_PAINT,
        );
        b.add_strut(
            [0.92, py - 0.16, 0.19],
            [0.92, py + 0.16, 0.19],
            0.032,
            6,
            CHROME_ROD,
            MAT_CHROME,
        );
    }

    // 3. Mesa central mecanizada CNC con ranuras en T y mordazas de sujeción (`z = 0.22..0.34`)
    b.add_chamfer_box(
        0.0, 0.0, 0.22, 0.32, 0.56, 0.56, 0.020, STEEL_MID, MAT_STEEL,
    );
    for &ty in &[-0.32f32, 0.0f32, 0.32f32] {
        b.add_box(
            -0.50,
            ty - 0.025,
            0.305,
            0.50,
            ty + 0.025,
            0.330,
            CHARRED_BLACK,
            MAT_IRON,
        );
    }
    b.add_chamfer_box(0.0, 0.0, 0.32, 0.37, 0.28, 0.28, 0.015, IRON_DARK, MAT_IRON);

    // 4. Armarios laterales de servocontrol (`y = ±0.74`) en azul petróleo con embarrados de cobre vistos
    for &sy in &[-0.74f32, 0.74f32] {
        b.add_chamfer_box(
            -0.08,
            sy,
            0.22,
            0.84,
            0.62,
            0.14,
            0.025,
            petrol_teal,
            MAT_PAINT,
        );
        // Embarrados verticales de cobre electrolítico y disipadores
        for &bx in &[-0.42f32, -0.22f32, 0.28f32] {
            b.add_box(
                bx - 0.028,
                sy - 0.155,
                0.30,
                bx + 0.028,
                sy + 0.155,
                0.76,
                AGED_COPPER,
                MAT_COPPER,
            );
        }
        // Tira luminosa fría de trabajo apuntando hacia la mesa CNC
        let inner_y = if sy < 0.0 { sy + 0.145 } else { sy - 0.145 };
        b.add_box(
            -0.46,
            inner_y - 0.015,
            0.72,
            0.42,
            inner_y + 0.015,
            0.77,
            [0.55, 0.90, 1.00],
            MAT_EMISSIVE,
        );
    }

    // 5. Cuatro columnas I-Beam esquineras + Pórtico aéreo CNC (`z = 0.84..1.12`) con rieles cromados
    for &cx in &[-0.72f32, 0.72f32] {
        for &cy in &[-0.72f32, 0.72f32] {
            b.add_ibeam_z(cx, cy, 0.22, 1.06, 0.14, 0.14, 0.032, STEEL_MID, MAT_STEEL);
        }
    }
    // Largueros longitudinales superiores (`y = ±0.72`, a lo largo de `X`) con guías lineales cromadas
    for &ry in &[-0.72f32, 0.72f32] {
        b.add_chamfer_box(
            0.0,
            ry,
            0.96,
            1.12,
            0.84,
            0.085,
            0.018,
            petrol_light,
            MAT_PAINT,
        );
        b.add_strut(
            [-0.78, ry, 1.135],
            [0.78, ry, 1.135],
            0.026,
            6,
            CHROME_ROD,
            MAT_CHROME,
        );
    }
    // Travesaños delantero y trasero con cadena portacables industrial
    for &rx in &[-0.72f32, 0.72f32] {
        b.add_chamfer_box(rx, 0.0, 0.94, 1.08, 0.075, 0.78, 0.016, IRON_DARK, MAT_IRON);
    }
    // Torreta de estado sobre la esquina delantera del pórtico
    b.add_cyl_z(
        0.72, -0.72, 1.12, 1.24, 0.095, 0.085, 8, true, IRON_DARK, MAT_IRON,
    );
}

/// Puente móvil X-Y y Cabezal Robótico de Precisión (`AssemblerWelder`) que se desliza sobre el pórtico CNC:
/// - Puente transversal apoyado en `y = ±0.72, z = 1.14`
/// - Carro portaherramientas con husillo vertical Z, bobinas de cobre y punta de plasma/soldadura cian-blanca.
fn build_assembler_welder(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Puente transversal X sobre los rieles cromados (`y = -0.74 .. +0.74`)
    b.add_chamfer_box(
        0.0,
        0.0,
        1.12,
        1.22,
        0.095,
        0.78,
        0.016,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    for &sy in &[-0.72f32, 0.72f32] {
        b.add_chamfer_box(
            0.0, sy, 1.09, 1.24, 0.135, 0.095, 0.014, IRON_DARK, MAT_IRON,
        );
    }
    // Doble husillo roscado cromado a lo largo del puente
    b.add_strut(
        [0.0, -0.68, 1.235],
        [0.0, 0.68, 1.235],
        0.020,
        6,
        CHROME_ROD,
        MAT_CHROME,
    );

    // Carro central de precisión + cilindro Z descendente hacia la pieza (`z = 0.52 .. 1.28`)
    b.add_chamfer_box(
        0.0, 0.0, 0.96, 1.30, 0.145, 0.155, 0.020, STEEL_MID, MAT_STEEL,
    );
    b.add_cyl_z(
        0.0,
        0.0,
        0.66,
        0.96,
        0.078,
        0.092,
        8,
        true,
        AGED_COPPER,
        MAT_COPPER,
    );
    b.add_cyl_z(
        0.0, 0.0, 0.48, 0.68, 0.042, 0.056, 8, true, CHROME_ROD, MAT_CHROME,
    );
    // Boquilla de plasma/inducción incandescente cian-blanca
    b.add_cyl_z(
        0.0,
        0.0,
        0.40,
        0.49,
        0.032,
        0.018,
        6,
        true,
        [0.42, 0.94, 1.00],
        MAT_EMISSIVE,
    );
    b.ground_grime = true;
}

/// Laboratorio Modular de Calibración `2×2` (`LabBody`):
/// Chasis octogonal blanco aeroespacial / titanio FICSIT con 4 bocas perimetrales de admisión,
/// bobinas criogénicas de cobre y galería superior abierta de observación.
fn build_lab_body(b: &mut MeshBuilder) {
    let lab_white = [0.56, 0.59, 0.63];
    let lab_cyan_trim = [0.08, 0.34, 0.42];

    // 1. Zócalo pesado 2×2 con parachoques cian/acero
    b.add_chamfer_box(
        0.0,
        0.0,
        0.0,
        0.14,
        0.94,
        0.94,
        0.035,
        CONCRETE_DARK,
        MAT_ROCK,
    );
    b.add_chamfer_box(0.0, 0.0, 0.14, 0.26, 0.86, 0.86, 0.030, IRON_DARK, MAT_IRON);
    for &sx in &[-0.84f32, 0.84f32] {
        for &sy in &[-0.84f32, 0.84f32] {
            b.add_chamfer_box(
                sx,
                sy,
                0.02,
                0.28,
                0.10,
                0.10,
                0.020,
                lab_cyan_trim,
                MAT_PAINT,
            );
        }
    }

    // 2. Bocas de admisión en las 4 caras (permiten cintas directas y encadenado Lab-a-Lab con Brazos 3D)
    for &ofs in &[-0.46f32, 0.46f32] {
        // Oeste / Este
        for &sx in &[-0.88f32, 0.88f32] {
            b.add_chamfer_box(sx, ofs, 0.08, 0.36, 0.09, 0.20, 0.015, STEEL_MID, MAT_STEEL);
            b.add_box(
                sx - 0.06,
                ofs - 0.14,
                0.12,
                sx + 0.06,
                ofs + 0.14,
                0.30,
                CHARRED_BLACK,
                MAT_ROCK,
            );
        }
        // Norte / Sur
        for &sy in &[-0.88f32, 0.88f32] {
            b.add_chamfer_box(ofs, sy, 0.08, 0.36, 0.20, 0.09, 0.015, STEEL_MID, MAT_STEEL);
            b.add_box(
                ofs - 0.14,
                sy - 0.06,
                0.12,
                ofs + 0.14,
                sy + 0.06,
                0.30,
                CHARRED_BLACK,
                MAT_ROCK,
            );
        }
    }

    // 3. Cuerpo limpio octogonal blanco aeroespacial (`z = 0.26 .. 0.68`) + tanques criogénicos esquineros
    b.add_cyl_z(
        0.0, 0.0, 0.26, 0.68, 0.78, 0.72, 8, true, lab_white, MAT_PAINT,
    );
    b.add_cyl_z(
        0.0,
        0.0,
        0.68,
        0.76,
        0.73,
        0.66,
        8,
        true,
        lab_cyan_trim,
        MAT_PAINT,
    );
    for &cx in &[-0.64f32, 0.64f32] {
        for &cy in &[-0.64f32, 0.64f32] {
            b.add_cyl_z(
                cx,
                cy,
                0.26,
                0.78,
                0.13,
                0.11,
                8,
                true,
                AGED_COPPER,
                MAT_COPPER,
            );
            b.add_cyl_z(
                cx, cy, 0.78, 0.86, 0.09, 0.08, 8, true, CHROME_ROD, MAT_CHROME,
            );
        }
    }

    // 4. Jaula analítica octogonal abierta (`z = 0.76 .. 1.34`) con 8 montantes inclinados y corona superior
    b.add_cyl_z(
        0.0, 0.0, 0.74, 0.80, 0.52, 0.50, 8, true, IRON_DARK, MAT_IRON,
    );
    for i in 0..8 {
        let ang = (i as f32 + 0.5) * (TAU / 8.0);
        let (s, c) = ang.sin_cos();
        b.add_strut(
            [c * 0.60, s * 0.60, 0.76],
            [c * 0.44, s * 0.44, 1.32],
            0.034,
            6,
            STEEL_LIGHT,
            MAT_STEEL,
        );
    }
    b.add_cyl_z(
        0.0, 0.0, 1.30, 1.40, 0.48, 0.40, 8, true, lab_white, MAT_PAINT,
    );
    b.add_cyl_z(
        0.0,
        0.0,
        1.40,
        1.48,
        0.26,
        0.18,
        8,
        true,
        lab_cyan_trim,
        MAT_PAINT,
    );
}

/// Núcleo giroscópico luminoso del Laboratorio (`LabCore`):
/// Aros cardán cruzados de latón/cromo y prisma central de telemetría cian (`MAT_EMISSIVE`).
fn build_lab_core(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Doble aro giroscópico octogonal cruzado alrededor de `z = 1.03`
    let cz = 1.03f32;
    let r = 0.31f32;
    for i in 0..8 {
        let a0 = (i as f32) * (TAU / 8.0);
        let a1 = ((i + 1) as f32) * (TAU / 8.0);
        let p0 = [a0.cos() * r, a0.sin() * r * 0.55, cz + a0.sin() * r * 0.82];
        let p1 = [a1.cos() * r, a1.sin() * r * 0.55, cz + a1.sin() * r * 0.82];
        b.add_strut(p0, p1, 0.022, 5, BRASS_WARM, MAT_COPPER);

        let q0 = [a0.cos() * r * 0.55, a0.sin() * r, cz - a0.cos() * r * 0.82];
        let q1 = [a1.cos() * r * 0.55, a1.sin() * r, cz - a1.cos() * r * 0.82];
        b.add_strut(q0, q1, 0.020, 5, CHROME_ROD, MAT_CHROME);
    }
    // Prisma bipiramidal central cian luminoso
    b.add_cyl_z(
        0.0,
        0.0,
        cz - 0.18,
        cz,
        0.03,
        0.16,
        6,
        true,
        [0.22, 0.90, 1.00],
        MAT_EMISSIVE,
    );
    b.add_cyl_z(
        0.0,
        0.0,
        cz,
        cz + 0.18,
        0.16,
        0.03,
        6,
        true,
        [0.35, 0.96, 1.00],
        MAT_EMISSIVE,
    );
    b.ground_grime = true;
}

/// Bahía física de acoplamiento de cintas al Este de la cápsula `EV-07` (`PodDockBay`):
/// Conecta el borde Oeste de la losa (`x = 0, y = 9..10`) con el casco de `EV-07`, mostrando
/// claramente las 2 bocas receptoras de `Módulos de Telemetría Mk.1`.
fn build_pod_dock_bay(b: &mut MeshBuilder) {
    // Pasarela puente desde `x = -1.35` hasta `x = +0.02` centrada en `y = 0` (`2` celdas de ancho)
    b.add_box(
        -1.40,
        -1.05,
        -0.05,
        0.02,
        1.05,
        0.00,
        CONCRETE_DARK,
        MAT_ROCK,
    );
    b.add_chamfer_box(
        -0.68, 0.0, 0.00, 0.08, 0.70, 1.02, 0.025, IRON_DARK, MAT_IRON,
    );
    // Dos tolvas receptoras gemelas alineadas con las filas `y = -0.5` (`celda y=9`) y `y = +0.5` (`celda y=10`)
    for &py in &[-0.50f32, 0.50f32] {
        b.add_chamfer_box(
            -0.34, py, 0.08, 0.42, 0.34, 0.28, 0.022, STEEL_MID, MAT_STEEL,
        );
        b.add_box(
            -0.04,
            py - 0.22,
            0.34,
            0.05,
            py + 0.22,
            0.42,
            OCHRE_PAINT,
            MAT_PAINT,
        );
        b.add_box(
            -0.30,
            py - 0.18,
            0.12,
            0.03,
            py + 0.18,
            0.33,
            CHARRED_BLACK,
            MAT_ROCK,
        );
        // Rieles luminosos cian indicando admisión de telemetría
        for &ry in &[py - 0.21, py + 0.21] {
            b.add_box(
                -0.62,
                ry - 0.018,
                0.41,
                0.02,
                ry + 0.018,
                0.45,
                [0.22, 0.92, 1.00],
                MAT_EMISSIVE,
            );
        }
    }
    // Colector central blindado hacia el casco de EV-07 con bobinas de cobre
    b.add_chamfer_box(
        -0.98, 0.0, 0.08, 0.62, 0.36, 0.68, 0.030, AERO_BONE, MAT_PAINT,
    );
    b.add_cyl_z(
        -0.96,
        -0.42,
        0.62,
        0.86,
        0.11,
        0.09,
        8,
        true,
        AGED_COPPER,
        MAT_COPPER,
    );
    b.add_cyl_z(
        -0.96,
        0.42,
        0.62,
        0.86,
        0.11,
        0.09,
        8,
        true,
        AGED_COPPER,
        MAT_COPPER,
    );
}

/// Losa Industrial FICSIT `1×1` (`SlabTile`):
/// Superficie superior plana en `z = 0.004` (`mat = 0.160` para activar el shader arquitectónico FICSIT
/// en cualquier coordenada del planeta abierto) con faldón perimetral biselado de acero pesado.
fn build_slab_tile(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let hi = 0.492f32;
    let ho = 0.503f32;
    let z_top = 0.004f32;
    let z_bot = -0.026f32;

    // Cara superior continua de hormigón/acero FICSIT (`mat = 0.160`)
    b.quad(
        [-hi, -hi, z_top],
        [hi, -hi, z_top],
        [hi, hi, z_top],
        [-hi, hi, z_top],
        CONCRETE_TOP,
        0.160,
    );
    // Bisel perimetral de acero oscuro en los 4 bordes (fusiona limpiamente losas contiguas y remata bordes exteriores)
    b.quad(
        [-ho, -ho, z_bot],
        [ho, -ho, z_bot],
        [hi, -hi, z_top],
        [-hi, -hi, z_top],
        STEEL_MID,
        MAT_IRON,
    );
    b.quad(
        [ho, -ho, z_bot],
        [ho, ho, z_bot],
        [hi, hi, z_top],
        [hi, -hi, z_top],
        STEEL_MID,
        MAT_IRON,
    );
    b.quad(
        [ho, ho, z_bot],
        [-ho, ho, z_bot],
        [-hi, hi, z_top],
        [hi, hi, z_top],
        STEEL_MID,
        MAT_IRON,
    );
    b.quad(
        [-ho, ho, z_bot],
        [-ho, -ho, z_bot],
        [-hi, -hi, z_top],
        [-hi, hi, z_top],
        STEEL_MID,
        MAT_IRON,
    );
    b.ground_grime = true;
}

/// Veta Geológica 3D de Carbón Mineral / Antracita (`CoalVein`):
/// Lecho de lutita carbonífera oscura con prismas tabulares inclinados de antracita negra brillante
/// (`MAT_IRON` sub-vítreo para que el sol recorte las caras de exfoliación sin verse plano).
fn build_coal_vein(b: &mut MeshBuilder) {
    build_geological_vein(
        b,
        907,
        [0.026, 0.025, 0.023],
        [0.021, 0.024, 0.028],
        [0.050, 0.048, 0.043],
        MAT_IRON,
    );
}

/// Ítem 3D sobre cinta / pinza: Racimo facetado de Carbón Antracita (`ItemCoal`).
fn build_item_coal(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let coal_a = [0.020, 0.022, 0.028];
    let coal_b = [0.052, 0.058, 0.074];
    b.add_rock_polyhedron(-0.04, -0.02, 0.0, 0.11, 0.09, 0.11, 811, coal_a, MAT_IRON);
    b.add_rock_polyhedron(0.06, 0.03, 0.0, 0.09, 0.08, 0.095, 823, coal_b, MAT_STEEL);
    b.add_rock_polyhedron(0.00, 0.06, 0.01, 0.075, 0.07, 0.08, 839, coal_a, MAT_IRON);
    b.ground_grime = true;
}

/// Afloramiento geológico poliédrico natural (`RockOutcrop`) para los chunks del planeta abierto.
fn build_rock_outcrop(b: &mut MeshBuilder) {
    let slate = [0.052, 0.055, 0.064];
    let sub = [0.068, 0.062, 0.056];
    b.add_rock_polyhedron(0.0, 0.0, -0.04, 0.38, 0.33, 0.34, 907, slate, MAT_ROCK);
    b.add_rock_polyhedron(0.18, -0.12, -0.04, 0.22, 0.19, 0.21, 919, sub, MAT_ROCK);
    b.add_rock_polyhedron(
        -0.16,
        0.14,
        -0.04,
        0.17,
        0.16,
        0.16,
        937,
        mul_col(slate, 1.12),
        MAT_ROCK,
    );
}

// ============================================================================
// 11. FASE 3B — RED ELÉCTRICA INDUSTRIAL 3D (POSTES, CATENARIAS Y CENTRAL DE CARBÓN)
// ============================================================================

/// Poste de Distribución Eléctrica 3D (`PowerPole`, `1×1`):
/// Plinto biselado de hormigón + mástil estructural `I-Beam` de acero galvanizado + caja transformadora
/// con devanado de cobre + cruceta superior con 3 aisladores cerámicos nervados de alta tensión.
fn build_power_pole(b: &mut MeshBuilder) {
    let ceramic_cyan = [0.16, 0.42, 0.48];
    // Plinto octogonal/biselado de hormigón con collarín FICSIT y 4 pernos de anclaje
    b.add_chamfer_box(
        0.0,
        0.0,
        0.0,
        0.13,
        0.28,
        0.28,
        0.035,
        CONCRETE_DARK,
        MAT_ROCK,
    );
    b.add_chamfer_box(
        0.0,
        0.0,
        0.13,
        0.19,
        0.21,
        0.21,
        0.025,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    for &(ax, ay) in &[(-0.22, -0.22), (0.22, -0.22), (0.22, 0.22), (-0.22, 0.22)] {
        b.add_cyl_z(
            ax, ay, 0.12, 0.16, 0.024, 0.020, 6, true, IRON_DARK, MAT_IRON,
        );
    }

    // Mástil principal I-Beam de acero + cartelas diagonales inferiores
    b.add_ibeam_z(
        0.0, 0.0, 0.18, 1.56, 0.075, 0.085, 0.022, STEEL_MID, MAT_STEEL,
    );
    for &(sx, sy) in &[(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        b.add_strut(
            [sx * 0.18, sy * 0.18, 0.15],
            [sx * 0.06, sy * 0.06, 0.48],
            0.020,
            4,
            IRON_DARK,
            MAT_IRON,
        );
    }

    // Caja de seccionador / transformador a media altura con bornes de cobre
    b.add_chamfer_box(
        0.11,
        0.0,
        0.68,
        0.98,
        0.07,
        0.13,
        0.018,
        OLIVE_HOUSING,
        MAT_PAINT,
    );
    b.add_chamfer_box(
        0.16,
        0.0,
        0.74,
        0.92,
        0.03,
        0.09,
        0.010,
        AGED_COPPER,
        MAT_COPPER,
    );

    // Cruceta horizontal de alta tensión (`z = 1.48..1.54`) + jabalcones diagonales
    b.add_chamfer_box(
        0.0,
        0.0,
        1.47,
        1.53,
        0.065,
        0.34,
        0.014,
        STEEL_LIGHT,
        MAT_STEEL,
    );
    b.add_strut(
        [0.0, -0.27, 1.48],
        [0.0, -0.05, 1.24],
        0.018,
        4,
        STEEL_MID,
        MAT_STEEL,
    );
    b.add_strut(
        [0.0, 0.27, 1.48],
        [0.0, 0.05, 1.24],
        0.018,
        4,
        STEEL_MID,
        MAT_STEEL,
    );

    // 3 aisladores de porcelana de alta tensión con anillos y terminal de cobre (`z_top = 1.66`)
    for &iy in &[-0.26, 0.0, 0.26] {
        b.add_cyl_z(
            0.0,
            iy,
            1.53,
            1.65,
            0.036,
            0.026,
            8,
            true,
            ceramic_cyan,
            MAT_PAINT,
        );
        b.add_cyl_z(
            0.0,
            iy,
            1.56,
            1.58,
            0.048,
            0.044,
            8,
            true,
            ceramic_cyan,
            MAT_PAINT,
        );
        b.add_cyl_z(
            0.0,
            iy,
            1.60,
            1.62,
            0.045,
            0.041,
            8,
            true,
            ceramic_cyan,
            MAT_PAINT,
        );
        b.add_cyl_z(
            0.0,
            iy,
            1.65,
            1.68,
            0.020,
            0.016,
            6,
            true,
            AGED_COPPER,
            MAT_COPPER,
        );
    }
}

/// Generador Térmico de Carbón (`CoalGenBody`, `2×2` centrado en `(0, 0)` abarcando `[-0.95..+0.95]`):
/// Hogar de fundición con mirilla incandescente + tolva frontal de antracita + tambor caldera de vapor
/// de alta presión + colectores de cobre + doble chimenea estriada + aislador HV en cubierta.
fn build_coal_gen_body(b: &mut MeshBuilder) {
    let ceramic_cyan = [0.16, 0.42, 0.48];
    // Zócalo pesado 2×2 de hormigón armado y bastidor FICSIT
    b.add_chamfer_box(
        0.0,
        0.0,
        0.0,
        0.14,
        0.94,
        0.94,
        0.04,
        CONCRETE_DARK,
        MAT_ROCK,
    );
    b.add_chamfer_box(0.0, 0.0, 0.14, 0.21, 0.89, 0.89, 0.025, IRON_DARK, MAT_IRON);
    b.add_chamfer_box(
        0.84,
        0.0,
        0.14,
        0.22,
        0.06,
        0.72,
        0.015,
        OCHRE_PAINT,
        MAT_PAINT,
    );

    // Cámara inferior de combustión (`x in -0.78..0.32`) + mirillas laterales de brasa viva
    b.add_chamfer_box(
        -0.20, 0.0, 0.21, 0.72, 0.58, 0.74, 0.04, FIREBRICK, MAT_ROCK,
    );
    b.add_chamfer_box(
        -0.20, 0.0, 0.24, 0.69, 0.61, 0.66, 0.03, IRON_DARK, MAT_IRON,
    );
    // Rejilla incandescente naranja de carbón ardiendo visible en ambos costados
    b.add_chamfer_box(
        -0.18, 0.68, 0.32, 0.48, 0.34, 0.03, 0.008, EMIT_FORGE, 0.955,
    );
    b.add_chamfer_box(
        -0.18, -0.68, 0.32, 0.48, 0.34, 0.03, 0.008, EMIT_FORGE, 0.955,
    );

    // Tolva frontal receptora de Carbón Antracita (`+X`, `x in 0.34..0.86`)
    b.add_frustum_box(
        0.58, 0.0, 0.21, 0.62, 0.26, 0.46, 0.32, 0.54, STEEL_MID, MAT_STEEL,
    );
    b.add_chamfer_box(
        0.58,
        0.0,
        0.56,
        0.64,
        0.22,
        0.42,
        0.015,
        CHARRED_BLACK,
        MAT_ROCK,
    );

    // Tambor superior cilíndrico de caldera de vapor (aproximado con cuerpo octogonal/escalonado + cunas)
    b.add_chamfer_box(
        -0.16, 0.0, 0.72, 1.24, 0.62, 0.48, 0.14, STEEL_MID, MAT_STEEL,
    );
    for &rx in &[-0.56, -0.16, 0.24] {
        b.add_chamfer_box(rx, 0.0, 0.70, 1.26, 0.045, 0.52, 0.08, IRON_DARK, MAT_IRON);
    }
    // Colectores de vapor en cobre envejecido bajando hacia la carcasa lateral del alternador (`+Y`)
    b.add_chamfer_box(
        0.18,
        0.56,
        0.21,
        0.78,
        0.38,
        0.24,
        0.04,
        OLIVE_HOUSING,
        MAT_PAINT,
    );
    b.add_strut(
        [0.05, 0.34, 1.12],
        [0.18, 0.58, 0.76],
        0.055,
        8,
        AGED_COPPER,
        MAT_COPPER,
    );
    b.add_strut(
        [-0.28, 0.34, 1.12],
        [0.02, 0.58, 0.76],
        0.045,
        8,
        BRASS_WARM,
        MAT_COPPER,
    );

    // Doble chimenea industrial trasera (`x = -0.58`, `y = ±0.34`, altura `z = 1.92`)
    for &sy in &[-0.34, 0.34] {
        b.add_cyl_z(
            -0.58, sy, 0.72, 1.88, 0.15, 0.125, 10, true, IRON_DARK, MAT_IRON,
        );
        b.add_cyl_z(
            -0.58,
            sy,
            1.52,
            1.62,
            0.165,
            0.165,
            10,
            true,
            OCHRE_PAINT,
            MAT_PAINT,
        );
        b.add_cyl_z(
            -0.58,
            sy,
            1.84,
            1.92,
            0.145,
            0.135,
            10,
            true,
            CHARRED_BLACK,
            MAT_ROCK,
        );
    }

    // Aislador cerámico HV central en techo (`(0.0, 0.0, 1.24..1.56)`) para conexión de catenaria 3D
    b.add_chamfer_box(
        0.0,
        0.0,
        1.24,
        1.34,
        0.14,
        0.14,
        0.02,
        STEEL_LIGHT,
        MAT_STEEL,
    );
    b.add_cyl_z(
        0.0,
        0.0,
        1.34,
        1.52,
        0.055,
        0.040,
        8,
        true,
        ceramic_cyan,
        MAT_PAINT,
    );
    b.add_cyl_z(
        0.0,
        0.0,
        1.52,
        1.57,
        0.026,
        0.020,
        6,
        true,
        AGED_COPPER,
        MAT_COPPER,
    );
}

/// Rueda volante / turbina giratoria lateral del Generador Térmico (`CoalGenRotor`, plano `X-Z`, eje `Y`).
fn build_coal_gen_rotor(b: &mut MeshBuilder) {
    b.ground_grime = false;
    // Buje central de latón (eje Y) + aro exterior de acero + 6 radios cromados en el plano X-Z (`pitch` gira en eje Y!)
    b.add_chamfer_box(
        0.0, 0.0, -0.08, 0.08, 0.08, 0.055, 0.025, BRASS_WARM, MAT_COPPER,
    );
    let r_in = 0.07;
    let r_out = 0.27;
    for i in 0..6 {
        let a = (i as f32 / 6.0) * TAU;
        let (s, c) = a.sin_cos();
        b.add_strut(
            [c * r_in, 0.0, s * r_in],
            [c * r_out, 0.0, s * r_out],
            0.022,
            4,
            CHROME_ROD,
            MAT_CHROME,
        );
        let a2 = ((i + 1) as f32 / 6.0) * TAU;
        let (s2, c2) = a2.sin_cos();
        b.add_strut(
            [c * r_out, 0.0, s * r_out],
            [c2 * r_out, 0.0, s2 * r_out],
            0.028,
            4,
            STEEL_LIGHT,
            MAT_STEEL,
        );
    }
    b.ground_grime = true;
}

/// Cable Catenario Parabólico 3D (`PowerCable`):
/// Espina unitaria de `(0, 0, 0)` a `(1, 0, 0)` con caída gravitatoria `z(t) = -4 t (1 - t)`.
/// Permite estirar el cable entre dos aisladores cualesquiera `A -> B` (incluso a distinta cota `Z`)
/// con una sola matriz de instancia `4×3` (`col0 = B - A`, `col1 = perp_xy * grosor`, `col2 = (0, 0, flecha)`).
fn build_power_cable(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let segs = 12usize;
    let sides = 6usize;
    let r_y = 1.0_f32;
    let r_z = 0.052_f32; // escalado por `sag ~ 0.42` -> radio vertical `~0.022` == radio horizontal!
    let cable_sheath = [0.032, 0.036, 0.044];
    let copper_glint = [0.075, 0.052, 0.038];

    for s in 0..segs {
        let t0 = s as f32 / segs as f32;
        let t1 = (s + 1) as f32 / segs as f32;
        let z0 = -4.0 * t0 * (1.0 - t0);
        let z1 = -4.0 * t1 * (1.0 - t1);
        let col = if s == 0 || s + 1 == segs {
            copper_glint
        } else {
            cable_sheath
        };
        for k in 0..sides {
            let a0 = (k as f32 / sides as f32) * TAU;
            let a1 = ((k + 1) as f32 / sides as f32) * TAU;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();
            let p00 = [t0, c0 * r_y, z0 + s0 * r_z];
            let p10 = [t0, c1 * r_y, z0 + s1 * r_z];
            let p11 = [t1, c1 * r_y, z1 + s1 * r_z];
            let p01 = [t1, c0 * r_y, z1 + s0 * r_z];
            b.quad(p00, p01, p11, p10, col, MAT_IRON);
        }
    }
    b.ground_grime = true;
}

/// Ítem 3D sobre cinta / pinza: Haz atado de Xeno-Madera resinosa (`ItemWood`).
fn build_item_wood(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let bark = [0.16, 0.085, 0.042];
    let heartwood = [0.34, 0.19, 0.082];
    let bio_sap = [0.18, 0.78, 0.72];
    for &(dy, dz) in &[(-0.055f32, 0.045f32), (0.055, 0.045), (0.0, 0.115)] {
        b.add_strut([-0.13, dy, dz], [0.13, dy, dz], 0.044, 6, bark, MAT_ROCK);
        b.add_box(
            0.125,
            dy - 0.026,
            dz - 0.026,
            0.138,
            dy + 0.026,
            dz + 0.026,
            heartwood,
            MAT_ROCK,
        );
    }
    // Abrazadera metálica con veta de savia bioluminiscente
    b.add_box(
        -0.024, -0.105, 0.015, 0.024, 0.105, 0.155, STEEL_MID, MAT_STEEL,
    );
    b.add_box(
        -0.010,
        -0.025,
        0.152,
        0.010,
        0.025,
        0.166,
        bio_sap,
        MAT_EMISSIVE,
    );
    b.ground_grime = true;
}

/// Árbol Xeno-Leñoso Alienígena (`XenoTree`):
/// Tronco retorcido de corteza basáltica/ámbar con raíces aéreas y triple dosel coralino
/// con laminillas inferiores bioluminiscentes que brillan suavemente de noche y proyectan sombra solar de día.
fn build_xeno_tree(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let bark = [0.092, 0.051, 0.026];
    let bark_lit = [0.15, 0.092, 0.041];
    // Raíces y ramas asimétricas; la silueta deja de parecer un parasol repetido.
    for &(x, y) in &[(-0.24f32, -0.17f32), (0.22, -0.15), (-0.11, 0.25)] {
        b.add_strut(
            [x, y, -0.025],
            [x * 0.2, y * 0.2, 0.23],
            0.045,
            5,
            bark,
            MAT_ROCK,
        );
    }
    b.add_strut(
        [0.0, 0.0, 0.0],
        [-0.055, 0.025, 0.69],
        0.082,
        6,
        bark,
        MAT_ROCK,
    );
    b.add_strut(
        [-0.055, 0.025, 0.60],
        [0.025, -0.035, 1.28],
        0.055,
        6,
        bark_lit,
        MAT_ROCK,
    );
    for &(x, y, z) in &[
        (-0.28f32, 0.14f32, 1.02f32),
        (0.29, -0.10, 1.13),
        (-0.14, -0.24, 0.91),
    ] {
        b.add_strut([-0.04, 0.02, 0.54], [x, y, z], 0.035, 5, bark_lit, MAT_ROCK);
    }
    // Volúmenes foliares opacos: sin transparencias, texturas o nuevas pasadas.
    const LEAF: f32 = 0.105;
    for &(x, y, z, rx, ry, h, seed, col) in &[
        (
            0.025f32,
            -0.035f32,
            1.07f32,
            0.30f32,
            0.27f32,
            0.53f32,
            1101u32,
            [0.034f32, 0.088f32, 0.040f32],
        ),
        (
            -0.27,
            0.14,
            0.85,
            0.30,
            0.25,
            0.43,
            1117,
            [0.052, 0.125, 0.051],
        ),
        (
            0.26,
            -0.10,
            0.95,
            0.29,
            0.22,
            0.47,
            1129,
            [0.048, 0.110, 0.039],
        ),
        (
            -0.12,
            -0.22,
            0.76,
            0.24,
            0.23,
            0.39,
            1151,
            [0.080, 0.113, 0.035],
        ),
        (
            0.11,
            0.19,
            1.02,
            0.23,
            0.24,
            0.40,
            1171,
            [0.054, 0.096, 0.036],
        ),
    ] {
        b.add_rock_polyhedron(x, y, z, rx, ry, h, seed, col, LEAF);
    }
    // Una única y pequeña yema bioluminiscente, no tres anillos fluorescentes.
    b.add_cyl_z(
        -0.07,
        0.025,
        0.31,
        0.37,
        0.045,
        0.035,
        5,
        true,
        [0.10, 0.40, 0.22],
        MAT_EMISSIVE,
    );
    b.ground_grime = true;
}

/// Mata Xeno-Botánica Bioluminiscente (`BioShrub`):
/// Helechos cristalinos bajos con bulbos emisivos turquesa/ámbar que dan vida nocturna al planeta.
fn build_bio_shrub(b: &mut MeshBuilder) {
    let stalk = [0.055, 0.15, 0.14];
    let frond = [0.085, 0.25, 0.20];
    let bulb_cyan = [0.20, 0.96, 0.86];
    let bulb_amber = [1.00, 0.64, 0.18];

    b.add_rock_polyhedron(0.0, 0.0, -0.03, 0.20, 0.19, 0.10, 1201, stalk, MAT_ROCK);
    let shoots: &[(f32, f32, f32, bool)] = &[
        (0.00, 0.00, 0.38, true),
        (-0.18, -0.12, 0.29, false),
        (0.19, -0.10, 0.31, true),
        (-0.14, 0.17, 0.27, true),
        (0.16, 0.16, 0.25, false),
    ];
    for &(sx, sy, h, is_cyan) in shoots {
        b.add_strut(
            [sx * 0.35, sy * 0.35, 0.02],
            [sx, sy, h],
            0.028,
            5,
            frond,
            MAT_ROCK,
        );
        let glow = if is_cyan { bulb_cyan } else { bulb_amber };
        b.add_cyl_z(
            sx,
            sy,
            h - 0.03,
            h + 0.045,
            0.042,
            0.016,
            6,
            true,
            glow,
            MAT_EMISSIVE,
        );
    }
}

/// Peñasco Mineral Rico (`MineralBoulder`):
/// Mole basáltica fracturada con vetas expuestas de Hierro, Malaquita Cobre y Carbón Antracita.
fn build_mineral_boulder(b: &mut MeshBuilder) {
    let basalt = [0.058, 0.060, 0.070];
    let iron_vein = [0.34, 0.14, 0.075];
    let malachite = [0.10, 0.42, 0.30];
    let anthracite = [0.024, 0.028, 0.038];

    b.add_rock_polyhedron(0.0, 0.0, -0.04, 0.44, 0.40, 0.56, 1307, basalt, MAT_ROCK);
    b.add_rock_polyhedron(
        -0.18, -0.14, -0.03, 0.28, 0.25, 0.38, 1319, anthracite, MAT_IRON,
    );
    b.add_rock_polyhedron(
        0.20,
        0.13,
        -0.03,
        0.26,
        0.24,
        0.34,
        1327,
        mul_col(basalt, 1.15),
        MAT_ROCK,
    );
    // Cristales minerales incrustados
    b.add_strut(
        [-0.10, 0.12, 0.16],
        [-0.22, 0.24, 0.52],
        0.075,
        6,
        malachite,
        MAT_COPPER,
    );
    b.add_strut(
        [0.12, -0.10, 0.18],
        [0.24, -0.18, 0.56],
        0.080,
        6,
        iron_vein,
        MAT_IRON,
    );
    b.add_strut(
        [0.02, 0.02, 0.32],
        [0.06, -0.04, 0.66],
        0.068,
        6,
        malachite,
        MAT_COPPER,
    );
}

/// Resto Orbital Siniestrado de la Flota `EV` (`OrbitalWreck`):
/// Mamparo aeroespacial calcinado de hueso/naranja FICSIT con costillas de cobre, caja de engranajes
/// expuesta y baliza de socorro parpadeante (`MAT_EMISSIVE`).
fn build_orbital_wreck(b: &mut MeshBuilder) {
    let scorched = [0.038, 0.036, 0.040];
    b.add_rock_polyhedron(0.0, 0.0, -0.04, 0.46, 0.44, 0.12, 1409, scorched, MAT_ROCK);
    // Panel curvado/inclinado del fuselaje aeroespacial FICSIT
    b.add_strut(
        [-0.32, -0.22, 0.04],
        [0.26, 0.18, 0.54],
        0.16,
        6,
        AERO_BONE,
        MAT_PAINT,
    );
    b.add_strut(
        [-0.24, 0.20, 0.05],
        [0.30, -0.14, 0.42],
        0.11,
        6,
        [0.92, 0.42, 0.08],
        MAT_PAINT,
    );
    // Viga estructural de acero + bobina de cobre sobreviviente
    b.add_strut(
        [-0.36, 0.04, 0.02],
        [0.12, 0.06, 0.68],
        0.045,
        5,
        STEEL_LIGHT,
        MAT_STEEL,
    );
    b.add_cyl_z(
        0.16,
        -0.16,
        0.04,
        0.32,
        0.11,
        0.10,
        8,
        true,
        AGED_COPPER,
        MAT_COPPER,
    );
    // Caja negra / baliza de telemetría activa
    b.add_chamfer_box(
        -0.12, -0.14, 0.12, 0.22, 0.20, 0.22, 0.02, STEEL_MID, MAT_STEEL,
    );
    b.add_cyl_z(
        -0.12,
        -0.14,
        0.34,
        0.44,
        0.048,
        0.032,
        8,
        true,
        [0.22, 0.94, 1.00],
        MAT_EMISSIVE,
    );
}

/// Haz Láser Extractor 3D (`LaserBeam`, translúcido `>= FIRST_TRANSLUCENT_MESH`):
/// Espina unitaria `(0, 0, 0) -> (1, 0, 0)` con filamento central blanco-cian incandescente y
/// vaina exterior de plasma turquesa para estirar entre el guantelete del Pionero y el objetivo.
fn build_laser_beam(b: &mut MeshBuilder) {
    b.ground_grime = false;
    let core_col = [0.88, 0.99, 1.00];
    let sheath_col = [0.12, 0.86, 1.00];
    let impact_col = [1.00, 0.76, 0.28];

    // Filamento interior de alta energía
    let sides = 6usize;
    for &(r, col) in &[(0.38f32, core_col), (1.00f32, sheath_col)] {
        for k in 0..sides {
            let a0 = (k as f32 / sides as f32) * TAU;
            let a1 = ((k + 1) as f32 / sides as f32) * TAU;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();
            b.quad(
                [0.0, c0 * r, s0 * r],
                [1.0, c0 * r, s0 * r],
                [1.0, c1 * r, s1 * r],
                [0.0, c1 * r, s1 * r],
                col,
                MAT_EMISSIVE,
            );
        }
    }
    // Destello en boquilla `(x = 0)` y corona de corte en el punto de impacto `(x = 1)`
    b.add_box(
        -0.02,
        -1.25,
        -1.25,
        0.03,
        1.25,
        1.25,
        sheath_col,
        MAT_EMISSIVE,
    );
    b.add_box(
        0.96,
        -1.65,
        -1.65,
        1.02,
        1.65,
        1.65,
        impact_col,
        MAT_EMISSIVE,
    );
    b.ground_grime = true;
}

/// Andén de carga con marquesina, columnas, defensas y rampa.
fn build_depot_base(b: &mut MeshBuilder) {
    b.add_chamfer_box(
        0.0,
        0.0,
        0.0,
        0.20,
        0.96,
        0.96,
        0.03,
        CONCRETE_DARK,
        MAT_ROCK,
    );
    b.add_chamfer_box(
        -0.72, 0.0, 0.20, 0.65, 0.19, 0.86, 0.02, STEEL_MID, MAT_STEEL,
    );
    for y in [-0.83, 0.83] {
        for x in [-0.76, 0.72] {
            b.add_chamfer_box(x, y, 0.20, 1.75, 0.045, 0.045, 0.01, OCHRE_PAINT, MAT_PAINT);
        }
        b.add_chamfer_box(0.0, y, 0.22, 0.38, 0.82, 0.06, 0.01, OCHRE_PAINT, MAT_PAINT);
    }
    b.add_chamfer_box(0.0, 0.0, 1.75, 1.86, 0.98, 0.98, 0.02, STEEL_MID, MAT_STEEL);
    for y in [-0.85, -0.55, -0.25, 0.05, 0.35, 0.65, 0.85] {
        b.add_chamfer_box(0.0, y, 1.86, 1.90, 0.97, 0.022, 0.005, IRON_DARK, MAT_IRON);
    }
    b.add_chamfer_box(
        0.99,
        0.0,
        0.02,
        0.08,
        0.22,
        0.65,
        0.01,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    b.add_chamfer_box(
        0.55,
        -0.83,
        1.20,
        1.42,
        0.18,
        0.025,
        0.01,
        EMIT_FORGE,
        MAT_EMISSIVE,
    );
}
/// Camión 6×6: bastidor longitudinal, cabina acristalada, caja abierta y seis neumáticos.
fn build_truck_chassis(b: &mut MeshBuilder) {
    b.add_chamfer_box(0.0, 0.0, 0.20, 0.36, 0.70, 0.31, 0.025, IRON_DARK, MAT_IRON);
    b.add_chamfer_box(
        0.43,
        0.0,
        0.35,
        0.82,
        0.27,
        0.33,
        0.035,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    b.add_chamfer_box(
        0.50,
        0.0,
        0.66,
        0.78,
        0.205,
        0.345,
        0.012,
        [0.12, 0.28, 0.34],
        MAT_STEEL,
    );
    b.add_chamfer_box(
        0.43,
        0.0,
        0.82,
        0.87,
        0.29,
        0.36,
        0.01,
        OCHRE_PAINT,
        MAT_PAINT,
    );
    b.add_chamfer_box(
        -0.28, 0.0, 0.36, 0.44, 0.43, 0.34, 0.015, STEEL_MID, MAT_STEEL,
    );
    for y in [-0.32, 0.32] {
        b.add_chamfer_box(
            -0.28,
            y,
            0.44,
            0.64,
            0.44,
            0.025,
            0.008,
            OCHRE_PAINT,
            MAT_PAINT,
        );
    }
    for x in [-0.50, -0.10, 0.48] {
        for y in [-0.37, 0.37] {
            b.add_chamfer_box(
                x,
                y,
                0.04,
                0.34,
                0.16,
                0.09,
                0.075,
                [0.035, 0.04, 0.045],
                MAT_ROCK,
            );
            b.add_chamfer_box(
                x,
                y * 1.25,
                0.12,
                0.26,
                0.075,
                0.015,
                0.03,
                STEEL_MID,
                MAT_STEEL,
            );
        }
    }
    for y in [-0.23, 0.23] {
        b.add_chamfer_box(
            0.71,
            y,
            0.42,
            0.51,
            0.015,
            0.065,
            0.01,
            [1.0, 0.94, 0.7],
            MAT_EMISSIVE,
        );
    }
}

#[cfg(test)]
mod industrial_mesh_tests {
    use super::*;
    #[test]
    fn industrial_library_is_finite_indexed_and_within_geometry_budget() {
        let lib = MeshLibrary::build();
        assert_eq!(lib.verts.len() % VERT_FLOATS, 0);
        assert!(lib.verts.iter().all(|v| v.is_finite()));
        let vertices = lib.verts.len() / VERT_FLOATS;
        assert!(lib.indices.iter().all(|i| (*i as usize) < vertices));
        assert!(
            vertices < 250_000,
            "{vertices} vertices exceeds review budget"
        );
        for r in &lib.ranges {
            assert!(r.index_count > 0);
            assert_eq!(r.index_count % 3, 0);
            assert!((r.index_offset + r.index_count) as usize <= lib.indices.len());
        }
    }
    #[test]
    fn machine_reinforcements_do_not_extend_footprints() {
        let lib = MeshLibrary::build();
        for (id, radius) in [
            (MeshId::MinerBase, 0.53f32),
            (MeshId::SmelterHall, 1.01),
            (MeshId::SiloBase, 0.53),
        ] {
            let range = lib.ranges[id as usize];
            for &idx in &lib.indices
                [range.index_offset as usize..(range.index_offset + range.index_count) as usize]
            {
                let p = &lib.verts[idx as usize * VERT_FLOATS..];
                assert!(
                    p[0].abs() <= radius && p[1].abs() <= radius,
                    "{id:?} footprint: {},{}",
                    p[0],
                    p[1]
                );
            }
        }
    }
}

#[cfg(test)]
mod outlet_clearance_tests {
    use super::*;
    #[test]
    fn furnace_front_mouth_has_no_triangles_in_cargo_clearance_prism() {
        let lib = MeshLibrary::build();
        let r = lib.ranges[MeshId::SmelterHall as usize];
        for ly in [-0.5f32, 0.5] {
            for tri in lib.indices
                [r.index_offset as usize..(r.index_offset + r.index_count) as usize]
                .chunks_exact(3)
            {
                let points: Vec<_> = tri
                    .iter()
                    .map(|&i| &lib.verts[i as usize * VERT_FLOATS..][..3])
                    .collect();
                let lo = [0.901, ly - 0.245, 0.181];
                let hi = [1.001, ly + 0.245, 0.419];
                let separated = (0..3).any(|axis| {
                    points.iter().all(|v| v[axis] <= lo[axis])
                        || points.iter().all(|v| v[axis] >= hi[axis])
                });
                assert!(
                    separated,
                    "solid triangle in outlet throat ly={ly}: {points:?}"
                );
            }
        }
    }
}

#[cfg(test)]
mod r5_physical_throat_tests {
    use super::*;
    #[test]
    fn every_real_cell_port_is_clear_at_belt_height_for_all_tiers_and_rotations() {
        let lib = MeshLibrary::build();
        for (id, size, miner) in [
            (MeshId::MinerBase, 1, true),
            (MeshId::SmelterHall, 2, false),
            (MeshId::AssemblerBody, 2, false),
            (MeshId::AssemblerBodyMk2, 3, false),
            (MeshId::AssemblerBodyMk3, 4, false),
        ] {
            let r = lib.ranges[id as usize];
            let half = size as f32 / 2.;
            for rotation in 0..4 {
                for (axis, sign) in [(0, 1.0f32), (0, -1.), (1, 1.), (1, -1.)] {
                    if miner && (axis != 0 || sign < 0.) {
                        continue;
                    }
                    for k in 0..size {
                        let t = k as f32 + 0.5 - half;
                        let mut lo = [0.; 3];
                        let mut hi = [0.; 3];
                        lo[axis] = ((half - 0.39) * sign).min((half + 0.001) * sign);
                        hi[axis] = ((half - 0.39) * sign).max((half + 0.001) * sign);
                        lo[1 - axis] = t - 0.245;
                        hi[1 - axis] = t + 0.245;
                        lo[2] = 0.181;
                        hi[2] = 0.419;
                        let rotate = |mut p: [f32; 3]| {
                            for _ in 0..rotation {
                                p = [-p[1], p[0], p[2]];
                            }
                            p
                        };
                        let a = rotate(lo);
                        let c = rotate(hi);
                        let low = std::array::from_fn::<_, 3, _>(|i| a[i].min(c[i]));
                        let high = std::array::from_fn::<_, 3, _>(|i| a[i].max(c[i]));
                        for tri in lib.indices
                            [r.index_offset as usize..(r.index_offset + r.index_count) as usize]
                            .chunks_exact(3)
                        {
                            let points: Vec<_> = tri
                                .iter()
                                .map(|&i| {
                                    let v = &lib.verts[i as usize * VERT_FLOATS..];
                                    rotate([v[0], v[1], v[2]])
                                })
                                .collect();
                            assert!((0..3).any(|j|points.iter().all(|p|p[j]<=low[j]+1e-6)||points.iter().all(|p|p[j]>=high[j]-1e-6)),"{id:?} rot={rotation} axis={axis} sign={sign} port={k} obstructs cargo: {points:?}");
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn aperture_cut_preserves_opaque_mesh_partition_finite_geometry_and_top_structure() {
        let lib = MeshLibrary::build();
        assert_eq!(MESH_COUNT - FIRST_TRANSLUCENT_MESH, 3);
        assert!(lib.verts.iter().all(|v| v.is_finite()));
        for id in [
            MeshId::MinerBase,
            MeshId::SmelterHall,
            MeshId::AssemblerBody,
            MeshId::AssemblerBodyMk2,
            MeshId::AssemblerBodyMk3,
        ] {
            let r = lib.ranges[id as usize];
            assert!((id as usize) < FIRST_TRANSLUCENT_MESH);
            assert!(r.index_count > 100);
            let max_z = lib.indices
                [r.index_offset as usize..(r.index_offset + r.index_count) as usize]
                .iter()
                .map(|i| lib.verts[*i as usize * VERT_FLOATS + 2])
                .fold(0.0f32, f32::max);
            assert!(max_z > 0.9, "heavy upper structure lost");
        }
    }
}

#[cfg(test)]
mod r5_web_layout_tests {
    #[test]
    fn web_scene_layout_matches_native_mesh_count_and_shadow_partition() {
        let template = include_str!("../../autofact-web/static/index.template.html");
        assert!(template.contains(&format!(
            "const SCENE3D_HEADER_FLOATS = {};",
            crate::SCENE3D_HEADER_FLOATS
        )));
        assert!(template.contains(&format!(
            "const FIRST_TRANSLUCENT_MESH = {};",
            super::FIRST_TRANSLUCENT_MESH
        )));
        assert_eq!(
            crate::SCENE3D_HEADER_FLOATS,
            crate::SCENE3D_COUNTS_OFFSET + super::MESH_COUNT
        );
    }
}
