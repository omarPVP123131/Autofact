//! World: terrain responsibility.
use super::*;

impl World {
    // ---- Capa de Planeta Abierto `32×32` y Losas Industriales FICSIT ----

    /// Garantiza que el `ChunkCoord` indicado haya sido generado determinísticamente si `procedural_planet` está activo.
    pub fn ensure_chunk_generated(&mut self, coord: ChunkCoord) {
        if !self.procedural_planet {
            return;
        }
        if self.generated_chunks.insert(coord) {
            let (gen_chunk, veins) = generate_chunk(self.planet_seed, coord);
            if let Some(existing) = self.chunks.get_mut(&coord) {
                existing.biome = gen_chunk.biome;
                existing.props = gen_chunk.props;
            } else {
                self.chunks.insert(coord, gen_chunk);
            }
            for (vx, vy, kind) in veins {
                if self.vein_stock.get(&(vx, vy)) != Some(&0) {
                    self.resources.entry((vx, vy)).or_insert(kind);
                }
            }
        }
    }

    /// Materializa bajo demanda todos los chunks `32×32` en un radio `radius_chunks` alrededor de `(center_gx, center_gy)`.
    pub fn ensure_chunks_around(&mut self, center_gx: i32, center_gy: i32, radius_chunks: i32) {
        if !self.procedural_planet {
            return;
        }
        let center = ChunkCoord::from_cell(center_gx, center_gy);
        for dy in -radius_chunks..=radius_chunks {
            for dx in -radius_chunks..=radius_chunks {
                self.ensure_chunk_generated(ChunkCoord::new(center.cx + dx, center.cy + dy));
            }
        }
    }

    /// Marca como explorados por el Pionero/Radar los chunks en radio `radius_chunks` alrededor de `(center_gx, center_gy)`.
    pub fn explore_chunks_around(&mut self, center_gx: i32, center_gy: i32, radius_chunks: i32) {
        let center = ChunkCoord::from_cell(center_gx, center_gy);
        for dy in -radius_chunks..=radius_chunks {
            for dx in -radius_chunks..=radius_chunks {
                let c = ChunkCoord::new(center.cx + dx, center.cy + dy);
                self.ensure_chunk_generated(c);
                self.explored_chunks.insert(c);
            }
        }
    }

    #[inline]
    pub fn explored_chunk_count(&self) -> usize {
        self.explored_chunks.len()
    }

    #[inline]
    pub fn is_chunk_explored(&self, coord: ChunkCoord) -> bool {
        !self.procedural_planet || self.explored_chunks.contains(&coord)
    }

    #[inline]
    pub fn biome_at(&self, gx: i32, gy: i32) -> BiomeKind {
        biome_at_cell(self.planet_seed, gx, gy)
    }

    /// Devuelve `true` si la celda `(x, y)` tiene una **Losa Industrial FICSIT** pavimentada.
    #[inline]
    pub fn has_slab(&self, x: i32, y: i32) -> bool {
        let (coord, lx, ly) = split_cell_coord(x, y);
        self.chunks
            .get(&coord)
            .map(|ch| ch.has_slab(lx, ly))
            .unwrap_or(false)
    }

    pub(in crate::world) fn set_slab_raw(&mut self, x: i32, y: i32, paved: bool) -> bool {
        let (coord, lx, ly) = split_cell_coord(x, y);
        let seed = self.planet_seed;
        let ch = self
            .chunks
            .entry(coord)
            .or_insert_with(|| ChunkData::new_empty(coord, biome_at_chunk(seed, coord)));
        ch.set_slab(lx, ly, paved)
    }

    /// Pavimenta la plataforma histórica de aterrizaje `0..30 × 0..20`, dejando descubiertas
    /// las canteras naturales de mineral para que las vetas conserven su lecho geológico.
    pub fn pave_landing_zone(&mut self) {
        for gy in 0..20 {
            for gx in 0..30 {
                let mut near_vein = false;
                'check: for vy in (gy - 1)..=(gy + 1) {
                    for vx in (gx - 1)..=(gx + 1) {
                        if self.resources.contains_key(&(vx, vy)) {
                            near_vein = true;
                            break 'check;
                        }
                    }
                }
                if !near_vein {
                    self.set_slab_raw(gx, gy, true);
                }
            }
        }
    }

    /// Verifica si se puede pavimentar **Losa Industrial FICSIT** en `(x, y)`.
    /// Devuelve `Ok(false)` si ya estaba pavimentada (sin costo), `Ok(true)` si colocaría una nueva losa.
    /// Devuelve el elemento natural/orbital activo en `(x, y)` si la celda no está pavimentada ni ocupada.
    #[inline]
    pub fn prop_at_cell(&self, x: i32, y: i32) -> Option<SurfaceProp> {
        if self.is_occupied(x, y) || self.has_slab(x, y) || is_ev07_cell(x, y) {
            return None;
        }
        let (coord, lx, ly) = split_cell_coord(x, y);
        self.chunks
            .get(&coord)
            .and_then(|ch| ch.prop_at(lx as u8, ly as u8))
    }

    /// Cosecha o despeja un elemento superficial en `(x, y)` y entrega su botín a la Mochila si `grant_loot` es `true`.
    pub fn clear_prop_at_cell(
        &mut self,
        x: i32,
        y: i32,
        grant_loot: bool,
    ) -> Option<(PropKind, ItemBag)> {
        self.ensure_chunk_generated(ChunkCoord::from_cell(x, y));
        let (coord, lx, ly) = split_cell_coord(x, y);
        let prop = self
            .chunks
            .get_mut(&coord)
            .and_then(|ch| ch.clear_prop_at(lx as u8, ly as u8))?;
        let loot = prop.kind.harvest_loot(coord);
        if grant_loot {
            for it in ItemType::ALL {
                let c = loot.get(it);
                if c > 0 {
                    self.backpack.add(it, c);
                }
            }
        }
        Some((prop.kind, loot))
    }

    /// Consulta si `(x, y)` es un objetivo válido para el Láser Extractor del Pionero (`Prop` o `Vein` libre).
    pub fn laser_target_at(&self, x: i32, y: i32) -> Option<LaserTarget> {
        if self.is_occupied(x, y) || is_ev07_cell(x, y) {
            return None;
        }
        if let Some(prop) = self.prop_at_cell(x, y) {
            return Some(LaserTarget::Prop(prop.kind));
        }
        if let Some(vein) = self.resource_at(x, y) {
            return Some(LaserTarget::Vein(vein));
        }
        None
    }

    /// Completa un pulso de extracción del Láser del Pionero sobre `(x, y)` y deposita el botín directamente en la Mochila.
    pub fn harvest_laser_target(&mut self, x: i32, y: i32) -> Option<(LaserTarget, ItemBag)> {
        if self.is_occupied(x, y) || is_ev07_cell(x, y) {
            return None;
        }
        if self.prop_at_cell(x, y).is_some() {
            let (pk, loot) = self.clear_prop_at_cell(x, y, true)?;
            return Some((LaserTarget::Prop(pk), loot));
        }
        if let Some(vein_item) = self.extract_vein_unit(x, y) {
            let mut loot = ItemBag::new();
            loot.add(vein_item, 1);
            self.backpack.add(vein_item, 1);
            return Some((LaserTarget::Vein(vein_item), loot));
        }
        None
    }

    pub fn can_place_slab(&self, x: i32, y: i32, mode: BuildMode) -> Result<bool, PlaceError> {
        if is_ev07_cell(x, y) {
            return Err(PlaceError::ReservedByPod);
        }
        if let Some(prop) = self.prop_at_cell(x, y) {
            if matches!(prop.kind, PropKind::OrbitalWreck | PropKind::MineralBoulder) {
                return Err(PlaceError::BlockedByProp(prop.kind));
            }
        }
        if self.resource_at(x, y).is_some() {
            return Err(PlaceError::CannotPaveVein);
        }
        if self.has_slab(x, y) {
            return Ok(false);
        }
        if mode == BuildMode::Cost {
            let available = self.available_for_build(ItemType::Plate);
            if available < 1 {
                return Err(PlaceError::InsufficientPlates {
                    needed: 1,
                    available,
                });
            }
        }
        Ok(true)
    }

    /// Pavimenta una **Losa Industrial FICSIT** (`1×1`, `1 Placa Fe` en `BuildMode::Cost`) en `(x, y)`.
    /// Se puede pavimentar incluso debajo de cintas o máquinas ya instaladas!
    pub fn place_slab(&mut self, x: i32, y: i32, mode: BuildMode) -> Result<bool, PlaceError> {
        let newly_placed = self.can_place_slab(x, y, mode)?;
        if !newly_placed {
            return Ok(false);
        }
        if mode == BuildMode::Cost {
            let ok = self.spend_item(ItemType::Plate, 1);
            debug_assert!(ok);
        }
        self.ensure_chunk_generated(ChunkCoord::from_cell(x, y));
        // Despejar automáticamente vegetación o afloramientos menores y entregar su biomasa/mena a la Mochila
        if self.prop_at_cell(x, y).is_some() {
            let _ = self.clear_prop_at_cell(x, y, mode == BuildMode::Cost);
        }
        let changed = self.set_slab_raw(x, y, true);
        Ok(changed)
    }

    /// Levanta la **Losa Industrial FICSIT** en `(x, y)` (reembolsando `1 Placa Fe` en `BuildMode::Cost`).
    pub fn remove_slab(&mut self, x: i32, y: i32, mode: BuildMode) -> bool {
        if !self.has_slab(x, y) {
            return false;
        }
        let removed = self.set_slab_raw(x, y, false);
        if removed && mode == BuildMode::Cost {
            self.backpack.add(ItemType::Plate, 1);
        }
        removed
    }

    // ---- Capa de recursos del terreno (vetas) ----

    pub fn set_resource(&mut self, x: i32, y: i32, item: ItemType) {
        self.resources.insert((x, y), item);
        self.vein_stock.remove(&(x, y));
    }

    pub fn remove_resource(&mut self, x: i32, y: i32) -> Option<ItemType> {
        self.vein_stock.insert((x, y), 0);
        self.resources.remove(&(x, y))
    }

    #[inline]
    pub fn resource_at(&self, x: i32, y: i32) -> Option<ItemType> {
        self.resources.get(&(x, y)).copied()
    }

    /// La zona inicial dura varios minutos; los yacimientos remotos son más ricos.
    pub fn initial_vein_amount(&self, x: i32, y: i32) -> u32 {
        let distance = (x as i64 - 10).abs() + (y as i64 - 10).abs();
        let variation = ((x as u64)
            .wrapping_mul(73)
            .wrapping_add((y as u64).wrapping_mul(137))
            .wrapping_add(self.planet_seed)
            % 121) as u32;
        if distance < 40 {
            480 + variation
        } else {
            1200 + distance.min(1000) as u32 * 8 + variation
        }
    }
    pub fn vein_remaining(&self, x: i32, y: i32) -> u32 {
        if !self.resources.contains_key(&(x, y)) {
            return 0;
        }
        self.vein_stock
            .get(&(x, y))
            .copied()
            .unwrap_or_else(|| self.initial_vein_amount(x, y))
    }
    pub fn extract_vein_unit(&mut self, x: i32, y: i32) -> Option<ItemType> {
        let it = self.resource_at(x, y)?;
        let n = self.vein_remaining(x, y);
        if n == 0 {
            return None;
        }
        self.vein_stock.insert((x, y), n - 1);
        if n == 1 {
            self.resources.remove(&(x, y));
        }
        Some(it)
    }
}
