//! World: persistence responsibility.
use super::*;

impl World {
    pub fn save_to_string(&self) -> String {
        let mut s = String::new();
        s.push_str("# Autofact save v11\n");
        s.push_str(&format!(
            "CONFIG require_veins {}\n",
            if self.require_veins { 1 } else { 0 }
        ));
        s.push_str(&format!(
            "CONFIG require_power {}\n",
            if self.require_power { 1 } else { 0 }
        ));
        s.push_str(&format!(
            "CONFIG logistic_net {}\n",
            if self.logistic_network_unlocked { 1 } else { 0 }
        ));
        for &(tx, ty) in &self.power.tripped_anchors {
            s.push_str(&format!("POWER_TRIP {} {}\n", tx, ty));
        }
        s.push_str(&format!(
            "PLANET {:016x} {}\n",
            self.planet_seed,
            if self.procedural_planet { 1 } else { 0 }
        ));
        for &c in &self.generated_chunks {
            s.push_str(&format!("GENERATED {} {}\n", c.cx, c.cy));
        }
        for &c in &self.explored_chunks {
            s.push_str(&format!("EXPLORED {} {}\n", c.cx, c.cy));
        }
        for (&c, ch) in &self.chunks {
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
        let active_code = self
            .research
            .active_tech
            .map(|t| t.code())
            .unwrap_or("none");
        s.push_str(&format!(
            "RESEARCH {} {} {} {} {} {} {}\n",
            self.research.unlocked_mask,
            active_code,
            self.research.progress[0],
            self.research.progress[1],
            self.research.progress[2],
            self.research.progress[3],
            self.research.total_modules_consumed
        ));
        if self.pod_lab.modules > 0 || self.pod_lab.timer > 0.0001 {
            s.push_str(&format!(
                "POD_LAB {} {:.4}\n",
                self.pod_lab.modules, self.pod_lab.timer
            ));
        }
        if !self.backpack.is_empty() {
            s.push_str("BACKPACK");
            for it in ItemType::ALL {
                s.push_str(&format!(" {}", self.backpack.get(it)));
            }
            s.push('\n');
        }
        if !self.pod_cargo.is_empty() {
            s.push_str("POD_CARGO");
            for it in ItemType::ALL {
                s.push_str(&format!(" {}", self.pod_cargo.get(it)));
            }
            s.push('\n');
        }
        if !self.hand_craft.queue.is_empty() || self.hand_craft.timer > 0.0001 {
            s.push_str(&format!("HAND_CRAFT {:.4}", self.hand_craft.timer));
            for job in &self.hand_craft.queue {
                s.push_str(&format!(" {}:{}", job.recipe.def().code, job.count));
            }
            s.push('\n');
        }
        if !self.hand_craft.staging.is_empty() {
            s.push_str("CRAFT_STAGING");
            for it in ItemType::ALL {
                s.push_str(&format!(" {}", self.hand_craft.staging.get(it)));
            }
            s.push('\n');
        }
        for (i, j) in self.hand_craft.queue.iter().enumerate() {
            if j.staged {
                s.push_str(&format!(
                    "CRAFT_FLAGS {} {}\n",
                    i,
                    u8::from(j.is_intermediate)
                ));
            }
        }
        for (&(x, y), &item) in &self.resources {
            s.push_str(&format!("VEIN {} {} {}\n", x, y, fmt_item(item)));
        }
        for (p, id) in self.spatial_entries() {
            if let Some(m) = self.miners.get(id) {
                s.push_str(&format!(
                    "MINER {} {} {} {} {} {:.4}\n",
                    p.x,
                    p.y,
                    fmt_dir(m.dir),
                    m.interval,
                    fmt_item(m.output),
                    m.timer
                ));
            } else if let Some(b) = self.belts.get(id) {
                s.push_str(&format!(
                    "BELT {} {} {} {} {:.4}\n",
                    p.x,
                    p.y,
                    fmt_dir(b.dir),
                    fmt_opt_item(b.item),
                    b.progress
                ));
            } else if let Some(ug) = self.undergrounds.get(id) {
                s.push_str(&format!(
                    "UNDERGROUND {} {} {} {} {} {:.4}\n",
                    p.x,
                    p.y,
                    fmt_dir(ug.dir),
                    if ug.is_exit { "exit" } else { "in" },
                    fmt_opt_item(ug.item),
                    ug.progress
                ));
            } else if let Some(ins) = self.inserters.get(id) {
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
            } else if let Some(sm) = self.smelters.get(id) {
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
            } else if let Some(asm) = self.assemblers.get(id) {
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
            } else if let Some(sp) = self.splitters.get(id) {
                s.push_str(&format!(
                    "SPLITTER {} {} {} {} {} {}\n",
                    p.x,
                    p.y,
                    fmt_dir(sp.dir),
                    fmt_opt_item(sp.buffer),
                    sp.rr_index,
                    fmt_opt_item(sp.filter_left)
                ));
            } else if let Some(sl) = self.silos.get(id) {
                s.push_str(&format!("SILO2 {} {}", p.x, p.y));
                for it in ItemType::ALL {
                    s.push_str(&format!(" {}", sl.count_of(it)));
                }
                s.push('\n');
            } else if let Some(lab) = self.labs.get(id) {
                s.push_str(&format!(
                    "LAB {} {} {} {} {:.4} {:.4}\n",
                    p.x,
                    p.y,
                    fmt_dir(lab.dir),
                    lab.modules,
                    lab.timer,
                    lab.research_time
                ));
            } else if self.power_poles.get(id).is_some() {
                s.push_str(&format!("POWER_POLE {} {}\n", p.x, p.y));
            } else if let Some(d) = self.depots.get(id) {
                let target = d
                    .target_depot
                    .and_then(|t| self.positions.get(t))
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
            } else if let Some(gen) = self.coal_generators.get(id) {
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
        for (&(x, y), &n) in &self.vein_stock {
            s.push_str(&format!("VEIN_STOCK {} {} {}\n", x, y, n));
        }
        for (id, lab) in self.labs.iter() {
            if let (Some(t), Some(p)) = (lab.project, self.positions.get(id)) {
                s.push_str(&format!("LAB_PROJECT {} {} {}\n", p.x, p.y, t.code()));
            }
        }
        for id in &self.disabled_entities {
            if let Some(p) = self.positions.get(*id) {
                s.push_str(&format!("STANDBY {} {}\n", p.x, p.y));
            }
        }
        for (_, tr) in self.trucks.iter() {
            if let (Some(h), Some(t)) = (
                self.positions.get(tr.home_depot),
                self.positions.get(tr.target_depot),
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

    pub fn load_from_str(&mut self, data: &str) -> Result<(), String> {
        let mut next = World::new();
        let mut has_planet_tag = false;
        let mut links = Vec::new();
        let mut truck_lines = Vec::new();
        for (line_idx, raw_line) in data.lines().enumerate() {
            let line_no = line_idx + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let p: Vec<&str> = line.split_whitespace().collect();
            match p.as_slice() {
                ["PLANET", seed_hex, proc_flag] => {
                    has_planet_tag = true;
                    next.planet_seed = u64::from_str_radix(seed_hex, 16).map_err(|e| {
                        format!("línea {}: semilla PLANET inválida ({})", line_no, e)
                    })?;
                    next.procedural_planet = match *proc_flag {
                        "1" | "true" => true,
                        "0" | "false" => false,
                        _ => {
                            return Err(format!(
                                "línea {}: valor procedural PLANET inválido '{}'",
                                line_no, proc_flag
                            ))
                        }
                    };
                }
                ["GENERATED", cx_s, cy_s] => {
                    let cx = parse_i32(cx_s, line_no, "cx")?;
                    let cy = parse_i32(cy_s, line_no, "cy")?;
                    let coord = ChunkCoord::new(cx, cy);
                    next.generated_chunks.insert(coord);
                    let (gen_chunk, _veins) = generate_chunk(next.planet_seed, coord);
                    if let Some(existing) = next.chunks.get_mut(&coord) {
                        existing.biome = gen_chunk.biome;
                        existing.props = gen_chunk.props;
                    } else {
                        next.chunks.insert(coord, gen_chunk);
                    }
                }
                ["CLEARED_PROPS", cx_s, cy_s, pairs @ ..] => {
                    let cx = parse_i32(cx_s, line_no, "cx")?;
                    let cy = parse_i32(cy_s, line_no, "cy")?;
                    let coord = ChunkCoord::new(cx, cy);
                    let seed = next.planet_seed;
                    let proc_on = next.procedural_planet;
                    let ch = next.chunks.entry(coord).or_insert_with(|| {
                        if proc_on {
                            generate_chunk(seed, coord).0
                        } else {
                            ChunkData::new_empty(coord, biome_at_chunk(seed, coord))
                        }
                    });
                    for tok in pairs {
                        if let Some((lx_s, ly_s)) = tok.split_once(',') {
                            if let (Ok(lx), Ok(ly)) = (lx_s.parse::<u8>(), ly_s.parse::<u8>()) {
                                ch.cleared_props.insert((lx, ly));
                            }
                        }
                    }
                }
                ["EXPLORED", cx_s, cy_s] => {
                    let cx = parse_i32(cx_s, line_no, "cx")?;
                    let cy = parse_i32(cy_s, line_no, "cy")?;
                    next.explored_chunks.insert(ChunkCoord::new(cx, cy));
                }
                ["SLAB_CHUNK", cx_s, cy_s, words @ ..] if words.len() == 16 => {
                    let cx = parse_i32(cx_s, line_no, "cx")?;
                    let cy = parse_i32(cy_s, line_no, "cy")?;
                    let coord = ChunkCoord::new(cx, cy);
                    let mut parsed_words = [0u64; 16];
                    for (wi, tok) in words.iter().enumerate() {
                        parsed_words[wi] = u64::from_str_radix(tok, 16).map_err(|e| {
                            format!("línea {}: palabra SLAB_CHUNK inválida ({})", line_no, e)
                        })?;
                    }
                    let seed = next.planet_seed;
                    let proc_on = next.procedural_planet;
                    let ch = next.chunks.entry(coord).or_insert_with(|| {
                        if proc_on {
                            generate_chunk(seed, coord).0
                        } else {
                            ChunkData::new_empty(coord, biome_at_chunk(seed, coord))
                        }
                    });
                    ch.slabs = parsed_words;
                }
                ["CONFIG", "require_veins", flag] => {
                    next.require_veins = match *flag {
                        "1" | "true" => true,
                        "0" | "false" => false,
                        _ => {
                            return Err(format!(
                                "línea {}: valor require_veins inválido '{}'",
                                line_no, flag
                            ))
                        }
                    };
                }
                ["CONFIG", "require_power", flag] => {
                    next.require_power = match *flag {
                        "1" | "true" => true,
                        "0" | "false" => false,
                        _ => {
                            return Err(format!(
                                "línea {}: valor require_power inválido '{}'",
                                line_no, flag
                            ))
                        }
                    };
                }
                ["POWER_TRIP", tx_s, ty_s] => {
                    let tx = parse_i32(tx_s, line_no, "tx")?;
                    let ty = parse_i32(ty_s, line_no, "ty")?;
                    next.power.tripped_anchors.insert((tx, ty));
                }
                ["CONFIG", "logistic_net", flag] => {
                    next.logistic_network_unlocked = match *flag {
                        "1" | "true" => true,
                        "0" | "false" => false,
                        _ => {
                            return Err(format!(
                                "línea {}: valor logistic_net inválido '{}'",
                                line_no, flag
                            ))
                        }
                    };
                }
                ["BACKPACK", counts @ ..] => {
                    for (idx, tok) in counts.iter().take(ItemType::COUNT).enumerate() {
                        let v: u32 = tok.parse().map_err(|e| {
                            format!("línea {}: cuenta BACKPACK inválida ({})", line_no, e)
                        })?;
                        if let Some(it) = ItemType::from_index(idx) {
                            next.backpack.set(it, v);
                        }
                    }
                }
                ["POD_CARGO", counts @ ..] => {
                    for (idx, tok) in counts.iter().take(ItemType::COUNT).enumerate() {
                        let v: u32 = tok.parse().map_err(|e| {
                            format!("línea {}: cuenta POD_CARGO inválida ({})", line_no, e)
                        })?;
                        if let Some(it) = ItemType::from_index(idx) {
                            next.pod_cargo.set(it, v);
                        }
                    }
                }
                ["DEPOT", x, y, dir, role, filter, tx, ty, counts @ ..] => {
                    let x = parse_i32(x, line_no, "x")?;
                    let y = parse_i32(y, line_no, "y")?;
                    let id = next
                        .try_spawn_depot(x, y, parse_dir(dir, line_no)?)
                        .map_err(|e| format!("{:?}", e))?;
                    let d = next.depots.get_mut(id).unwrap();
                    d.role = DepotRole::from_code(role).ok_or("modo estación inválido")?;
                    d.filter = parse_opt_item(filter, line_no)?;
                    for (i, c) in counts.iter().take(ItemType::COUNT).enumerate() {
                        d.storage.counts[i] = c.parse().map_err(|_| "carga inválida")?;
                    }
                    links.push((
                        id,
                        parse_i32(tx, line_no, "tx")?,
                        parse_i32(ty, line_no, "ty")?,
                    ));
                }
                ["TRUCK", rest @ ..] => {
                    truck_lines.push((
                        line_no,
                        rest.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                    ));
                }
                ["CRAFT_STAGING", counts @ ..] => {
                    for (i, c) in counts.iter().take(ItemType::COUNT).enumerate() {
                        next.hand_craft.staging.counts[i] =
                            c.parse().map_err(|_| "reserva inválida")?;
                    }
                }
                ["CRAFT_FLAGS", idx, flag] => {
                    let i: usize = idx.parse().map_err(|_| "trabajo inválido")?;
                    if let Some(j) = next.hand_craft.queue.get_mut(i) {
                        j.staged = true;
                        j.is_intermediate = *flag == "1";
                    }
                }
                ["HAND_CRAFT", tm_s, jobs @ ..] => {
                    next.hand_craft.timer = parse_f32(tm_s, line_no, "hand_timer")?.max(0.0);
                    for tok in jobs {
                        if let Some((code_s, cnt_s)) = tok.split_once(':') {
                            if let (Some(recipe), Ok(cnt)) =
                                (HandRecipeId::from_code(code_s), cnt_s.parse::<u16>())
                            {
                                if cnt > 0 {
                                    next.hand_craft.queue.push(HandCraftJob {
                                        recipe,
                                        count: cnt,
                                        is_intermediate: false,
                                        staged: false,
                                    });
                                }
                            }
                        }
                    }
                }
                ["RESEARCH", mask_s, act_s, p0, p1, p2, p3, tot_s] => {
                    let mask: u8 = mask_s.parse().map_err(|e| {
                        format!("línea {}: máscara RESEARCH inválida ({})", line_no, e)
                    })?;
                    let active_tech = if *act_s == "none" {
                        None
                    } else {
                        Some(TechId::from_code(act_s).ok_or_else(|| {
                            format!("línea {}: TechId inválido '{}'", line_no, act_s)
                        })?)
                    };
                    let mut prog = [0u32; TechId::COUNT];
                    for (i, tok) in [p0, p1, p2, p3].iter().enumerate() {
                        prog[i] = tok.parse().map_err(|e| {
                            format!("línea {}: progreso RESEARCH inválido ({})", line_no, e)
                        })?;
                    }
                    let tot: u32 = tot_s.parse().map_err(|e| {
                        format!("línea {}: total RESEARCH inválido ({})", line_no, e)
                    })?;
                    next.research.unlocked_mask = mask & 0x0F;
                    next.research.progress = prog;
                    next.research.active_tech = active_tech;
                    next.research.total_modules_consumed = tot;
                    next.sync_tech_effects();
                }
                ["POD_LAB", mods_s, tm_s] => {
                    let mods: u8 = mods_s.parse().map_err(|e| {
                        format!("línea {}: módulos POD_LAB inválidos ({})", line_no, e)
                    })?;
                    let tm = parse_f32(tm_s, line_no, "timer")?;
                    next.pod_lab = PodResearchCore {
                        modules: mods.min(LAB_MAX_MODULES),
                        timer: tm.max(0.0),
                    };
                }
                ["VEIN_STOCK", x, y, n] => {
                    let x = parse_i32(x, line_no, "x")?;
                    let y = parse_i32(y, line_no, "y")?;
                    let n: u32 = n.parse().map_err(|_| "reserva de mineral inválida")?;
                    next.vein_stock.insert((x, y), n);
                    if n == 0 {
                        next.resources.remove(&(x, y));
                    }
                }
                ["LAB_PROJECT", x, y, tech] => {
                    let x = parse_i32(x, line_no, "x")?;
                    let y = parse_i32(y, line_no, "y")?;
                    let id = next.lab_at(x, y).ok_or("laboratorio ausente")?;
                    next.labs.get_mut(id).unwrap().project =
                        Some(TechId::from_code(tech).ok_or("proyecto inválido")?);
                }
                ["STANDBY", x, y] => {
                    let id = next
                        .entity_at(parse_i32(x, line_no, "x")?, parse_i32(y, line_no, "y")?)
                        .ok_or("máquina ausente")?;
                    next.disabled_entities.insert(id);
                }
                ["VEIN", x, y, kind] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let it = parse_item(kind, line_no)?;
                    next.set_resource(ix, iy, it);
                }
                ["MINER", x, y, rest @ ..] if rest.len() >= 2 => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let (dir, interval_str, out_str, timer_opt) =
                        if let Ok(d) = parse_dir(rest[0], line_no) {
                            if rest.len() < 3 {
                                return Err(format!("línea {}: MINER v2 incompleto", line_no));
                            }
                            (d, rest[1], rest[2], rest.get(3).copied())
                        } else {
                            (Dir::East, rest[0], rest[1], rest.get(2).copied())
                        };
                    let iv = parse_f32(interval_str, line_no, "interval")?;
                    let ot = parse_item(out_str, line_no)?;
                    let timer = match timer_opt {
                        Some(t) => parse_f32(t, line_no, "timer")?,
                        None => 0.0,
                    };
                    let id = next.spawn_miner_dir(ix, iy, dir, iv, ot);
                    if let Some(m) = next.miners.get_mut(id) {
                        m.timer = timer;
                    }
                }
                ["BELT", x, y, dir, item, prog] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let it = parse_opt_item(item, line_no)?;
                    let pr = parse_f32(prog, line_no, "progress")?;
                    let id = next.spawn_belt(ix, iy, d);
                    next.belts.insert(
                        id,
                        Belt {
                            dir: d,
                            item: it,
                            progress: pr,
                        },
                    );
                }
                ["UNDERGROUND", x, y, dir, mode_str, item, prog] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let is_exit = match *mode_str {
                        "exit" | "out" | "1" => true,
                        "in" | "entry" | "0" => false,
                        _ => {
                            return Err(format!(
                                "línea {}: modo UNDERGROUND inválido '{}'",
                                line_no, mode_str
                            ))
                        }
                    };
                    let it = parse_opt_item(item, line_no)?;
                    let pr = parse_f32(prog, line_no, "progress")?;
                    let id = next.spawn_underground(ix, iy, d, is_exit);
                    next.undergrounds.insert(
                        id,
                        UndergroundBelt {
                            dir: d,
                            is_exit,
                            item: it,
                            progress: pr,
                        },
                    );
                }
                ["INSERTER", x, y, dir, held_str, swing_str, speed_str, filter_str] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let held = parse_opt_item(held_str, line_no)?;
                    let swing = parse_f32(swing_str, line_no, "swing")?.clamp(0.0, 1.0);
                    let speed = parse_f32(speed_str, line_no, "speed")?.max(0.1);
                    let filter = parse_opt_item(filter_str, line_no)?;
                    let id = next.spawn_inserter(ix, iy, d, filter);
                    next.inserters.insert(
                        id,
                        Inserter {
                            dir: d,
                            held,
                            swing,
                            speed,
                            filter,
                        },
                    );
                }
                ["SMELTER", x, y, dir, craft, timer, in_ore, out_pl, toggle] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let ct = parse_f32(craft, line_no, "craft_time")?;
                    let tm = parse_f32(timer, line_no, "timer")?;
                    let io: u8 = in_ore
                        .parse()
                        .map_err(|e| format!("línea {}: input_ore inválido ({})", line_no, e))?;
                    let op: u8 = out_pl.parse().map_err(|e| {
                        format!("línea {}: output_plates inválido ({})", line_no, e)
                    })?;
                    let tg: u8 = toggle
                        .parse()
                        .map_err(|e| format!("línea {}: out_toggle inválido ({})", line_no, e))?;
                    let id = next.spawn_smelter(ix, iy, d, ct);
                    next.smelters.insert(
                        id,
                        Smelter {
                            dir: d,
                            mode: SmelterMode::Auto,
                            active_ore: if io > 0 || op > 0 {
                                Some(ItemType::Ore)
                            } else {
                                None
                            },
                            timer: tm,
                            craft_time: ct,
                            input_ore: io,
                            output_plates: op,
                            out_toggle: tg & 1,
                        },
                    );
                }
                ["SMELTER2", x, y, dir, mode_s, act_s, craft, timer, in_ore, out_pl, toggle] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let mode = SmelterMode::from_code(mode_s).ok_or_else(|| {
                        format!("línea {}: SmelterMode inválido '{}'", line_no, mode_s)
                    })?;
                    let active_ore = parse_opt_item(act_s, line_no)?;
                    let ct = parse_f32(craft, line_no, "craft_time")?;
                    let tm = parse_f32(timer, line_no, "timer")?;
                    let io: u8 = in_ore
                        .parse()
                        .map_err(|e| format!("línea {}: input_ore inválido ({})", line_no, e))?;
                    let op: u8 = out_pl.parse().map_err(|e| {
                        format!("línea {}: output_plates inválido ({})", line_no, e)
                    })?;
                    let tg: u8 = toggle
                        .parse()
                        .map_err(|e| format!("línea {}: out_toggle inválido ({})", line_no, e))?;
                    let id = next.spawn_smelter(ix, iy, d, ct);
                    next.smelters.insert(
                        id,
                        Smelter {
                            dir: d,
                            mode,
                            active_ore,
                            timer: tm,
                            craft_time: ct,
                            input_ore: io,
                            output_plates: op,
                            out_toggle: tg & 1,
                        },
                    );
                }
                ["ASSEMBLER", x, y, tier_s, dir, rec_s, timer, ia, ib, ic, oc, tg] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let tier: u8 = tier_s
                        .parse()
                        .map_err(|e| format!("línea {}: tier inválido ({})", line_no, e))?;
                    let d = parse_dir(dir, line_no)?;
                    let recipe = RecipeId::from_code(rec_s).ok_or_else(|| {
                        format!("línea {}: receta ASSEMBLER inválida '{}'", line_no, rec_s)
                    })?;
                    let tm = parse_f32(timer, line_no, "timer")?;
                    let in_a: u8 = ia
                        .parse()
                        .map_err(|e| format!("línea {}: in_a inválido ({})", line_no, e))?;
                    let in_b: u8 = ib
                        .parse()
                        .map_err(|e| format!("línea {}: in_b inválido ({})", line_no, e))?;
                    let in_c: u8 = ic
                        .parse()
                        .map_err(|e| format!("línea {}: in_c inválido ({})", line_no, e))?;
                    let out_count: u8 = oc
                        .parse()
                        .map_err(|e| format!("línea {}: out_count inválido ({})", line_no, e))?;
                    let out_toggle: u8 = tg
                        .parse()
                        .map_err(|e| format!("línea {}: out_toggle inválido ({})", line_no, e))?;
                    let id = next.spawn_assembler_tier(ix, iy, tier, d, recipe);
                    next.assemblers.insert(
                        id,
                        Assembler {
                            tier: tier.max(1),
                            dir: d,
                            recipe,
                            timer: tm,
                            in_a,
                            in_b,
                            in_c,
                            out_count,
                            out_toggle,
                        },
                    );
                }
                // Formato v3: SPLITTER x y dir buf rr
                ["SPLITTER", x, y, dir, buf, rr] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let buffer = parse_opt_item(buf, line_no)?;
                    let rr_idx: u8 = rr
                        .parse()
                        .map_err(|e| format!("línea {}: rr_index inválido ({})", line_no, e))?;
                    let id = next.spawn_splitter(ix, iy, d);
                    next.splitters.insert(
                        id,
                        Splitter {
                            dir: d,
                            buffer,
                            rr_index: rr_idx % 3,
                            filter_left: None,
                        },
                    );
                }
                // Formato v4: SPLITTER x y dir buf rr filter_left
                ["SPLITTER", x, y, dir, buf, rr, flt] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let buffer = parse_opt_item(buf, line_no)?;
                    let rr_idx: u8 = rr
                        .parse()
                        .map_err(|e| format!("línea {}: rr_index inválido ({})", line_no, e))?;
                    let filter_left = parse_opt_item(flt, line_no)?;
                    let id = next.spawn_splitter(ix, iy, d);
                    next.splitters.insert(
                        id,
                        Splitter {
                            dir: d,
                            buffer,
                            rr_index: rr_idx % 3,
                            filter_left,
                        },
                    );
                }
                // Formato v1/v2: SILO x y ore_count
                ["SILO", x, y, count] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let c: u32 = count
                        .parse()
                        .map_err(|e| format!("línea {}: count inválido ({})", line_no, e))?;
                    let id = next.spawn_silo(ix, iy);
                    next.silos.insert(
                        id,
                        Silo {
                            ore_count: c,
                            plate_count: 0,
                            extra: ItemBag::new(),
                        },
                    );
                }
                // Formato v3/v4: SILO x y ore_count plate_count
                ["SILO", x, y, ore_c, plate_c] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let oc: u32 = ore_c
                        .parse()
                        .map_err(|e| format!("línea {}: ore_count inválido ({})", line_no, e))?;
                    let pc: u32 = plate_c
                        .parse()
                        .map_err(|e| format!("línea {}: plate_count inválido ({})", line_no, e))?;
                    let id = next.spawn_silo(ix, iy);
                    next.silos.insert(
                        id,
                        Silo {
                            ore_count: oc,
                            plate_count: pc,
                            extra: ItemBag::new(),
                        },
                    );
                }
                // Formato v5: SILO2 x y c0 c1 c2 c3 c4 c5 c6
                ["SILO2", x, y, counts @ ..] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let id = next.spawn_silo(ix, iy);
                    let mut silo = Silo::default();
                    for (idx, tok) in counts.iter().take(ItemType::COUNT).enumerate() {
                        let v: u32 = tok.parse().map_err(|e| {
                            format!("línea {}: cuenta SILO2 inválida ({})", line_no, e)
                        })?;
                        if let Some(it) = ItemType::from_index(idx) {
                            silo.add_item(it, v);
                        }
                    }
                    next.silos.insert(id, silo);
                }
                // Formato v6: LAB x y dir modules timer research_time
                ["LAB", x, y, dir, mods_s, tm_s, rt_s] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let mods: u8 = mods_s
                        .parse()
                        .map_err(|e| format!("línea {}: módulos LAB inválidos ({})", line_no, e))?;
                    let tm = parse_f32(tm_s, line_no, "timer")?;
                    let rt = parse_f32(rt_s, line_no, "research_time")?;
                    let id = next.spawn_lab(ix, iy, d);
                    next.labs.insert(
                        id,
                        Lab {
                            dir: d,
                            project: None,
                            modules: mods.min(LAB_MAX_MODULES),
                            timer: tm.max(0.0),
                            research_time: rt.max(0.1),
                        },
                    );
                }
                ["POWER_POLE", x, y] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    next.spawn_power_pole(ix, iy);
                }
                ["COAL_GEN", x, y, dir, coal_s, bt_s, rest @ ..] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let coal: u8 = coal_s.parse().map_err(|e| {
                        format!("línea {}: carbón COAL_GEN inválido ({})", line_no, e)
                    })?;
                    let bt = parse_f32(bt_s, line_no, "burn_timer")?;
                    let wood: u8 = if let Some(w_s) = rest.first() {
                        w_s.parse().map_err(|e| {
                            format!("línea {}: madera COAL_GEN inválida ({})", line_no, e)
                        })?
                    } else {
                        0
                    };
                    let bmax: f32 = if let Some(bm_s) = rest.get(1) {
                        parse_f32(bm_s, line_no, "burn_max")?
                    } else {
                        COAL_GEN_BURN_TIME
                    };
                    let id = next.spawn_coal_generator(ix, iy, d);
                    next.coal_generators.insert(
                        id,
                        CoalGenerator {
                            dir: d,
                            coal: coal.min(COAL_GEN_MAX_COAL),
                            wood: wood.min(COAL_GEN_MAX_WOOD),
                            burn_timer: bt.max(0.0),
                            burn_max: bmax.max(0.1),
                        },
                    );
                }
                _ => {
                    return Err(format!(
                        "línea {}: instrucción desconocida '{}'",
                        line_no, line
                    ));
                }
            }
        }
        if !has_planet_tag && next.require_veins {
            next.procedural_planet = true;
            next.pave_landing_zone();
            next.ensure_chunks_around(14, 10, 2);
            next.explore_chunks_around(14, 10, 1);
        }
        next.refresh_power();
        for (id, x, y) in links {
            let target = next.depot_at(x, y);
            next.depots.get_mut(id).unwrap().target_depot = target;
        }
        for (ln, v) in truck_lines {
            if v.len() < 11 + ItemType::COUNT {
                return Err("TRUCK incompleto".into());
            }
            let h = next
                .depot_at(parse_i32(&v[0], ln, "hx")?, parse_i32(&v[1], ln, "hy")?)
                .ok_or("origen ausente")?;
            let t = next
                .depot_at(parse_i32(&v[2], ln, "tx")?, parse_i32(&v[3], ln, "ty")?)
                .ok_or("destino ausente")?;
            let state = match v[4].as_str() {
                "0" => TruckState::Loading,
                "1" => TruckState::ToTarget,
                "2" => TruckState::Unloading,
                "3" => TruckState::Returning,
                _ => return Err("estado inválido".into()),
            };
            let x = parse_f32(&v[5], ln, "x")?;
            let y = parse_f32(&v[6], ln, "y")?;
            let goal_id = if state == TruckState::Returning { h } else { t };
            let goal = next.truck_dock(goal_id);
            let route = if matches!(state, TruckState::Returning | TruckState::ToTarget) {
                goal.map(|g| next.compute_truck_route((x.floor() as i32, y.floor() as i32), g))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let mut cargo = ItemBag::new();
            for i in 0..ItemType::COUNT {
                cargo.counts[i] = v[11 + i].parse().map_err(|_| "carga inválida")?;
            }
            let id = next.entities.alloc();
            next.trucks.insert(
                id,
                CargoTruck {
                    home_depot: h,
                    target_depot: t,
                    state,
                    x,
                    y,
                    yaw: parse_f32(&v[7], ln, "yaw")?,
                    wait_timer: parse_f32(&v[8], ln, "wait")?,
                    wheel_spin: parse_f32(&v[9], ln, "wheel")?,
                    on_highway: v[10] == "1",
                    cargo,
                    waypoints: route,
                    wp_index: 0,
                },
            );
        }
        if !data.lines().any(|l| l.trim() == "# Autofact save v11") {
            next.research.active_tech = None;
            next.pod_lab.timer = 0.0;
        }
        *self = next;
        Ok(())
    }

    pub fn save(&self, path: &str) -> Result<(), String> {
        fs::write(path, self.save_to_string()).map_err(|e| format!("no se pudo guardar: {:?}", e))
    }

    pub fn load(&mut self, path: &str) -> Result<(), String> {
        let data = fs::read_to_string(path).map_err(|e| format!("no se pudo leer: {:?}", e))?;
        self.load_from_str(&data)
    }
}
