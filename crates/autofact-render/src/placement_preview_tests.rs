use super::*;
use autofact_core::{
    planet::{BiomeKind, ChunkCoord, ChunkData, PropKind, SurfaceProp},
    ItemType,
};
#[test]
fn placement_query_matches_canonical_rules_without_mutation_for_every_kind_and_direction() {
    for mode in [BuildMode::Cost, BuildMode::Sandbox] {
        for kind in BuildKind::ALL {
            for dir in [Dir::North, Dir::East, Dir::South, Dir::West] {
                let mut w = World::new();
                w.require_veins = true;
                for occupied in [false, true] {
                    if occupied {
                        w.spawn_silo(21, 21);
                    }
                    let before = w.save_to_string();
                    let p = inspect(&w, kind, (20, 20), dir, mode);
                    assert_eq!(p.result, w.can_build(kind, 20, 20, dir, mode));
                    assert_eq!(w.save_to_string(), before);
                    if let Some((x, y)) = p.blocker {
                        assert!(
                            x >= 20
                                && y >= 20
                                && x < 20 + i32::from(kind.footprint().w)
                                && y < 20 + i32::from(kind.footprint().h)
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn placement_blocker_is_actual_intersection_not_other_machine_anchor() {
    let mut w = World::new();
    let id = w.spawn_smelter(19, 19, Dir::East, 1.);
    let p = inspect(
        &w,
        BuildKind::Assembler,
        (20, 20),
        Dir::East,
        BuildMode::Sandbox,
    );
    assert_eq!(p.result, Err(PlaceError::Occupied(id)));
    assert_eq!(p.blocker, Some((20, 20)));
    let p = inspect(
        &w,
        BuildKind::Smelter,
        (-1, 10),
        Dir::East,
        BuildMode::Sandbox,
    );
    assert_eq!(p.result, Err(PlaceError::ReservedByPod));
    assert_eq!(p.blocker, Some((-1, 10)));
    let coord = ChunkCoord::new(0, 0);
    let mut chunk = ChunkData::new_empty(coord, BiomeKind::BasaltSteppe);
    chunk.props.push(SurfaceProp {
        lx: 25,
        ly: 25,
        kind: PropKind::MineralBoulder,
        variant: 0,
    });
    w.chunks.insert(coord, chunk);
    let p = inspect(
        &w,
        BuildKind::Smelter,
        (24, 24),
        Dir::North,
        BuildMode::Sandbox,
    );
    assert_eq!(
        p.result,
        Err(PlaceError::BlockedByProp(PropKind::MineralBoulder))
    );
    assert_eq!(p.blocker, Some((25, 25)));
}
#[test]
fn placement_reorientation_is_free_only_when_core_approves_existing_piece() {
    for kind in [BuildKind::Belt, BuildKind::Underground, BuildKind::Inserter] {
        let mut w = World::new();
        w.build_structure(kind, 20, 20, Dir::East, BuildMode::Sandbox)
            .unwrap();
        let before = w.save_to_string();
        let p = inspect(&w, kind, (20, 20), Dir::South, BuildMode::Cost);
        assert!(p.result.is_ok() && p.reorient);
        assert!(p.blocker.is_none());
        assert_eq!(w.save_to_string(), before);
        let p = inspect(&w, kind, (20, 20), Dir::East, BuildMode::Cost);
        assert!(!p.reorient && p.result.is_err());
        let p = inspect(&w, kind, (24, 24), Dir::East, BuildMode::Cost);
        assert!(!p.reorient && p.result.is_err());
    }
}
#[test]
fn placement_material_vein_and_technology_reasons_do_not_invent_blocking_cells() {
    let mut w = World::new();
    w.require_veins = true;
    for (kind, error) in [
        (
            BuildKind::Smelter,
            PlaceError::InsufficientPlates {
                needed: 12,
                available: 0,
            },
        ),
        (BuildKind::Miner, PlaceError::MissingResourceVein),
        (
            BuildKind::Lab,
            PlaceError::TechLocked(autofact_core::TechId::ModularLabs),
        ),
    ] {
        let p = inspect(&w, kind, (20, 20), Dir::East, BuildMode::Cost);
        assert_eq!(p.result, Err(error));
        assert!(p.blocker.is_none());
    }
    w.backpack.add(ItemType::Plate, 12);
    assert!(
        inspect(&w, BuildKind::Smelter, (20, 20), Dir::East, BuildMode::Cost)
            .result
            .is_ok()
    );
}
