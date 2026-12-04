use super::*;
impl Session {
    pub(crate) fn pack_minimap_reference(&self, out: &mut [u8]) {
        let total = MINIMAP_W * MINIMAP_H;
        if out.len() < total {
            return;
        }
        let (x0, y0) = self.minimap_origin();

        #[inline]
        fn cell_radar_code(world: &World, gx: i32, gy: i32) -> (u8, u8) {
            // Devuelve `(codigo, prioridad)` para que una máquina o veta nunca quede oculta en muestreo 2×2!
            if (-4..=-1).contains(&gx) && (8..=11).contains(&gy) {
                return (20, 100); // Baliza Orbital EV-07
            }
            if world.procedural_planet && !world.is_chunk_explored(ChunkCoord::from_cell(gx, gy)) {
                return (0, 0); // Niebla no explorada
            }
            if let Some(id) = world.entity_at(gx, gy) {
                if let Some(b) = world.belts.get(id) {
                    let c = match b.item {
                        None => 3,
                        Some(ItemType::Ore) | Some(ItemType::CopperOre) | Some(ItemType::Coal) => 4,
                        _ => 4,
                    };
                    return (c, 45);
                } else if world.undergrounds.get(id).is_some() {
                    return (13, 55);
                } else if world.inserters.get(id).is_some() {
                    return (14, 50);
                } else if let Some(m) = world.miners.get(id) {
                    let has_vein = !world.require_veins || world.resource_at(gx, gy).is_some();
                    let jammed = m.timer >= m.interval * 0.99;
                    return (if has_vein && !jammed { 6 } else { 7 }, 80);
                } else if let Some(sm) = world.smelters.get(id) {
                    let working = sm.timer > 0.001 && sm.output_plates < 6;
                    return (if working { 8 } else { 9 }, 85);
                } else if world.assemblers.get(id).is_some() {
                    return (16, 85);
                } else if world.labs.get(id).is_some() {
                    return (12, 90);
                } else if world.power_poles.get(id).is_some() {
                    return (21, 70);
                } else if world.depots.get(id).is_some() {
                    return (26, 95);
                } else if world.coal_generators.get(id).is_some() {
                    return (22, 92);
                } else if world.splitters.get(id).is_some() {
                    return (10, 75);
                } else if world.silos.get(id).is_some() {
                    return (11, 88);
                }
            }
            if let Some(v) = world.resource_at(gx, gy) {
                let c = match v {
                    ItemType::CopperOre => 15,
                    ItemType::Coal => 19,
                    _ => 5,
                };
                return (c, 65);
            }
            if let Some(prop) = world.prop_at_cell(gx, gy) {
                match prop.kind {
                    PropKind::OrbitalWreck => return (23, 84),
                    PropKind::MineralBoulder => return (25, 42),
                    PropKind::XenoTree => return (24, 24),
                    PropKind::BioShrub | PropKind::RockOutcrop => {}
                }
            }
            if world.has_slab(gx, gy) {
                return (2, 20);
            }
            let bc = match world.biome_at(gx, gy) {
                BiomeKind::BasaltSteppe => 1,
                BiomeKind::OchreBadlands => 17,
                BiomeKind::CarbonBasin => 18,
            };
            (bc, 10)
        }

        for my in 0..MINIMAP_H {
            let base_gy = y0 + (my as i32) * MINIMAP_CELL_STEP;
            for mx in 0..MINIMAP_W {
                let base_gx = x0 + (mx as i32) * MINIMAP_CELL_STEP;
                let mut best_code = 0u8;
                let mut best_prio = 0u8;
                for sy in 0..MINIMAP_CELL_STEP {
                    for sx in 0..MINIMAP_CELL_STEP {
                        let (code, prio) = cell_radar_code(&self.world, base_gx + sx, base_gy + sy);
                        if prio >= best_prio {
                            best_prio = prio;
                            best_code = code;
                        }
                    }
                }
                out[my * MINIMAP_W + mx] = best_code;
            }
        }
        for (_, tr) in self.world.trucks.iter() {
            let mx = (tr.x.floor() as i32 - x0).div_euclid(MINIMAP_CELL_STEP);
            let my = (tr.y.floor() as i32 - y0).div_euclid(MINIMAP_CELL_STEP);
            if mx >= 0 && my >= 0 && mx < MINIMAP_W as i32 && my < MINIMAP_H as i32 {
                out[my as usize * MINIMAP_W + mx as usize] = 27;
            }
        }
    }
}

fn assert_map(s: &Session) {
    let mut a = vec![0xa5; MINIMAP_W * MINIMAP_H + 7];
    let mut b = a.clone();
    s.pack_minimap_reference(&mut a);
    s.pack_minimap(&mut b);
    assert_eq!(a, b, "origin {:?}", s.minimap_origin());
    assert_eq!(&b[MINIMAP_W * MINIMAP_H..], &[0xa5; 7]);
}
#[test]
fn minimap_matches_across_seeds_fog_origins_and_live_edits() {
    let mut comparisons = 0;
    for seed in [0, 1, 29, DEFAULT_PLANET_SEED, u64::MAX] {
        let mut s = Session::new(
            World::starter_with_seed(seed),
            HudConfig::from_preset("immersive"),
            1280,
            720,
        );
        for (cx, cy) in [
            (0, 0),
            (-32, -32),
            (31, 31),
            (32, 32),
            (-33, 33),
            (200, -190),
        ] {
            s.world.ensure_chunks_around(cx, cy, 2);
            s.cam.center_on(
                cx as f32 * CELL as f32,
                cy as f32 * CELL as f32,
                1280.,
                720.,
            );
            for edit in 0..6 {
                match edit {
                    1 => s.world.explore_chunks_around(cx, cy, 1),
                    2 => {
                        s.world.spawn_belt(cx, cy, Dir::East);
                        s.world.set_resource(cx + 2, cy, ItemType::CopperOre);
                    }
                    3 => {
                        let _ = s.world.clear_prop_at_cell(cx + 1, cy, false);
                        s.world.remove_resource(cx + 2, cy);
                    }
                    4 => {
                        s.world.demolish_at(cx, cy, BuildMode::Sandbox);
                        let _ = s.world.place_slab(cx, cy, BuildMode::Sandbox);
                    }
                    5 => {
                        s.world.remove_slab(cx, cy, BuildMode::Sandbox);
                        s.world.step(0.5);
                    }
                    _ => (),
                }
                assert_map(&s);
                comparisons += 1;
            }
        }
        let world = s.world.save_to_string();
        assert_map(&s);
        assert_eq!(world, s.world.save_to_string());
        comparisons += 1;
        for len in [0, 1, MINIMAP_W * MINIMAP_H - 1] {
            let mut b = vec![97; len];
            s.pack_minimap(&mut b);
            assert_eq!(b, vec![97; len]);
        }
    }
    let mut s = Session::new(
        World::demo(),
        HudConfig::from_preset("immersive"),
        1280,
        720,
    );
    for tick in 0..240 {
        s.world.step(1. / 30.);
        if tick % 4 == 0 {
            assert_map(&s);
            comparisons += 1;
        }
    }
    let saved = s.world.save_to_string();
    s.world.load_from_str(&saved).unwrap();
    assert_map(&s);
    comparisons += 1;
    s.world = World::new();
    assert_map(&s);
    comparisons += 1;
    println!("MINIMAP_DIRECT_EQUIVALENCE comparisons={comparisons}");
}
#[test]
fn minimap_preserves_first_prop_cleared_slab_occupancy_and_priority() {
    use autofact_core::{ChunkData, SurfaceProp};
    let mut s = Session::new(World::new(), HudConfig::from_preset("immersive"), 1280, 720);
    s.cam.center_on(0., 0., 1280., 720.);
    let coord = ChunkCoord::new(-1, -1);
    let mut c = ChunkData::new_empty(coord, BiomeKind::BasaltSteppe);
    for (i, kind) in [
        PropKind::BioShrub,
        PropKind::OrbitalWreck,
        PropKind::MineralBoulder,
        PropKind::XenoTree,
        PropKind::RockOutcrop,
    ]
    .into_iter()
    .enumerate()
    {
        c.props.push(SurfaceProp {
            lx: i as u8,
            ly: 0,
            kind,
            variant: 0,
        });
        // Deliberate duplicate: old query takes first, even if visually ignored.
        c.props.push(SurfaceProp {
            lx: i as u8,
            ly: 0,
            kind: PropKind::OrbitalWreck,
            variant: 0,
        });
    }
    c.props.push(SurfaceProp {
        lx: 255,
        ly: 255,
        kind: PropKind::OrbitalWreck,
        variant: 0,
    });
    s.world.chunks.insert(coord, c);
    assert_map(&s);
    s.world
        .chunks
        .get_mut(&coord)
        .unwrap()
        .cleared_props
        .insert((1, 0));
    assert_map(&s);
    let _ = s.world.place_slab(-30, -32, BuildMode::Sandbox);
    assert_map(&s);
    s.world.spawn_belt(-29, -32, Dir::East);
    assert_map(&s);
    s.world.set_resource(-28, -32, ItemType::Coal);
    assert_map(&s);
    // Same local cell overlaps the orbital EV07 special case and keeps its priority.
    let coord = ChunkCoord::new(-1, 0);
    let mut c = ChunkData::new_empty(coord, BiomeKind::BasaltSteppe);
    c.props.push(SurfaceProp {
        lx: 28,
        ly: 8,
        kind: PropKind::OrbitalWreck,
        variant: 0,
    });
    s.world.chunks.insert(coord, c);
    assert_map(&s);
}
