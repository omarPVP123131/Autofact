//! World: initialization responsibility.
use super::*;

impl World {
    pub fn new() -> Self {
        World {
            topology_revision: super::belt_removal::next_topology_revision(),
            entities: EntityAllocator::new(),
            positions: ComponentStore::new(),
            footprints: ComponentStore::new(),
            miners: ComponentStore::new(),
            belts: ComponentStore::new(),
            undergrounds: ComponentStore::new(),
            inserters: ComponentStore::new(),
            smelters: ComponentStore::new(),
            assemblers: ComponentStore::new(),
            splitters: ComponentStore::new(),
            silos: ComponentStore::new(),
            labs: ComponentStore::new(),
            power_poles: ComponentStore::new(),
            coal_generators: ComponentStore::new(),
            depots: ComponentStore::new(),
            trucks: ComponentStore::new(),
            resources: BTreeMap::new(),
            vein_stock: BTreeMap::new(),
            disabled_entities: BTreeSet::new(),
            require_veins: false,
            require_power: false,
            power: PowerState::default(),
            planet_seed: DEFAULT_PLANET_SEED,
            procedural_planet: false,
            chunks: BTreeMap::new(),
            generated_chunks: BTreeSet::new(),
            explored_chunks: BTreeSet::new(),
            backpack: ItemBag::new(),
            logistic_network_unlocked: true,
            research: ResearchState::new(),
            pod_lab: PodResearchCore::default(),
            pod_cargo: ItemBag::new(),
            hand_craft: HandCraftState::default(),
            anchors: BTreeMap::new(),
            spatial: BTreeMap::new(),
        }
    }

    pub(in crate::world) fn init_default_pod_cargo(&mut self) {
        self.pod_cargo.add(ItemType::Plate, 16);
        self.pod_cargo.add(ItemType::CopperPlate, 10);
        self.pod_cargo.add(ItemType::Coal, 6);
        self.pod_cargo.add(ItemType::IronGear, 4);
        self.pod_cargo.add(ItemType::CopperWire, 4);
        self.pod_cargo.add(ItemType::Wood, 8);
    }

    /// Escenario de demostración de Fase 1:
    /// Vetas geológicas → Mineros en 4 direcciones → Fundiciones 2×2 (`Ore → Plate`)
    /// → Splitters direccionales 1×1 → Silos de almacenamiento.
    pub fn demo() -> Self {
        let mut w = Self::new();
        w.require_veins = true;

        // 1) Veta Noroeste
        for &(vx, vy) in &[
            (2, 5),
            (3, 5),
            (4, 5),
            (2, 6),
            (3, 6),
            (4, 6),
            (3, 7),
            (4, 7),
        ] {
            w.set_resource(vx, vy, ItemType::Ore);
        }

        // 2) Veta Suroeste
        for &(vx, vy) in &[(3, 14), (4, 14), (3, 15), (4, 15), (5, 15), (4, 16)] {
            w.set_resource(vx, vy, ItemType::Ore);
        }

        // 3) Veta Este
        for &(vx, vy) in &[
            (22, 11),
            (23, 11),
            (21, 12),
            (22, 12),
            (23, 12),
            (22, 13),
            (23, 13),
        ] {
            w.set_resource(vx, vy, ItemType::Ore);
        }

        // --- Complejo Norte: 2 Mineros -> Fundición 2×2 (8,6..9,7) -> Splitter (13,6) -> Silo (18,7) ---
        w.spawn_miner_dir(4, 6, Dir::East, 0.75, ItemType::Ore);
        for x in 5..8 {
            w.spawn_belt(x, 6, Dir::East);
        }
        w.spawn_miner_dir(4, 7, Dir::East, 0.90, ItemType::Ore);
        for x in 5..8 {
            w.spawn_belt(x, 7, Dir::East);
        }
        // Fundición 2×2 alimentada por sus 2 tolvas traseras (fila 6 y fila 7)
        w.spawn_smelter(8, 6, Dir::East, 1.15);

        // Las 2 bocas frontales (10,6) y (10,7) convergen hacia el Splitter en (13,6)
        w.spawn_belt(10, 6, Dir::East);
        w.spawn_belt(11, 6, Dir::East);
        w.spawn_belt(12, 6, Dir::East);
        w.spawn_belt(10, 7, Dir::East);
        w.spawn_belt(11, 7, Dir::North); // se fusiona con la línea principal en (11,6)

        // Splitter direccional 1×1 en (13,6) repartiendo placas 50% / 50% (Frente y Derecha/Sur)
        w.spawn_splitter(13, 6, Dir::East);
        // Rama A (frontal): (14,6)..(18,6) -> gira al Sur hacia la boca Norte del Silo (18,7)
        for x in 14..18 {
            w.spawn_belt(x, 6, Dir::East);
        }
        w.spawn_belt(18, 6, Dir::South);
        // Rama B (derecha/Sur): (13,7)..(17,7) -> entra por la boca Oeste del Silo (18,7)
        for x in 13..18 {
            w.spawn_belt(x, 7, Dir::East);
        }
        w.spawn_silo(18, 7);

        // --- Complejo Sur: 2 Fundiciones opuestas (Oeste y Este) convergiendo al Silo central (13,12) ---
        w.spawn_miner_dir(4, 14, Dir::North, 0.80, ItemType::Ore);
        w.spawn_belt(4, 13, Dir::North);
        for x in 4..7 {
            w.spawn_belt(x, 12, Dir::East);
        }
        w.spawn_smelter(7, 12, Dir::East, 1.25);
        for x in 9..13 {
            w.spawn_belt(x, 12, Dir::East);
        }
        w.spawn_belt(9, 13, Dir::East);
        w.spawn_belt(10, 13, Dir::North);

        // Fundición Este mirando al Oeste (16,12..17,13) alimentada por minero Oeste en (21,12)
        w.spawn_miner_dir(21, 12, Dir::West, 0.85, ItemType::Ore);
        for x in (18..=20).rev() {
            w.spawn_belt(x, 12, Dir::West);
        }
        w.spawn_smelter(16, 12, Dir::West, 1.25);
        w.spawn_belt(15, 12, Dir::West);
        w.spawn_belt(14, 12, Dir::West);
        w.spawn_belt(15, 13, Dir::West);
        w.spawn_belt(14, 13, Dir::North);

        let central_silo = w.spawn_silo(13, 12);
        if let Some(s) = w.silos.get_mut(central_silo) {
            // Reserva inicial para poder ampliar de inmediato en Modo Costos
            s.plate_count = 25;
        }

        // --- Muestra en vivo Fase 2A (Logística Híbrida 3D): Brazo Insertador + Túnel Subterráneo + Filtro ---
        // 1) Minero extra en (3,7) -> cinta (3,8..8,8) -> Brazo Insertador con filtro `Ore` en (8,8) cargando la Fundición Norte (8,6)
        w.spawn_miner_dir(3, 7, Dir::South, 1.05, ItemType::Ore);
        for x in 3..8 {
            w.spawn_belt(x, 8, Dir::East);
        }
        w.spawn_belt(8, 9, Dir::North);
        let ins_ore = w.spawn_inserter(8, 8, Dir::North, Some(ItemType::Ore));
        let _ = ins_ore;
        // Reorientar (7,8)->(8,9) para que el brazo (8,8) tome de (8,9) detrás suyo y deposite en la Fundición (8,7) delante suyo
        if let Some(bid) = w.belt_at(7, 8) {
            if let Some(b) = w.belts.get_mut(bid) {
                b.dir = Dir::South;
            }
        }
        w.spawn_belt(7, 9, Dir::East);

        // 2) Puente Subterráneo Norte-Sur: Brazo con filtro `Plate` en (15,11) toma placas de la línea Este (15,12)
        // y las envía por Cinta Subterránea desde (15,8) cruzando BAJO el doble bus (15,7) y (15,6) hasta salir en (15,5) -> Silo Norte (18,7)!
        w.spawn_inserter(15, 11, Dir::North, Some(ItemType::Plate));
        w.spawn_belt(15, 10, Dir::North);
        w.spawn_belt(15, 9, Dir::North);
        w.spawn_underground(15, 8, Dir::North, false); // Entrada (Bajada)
        w.spawn_underground(15, 5, Dir::North, true); // Salida (Subida tras cruzar 2 cintas activas!)
        for x in 15..18 {
            w.spawn_belt(x, 4, Dir::East);
        }
        w.spawn_belt(18, 4, Dir::South);
        w.spawn_belt(18, 5, Dir::South);

        // --- Muestra en vivo Fase 2B.1: Veta de Malaquita/Cobre + Fundición Auto + 3 Ensambladoras Mk.1 (2×2) ---
        w.logistic_network_unlocked = false;
        w.backpack.add(ItemType::Plate, 40);
        w.backpack.add(ItemType::CopperPlate, 20);

        for &(cx, cy) in &[(23, 2), (24, 2), (23, 3), (24, 3), (24, 4)] {
            w.set_resource(cx, cy, ItemType::CopperOre);
        }
        // Minero de Cobre (23,3) -> Cinta (22,3) -> Fundición Auto (20,2..21,3) produciendo Placa Cu
        w.spawn_miner_dir(23, 3, Dir::West, 0.75, ItemType::CopperOre);
        w.spawn_belt(22, 3, Dir::West);
        w.spawn_smelter(20, 2, Dir::South, 1.05);
        w.spawn_belt(20, 4, Dir::South);
        w.spawn_belt(21, 4, Dir::South);

        // Ensambladora #1 (20,5..21,6): `1 Placa Cu -> 2 Bobinas Cu`
        w.spawn_assembler(20, 5, Dir::South, RecipeId::CopperWire);
        w.spawn_belt(20, 7, Dir::East);
        w.spawn_belt(21, 7, Dir::South);

        // Inserter directo (18,8) toma `Placa Fe` del Silo (18,7) e inyecta en Ensambladora #2 (17,9..18,10): `Engranaje Fe`
        w.spawn_inserter(18, 8, Dir::South, Some(ItemType::Plate));
        w.spawn_assembler(17, 9, Dir::East, RecipeId::IronGear);
        w.spawn_belt(19, 10, Dir::North);
        w.spawn_belt(19, 9, Dir::East);
        w.spawn_belt(20, 9, Dir::East);

        // Ensambladora #3 (21,8..22,9): combina `Engranaje Fe + 2 Bobinas Cu -> Módulo Telemetría Mk.1`
        // reparte entre el Silo tecnológico (24,8) y el complejo de 2 Laboratorios Modulares 2×2 encadenados (26,7 -> 26,10)
        w.spawn_assembler(21, 8, Dir::East, RecipeId::TelemetryModule);
        w.spawn_splitter(23, 8, Dir::East);
        for x in 23..26 {
            w.spawn_belt(x, 7, Dir::East);
        }
        w.spawn_belt(23, 9, Dir::East);
        w.spawn_belt(24, 9, Dir::North);
        let tech_silo = w.spawn_silo(24, 8);
        if let Some(ts) = w.silos.get_mut(tech_silo) {
            ts.add_item(ItemType::Circuit, 2);
        }

        // --- Muestra en vivo Fase 2B.2: 2 Laboratorios Modulares 2×2 encadenados por Brazo 3D investigando en vivo ---
        w.research.unlock(TechId::ModularLabs);
        w.research.active_tech = None;
        w.backpack.add(ItemType::Circuit, 4);
        let lab1 = w.spawn_lab(26, 7, Dir::East);
        if let Some(l1) = w.labs.get_mut(lab1) {
            l1.modules = 3;
        }
        // Encadenamiento estilo Factorio: el Brazo (26,9) pasa módulos excedentes del Lab #1 (26,7) al Lab #2 (26,10)
        w.spawn_inserter(26, 9, Dir::South, Some(ItemType::Circuit));
        w.spawn_lab(26, 10, Dir::East);

        // --- Fase 3A: Apertura Planetaria por Semilla (Chunks 32×32) + Avanzada de Carbón al Este ---
        w.planet_seed = DEFAULT_PLANET_SEED;
        w.procedural_planet = true;
        w.pave_landing_zone();
        w.ensure_chunks_around(14, 10, 2);
        w.explore_chunks_around(14, 10, 1);
        w.explore_chunks_around(40, 10, 1);

        // Localizar la veta procedural de Carbón Antracita al Este en el Chunk `(1, 0)` y tender calzada FICSIT + Minero
        let mut coal_target: Option<(i32, i32)> = None;
        for (&(vx, vy), &it) in &w.resources {
            if it == ItemType::Coal && (35..=48).contains(&vx) && (3..=17).contains(&vy) {
                match coal_target {
                    None => coal_target = Some((vx, vy)),
                    Some((best_x, _)) if vx < best_x => coal_target = Some((vx, vy)),
                    _ => {}
                }
            }
        }
        if let Some((cvx, cvy)) = coal_target {
            for rx in 29..=cvx {
                for ry in (cvy - 2)..=(cvy + 3) {
                    if !w.resources.contains_key(&(rx, ry)) {
                        let _ = w.place_slab(rx, ry, BuildMode::Sandbox);
                    }
                }
            }
            let silo_x = 33;
            w.spawn_miner_dir(cvx, cvy, Dir::West, 0.70, ItemType::Coal);
            for bx in (silo_x + 1)..cvx {
                w.spawn_belt(bx, cvy, Dir::West);
            }
            if w.resource_at(cvx, cvy + 1) == Some(ItemType::Coal) {
                w.spawn_miner_dir(cvx, cvy + 1, Dir::West, 0.75, ItemType::Coal);
                for bx in (silo_x + 1)..cvx {
                    w.spawn_belt(bx, cvy + 1, Dir::West);
                }
                if silo_x + 1 < cvx {
                    if let Some(bid) = w.belt_at(silo_x + 1, cvy + 1) {
                        if let Some(b) = w.belts.get_mut(bid) {
                            b.dir = Dir::North;
                        }
                    }
                } else {
                    w.spawn_belt(silo_x, cvy + 1, Dir::North);
                }
            }
            let coal_silo = w.spawn_silo(silo_x, cvy);
            if let Some(cs) = w.silos.get_mut(coal_silo) {
                cs.add_item(ItemType::Coal, 14);
            }

            // --- Fase 3B: Central Térmica de Carbón (2 Generadores 2×2 = +30 MW) + Red de Catenarias 3D ---
            w.spawn_inserter(silo_x - 1, cvy, Dir::West, Some(ItemType::Coal));
            let gen1 = w.spawn_coal_generator(silo_x - 3, cvy - 1, Dir::North);
            if let Some(g1) = w.coal_generators.get_mut(gen1) {
                g1.coal = 6;
                g1.burn_timer = 3.2;
            }
            w.spawn_inserter(silo_x, cvy - 1, Dir::North, Some(ItemType::Coal));
            let gen2 = w.spawn_coal_generator(silo_x - 1, cvy - 3, Dir::North);
            if let Some(g2) = w.coal_generators.get_mut(gen2) {
                g2.coal = 6;
                g2.burn_timer = 1.8;
            }

            // Puente de Postes Eléctricos 3D desde la fábrica hacia la Central Térmica Este
            w.spawn_power_pole(34, cvy - 1);
            if (cvy - 9).abs() > 6 {
                let mid_y = (9 + cvy - 1) / 2;
                w.spawn_power_pole(31, mid_y);
            }
        }

        // Dorsal eléctrica principal desde EV-07 (`15 MW` + `30 MW` Carbón = `45 MW` totales)
        w.require_power = true;
        for &(px, py) in &[(6, 9), (14, 10), (20, 8), (20, 13), (22, 2), (28, 9)] {
            if !w.is_occupied(px, py) {
                w.spawn_power_pole(px, py);
            }
        }
        w.init_default_pod_cargo();
        w.explore_chunks_around(6, 10, 1);
        w.refresh_power();

        w
    }

    /// Escenario limpio de progresión ("Nueva Partida") con la semilla estándar.
    pub fn starter() -> Self {
        Self::starter_with_seed(DEFAULT_PLANET_SEED)
    }

    /// Escenario limpio de progresión ("Nueva Partida") sobre cualquier semilla planetaria `u64`:
    /// Vetas intactas de Hierro y Malaquita/Cobre en la Zona Cero + Planeta Abierto `32×32` +
    /// Micro-Reactor `EV-07` (`15 MW`) con Poste inicial en `(6, 9)` + `36 Placas Fe` en Mochila + Bodega `EV-07`.
    pub fn starter_with_seed(seed: u64) -> Self {
        let mut w = Self::new();
        w.require_veins = true;
        w.require_power = true;
        w.planet_seed = seed;
        w.procedural_planet = true;
        w.logistic_network_unlocked = false;
        w.backpack.add(ItemType::Plate, 36);
        w.init_default_pod_cargo();

        for &(vx, vy) in &[
            (4, 6),
            (5, 6),
            (6, 6),
            (4, 7),
            (5, 7),
            (6, 7),
            (5, 8),
            (6, 8),
        ] {
            w.set_resource(vx, vy, ItemType::Ore);
        }

        for &(vx, vy) in &[(5, 13), (6, 13), (5, 14), (6, 14), (7, 14), (6, 15)] {
            w.set_resource(vx, vy, ItemType::Ore);
        }

        for &(vx, vy) in &[
            (20, 10),
            (21, 10),
            (19, 11),
            (20, 11),
            (21, 11),
            (20, 12),
            (21, 12),
        ] {
            w.set_resource(vx, vy, ItemType::Ore);
        }

        // Veta Noreste de Malaquita / Cobre Nativo lista para desbloquear Ensambladoras Mk.1
        for &(cx, cy) in &[
            (19, 4),
            (20, 4),
            (21, 4),
            (19, 5),
            (20, 5),
            (21, 5),
            (20, 6),
        ] {
            w.set_resource(cx, cy, ItemType::CopperOre);
        }

        w.spawn_silo(13, 10);
        // Poste inicial conectado por catenaria 3D al micro-reactor de `EV-07` (`15 MW`), cubriendo la primera línea Fe `(3..=9, 6..=12)`
        w.spawn_power_pole(6, 9);
        w.pave_landing_zone();
        w.ensure_chunks_around(10, 10, 2);
        w.explore_chunks_around(8, 10, 1);
        w.refresh_power();
        w
    }
}
