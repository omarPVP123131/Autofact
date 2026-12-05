//! Guest inspector: convert a closed subset of UI actions into targeted requests.
use super::*;
use crate::native_lan::configuration::{cycle, queue, read};
use autofact_net::Setting;
impl DesktopUi {
    pub(super) fn lan_machine_action(&mut self, s: &mut Session, a: Action) -> bool {
        let setting = match a {
            Action::Craft(recipe) => {
                crate::native_lan::inventory::enqueue(s, autofact_net::Command::Craft { recipe });
                return true;
            }
            Action::Cancel(slot) => {
                if slot < 64 {
                    let expected = crate::native_lan::inventory::queue_hash(s);
                    crate::native_lan::inventory::enqueue(
                        s,
                        autofact_net::Command::CancelCraft {
                            slot: slot as u8,
                            expected,
                        },
                    );
                }
                return true;
            }
            Action::Command(21) => {
                crate::native_lan::inventory::selected(s, false);
                return true;
            }
            Action::Command(37) => {
                crate::native_lan::inventory::selected(s, true);
                return true;
            }
            Action::Command(33) => {
                crate::native_lan::inventory::enqueue(s, autofact_net::Command::ClaimCargo);
                return true;
            }

            Action::Command(1) => {
                if let Some((x, y)) = s.selected_cell {
                    if let Some(v) = read(&s.world, x, y, Setting::Direction) {
                        queue(s, (x, y), Setting::Direction, (v + 1) % 4);
                    }
                }
                return true;
            }
            Action::Command(0) => {
                s.clear_selection();
                return true;
            }
            Action::Command(3) => {
                s.pipette_selected();
                return true;
            }
            Action::Command(9) => {
                cycle(s);
                return true;
            }
            Action::Direction(d) if d < 4 => Some((Setting::Direction, (d + 1) % 4)), // UI E,S,W,N -> wire N,E,S,W
            Action::Command(4) => Some((Setting::Filter, 0)),
            Action::Command(5) => Some((Setting::Filter, 1)),
            Action::Command(6) => Some((Setting::Filter, 2)),
            Action::Command(n @ 10..=14) => Some((Setting::Filter, (n - 7) as u8)),
            Action::Command(30) => Some((Setting::Filter, 8)),
            Action::Command(34) => Some((Setting::Filter, 9)),
            Action::Command(n @ 15..=17) => Some((Setting::SmelterMode, (n - 15) as u8)),
            Action::Command(n @ 18..=20) => Some((Setting::Recipe, (n - 18) as u8)),
            Action::Command(n @ 7..=8) => Some((Setting::UndergroundExit, (n - 7) as u8)),
            Action::Command(36) => {
                if let Some((x, y)) = s.selected_cell {
                    if let Some(v) = read(&s.world, x, y, Setting::Enabled) {
                        queue(s, (x, y), Setting::Enabled, 1 - v);
                    }
                }
                return true;
            }
            _ => return false,
        };
        if let (Some((setting, value)), Some(cell)) = (setting, s.selected_cell) {
            if !queue(s, cell, setting, value) {
                s.set_status("No se envió el ajuste: selección no compatible, conexión pendiente o cola llena");
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inspector_settings_queue_without_mutating_replica() {
        let mut s = Session::new(crate::World::new(), crate::HudConfig::immersive(), 800, 600);
        s.world.procedural_planet = false;
        s.world
            .build_structure(
                BuildKind::Smelter,
                10,
                10,
                Dir::East,
                crate::BuildMode::Sandbox,
            )
            .unwrap();
        s.lan_client = true;
        s.remote_engineer = Some([0.; 4]);
        s.selected_cell = Some((10, 10));
        let before = s.world.save_to_string();
        let mut ui = DesktopUi::default();
        for a in [
            Action::Direction(0),
            Action::Direction(3),
            Action::Command(15),
            Action::Command(16),
            Action::Command(36),
            Action::Command(1),
        ] {
            ui.dispatch(&mut s, a);
        }
        assert_eq!(s.lan_commands.len(), 6);
        assert_eq!(s.world.save_to_string(), before);
        let autofact_net::Command::Configure { value, .. } = s.lan_commands[0] else {
            panic!()
        };
        assert_eq!(value, 1); // E in UI = E in wire; not North
        let autofact_net::Command::Configure { value, .. } = s.lan_commands[1] else {
            panic!()
        };
        assert_eq!(value, 0); // N in UI
        let n = s.lan_commands.len();
        for a in [
            Action::StartResearch,
            Action::Command(22),
            Action::Command(31),
            Action::PasteConfiguration,
        ] {
            ui.dispatch(&mut s, a);
        }
        assert_eq!(n, s.lan_commands.len());
        assert_eq!(before, s.world.save_to_string());
    }
    #[test]
    fn guest_rotate_and_cycle_are_requests_not_local_edits() {
        let mut s = Session::new(crate::World::new(), crate::HudConfig::immersive(), 800, 600);
        s.world.procedural_planet = false;
        s.world
            .build_structure(
                BuildKind::Inserter,
                10,
                10,
                Dir::East,
                crate::BuildMode::Sandbox,
            )
            .unwrap();
        s.lan_client = true;
        s.remote_engineer = Some([0.; 4]);
        s.selected_cell = Some((10, 10));
        s.tool = Tool::Inspect;
        let before = s.world.save_to_string();
        DesktopUi::default().dispatch(&mut s, Action::Rotate);
        cycle(&mut s);
        assert_eq!(s.lan_commands.len(), 2);
        assert_eq!(s.world.save_to_string(), before);
    }
}

#[cfg(test)]
mod backpack_tests {
    use super::*;
    #[test]
    fn guest_backpack_actions_queue_but_do_not_speculate_or_replay_before_snapshot() {
        let mut s = Session::new(crate::World::new(), crate::HudConfig::immersive(), 800, 600);
        s.world.procedural_planet = false;
        s.world.spawn_smelter(10, 10, Dir::East, 60.);
        s.selected_cell = Some((10, 10));
        s.lan_client = true;
        let before = s.world.save_to_string();
        let mut ui = DesktopUi::default();
        let actions = [
            Action::Craft(0),
            Action::Cancel(0),
            Action::Command(21),
            Action::Command(37),
            Action::Command(33),
        ];
        for a in actions {
            ui.dispatch(&mut s, a);
        }
        assert!(s.lan_commands.is_empty());
        s.remote_engineer = Some([0.; 4]);
        for a in actions {
            ui.dispatch(&mut s, a);
        }
        assert_eq!(s.lan_commands.len(), 5);
        assert_eq!(s.world.save_to_string(), before);
        for _ in 0..20 {
            ui.dispatch(&mut s, Action::Craft(0));
        }
        assert_eq!(s.lan_commands.len(), 8);
        assert_eq!(s.world.save_to_string(), before);
    }
}
