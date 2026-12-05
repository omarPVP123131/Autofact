//! Pure engineering glyph geometry shared by construction, selection and flow.
use super::*;

pub(super) fn emit_ports(
    chev_slide: f32,
    world: &World,
    buckets: &mut [Vec<f32>; MESH_COUNT],
    kind: BuildKind,
    ax: i32,
    ay: i32,
    dir: Dir,
) {
    let fp = kind.footprint();
    let cx = ax as f32 + fp.w as f32 * 0.5;
    let cy = ay as f32 + fp.h as f32 * 0.5;
    let yaw = dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
    let (sy_a, cy_a) = yaw.sin_cos();
    let rot = |lx: f32, ly: f32| -> (f32, f32) {
        (cx + lx * cy_a - ly * sy_a, cy + lx * sy_a + ly * cy_a)
    };
    // Colores de ingeniería claros: Ámbar cálido = ENTRADA, Verde esmeralda = SALIDA
    let in_col = (1.00, 0.70, 0.22);
    let out_col = (0.26, 0.98, 0.58);

    match kind {
        BuildKind::Belt => {
            let (ox, oy) = rot(0.56 + chev_slide, 0.0);
            push_inst(
                buckets,
                MeshId::PortChevron,
                ox,
                oy,
                0.0,
                yaw,
                0.72,
                0.72,
                1.0,
                0.0,
                out_col.0,
                out_col.1,
                out_col.2,
                -0.82,
            );
        }
        BuildKind::Underground => {
            let (ix, iy) = rot(-0.68 + chev_slide, 0.0);
            push_inst(
                buckets,
                MeshId::PortChevron,
                ix,
                iy,
                0.0,
                yaw,
                0.78,
                0.78,
                1.0,
                0.0,
                in_col.0,
                in_col.1,
                in_col.2,
                -0.84,
            );
            let (ox, oy) = rot(0.68 + chev_slide, 0.0);
            push_inst(
                buckets,
                MeshId::PortChevron,
                ox,
                oy,
                0.0,
                yaw,
                0.78,
                0.78,
                1.0,
                0.0,
                out_col.0,
                out_col.1,
                out_col.2,
                -0.84,
            );
        }
        BuildKind::Inserter => {
            // Toma detrás (`-X` Ámbar) -> Entrega delante (`+X` Esmeralda)
            let (ix, iy) = rot(-0.82 + chev_slide, 0.0);
            push_inst(
                buckets,
                MeshId::PortChevron,
                ix,
                iy,
                0.05,
                yaw,
                0.82,
                0.82,
                1.0,
                0.0,
                in_col.0,
                in_col.1,
                in_col.2,
                -0.88,
            );
            let (ox, oy) = rot(0.82 + chev_slide, 0.0);
            push_inst(
                buckets,
                MeshId::PortChevron,
                ox,
                oy,
                0.05,
                yaw,
                0.86,
                0.86,
                1.0,
                0.0,
                out_col.0,
                out_col.1,
                out_col.2,
                -0.90,
            );
        }
        BuildKind::Miner => {
            let (ox, oy) = rot(0.68 + chev_slide, 0.0);
            push_inst(
                buckets,
                MeshId::PortChevron,
                ox,
                oy,
                0.0,
                yaw,
                0.92,
                0.92,
                1.0,
                0.0,
                out_col.0,
                out_col.1,
                out_col.2,
                -0.88,
            );
        }
        BuildKind::Smelter | BuildKind::Assembler => {
            // Soporta tanto huella 2×2 (Mk.1) como 3×3 (Assembler Mk.2)!
            let fp_actual = if kind == BuildKind::Assembler {
                world
                    .entity_at(ax, ay)
                    .map(|eid| world.footprint_of(eid))
                    .unwrap_or(fp)
            } else {
                fp
            };
            let cx_m = ax as f32 + fp_actual.w as f32 * 0.5;
            let cy_m = ay as f32 + fp_actual.h as f32 * 0.5;
            let half_ext = fp_actual.w as f32 * 0.5;
            let rot_m = |lx: f32, ly: f32| -> (f32, f32) {
                (cx_m + lx * cy_a - ly * sy_a, cy_m + lx * sy_a + ly * cy_a)
            };
            let offsets: &[f32] = if fp_actual.w >= 3 {
                &[-0.95, 0.0, 0.95]
            } else {
                &[-0.50, 0.50]
            };
            for &ly in offsets {
                let (ix, iy) = rot_m(-(half_ext + 0.28) + chev_slide, ly);
                push_inst(
                    buckets,
                    MeshId::PortChevron,
                    ix,
                    iy,
                    0.0,
                    yaw,
                    0.88,
                    0.88,
                    1.0,
                    0.0,
                    in_col.0,
                    in_col.1,
                    in_col.2,
                    -0.86,
                );
                let (ox, oy) = rot_m((half_ext + 0.26) + chev_slide, ly);
                push_inst(
                    buckets,
                    MeshId::PortChevron,
                    ox,
                    oy,
                    0.0,
                    yaw,
                    0.88,
                    0.88,
                    1.0,
                    0.0,
                    out_col.0,
                    out_col.1,
                    out_col.2,
                    -0.88,
                );
            }
        }
        BuildKind::Splitter => {
            // 1 entrada trasera (`-X`) + 3 salidas (`+X`, `-Y`, `+Y`)
            let (ix, iy) = rot(-0.74 + chev_slide, 0.0);
            push_inst(
                buckets,
                MeshId::PortChevron,
                ix,
                iy,
                0.0,
                yaw,
                0.82,
                0.82,
                1.0,
                0.0,
                in_col.0,
                in_col.1,
                in_col.2,
                -0.86,
            );
            for &(lx, ly, dyaw) in &[
                (0.72 + chev_slide, 0.0f32, 0.0f32),
                (0.0, -0.72 - chev_slide, -FRAC_PI_2),
                (0.0, 0.72 + chev_slide, FRAC_PI_2),
            ] {
                let (ox, oy) = rot(lx, ly);
                push_inst(
                    buckets,
                    MeshId::PortChevron,
                    ox,
                    oy,
                    0.0,
                    yaw + dyaw,
                    0.80,
                    0.80,
                    1.0,
                    0.0,
                    out_col.0,
                    out_col.1,
                    out_col.2,
                    -0.86,
                );
            }
        }
        BuildKind::Silo => {
            // 4 bocas receptoras omnidireccionales apuntando hacia el interior del Silo
            for i in 0..4 {
                let a = i as f32 * FRAC_PI_2;
                let dist = 0.76 - chev_slide;
                push_inst(
                    buckets,
                    MeshId::PortChevron,
                    cx + a.cos() * dist,
                    cy + a.sin() * dist,
                    0.0,
                    a + std::f32::consts::PI,
                    0.78,
                    0.78,
                    1.0,
                    0.0,
                    in_col.0,
                    in_col.1,
                    in_col.2,
                    -0.84,
                );
            }
        }
        BuildKind::Lab => {
            // 4 bocas receptoras omnidireccionales apuntando hacia el Laboratorio 2×2
            for i in 0..4 {
                let a = i as f32 * FRAC_PI_2;
                let dist = 1.24 - chev_slide;
                push_inst(
                    buckets,
                    MeshId::PortChevron,
                    cx + a.cos() * dist,
                    cy + a.sin() * dist,
                    0.0,
                    a + std::f32::consts::PI,
                    0.84,
                    0.84,
                    1.0,
                    0.0,
                    0.28,
                    0.94,
                    1.00,
                    -0.86,
                );
            }
        }
        BuildKind::CoalGenerator | BuildKind::Depot => {
            // 4 bocas omnidireccionales de admisión de Carbón por Brazo Insertador hacia el hogar 2×2
            for i in 0..4 {
                let a = i as f32 * FRAC_PI_2;
                let dist = 1.24 - chev_slide;
                push_inst(
                    buckets,
                    MeshId::PortChevron,
                    cx + a.cos() * dist,
                    cy + a.sin() * dist,
                    0.0,
                    a + std::f32::consts::PI,
                    0.84,
                    0.84,
                    1.0,
                    0.0,
                    in_col.0,
                    in_col.1,
                    in_col.2,
                    -0.86,
                );
            }
        }
        BuildKind::PowerPole => {}
    }
}

pub(super) fn emit_tunnel_span(
    chev_slide: f32,
    buckets: &mut [Vec<f32>; MESH_COUNT],
    start: Position,
    dir: Dir,
    dist: i32,
) {
    let (dx, dy) = dir.delta();
    let yaw = dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
    for step in 1..dist {
        let tx = (start.x + dx * step) as f32 + 0.5 + dx as f32 * chev_slide;
        let ty = (start.y + dy * step) as f32 + 0.5 + dy as f32 * chev_slide;
        push_inst(
            buckets,
            MeshId::PortChevron,
            tx,
            ty,
            0.32,
            yaw,
            0.76,
            0.76,
            1.0,
            0.0,
            0.30,
            0.92,
            1.00,
            -0.86,
        );
    }
}
