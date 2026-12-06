use super::*;
use crate::{HudConfig, World};
use autofact_core::HandCraftJob;
use std::collections::BTreeSet;
fn setup(count: usize) -> (DesktopUi, Session) {
    let mut w = World::new();
    for i in 0..count {
        w.hand_craft.queue.push(HandCraftJob {
            recipe: HandRecipeId::from_index(i % 6).unwrap(),
            count: 3,
            is_intermediate: false,
            staged: false,
        });
    }
    let s = Session::new(w, HudConfig::immersive(), 1100, 820);
    let mut u = DesktopUi::default();
    u.inventory = true;
    (u, s)
}
#[test]
fn craft_queue_all_jobs_are_reachable_without_scrolling_limit_drift_at_every_ui_scale() {
    for (width, height) in [(1100, 820), (1600, 1200), (800, 600)] {
        for scale in [100, 125, 150] {
            let (mut u, mut s) = setup(24);
            s.lan_client = scale == 150;
            u.ui_scale = scale;
            let before = s.world.save_to_string();
            let mut pixels = vec![0; width * height];
            let mut seen = BTreeSet::new();
            let mut limit = None;
            for _ in 0..120 {
                u.draw(&s, &mut pixels, width, height);
                if let Some(max) = limit {
                    assert_eq!(u.max_scroll, max, "scroll must not grow its own extent");
                } else {
                    limit = Some(u.max_scroll);
                }
                for hit in &u.hits {
                    if let Action::Cancel(i) = hit.action {
                        let r = hit.rect;
                        assert!(
                            r.x >= 0
                                && r.y >= 0
                                && r.x + r.w <= u.viewport.0
                                && r.y + r.h <= u.viewport.1
                        );
                        if r.h >= 30 {
                            seen.insert(i);
                        }
                        for other in &u.hits {
                            if matches!(other.action, Action::Craft(_)) {
                                let b = other.rect;
                                assert!(
                                    !(r.x < b.x + b.w
                                        && r.x + r.w > b.x
                                        && r.y < b.y + b.h
                                        && r.y + r.h > b.y)
                                );
                            }
                        }
                    }
                }
                if u.scroll == u.max_scroll {
                    break;
                }
                u.scroll = (u.scroll + 45).min(u.max_scroll);
            }
            assert_eq!(seen.len(), 24, "{width}x{height}, scale{scale}");
            assert_eq!(s.world.save_to_string(), before);
            assert!(s.lan_commands.is_empty());
        }
    }
}
#[test]
fn craft_queue_extent_is_finite_and_wide_scroll_clamps_after_completion() {
    let (mut u, mut s) = setup(24);
    let mut pixels = vec![0; 1100 * 820];
    u.draw(&s, &mut pixels, 1100, 820);
    u.scroll = u.max_scroll;
    s.world.hand_craft.queue.clear();
    let before = s.world.save_to_string();
    u.draw(&s, &mut pixels, 1100, 820);
    assert_eq!(u.scroll, 0);
    assert_eq!(u.max_scroll, 0);
    assert!(u.hits.iter().any(|h| h.action == Action::Craft(0)));
    assert_eq!(s.world.save_to_string(), before);
    assert_eq!(craft_lane_extent(3, 550), 0);
    assert!(craft_lane_extent(24, 550) > 0);
}
#[test]
fn craft_queue_accessible_later_job_uses_existing_exact_batch_refund() {
    let mut w = World::new();
    w.load_from_str("# Autofact save v11\nHAND_CRAFT 0.0000 hand_gear:3 hand_wire:2 hand_gear:5\n")
        .unwrap();
    let mut s = Session::new(w, HudConfig::immersive(), 1100, 820);
    let mut u = DesktopUi::default();
    u.inventory = true;
    let mut pixels = vec![0; 1100 * 820];
    u.draw(&s, &mut pixels, 1100, 820);
    assert!(u
        .hits
        .iter()
        .any(|h| h.action == Action::Cancel(2) && h.enabled));
    u.dispatch(&mut s, Action::Cancel(2));
    assert_eq!(s.world.hand_craft.queue.len(), 2);
    assert_eq!(s.world.backpack.get(ItemType::Plate), 10);
    assert_eq!(s.world.hand_craft.queue[0].count, 3);
    assert_eq!(s.world.hand_craft.queue[1].count, 2);
}
