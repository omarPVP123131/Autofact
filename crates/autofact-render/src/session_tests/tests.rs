use super::*;
fn instance_glow(scene: &[f32], mesh: MeshId) -> f32 {
    let offset = SCENE3D_HEADER_FLOATS
        + (0..mesh as usize)
            .map(|i| scene[SCENE3D_COUNTS_OFFSET + i] as usize * SCENE3D_INST_FLOATS)
            .sum::<usize>();
    assert!(scene[SCENE3D_COUNTS_OFFSET + mesh as usize] > 0.0);
    scene[offset + 11]
}
#[test]
fn furnace_heat_lights_and_smoke_follow_real_prerequisites_without_mutating_world() {
    let mut w = World::new();
    w.require_power = false;
    let id = w.spawn_smelter(8, 8, Dir::East, 1.0);
    w.smelters.get_mut(id).unwrap().input_ore = 3;
    let mut s = Session::new(w, HudConfig::maximal(), 1600, 1200);
    s.cam.enable_orbit_3d(1600.0, 1200.0);
    s.cam.center_on(9.0 * 32.0, 9.0 * 32.0, 1600.0, 1200.0);
    let mut scene = Vec::new();
    for state in 0..5 {
        s.world.disabled_entities.remove(&id);
        s.world.require_power = false;
        let sm = s.world.smelters.get_mut(id).unwrap();
        sm.input_ore = 3;
        sm.output_plates = 0;
        match state {
            1 => {
                s.world.disabled_entities.insert(id);
            }
            2 => {
                s.world.smelters.get_mut(id).unwrap().input_ore = 0;
            }
            3 => {
                s.world.smelters.get_mut(id).unwrap().output_plates =
                    autofact_core::systems::SMELTER_MAX_OUTPUT;
            }
            4 => {
                s.world.require_power = true;
            }
            _ => {}
        }
        let before = s.world.save_to_string();
        s.pack_3d_scene(2048.0, &mut scene);
        assert_eq!(before, s.world.save_to_string());
        if state == 0 {
            assert!(instance_glow(&scene, MeshId::SmelterCrucible) > 0.5);
            assert!(scene[94] > 0.0 && scene[95] > 0.0);
        } else {
            assert_eq!(
                instance_glow(&scene, MeshId::SmelterCrucible),
                0.0,
                "state {state}"
            );
            assert_eq!(scene[95], 0.0, "smoke still emitted in state {state}");
        }
    }
}
#[test]
fn generator_fire_turns_off_when_disabled_or_out_of_fuel() {
    let mut w = World::new();
    w.require_power = false;
    let id = w.spawn_coal_generator(8, 8, Dir::East);
    w.coal_generators.get_mut(id).unwrap().coal = 5;
    let mut s = Session::new(w, HudConfig::maximal(), 1600, 1200);
    s.cam.enable_orbit_3d(1600.0, 1200.0);
    s.cam.center_on(9.0 * 32.0, 9.0 * 32.0, 1600.0, 1200.0);
    let mut scene = Vec::new();
    s.pack_3d_scene(2048.0, &mut scene);
    assert!(instance_glow(&scene, MeshId::CoalGenBody) > 0.5);
    s.world.disabled_entities.insert(id);
    s.pack_3d_scene(2048.0, &mut scene);
    assert_eq!(instance_glow(&scene, MeshId::CoalGenBody), 0.0);
    s.world.disabled_entities.remove(&id);
    s.world.coal_generators.get_mut(id).unwrap().coal = 0;
    s.pack_3d_scene(2048.0, &mut scene);
    assert_eq!(instance_glow(&scene, MeshId::CoalGenBody), 0.0);
}
#[test]
fn junction_connection_morph_is_identical_in_color_and_shadow_passes() {
    let extract = |s: &'static str| {
        s.split("vec3 connectedBeltPosition")
            .nth(1)
            .unwrap()
            .split("void main()")
            .next()
            .unwrap()
    };
    assert_eq!(
        extract(include_str!("../../shaders/mesh3d.vert.glsl")),
        extract(include_str!("../../shaders/shadow3d.vert.glsl"))
    );
}

#[test]
fn v09_lab_inspector_and_selection_are_local_not_global() {
    let mut w = World::new();
    w.research.unlock(TechId::ModularLabs);
    w.research.active_tech = Some(TechId::LogisticNetwork);
    let a = w.spawn_lab(4, 4, Dir::East);
    let b = w.spawn_lab(8, 4, Dir::East);
    let mut s = Session::new(w, HudConfig::maximal(), WIDTH, HEIGHT);
    s.selected_cell = Some((4, 4));
    assert_eq!(s.selected_project(), None);
    assert!(s
        .compute_machine_ui()
        .unwrap()
        .detail_b
        .contains("Sin proyecto"));
    s.set_research_tech(TechId::AssemblerMk2);
    assert_eq!(
        s.world.labs.get(a).unwrap().project,
        Some(TechId::AssemblerMk2)
    );
    assert_eq!(s.world.labs.get(b).unwrap().project, None);
    assert_eq!(s.world.research.active_tech, Some(TechId::LogisticNetwork));
    match s.compute_machine_ui().unwrap().control {
        MachineControlKind::ResearchTree { active_tech, .. } => {
            assert_eq!(active_tech, Some(TechId::AssemblerMk2))
        }
        _ => panic!("expected research controls"),
    }
    s.clear_selected_project();
    assert_eq!(s.selected_project(), None);
    assert_eq!(s.world.research.active_tech, Some(TechId::LogisticNetwork));
    s.selected_cell = Some((-3, 9));
    s.clear_selected_project();
    assert_eq!(s.world.research.active_tech, None);
}

struct MemSave(String);
impl SaveStorage for MemSave {
    fn save(&mut self, s: &str) -> Result<(), String> {
        self.0 = s.to_string();
        Ok(())
    }
    fn load(&mut self) -> Result<String, String> {
        Ok(self.0.clone())
    }
}

#[test]
fn phase4_station_truck_cargo_ports_and_radar_emit() {
    let mut w = World::new();
    let h = w.spawn_depot(2, 2, Dir::East);
    let d = w.spawn_depot(14, 2, Dir::East);
    w.depots
        .get_mut(h)
        .unwrap()
        .storage
        .add(ItemType::CopperPlate, 24);
    w.set_depot_target(h, d);
    for _ in 0..28 {
        w.step(0.05);
    }
    let mut session = Session::new(w, HudConfig::maximal(), WIDTH, HEIGHT);
    session.enable_3d_camera(WIDTH, HEIGHT);
    session.selected_cell = Some((2, 2));
    let mut scene = Vec::new();
    session.pack_3d_scene(1024.0, &mut scene);
    assert_eq!(scene[103], 13.0);
    assert!(scene[SCENE3D_COUNTS_OFFSET + MeshId::DepotBase as usize] >= 2.0);
    assert_eq!(
        scene[SCENE3D_COUNTS_OFFSET + MeshId::TruckChassis as usize],
        1.0
    );
    assert!(scene[SCENE3D_COUNTS_OFFSET + MeshId::ItemCopperPlate as usize] >= 1.0);
    assert!(scene[SCENE3D_COUNTS_OFFSET + MeshId::PortChevron as usize] > 0.0);
    let mut radar = vec![0; MINIMAP_W * MINIMAP_H];
    session.pack_minimap(&mut radar);
    assert!(radar.contains(&26));
    assert!(radar.contains(&27));
    let meshes = mesh3d::MeshLibrary::build();
    assert!(meshes.ranges[MeshId::DepotBase as usize].index_count > 0);
    assert!(meshes.ranges[MeshId::TruckChassis as usize].index_count > 0);
}

#[test]
fn smart_belt_drag_orients_corners_and_hotbar_selects_tools() {
    let mut session = Session::new(World::starter(), HudConfig::maximal(), WIDTH, HEIGHT);
    let mut save = MemSave(String::new());

    // Activar modo Costos y seleccionar Cinta [1]
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            toggle_mode_pressed: true,
            tool_hotkey: Some(1),
            ..Default::default()
        },
        &mut save,
    );
    assert_eq!(session.build_mode, BuildMode::Cost);
    assert_eq!(session.tool, Tool::Build(BuildKind::Belt));

    // Arrastrar cinta de (7,10) -> (8,10) -> (8,11) formando una esquina Este -> Sur
    let p0 = session.cam.world_to_screen(7.5 * 32.0, 10.5 * 32.0);
    let p1 = session.cam.world_to_screen(8.5 * 32.0, 10.5 * 32.0);
    let p2 = session.cam.world_to_screen(8.5 * 32.0, 11.5 * 32.0);

    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(p0),
            left_down: true,
            left_pressed: true,
            ..Default::default()
        },
        &mut save,
    );
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(p1),
            left_down: true,
            ..Default::default()
        },
        &mut save,
    );
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(p2),
            left_down: true,
            ..Default::default()
        },
        &mut save,
    );
    session.update(1.0 / 60.0, WIDTH, HEIGHT, &FrameInput::default(), &mut save);

    // 3 cintas colocadas (-3 placas de la Mochila inicial de 36 -> quedan 33), y la esquina (8,10) apuntando al Sur
    assert_eq!(session.world.backpack.get(ItemType::Plate), 33);
    assert_eq!(
        session
            .world
            .belts
            .get(session.world.belt_at(7, 10).unwrap())
            .unwrap()
            .dir,
        Dir::East
    );
    assert_eq!(
        session
            .world
            .belts
            .get(session.world.belt_at(8, 10).unwrap())
            .unwrap()
            .dir,
        Dir::South
    );
    assert_eq!(
        session
            .world
            .belts
            .get(session.world.belt_at(8, 11).unwrap())
            .unwrap()
            .dir,
        Dir::South
    );

    // Clic derecho corto (sin arrastrar) sobre (8,11) demuele y reembolsa +1 placa a Mochila -> 34
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(p2),
            right_down: true,
            ..Default::default()
        },
        &mut save,
    );
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(p2),
            right_down: false,
            ..Default::default()
        },
        &mut save,
    );
    assert!(session.world.belt_at(8, 11).is_none());
    assert_eq!(session.world.backpack.get(ItemType::Plate), 34);
}

#[test]
fn phase1_goal_triggers_without_false_spike_on_refund() {
    let mut session = Session::new(World::demo(), HudConfig::maximal(), WIDTH, HEIGHT);
    let mut save = MemSave(String::new());
    assert!(!session.goal_reached);

    // Avanzar 10 segundos a 60 FPS -> la fábrica demo supera ampliamente las 30 placas/min
    for _ in 0..600 {
        session.update(1.0 / 60.0, WIDTH, HEIGHT, &FrameInput::default(), &mut save);
    }
    assert!(session.goal_reached);
    assert!(session.plates_per_min >= PHASE1_GOAL_PLATES_PER_MIN);
}

#[test]
fn solid_factories_collide_and_belts_push_player() {
    let mut w = World::new();
    w.require_veins = false;
    w.spawn_smelter(10, 10, Dir::East, 1.2);
    w.spawn_belt(6, 10, Dir::East);

    let mut session = Session::new(w, HudConfig::maximal(), WIDTH, HEIGHT);
    let mut save = MemSave(String::new());

    // 1) Pararse quieto sobre la cinta (6,10) empuja suavemente al jugador hacia el Este (+X)
    session.player_x = 6.2 * CELL as f32;
    session.player_y = 10.5 * CELL as f32;
    let x_start = session.player_x;
    for _ in 0..10 {
        session.update(1.0 / 60.0, WIDTH, HEIGHT, &FrameInput::default(), &mut save);
    }
    assert!(
        session.player_x > x_start + 5.0,
        "la cinta debe empujar suavemente al ingeniero"
    );

    // 2) Caminar directo hacia la Fundición 2×2 en (10..12, 10..12) detiene la penetración física
    session.player_x = 9.4 * CELL as f32;
    session.player_y = 10.8 * CELL as f32;
    for _ in 0..45 {
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                move_x: 1.0,
                ..Default::default()
            },
            &mut save,
        );
    }
    let smelter_left_wall = 10.0 * CELL as f32 + 2.2;
    assert!(
        session.player_x <= smelter_left_wall - PLAYER_RADIUS + 0.5,
        "el ingeniero no debe atravesar la pared de la Fundición 2x2 (player_x={}, wall={})",
        session.player_x,
        smelter_left_wall
    );
}

#[test]
fn pipette_smart_belt_overwrite_and_solar_cycle_work_deterministically() {
    let mut w = World::starter();
    w.spawn_smelter(10, 6, Dir::South, 1.2);
    let b0 = w.spawn_belt(7, 12, Dir::East);
    let b1 = w.spawn_belt(8, 12, Dir::East);
    w.belts.get_mut(b1).unwrap().item = Some(ItemType::Plate);

    let mut session = Session::new(w, HudConfig::maximal(), WIDTH, HEIGHT);
    session.build_mode = BuildMode::Cost;
    let mut save = MemSave(String::new());
    let plates_before = session.world.total_plates_in_silos();

    // 1) Pipeta [Q] sobre Fundición 2×2 orientada al Sur copia tipo + rotación
    let sm_screen = session.cam.world_to_screen(10.5 * 32.0, 6.5 * 32.0);
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(sm_screen),
            pipette_pressed: true,
            ..Default::default()
        },
        &mut save,
    );
    assert_eq!(session.tool, Tool::Build(BuildKind::Smelter));
    assert_eq!(session.build_dir, Dir::South);

    // Segunda pulsación de [Q] sobre la misma máquina limpia el cursor a Inspect
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(sm_screen),
            pipette_pressed: true,
            ..Default::default()
        },
        &mut save,
    );
    assert_eq!(session.tool, Tool::Inspect);

    // Pipeta [Q] sobre veta libre en (4, 6) equipa automáticamente Minero
    let vein_screen = session.cam.world_to_screen(4.5 * 32.0, 6.5 * 32.0);
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(vein_screen),
            pipette_pressed: true,
            ..Default::default()
        },
        &mut save,
    );
    assert_eq!(session.tool, Tool::Build(BuildKind::Miner));

    // 2) Smart Belt Overwrite: arrastrar Cinta de (8,12) -> (7,12) invierte ambas al Oeste con 0 costo y conserva ítem
    let s8 = session.cam.world_to_screen(8.5 * 32.0, 12.5 * 32.0);
    let s7 = session.cam.world_to_screen(7.5 * 32.0, 12.5 * 32.0);
    session.tool = Tool::Build(BuildKind::Belt);
    session.build_dir = Dir::West;
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(s8),
            left_down: true,
            left_pressed: true,
            ..Default::default()
        },
        &mut save,
    );
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(s7),
            left_down: true,
            ..Default::default()
        },
        &mut save,
    );
    session.update(1.0 / 60.0, WIDTH, HEIGHT, &FrameInput::default(), &mut save);
    assert_eq!(session.world.total_plates_in_silos(), plates_before);
    assert_eq!(session.world.belts.get(b1).unwrap().dir, Dir::West);
    assert_eq!(
        session.world.belts.get(b1).unwrap().item,
        Some(ItemType::Plate)
    );
    assert_eq!(session.world.belts.get(b0).unwrap().dir, Dir::West);

    // 3) Ciclo Solar dinámico + alternancia con [L]
    assert_eq!(session.solar_mode, SolarMode::AutoCycle);
    session.solar_phase = 18.6 / 24.0; // Atardecer dorado
    let (_, twi_dusk, _, _) = session.solar_state();
    assert!(
        twi_dusk > 0.65,
        "el atardecer debe activar tinte dorado uTwilight"
    );

    session.cycle_solar_mode();
    assert_eq!(session.solar_mode, SolarMode::FixedDay);
    session.cycle_solar_mode();
    assert_eq!(session.solar_mode, SolarMode::FixedNight);
    let mut buf = Vec::new();
    session.enable_3d_camera(WIDTH, HEIGHT);
    session.pack_3d_scene(2048.0, &mut buf);
    assert!(buf[112] > 0.99 && buf[102] > 0.99);
}

#[test]
fn left_click_opens_machine_ui_and_configures_inserter_and_splitter_filters() {
    let mut w = World::starter();
    let ins_id = w.spawn_inserter(9, 9, Dir::East, None);
    let sp_id = w.spawn_splitter(11, 9, Dir::East);

    let mut session = Session::new(w, HudConfig::maximal(), WIDTH, HEIGHT);
    let mut save = MemSave(String::new());

    // 1) Incluso teniendo una herramienta de construcción activa (`Tool::Build(Smelter)`),
    //    hacer Clic Izquierdo sobre un Brazo Insertador ya colocado abre su Interfaz de Maquinaria!
    session.tool = Tool::Build(BuildKind::Smelter);
    let ins_screen = session.cam.world_to_screen(9.5 * 32.0, 9.5 * 32.0);
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(ins_screen),
            left_down: true,
            left_pressed: true,
            ..Default::default()
        },
        &mut save,
    );
    session.update(1.0 / 60.0, WIDTH, HEIGHT, &FrameInput::default(), &mut save);
    assert_eq!(session.selected_cell, Some((9, 9)));

    // 2) Hacer Clic Izquierdo en la píldora "MenaFe" (col 1, fila 0 de la matriz 3×3) configura el filtro!
    let (ux0, uy0, _, _) = hud::machine_ui_rect(WIDTH, HEIGHT).unwrap();
    let mena_btn = ((ux0 + 10 + 97 + 24) as f32, (uy0 + 108) as f32);
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(mena_btn),
            left_down: true,
            left_pressed: true,
            ..Default::default()
        },
        &mut save,
    );
    session.update(1.0 / 60.0, WIDTH, HEIGHT, &FrameInput::default(), &mut save);
    assert_eq!(
        session.world.inserters.get(ins_id).unwrap().filter,
        Some(ItemType::Ore)
    );

    // 3) En modo Cursor (`Inspect`), Clic Izquierdo sobre el Splitter (11,9) abre su interfaz y `F` cicla su filtro izquierdo!
    session.tool = Tool::Inspect;
    let sp_screen = session.cam.world_to_screen(11.5 * 32.0, 9.5 * 32.0);
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(sp_screen),
            left_down: true,
            left_pressed: true,
            ..Default::default()
        },
        &mut save,
    );
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            mouse_pos: Some(sp_screen),
            left_down: false,
            ..Default::default()
        },
        &mut save,
    );
    assert_eq!(session.selected_cell, Some((11, 9)));

    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            cycle_filter_pressed: true,
            ..Default::default()
        },
        &mut save,
    );
    assert_eq!(
        session.world.splitters.get(sp_id).unwrap().filter_left,
        Some(ItemType::Ore)
    );

    // 4) Ensambladora CNC: cambiar receta vía Machine UI y recoger con `[G]` desde un Silo cercano
    let asm_id = session
        .world
        .spawn_assembler(13, 9, Dir::East, RecipeId::CopperWire);
    session.select_at_cell(13, 9);
    session.apply_machine_ui_action(MachineUiAction::SetAssemblerRecipe(
        RecipeId::TelemetryModule,
    ));
    assert_eq!(
        session.world.assemblers.get(asm_id).unwrap().recipe,
        RecipeId::TelemetryModule
    );

    let silo_id = session.world.spawn_silo(16, 9);
    session
        .world
        .silos
        .get_mut(silo_id)
        .unwrap()
        .add_item(ItemType::CopperPlate, 12);
    session.select_at_cell(16, 9);
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            collect_pressed: true,
            ..Default::default()
        },
        &mut save,
    );
    assert_eq!(session.world.backpack.get(ItemType::CopperPlate), 12);
    assert_eq!(
        session
            .world
            .silos
            .get(silo_id)
            .unwrap()
            .count_of(ItemType::CopperPlate),
        0
    );

    // 5) Tecla `[T]` abre el Árbol Tecnológico de EV-07 y carga Módulos desde la Mochila
    session.world.backpack.add(ItemType::Circuit, 5);
    session.update(
        1.0 / 60.0,
        WIDTH,
        HEIGHT,
        &FrameInput {
            tech_tree_pressed: true,
            ..Default::default()
        },
        &mut save,
    );
    assert_eq!(session.selected_cell, Some((-3, 9)));
    session.apply_machine_ui_action(MachineUiAction::DepositResearchModules);
    assert_eq!(session.world.pod_lab.modules, 5);
    assert_eq!(session.world.backpack.get(ItemType::Circuit), 0);
}

#[test]
fn open_planet_exploration_ficsit_slab_speed_and_frustum_culling() {
    let mut session = Session::new(
        World::starter_with_seed(0xC0A1_2026),
        HudConfig::maximal(),
        WIDTH,
        HEIGHT,
    );
    let mut save = MemSave(String::new());
    session.cam.projection = Projection::Orbit3D;
    session.cam.set_viewport(WIDTH as f32, HEIGHT as f32);

    // 1) Velocidad sobre Losa FICSIT (`+35%`) vs suelo planetario natural sin pavimentar
    session.player_x = 10.5 * CELL as f32;
    session.player_y = 10.5 * CELL as f32;
    session.player_vx = 0.0;
    session.player_vy = 0.0;
    assert!(session.world.has_slab(10, 10));
    let x0_slab = session.player_x;
    for _ in 0..12 {
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                move_x: 1.0,
                ..Default::default()
            },
            &mut save,
        );
    }
    let dist_on_slab = (session.player_x - x0_slab).hypot(session.player_y - 10.5 * CELL as f32);

    // Teletransportar al Ingeniero a Estepa Basáltica natural lejos de la zona cero (`x = 75, y = 10`)
    session.player_x = 75.5 * CELL as f32;
    session.player_y = 10.5 * CELL as f32;
    session.player_vx = 0.0;
    session.player_vy = 0.0;
    assert!(!session.world.has_slab(75, 10));
    let x0_raw = session.player_x;
    for _ in 0..12 {
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                move_x: 1.0,
                ..Default::default()
            },
            &mut save,
        );
    }
    let dist_on_raw = (session.player_x - x0_raw).hypot(session.player_y - 10.5 * CELL as f32);
    assert!(
        dist_on_slab > dist_on_raw * 1.28,
        "Losa FICSIT debe acelerar al Ingeniero ~+35% (slab={:.2}, raw={:.2})",
        dist_on_slab,
        dist_on_raw
    );
    // Al caminar en x=75 (chunk cx=2), ese chunk queda explorado automáticamente!
    assert!(session.world.is_chunk_explored(ChunkCoord::new(2, 0)));

    // 2) Frustum Culling 3D: generar 49 chunks (`7×7`), pero al empaquetar escena 3D solo se emiten los visibles!
    session.world.ensure_chunks_around(0, 0, 3);
    assert!(session.world.chunks.len() >= 49);
    let mut scene = Vec::new();
    session.pack_3d_scene(2048.0, &mut scene);
    let visible_terrain_chunks =
        scene[SCENE3D_COUNTS_OFFSET + MeshId::AlienTerrain as usize] as usize;
    assert!(
        visible_terrain_chunks > 0 && visible_terrain_chunks < 20,
        "Frustum culling debe descartar chunks fuera de cámara (visibles={} de {})",
        visible_terrain_chunks,
        session.world.chunks.len()
    );
    assert_eq!(scene[136] as u8, session.world.research.unlocked_mask);
}

#[test]
fn power_pole_catenary_coal_generator_rotation_and_breaker_ui_work() {
    let mut session = Session::new(World::demo(), HudConfig::maximal(), WIDTH, HEIGHT);
    session.enable_3d_camera(WIDTH, HEIGHT);
    let mut save = MemSave(String::new());

    // 1) World::demo() incluye 45.0 MW activos (15.0 EV-07 + 2 × 15.0 Generadores Térmicos) + Postes + Catenarias 3D
    let mut scene = Vec::new();
    session.pack_3d_scene(2048.0, &mut scene);
    assert!(
        (scene[153] - 45.0).abs() < 0.05,
        "Demo debe reportar 45.0 MW de capacidad en out[153], obtuvo {}",
        scene[153]
    );
    assert!(
        scene[SCENE3D_COUNTS_OFFSET + MeshId::PowerPole as usize] >= 3.0,
        "Deben renderizarse Postes Eléctricos 3D"
    );
    assert!(
        scene[SCENE3D_COUNTS_OFFSET + MeshId::PowerCable as usize] >= 4.0,
        "Deben renderizarse catenarias 3D colgantes (`PowerCable`)"
    );

    // 2) Localizar uno de los Generadores Térmicos demo, centrar cámara y verificar malla + rotación `[R]` + `out[103] == 12`
    let gen_pos = session
        .world
        .spatial_entries()
        .find(|&(_, id)| session.world.coal_generators.get(id).is_some())
        .map(|(p, _)| p)
        .expect("debe existir al menos un Generador Térmico en demo");
    session.selected_cell = Some((gen_pos.x, gen_pos.y));
    session.cam.center_on(
        (gen_pos.x as f32 + 1.0) * CELL as f32,
        (gen_pos.y as f32 + 1.0) * CELL as f32,
        WIDTH as f32,
        HEIGHT as f32,
    );
    session.pack_3d_scene(2048.0, &mut scene);
    assert!(
        scene[SCENE3D_COUNTS_OFFSET + MeshId::CoalGenBody as usize] >= 1.0
            && scene[SCENE3D_COUNTS_OFFSET + MeshId::CoalGenRotor as usize] >= 1.0,
        "Debe renderizarse Generador Térmico 2x2 + Rueda Volante"
    );
    assert_eq!(scene[103] as i32, 12);
    let dir0 = scene[106] as i32;
    session.rotate_selected();
    session.pack_3d_scene(2048.0, &mut scene);
    assert_eq!(scene[106] as i32, (dir0 + 1) % 4);

    // 3) Provocar sobrecarga > 15.0 MW en una partida starter (`15.0 MW` de EV-07) y rearmar con `reset_fuse_pressed`
    session.world = World::starter();
    for i in 0..8 {
        let sx = (i % 4) * 2;
        let sy = if i < 4 { 6 } else { 11 };
        let gid = session.world.spawn_smelter(sx, sy, Dir::East, 1.6);
        session.world.smelters.get_mut(gid).unwrap().input_ore = 2;
    }
    session.world.refresh_power();
    // 8 hornos activos en la red de EV-07 + poste (6,9) = 20.0 MW > 15.0 MW -> salta disyuntor!
    session.update(0.25, WIDTH, HEIGHT, &FrameInput::default(), &mut save);
    assert!(session.world.power.any_tripped());
    session.pack_3d_scene(2048.0, &mut scene);
    assert_eq!(
        scene[156] as i32, 3,
        "out[156] debe reportar 3 (disyuntor saltado)"
    );

    // Demoler 3 hornos (12.5 MW <= 15.0 MW) y pulsar `reset_fuse_pressed` (`[E]`)
    assert!(session
        .world
        .demolish_at(2, 6, BuildMode::Sandbox)
        .is_some());
    assert!(session
        .world
        .demolish_at(4, 6, BuildMode::Sandbox)
        .is_some());
    assert!(session
        .world
        .demolish_at(6, 6, BuildMode::Sandbox)
        .is_some());
    session.update(
        0.10,
        WIDTH,
        HEIGHT,
        &FrameInput {
            reset_fuse_pressed: true,
            ..Default::default()
        },
        &mut save,
    );
    assert!(!session.world.power.any_tripped());
    session.pack_3d_scene(2048.0, &mut scene);
    assert_eq!(
        scene[156] as i32, 2,
        "out[156] debe reportar 2 (carga alta >80% a 12.5/15 MW)"
    );
    assert!(session
        .world
        .demolish_at(0, 6, BuildMode::Sandbox)
        .is_some());
    session.pack_3d_scene(2048.0, &mut scene);
    assert_eq!(
        scene[156] as i32, 1,
        "out[156] debe volver a 1 (red sana <=80% a 10.0/15 MW)"
    );
}

#[test]
fn phase35_laser_extraction_and_handcraft_scene3d() {
    let mut session = Session::new(World::starter(), HudConfig::maximal(), WIDTH, HEIGHT);
    session.enable_3d_camera(WIDTH, HEIGHT);
    let mut save = MemSave(String::new());
    let mut scene = Vec::new();

    // 1) Al encuadrar el borde Sur (`(4, 21)`), `SCENE3D` emite Xeno-Bosques (`XenoTree`) y el Resto Orbital (`OrbitalWreck`)
    session.player_x = 4.5 * CELL as f32;
    session.player_y = 19.5 * CELL as f32;
    session.cam.center_on(
        4.5 * CELL as f32,
        21.0 * CELL as f32,
        WIDTH as f32,
        HEIGHT as f32,
    );
    session.pack_3d_scene(2048.0, &mut scene);
    assert!(
        scene[SCENE3D_COUNTS_OFFSET + MeshId::OrbitalWreck as usize] >= 1.0,
        "debe emitirse la malla 3D del Resto Orbital cercano"
    );
    assert!(
        scene[SCENE3D_COUNTS_OFFSET + MeshId::XenoTree as usize] >= 1.0
            || scene[SCENE3D_COUNTS_OFFSET + MeshId::BioShrub as usize] >= 1.0,
        "debe emitirse flora xeno-botánica en el perímetro"
    );

    // 2) Disparar Láser Extractor (`laser_held = true`) sobre el Resto Orbital `(5, 21)`:
    //    emite `MeshId::LaserBeam` durante el corte y al completar deposita piezas en Mochila + dispara popup!
    session.player_x = 5.5 * CELL as f32;
    session.player_y = 20.2 * CELL as f32;
    for _ in 0..4 {
        session.update(
            0.09,
            WIDTH,
            HEIGHT,
            &FrameInput {
                laser_held: true,
                ..Default::default()
            },
            &mut save,
        );
    }
    session.pack_3d_scene(2048.0, &mut scene);
    assert_eq!(
        scene[SCENE3D_COUNTS_OFFSET + MeshId::LaserBeam as usize],
        1.0,
        "debe emitirse el haz 3D `LaserBeam` mientras corta"
    );
    assert!(scene[172] > 0.25 && scene[172] < 0.99);

    for _ in 0..10 {
        session.update(
            0.09,
            WIDTH,
            HEIGHT,
            &FrameInput {
                laser_held: true,
                ..Default::default()
            },
            &mut save,
        );
    }
    assert!(session.world.backpack.get(ItemType::IronGear) >= 2);
    assert!(session.loot_popup_seq >= 1);

    // 3) Reclamar Bodega `EV-07` y encolar Taller Portátil (`CraftWire` ×2)
    assert!(session.claim_pod_cargo_action() >= 40);
    assert_eq!(session.enqueue_hand_craft_action(3, 2), 2);
    session.pack_3d_scene(2048.0, &mut scene);
    assert_eq!(scene[168] as u32, 2);
    assert_eq!(scene[169] as i32, 3);
}
