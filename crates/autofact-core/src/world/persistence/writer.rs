//! Canonical v11 serialization; line order and float formatting are compatibility contracts.
use super::*;

pub(super) fn encode(world: &World) -> String {
    let mut s = String::new();
    s.push_str("# Autofact save v11\n");
    s.push_str(&format!(
        "CONFIG require_veins {}\n",
        if world.require_veins { 1 } else { 0 }
    ));
    s.push_str(&format!(
        "CONFIG require_power {}\n",
        if world.require_power { 1 } else { 0 }
    ));
    s.push_str(&format!(
        "CONFIG logistic_net {}\n",
        if world.logistic_network_unlocked {
            1
        } else {
            0
        }
    ));
    for &(tx, ty) in &world.power.tripped_anchors {
        s.push_str(&format!("POWER_TRIP {} {}\n", tx, ty));
    }
    s.push_str(&format!(
        "PLANET {:016x} {}\n",
        world.planet_seed,
        if world.procedural_planet { 1 } else { 0 }
    ));
    for &c in &world.generated_chunks {
        s.push_str(&format!("GENERATED {} {}\n", c.cx, c.cy));
    }
    for &c in &world.explored_chunks {
        s.push_str(&format!("EXPLORED {} {}\n", c.cx, c.cy));
    }
    for (&c, ch) in &world.chunks {
        if ch.any_slab() {
            s.push_str(&format!("SLAB_CHUNK {} {}", c.cx, c.cy));
            for &w in &ch.slabs {
                s.push_str(&format!(" {:016x}", w));
            }
            s.push('\n');
        }
        if !ch.cleared_props.is_empty() {
            s.push_str(&format!("CLEARED_PROPS {} {}", c.cx, c.cy));
            for &(lx, ly) in &ch.cleared_props {
                s.push_str(&format!(" {},{}", lx, ly));
            }
            s.push('\n');
        }
    }
    let active_code = world
        .research
        .active_tech
        .map(|t| t.code())
        .unwrap_or("none");
    s.push_str(&format!(
        "RESEARCH {} {} {} {} {} {} {}\n",
        world.research.unlocked_mask,
        active_code,
        world.research.progress[0],
        world.research.progress[1],
        world.research.progress[2],
        world.research.progress[3],
        world.research.total_modules_consumed
    ));
    if world.pod_lab.modules > 0 || world.pod_lab.timer > 0.0001 {
        s.push_str(&format!(
            "POD_LAB {} {:.4}\n",
            world.pod_lab.modules, world.pod_lab.timer
        ));
    }
    if !world.backpack.is_empty() {
        s.push_str("BACKPACK");
        for it in ItemType::ALL {
            s.push_str(&format!(" {}", world.backpack.get(it)));
        }
        s.push('\n');
    }
    if !world.pod_cargo.is_empty() {
        s.push_str("POD_CARGO");
        for it in ItemType::ALL {
            s.push_str(&format!(" {}", world.pod_cargo.get(it)));
        }
        s.push('\n');
    }
    if !world.hand_craft.queue.is_empty() || world.hand_craft.timer > 0.0001 {
        s.push_str(&format!("HAND_CRAFT {:.4}", world.hand_craft.timer));
        for job in &world.hand_craft.queue {
            s.push_str(&format!(" {}:{}", job.recipe.def().code, job.count));
        }
        s.push('\n');
    }
    if !world.hand_craft.staging.is_empty() {
        s.push_str("CRAFT_STAGING");
        for it in ItemType::ALL {
            s.push_str(&format!(" {}", world.hand_craft.staging.get(it)));
        }
        s.push('\n');
    }
    for (i, j) in world.hand_craft.queue.iter().enumerate() {
        if j.staged {
            s.push_str(&format!(
                "CRAFT_FLAGS {} {}\n",
                i,
                u8::from(j.is_intermediate)
            ));
        }
    }
    for (&(x, y), &item) in &world.resources {
        s.push_str(&format!("VEIN {} {} {}\n", x, y, fmt_item(item)));
    }
    for (p, id) in world.spatial_entries() {
        if let Some(m) = world.miners.get(id) {
            s.push_str(&format!(
                "MINER {} {} {} {} {} {:.4}\n",
                p.x,
                p.y,
                fmt_dir(m.dir),
                m.interval,
                fmt_item(m.output),
                m.timer
            ));
        } else if let Some(b) = world.belts.get(id) {
            s.push_str(&format!(
                "BELT {} {} {} {} {:.4}\n",
                p.x,
                p.y,
                fmt_dir(b.dir),
                fmt_opt_item(b.item),
                b.progress
            ));
        } else if let Some(ug) = world.undergrounds.get(id) {
            s.push_str(&format!(
                "UNDERGROUND {} {} {} {} {} {:.4}\n",
                p.x,
                p.y,
                fmt_dir(ug.dir),
                if ug.is_exit { "exit" } else { "in" },
                fmt_opt_item(ug.item),
                ug.progress
            ));
        } else if let Some(ins) = world.inserters.get(id) {
            s.push_str(&format!(
                "INSERTER {} {} {} {} {:.4} {:.4} {}\n",
                p.x,
                p.y,
                fmt_dir(ins.dir),
                fmt_opt_item(ins.held),
                ins.swing,
                ins.speed,
                fmt_opt_item(ins.filter)
            ));
        } else if let Some(sm) = world.smelters.get(id) {
            s.push_str(&format!(
                "SMELTER2 {} {} {} {} {} {} {:.4} {} {} {}\n",
                p.x,
                p.y,
                fmt_dir(sm.dir),
                sm.mode.code(),
                fmt_opt_item(sm.active_ore),
                sm.craft_time,
                sm.timer,
                sm.input_ore,
                sm.output_plates,
                sm.out_toggle
            ));
        } else if let Some(asm) = world.assemblers.get(id) {
            s.push_str(&format!(
                "ASSEMBLER {} {} {} {} {} {:.4} {} {} {} {} {}\n",
                p.x,
                p.y,
                asm.tier,
                fmt_dir(asm.dir),
                asm.recipe.code(),
                asm.timer,
                asm.in_a,
                asm.in_b,
                asm.in_c,
                asm.out_count,
                asm.out_toggle
            ));
        } else if let Some(sp) = world.splitters.get(id) {
            s.push_str(&format!(
                "SPLITTER {} {} {} {} {} {}\n",
                p.x,
                p.y,
                fmt_dir(sp.dir),
                fmt_opt_item(sp.buffer),
                sp.rr_index,
                fmt_opt_item(sp.filter_left)
            ));
        } else if let Some(sl) = world.silos.get(id) {
            s.push_str(&format!("SILO2 {} {}", p.x, p.y));
            for it in ItemType::ALL {
                s.push_str(&format!(" {}", sl.count_of(it)));
            }
            s.push('\n');
        } else if let Some(lab) = world.labs.get(id) {
            s.push_str(&format!(
                "LAB {} {} {} {} {:.4} {:.4}\n",
                p.x,
                p.y,
                fmt_dir(lab.dir),
                lab.modules,
                lab.timer,
                lab.research_time
            ));
        } else if world.power_poles.get(id).is_some() {
            s.push_str(&format!("POWER_POLE {} {}\n", p.x, p.y));
        } else if let Some(d) = world.depots.get(id) {
            let target = d
                .target_depot
                .and_then(|t| world.positions.get(t))
                .copied()
                .unwrap_or(Position {
                    x: i32::MIN,
                    y: i32::MIN,
                });
            s.push_str(&format!(
                "DEPOT {} {} {} {} {} {} {}",
                p.x,
                p.y,
                fmt_dir(d.dir),
                d.role.code(),
                fmt_opt_item(d.filter),
                target.x,
                target.y
            ));
            for it in ItemType::ALL {
                s.push_str(&format!(" {}", d.storage.get(it)));
            }
            s.push('\n');
        } else if let Some(gen) = world.coal_generators.get(id) {
            s.push_str(&format!(
                "COAL_GEN {} {} {} {} {:.4} {} {:.4}\n",
                p.x,
                p.y,
                fmt_dir(gen.dir),
                gen.coal,
                gen.burn_timer,
                gen.wood,
                gen.burn_max
            ));
        }
    }
    for (&(x, y), &n) in &world.vein_stock {
        s.push_str(&format!("VEIN_STOCK {} {} {}\n", x, y, n));
    }
    for (id, lab) in world.labs.iter() {
        if let (Some(t), Some(p)) = (lab.project, world.positions.get(id)) {
            s.push_str(&format!("LAB_PROJECT {} {} {}\n", p.x, p.y, t.code()));
        }
    }
    for id in &world.disabled_entities {
        if let Some(p) = world.positions.get(*id) {
            s.push_str(&format!("STANDBY {} {}\n", p.x, p.y));
        }
    }
    for (_, tr) in world.trucks.iter() {
        if let (Some(h), Some(t)) = (
            world.positions.get(tr.home_depot),
            world.positions.get(tr.target_depot),
        ) {
            s.push_str(&format!(
                "TRUCK {} {} {} {} {} {} {} {} {} {} {}",
                h.x,
                h.y,
                t.x,
                t.y,
                tr.state as u8,
                tr.x,
                tr.y,
                tr.yaw,
                tr.wait_timer,
                tr.wheel_spin,
                u8::from(tr.on_highway)
            ));
            for it in ItemType::ALL {
                s.push_str(&format!(" {}", tr.cargo.get(it)));
            }
            s.push('\n');
        }
    }
    s
}
