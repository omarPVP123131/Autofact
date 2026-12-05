//! World: entities responsibility.
use super::*;

impl World {
    // ---- Gestión multi-celda (`Footprint`) e índice espacial ----

    #[inline]
    pub fn footprint_of(&self, id: EntityId) -> Footprint {
        self.footprints.get(id).copied().unwrap_or(Footprint::ONE)
    }

    /// Verifica si el rectángulo `(x .. x+fp.w, y .. y+fp.h)` está completamente libre.
    /// Si invade la cápsula `EV-07` devuelve `Err(PlaceError::ReservedByPod)`.
    /// Si hay alguna estructura ocupando cualquiera de sus celdas, devuelve `Err(PlaceError::Occupied(id))`.
    pub fn check_rect_free(&self, x: i32, y: i32, fp: Footprint) -> Result<(), PlaceError> {
        for dy in 0..(fp.h as i32) {
            for dx in 0..(fp.w as i32) {
                let cx = x + dx;
                let cy = y + dy;
                if is_ev07_cell(cx, cy) {
                    return Err(PlaceError::ReservedByPod);
                }
                if let Some(&id) = self.spatial.get(&(cx, cy)) {
                    return Err(PlaceError::Occupied(id));
                }
                if let Some(prop) = self.prop_at_cell(cx, cy) {
                    if matches!(prop.kind, PropKind::OrbitalWreck | PropKind::MineralBoulder) {
                        return Err(PlaceError::BlockedByProp(prop.kind));
                    }
                }
            }
        }
        Ok(())
    }

    pub(in crate::world) fn alloc_footprint(&mut self, x: i32, y: i32, fp: Footprint) -> EntityId {
        // Despawner limpio de cualquier entidad previa solapada en el rectángulo
        for dy in 0..(fp.h as i32) {
            for dx in 0..(fp.w as i32) {
                if let Some(&prev) = self.spatial.get(&(x + dx, y + dy)) {
                    self.despawn(prev);
                }
            }
        }
        self.topology_revision = super::belt_removal::next_topology_revision();
        let id = self.entities.alloc();
        self.positions.insert(id, Position { x, y });
        self.footprints.insert(id, fp);
        self.anchors.insert((x, y), id);
        for dy in 0..(fp.h as i32) {
            for dx in 0..(fp.w as i32) {
                self.spatial.insert((x + dx, y + dy), id);
            }
        }
        id
    }

    pub fn despawn(&mut self, id: EntityId) -> bool {
        if !self.entities.is_alive(id) {
            return false;
        }
        self.topology_revision = super::belt_removal::next_topology_revision();
        let fp = self.footprint_of(id);
        if let Some(pos) = self.positions.remove(id) {
            if self.anchors.get(&(pos.x, pos.y)) == Some(&id) {
                self.anchors.remove(&(pos.x, pos.y));
            }
            for dy in 0..(fp.h as i32) {
                for dx in 0..(fp.w as i32) {
                    if self.spatial.get(&(pos.x + dx, pos.y + dy)) == Some(&id) {
                        self.spatial.remove(&(pos.x + dx, pos.y + dy));
                    }
                }
            }
        }
        self.disabled_entities.remove(&id);
        self.footprints.remove(id);
        self.miners.remove(id);
        self.belts.remove(id);
        self.undergrounds.remove(id);
        self.inserters.remove(id);
        self.smelters.remove(id);
        self.assemblers.remove(id);
        self.splitters.remove(id);
        self.silos.remove(id);
        self.labs.remove(id);
        self.power_poles.remove(id);
        self.coal_generators.remove(id);
        if let Some(dep) = self.depots.remove(id) {
            for it in ItemType::ALL {
                self.backpack.add(it, dep.storage.get(it));
            }
            // Limpiar rutas que apuntaban a esta estación y devolver carga de camiones asociados
            let dep_ids: Vec<EntityId> = self.depots.iter().map(|(did, _)| did).collect();
            for did in dep_ids {
                if let Some(d) = self.depots.get_mut(did) {
                    if d.target_depot == Some(id) {
                        d.target_depot = None;
                    }
                }
            }
            let tr_ids: Vec<EntityId> = self.trucks.iter().map(|(tid, _)| tid).collect();
            for tid in tr_ids {
                let related = self
                    .trucks
                    .get(tid)
                    .map_or(false, |t| t.home_depot == id || t.target_depot == id);
                if related {
                    if let Some(tr) = self.trucks.remove(tid) {
                        for it in ItemType::ALL {
                            let c = tr.cargo.get(it);
                            if c > 0 {
                                if let Some(hd) = self.depots.get_mut(tr.home_depot) {
                                    hd.storage.add(it, c);
                                } else {
                                    self.backpack.add(it, c);
                                }
                            }
                        }
                    }
                    self.entities.free(tid);
                }
            }
        }
        if let Some(tr) = self.trucks.remove(id) {
            for it in ItemType::ALL {
                let n = tr.cargo.get(it);
                if let Some(home) = self.depots.get_mut(tr.home_depot) {
                    home.storage.add(it, n);
                } else {
                    self.backpack.add(it, n);
                }
            }
        }
        self.entities.free(id)
    }

    /// Elimina la estructura que cubre `(x, y)` (aunque `(x, y)` no sea su esquina superior-izquierda).
    pub fn despawn_at(&mut self, x: i32, y: i32) -> Option<EntityId> {
        let id = self.entity_at(x, y)?;
        self.despawn(id);
        Some(id)
    }

    // ---- Helpers directos de construcción ----

    pub fn spawn_miner(&mut self, x: i32, y: i32, interval: f32, output: ItemType) -> EntityId {
        self.spawn_miner_dir(x, y, Dir::East, interval, output)
    }

    pub fn spawn_miner_dir(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        interval: f32,
        output: ItemType,
    ) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.miners.insert(
            id,
            Miner {
                dir,
                timer: 0.0,
                interval,
                output,
            },
        );
        id
    }

    pub fn spawn_belt(&mut self, x: i32, y: i32, dir: Dir) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.belts.insert(
            id,
            Belt {
                dir,
                item: None,
                progress: 0.0,
            },
        );
        id
    }

    pub fn spawn_underground(&mut self, x: i32, y: i32, dir: Dir, is_exit: bool) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.undergrounds.insert(
            id,
            UndergroundBelt {
                dir,
                is_exit,
                item: None,
                progress: 0.0,
            },
        );
        id
    }

    pub fn spawn_inserter(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        filter: Option<ItemType>,
    ) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.inserters.insert(
            id,
            Inserter {
                dir,
                held: None,
                swing: 0.0,
                speed: DEFAULT_INSERTER_SPEED,
                filter,
            },
        );
        id
    }

    /// Crea una Fundición 2×2 anclada en `(x, y)` cubriendo `(x..x+2, y..y+2)` en modo `Auto`.
    pub fn spawn_smelter(&mut self, x: i32, y: i32, dir: Dir, craft_time: f32) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::TWO);
        self.smelters.insert(
            id,
            Smelter {
                dir,
                mode: SmelterMode::Auto,
                active_ore: None,
                timer: 0.0,
                craft_time,
                input_ore: 0,
                output_plates: 0,
                out_toggle: 0,
            },
        );
        id
    }

    /// Crea una Ensambladora Mk.1 (`2×2`) anclada en `(x, y)` con la receta `recipe`.
    pub fn spawn_assembler(&mut self, x: i32, y: i32, dir: Dir, recipe: RecipeId) -> EntityId {
        self.spawn_assembler_tier(x, y, 1, dir, recipe)
    }

    /// Crea una Ensambladora Industrial de nivel `tier` (`1`=`2×2`, `2`=`3×3`, `3`=`4×4`).
    pub fn spawn_assembler_tier(
        &mut self,
        x: i32,
        y: i32,
        tier: u8,
        dir: Dir,
        recipe: RecipeId,
    ) -> EntityId {
        let fp = Footprint::for_tier(tier);
        let id = self.alloc_footprint(x, y, fp);
        self.assemblers.insert(
            id,
            Assembler {
                tier: tier.max(1),
                dir,
                recipe,
                timer: 0.0,
                in_a: 0,
                in_b: 0,
                in_c: 0,
                out_count: 0,
                out_toggle: 0,
            },
        );
        id
    }

    /// Crea un Splitter direccional 1×1 en `(x, y)`.
    pub fn spawn_splitter(&mut self, x: i32, y: i32, dir: Dir) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.splitters.insert(
            id,
            Splitter {
                dir,
                buffer: None,
                rr_index: 0,
                filter_left: None,
            },
        );
        id
    }

    pub fn spawn_silo(&mut self, x: i32, y: i32) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.silos.insert(id, Silo::default());
        id
    }

    pub fn spawn_lab(&mut self, x: i32, y: i32, dir: Dir) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::TWO);
        self.labs.insert(
            id,
            Lab {
                dir,
                project: None,
                modules: 0,
                timer: 0.0,
                research_time: DEFAULT_LAB_RESEARCH_TIME,
            },
        );
        id
    }

    pub fn spawn_power_pole(&mut self, x: i32, y: i32) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.power_poles.insert(id, PowerPole);
        id
    }

    pub fn spawn_coal_generator(&mut self, x: i32, y: i32, dir: Dir) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::TWO);
        self.coal_generators.insert(id, CoalGenerator::new(dir));
        id
    }

    pub fn spawn_depot(&mut self, x: i32, y: i32, dir: Dir) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::TWO);
        self.depots.insert(id, Depot::new(dir));
        id
    }

    // ---- Helpers validados para construcción interactiva ----

    pub fn try_spawn_miner(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        interval: f32,
        fallback_output: ItemType,
    ) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        let output = match (self.require_veins, self.resource_at(x, y)) {
            (true, Some(v)) => v,
            (true, None) => return Err(PlaceError::MissingResourceVein),
            (false, Some(v)) => v,
            (false, None) => fallback_output,
        };
        Ok(self.spawn_miner_dir(x, y, dir, interval, output))
    }

    pub fn try_spawn_belt(&mut self, x: i32, y: i32, dir: Dir) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        Ok(self.spawn_belt(x, y, dir))
    }

    /// Infiera estilo Factorio si una nueva Cinta Subterránea en `(x, y)` con dirección `dir`
    /// debe colocarse automáticamente como Salida (`true`) porque aguas arriba hay una Entrada libre sin pareja.
    pub fn infer_underground_is_exit(&self, x: i32, y: i32, dir: Dir) -> bool {
        let (dx, dy) = dir.delta();
        for dist in 1..=UNDERGROUND_MAX_SPAN {
            let sx = x - dx * dist;
            let sy = y - dy * dist;
            if let Some(uid) = self.underground_at(sx, sy) {
                if let Some(ug) = self.undergrounds.get(uid) {
                    if ug.dir == dir {
                        if ug.is_exit {
                            return false;
                        }
                        // Hay una entrada aguas arriba; si aún no tiene salida más cercana, emparejamos!
                        return self
                            .find_underground_exit(Position { x: sx, y: sy }, dir)
                            .is_none();
                    }
                }
            }
        }
        false
    }

    pub fn try_spawn_underground(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        is_exit: bool,
    ) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        Ok(self.spawn_underground(x, y, dir, is_exit))
    }

    pub fn try_spawn_inserter(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        filter: Option<ItemType>,
    ) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        Ok(self.spawn_inserter(x, y, dir, filter))
    }

    pub fn try_spawn_smelter(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        craft_time: f32,
    ) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::TWO)?;
        Ok(self.spawn_smelter(x, y, dir, craft_time))
    }

    pub fn try_spawn_assembler(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        recipe: RecipeId,
    ) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::TWO)?;
        Ok(self.spawn_assembler(x, y, dir, recipe))
    }

    pub fn try_spawn_splitter(&mut self, x: i32, y: i32, dir: Dir) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        Ok(self.spawn_splitter(x, y, dir))
    }

    pub fn try_spawn_silo(&mut self, x: i32, y: i32) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        Ok(self.spawn_silo(x, y))
    }

    pub fn try_spawn_lab(&mut self, x: i32, y: i32, dir: Dir) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::TWO)?;
        Ok(self.spawn_lab(x, y, dir))
    }

    pub fn try_spawn_power_pole(&mut self, x: i32, y: i32) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        Ok(self.spawn_power_pole(x, y))
    }

    pub fn try_spawn_coal_generator(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
    ) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::TWO)?;
        Ok(self.spawn_coal_generator(x, y, dir))
    }

    /// El muelle deja libres las dos cintas frontales; busca una plaza alternativa si hay obstáculos.
    pub fn truck_dock(&self, id: EntityId) -> Option<(i32, i32)> {
        let p = *self.positions.get(id)?;
        let d = self.depots.get(id)?;
        let primary = systems::depot_dock_cell(p, d.dir);
        let candidates = [
            primary,
            (p.x + 3, p.y),
            (p.x + 3, p.y + 1),
            (p.x, p.y + 3),
            (p.x + 1, p.y + 3),
            (p.x - 2, p.y + 1),
            (p.x - 2, p.y),
            (p.x + 1, p.y - 2),
            (p.x, p.y - 2),
        ];
        candidates.into_iter().find(|&(x, y)| {
            !self.is_occupied(x, y) && !is_ev07_cell(x, y) && self.prop_at_cell(x, y).is_none()
        })
    }
    pub fn depot_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.depots.get(id).is_some())
    }
    pub fn try_spawn_depot(&mut self, x: i32, y: i32, dir: Dir) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::TWO)?;
        Ok(self.spawn_depot(x, y, dir))
    }
    pub fn set_depot_target(&mut self, home: EntityId, target: EntityId) -> bool {
        if home == target || self.depots.get(home).is_none() || self.depots.get(target).is_none() {
            return false;
        }
        let d = self.depots.get_mut(home).unwrap();
        d.role = DepotRole::Send;
        d.target_depot = Some(target);
        let d = self.depots.get_mut(target).unwrap();
        d.role = DepotRole::Receive;
        d.target_depot = None;
        true
    }
    /// A* borné, déterministe; coûts entiers, chaussées privilégiées. Aucune téléportation en cas d'échec.
    pub fn compute_truck_route(&self, start: (i32, i32), goal: (i32, i32)) -> Vec<(f32, f32)> {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        let minx = start.0.min(goal.0).saturating_sub(24);
        let maxx = start.0.max(goal.0).saturating_add(24);
        let miny = start.1.min(goal.1).saturating_sub(24);
        let maxy = start.1.max(goal.1).saturating_add(24);
        let heuristic = |p: (i32, i32)| (p.0.abs_diff(goal.0) + p.1.abs_diff(goal.1)) * 7;
        let mut open = BinaryHeap::new();
        let mut cost = BTreeMap::new();
        let mut prev = BTreeMap::new();
        cost.insert(start, 0u32);
        open.push(Reverse((heuristic(start), 0u32, start)));
        for _ in 0..50000 {
            let Some(Reverse((_, g, p))) = open.pop() else {
                break;
            };
            if cost.get(&p) != Some(&g) {
                continue;
            }
            if p == goal {
                let mut path = vec![p];
                let mut c = p;
                while c != start {
                    c = prev[&c];
                    path.push(c);
                }
                path.reverse();
                return path
                    .into_iter()
                    .skip(1)
                    .map(|(x, y)| (x as f32 + 0.5, y as f32 + 0.5))
                    .collect();
            }
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let n = (p.0 + dx, p.1 + dy);
                if n.0 < minx || n.0 > maxx || n.1 < miny || n.1 > maxy {
                    continue;
                }
                if self.is_occupied(n.0, n.1)
                    || is_ev07_cell(n.0, n.1)
                    || self.prop_at_cell(n.0, n.1).is_some()
                {
                    continue;
                }
                let ng = g + if self.has_slab(n.0, n.1) { 7 } else { 10 };
                if ng < *cost.get(&n).unwrap_or(&u32::MAX) {
                    cost.insert(n, ng);
                    prev.insert(n, p);
                    open.push(Reverse((ng + heuristic(n), ng, n)));
                }
            }
        }
        Vec::new()
    }
}
