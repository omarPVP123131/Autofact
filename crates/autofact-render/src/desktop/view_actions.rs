//! Desktop UI responsibility: actions.
use super::*;

impl DesktopUi {
    pub fn dispatch(&mut self, s: &mut Session, a: Action) {
        // Local selection is independent of host authority and transport dispatch.
        if let Action::InspectorNeighbor(next) = a {
            self.inspector_neighbor(s, next);
            return;
        }
        if self.lan_action(s, a) {
            return;
        }
        if self.lan.active() && matches!(a, Action::New | Action::Demo | Action::Load) {
            s.set_status("Desconecta LAN antes de reemplazar la fábrica");
            return;
        }
        if s.lan_client && self.lan_machine_action(s, a) {
            return;
        }
        if s.lan_client && !Self::lan_guest_action_allowed(a) {
            s.set_status("LAN MVP: esta acción la gestiona el anfitrión");
            return;
        }
        if s.lan_client && a == Action::Rotate {
            s.lan_rotate();
            return;
        }
        if s.lan_client && a == Action::Lifecycle(Choice::RequestExit) {
            self.request_native_exit(s);
            return;
        }
        match a {
            Action::LanHost
            | Action::LanScan
            | Action::LanJoin(_)
            | Action::LanManual
            | Action::LanConnect
            | Action::LanLeave
            | Action::LanRetry => unreachable!(),
            Action::InspectorNeighbor(_) => unreachable!(),
            Action::StartupToggle => self.startup.expanded = !self.startup.expanded,
            Action::StartupFocus => self.focus_startup(s),
            Action::AudioMute => self.audio_muted = !self.audio_muted,
            Action::Lifecycle(choice) => self.lifecycle_action(s, choice),
            Action::Close => self.close(s),
            Action::Inventory => {
                let open = !self.inventory;
                self.close(s);
                self.inventory = open;
            }
            Action::Catalog => {
                self.close(s);
                self.inventory = true;
                self.catalog = true;
            }
            Action::Tab(cat) => {
                self.catalog = cat;
                self.scroll = 0;
            }
            Action::Category(c) => {
                self.category = c;
                self.scroll = 0;
            }
            Action::Command(c) => {
                // The reference research window closes on copy; the general
                // machine inspector deliberately remains open and selected.
                let close = c == 2 || (c == 3 && is_research(s));
                s.control_action(c);
                if close {
                    self.close(s);
                }
            }
            Action::Tool(t) => {
                let tool = tool(t);
                s.apply_hotbar_action(HotbarAction::SelectTool(tool));
                self.close(s);
            }
            Action::Craft(r) => {
                s.enqueue_hand_craft_action(r, 1);
            }
            Action::Cancel(i) => {
                // A queue pill represents the whole batch, including imported saves.
                s.cancel_hand_craft_action(i, true);
            }
            Action::Research(t) => self.research_choice = Some(t),
            Action::StartResearch => {
                if let Some(t) = self.research_choice {
                    s.control_action(23 + t as u32);
                }
            }
            Action::Direction(d) => {
                if let Some(data) = s
                    .selected_entity_id()
                    .and_then(|id| s.world.positions.get(id))
                    .copied()
                {
                    let _ = data;
                    let current = selected_dir(s);
                    for _ in 0..((d + 4 - current) % 4) {
                        s.control_action(1);
                    }
                }
            }
            Action::DepotChoose => {
                self.depot_choosing = true;
                self.depot_scroll = 0;
            }
            Action::DepotTarget(x, y) => {
                if let (Some(a), Some(b)) = (s.selected_depot(), s.world.depot_at(x, y)) {
                    s.world.set_depot_target(a, b);
                    self.depot_choosing = false;
                }
            }
            Action::DepotReceive => {
                if let Some(id) = s.selected_depot() {
                    if let Some(d) = s.world.depots.get_mut(id) {
                        d.role = autofact_core::DepotRole::Receive;
                        d.target_depot = None;
                    }
                    self.depot_choosing = false;
                }
            }
            Action::Pause => s.paused = !s.paused,
            Action::Rotate => s.rotate_action(),
            Action::Flow => s.flow_overlay = !s.flow_overlay,
            Action::Night => {
                let mut f = FrameInput::default();
                f.toggle_night_pressed = true;
                let mut disk = NoSave;
                s.update(0.0, crate::WIDTH, crate::HEIGHT, &f, &mut disk);
            }
            Action::System => self.system = !self.system,
            Action::Settings => {
                self.settings = !self.settings;
                self.scroll = 0;
                self.system = false;
            }
            Action::Quality(high) => self.high_quality = high,
            Action::UiScale(percent) => {
                if UI_SCALES.contains(&percent) {
                    self.ui_scale = percent;
                    self.scroll = 0;
                    self.focused = None;
                    self.shadow_cache = None;
                }
            }
            Action::LargeHudText => self.large_hud_text = !self.large_hud_text,
            Action::ToggleIssue(kind) => {
                self.muted_issues ^= issue_bit(kind);
                self.navigation.issue_page = 0;
            }
            Action::RestoreAlerts => {
                self.muted_issues = 0;
                self.navigation.issue_page = 0;
            }
            Action::Save => {
                match crate::native_storage::FileSaveStorage::new(&self.save_path)
                    .save(&s.world.save_to_string())
                {
                    Ok(_) => {
                        if let Some(flow) = &mut self.lifecycle {
                            flow.mark_saved(s.world.save_to_string());
                        }
                        s.set_status(format!("Partida guardada en {}", self.save_path.display()))
                    }
                    Err(e) => s.set_status(format!("No se pudo guardar: {e}")),
                }
                self.system = false;
            }
            Action::Load => {
                self.stage_navigation_reload();
                match crate::native_storage::FileSaveStorage::new(&self.save_path)
                    .load()
                    .and_then(|text| s.world.load_from_str(&text))
                {
                    Ok(_) => {
                        self.close(s);
                        s.reset_metrics();
                        if let Some(flow) = &mut self.lifecycle {
                            flow.mark_loaded(s.world.save_to_string());
                        }
                        self.sync_navigation_world();
                        s.set_status("Partida cargada");
                    }
                    Err(e) => s.set_status(format!("No se pudo cargar: {e}")),
                }
                self.system = false;
            }
            Action::New if self.lifecycle.is_some() => self.request_replace(s, Choice::New),
            Action::Demo if self.lifecycle.is_some() => self.request_replace(s, Choice::Demo),
            Action::New => {
                self.close(s);
                s.start_new_progression(crate::WIDTH, crate::HEIGHT);
                self.reset_navigation_world();
                self.system = false;
            }
            Action::Demo => {
                self.close(s);
                s.world = crate::World::demo();
                s.reset_metrics();
                self.reset_navigation_world();
                self.system = false;
            }
            Action::Mode => {
                s.apply_hotbar_action(HotbarAction::ToggleMode);
                self.system = false;
            }
            Action::Focus => {
                self.close(s);
                // Use the same logical-to-physical transform as HUD/hit testing.
                let sx = self.physical_viewport.0 as f32 / self.viewport.0.max(1) as f32;
                let sy = self.physical_viewport.1 as f32 / self.viewport.1.max(1) as f32;
                let safe = [
                    20.0 * sx,
                    112.0 * sy,
                    (self.viewport.0 as f32 - 256.0) * sx,
                    (self.viewport.1 as f32 - 116.0) * sy,
                ];
                s.frame_home_factory(
                    self.physical_viewport.0 as usize,
                    self.physical_viewport.1 as usize,
                    safe,
                );
            }
            Action::Zoom(inside) => s.set_zoom_preset(
                if inside { 2.95 } else { 0.58 },
                crate::WIDTH,
                crate::HEIGHT,
            ),
            Action::FollowEngineer => {
                self.close(s);
                s.pan_to_cell(
                    s.player_x / crate::CELL as f32,
                    s.player_y / crate::CELL as f32,
                    self.physical_viewport.0 as usize,
                    self.physical_viewport.1 as usize,
                );
                s.cam_follow = true;
                s.set_status("Cámara siguiendo al ingeniero. No se ha movido al jugador.");
            }
            Action::FocusDestination => {
                let d = self
                    .navigation
                    .destination
                    .clone()
                    .unwrap_or_else(Destination::base);
                self.close(s);
                s.clear_selection();
                s.pan_to_cell(
                    d.x / crate::CELL as f32,
                    d.y / crate::CELL as f32,
                    self.physical_viewport.0 as usize,
                    self.physical_viewport.1 as usize,
                );
                s.set_status(format!("Vista: {}. El ingeniero no se ha movido.", d.name));
            }
            Action::GuideBase => self.navigation.destination = Some(Destination::base()),
            Action::ClearDestination => self.navigation.destination = None,
            Action::LocateIssue(kind) => self.locate_issue(s, kind),
            Action::InspectMachine(x, y) => self.inspect_machine_at(s, x, y),
            Action::NextIssues => {
                self.navigation.issue_page = self.navigation.issue_page.wrapping_add(1)
            }
            Action::BeltRemovalMode => {
                self.construction.removal_mode = !self.construction.removal_mode;
                self.construction.route = None;
            }
            Action::BeltRouteMode => {
                self.construction.route_mode = !self.construction.route_mode;
                self.construction.route = None;
            }
            Action::BeltRouteOrder => {
                self.construction.vertical_first = !self.construction.vertical_first;
                self.construction.route = None;
            }
            Action::CopyConfiguration => self.configuration_action(s, false),
            Action::PasteConfiguration => self.configuration_action(s, true),
            Action::ShowConnections => {
                self.construction.pinned_flow = s.selected_entity_id();
                self.close(s);
                s.tool = Tool::Inspect;
                s.set_status("Conexiones fijadas: E entrada / S salida. Receptor y capacidad son instantáneos. Esc: quitar.");
            }
            Action::PinBuild => {
                if let Tool::Build(k) = s.tool {
                    self.navigation.goal = if self.navigation.goal == Some(k) {
                        None
                    } else {
                        Some(k)
                    };
                }
            }
            Action::ClearGoal => self.navigation.goal = None,
            Action::Map
            | Action::MapSurface
            | Action::MapZoom(_)
            | Action::MapCenter(_)
            | Action::MarkerAdd
            | Action::MarkerPage
            | Action::MarkerSelect(_)
            | Action::MarkerGuide
            | Action::MarkerRename
            | Action::MarkerDelete
            | Action::MarkerCommit
            | Action::MapPan(_, _) => self.map_action(s, a),
            Action::Radar => {}
        }
    }
}
