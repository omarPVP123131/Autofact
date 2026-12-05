use super::*;
// Backward-compatible UI v1 header + independently versioned/checksummed HUD extension.
// Old clients retain quickbar/quality and simply ignore the trailing extension.
#[derive(Clone, Debug)]
pub(super) struct SavedHud {
    pub(super) signature: u64,
    pub(super) goal: Option<BuildKind>,
    pub(super) destination: Option<Destination>,
    pub(super) markers: Vec<Destination>,
}
pub(super) fn hud_signature(text: &str) -> u64 {
    // Stable FNV-1a: accidental mismatch/corruption detection, NOT authentication.
    text.as_bytes().iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}
pub(super) fn hex_name(text: &str) -> String {
    text.as_bytes().iter().map(|b| format!("{b:02x}")).collect()
}
pub(super) fn parse_name(text: &str) -> Option<String> {
    if text.is_empty()
        || text.len() > 384
        || text.len() % 2 != 0
        || !text.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect();
    let name = String::from_utf8(bytes?).ok()?;
    if name.chars().any(char::is_control) {
        None
    } else {
        Some(name)
    }
}
pub(super) fn encode_hud(saved: &SavedHud) -> String {
    let goal = saved
        .goal
        .and_then(|k| BuildKind::ALL.iter().position(|&v| v == k))
        .map_or("none".into(), |i| i.to_string());
    let dest = saved
        .destination
        .as_ref()
        .map_or("destination none\n".into(), |d| {
            format!("destination {} {} {}\n", d.x, d.y, hex_name(&d.name))
        });
    let body = format!("HUD_NAV 1 {:016x}\ngoal {goal}\n{dest}", saved.signature);
    let mut out = format!("{body}HUD_END {:016x}\n", hud_signature(&body));
    if !saved.markers.is_empty() {
        let mut extra = format!("MARKERS 1 {}\n", saved.markers.len());
        for d in &saved.markers {
            extra.push_str(&format!("{} {} {}\n", d.x, d.y, hex_name(&d.name)));
        }
        out.push_str(&format!(
            "{extra}MARKERS_END {:016x}\n",
            hud_signature(&extra)
        ));
    }
    out
}
pub(super) fn decode_hud(text: &str) -> Option<SavedHud> {
    let lines: Vec<_> = text.lines().collect();
    if lines.len() < 4 {
        return None;
    }
    let header: Vec<_> = lines[0].split_whitespace().collect();
    if header.len() != 3 || header[..2] != ["HUD_NAV", "1"] {
        return None;
    }
    let signature = u64::from_str_radix(header[2], 16).ok()?;
    let trailer: Vec<_> = lines[3].split_whitespace().collect();
    if trailer.len() != 2 || trailer[0] != "HUD_END" {
        return None;
    }
    let body = format!("{}\n{}\n{}\n", lines[0], lines[1], lines[2]);
    if u64::from_str_radix(trailer[1], 16).ok()? != hud_signature(&body) {
        return None;
    }
    let g: Vec<_> = lines[1].split_whitespace().collect();
    if g.len() != 2 || g[0] != "goal" {
        return None;
    }
    let goal = if g[1] == "none" {
        None
    } else {
        Some(*BuildKind::ALL.get(g[1].parse::<usize>().ok()?)?)
    };
    let d: Vec<_> = lines[2].split_whitespace().collect();
    let destination = if d == ["destination", "none"] {
        None
    } else {
        if d.len() != 4 || d[0] != "destination" {
            return None;
        }
        let x = d[1].parse::<f32>().ok()?;
        let y = d[2].parse::<f32>().ok()?;
        if !x.is_finite() || !y.is_finite() || x.abs() > 1_100_000. || y.abs() > 1_100_000. {
            return None;
        }
        Some(Destination {
            name: parse_name(d[3])?,
            x,
            y,
        })
    };
    Some(SavedHud {
        signature,
        goal,
        destination,
        markers: decode_markers(&lines[4..]).unwrap_or_default(),
    })
}
impl DesktopUi {
    pub fn load_preferences(&mut self, path: &std::path::Path) {
        if std::fs::metadata(path).map_or(true, |m| m.len() > 65536) {
            return;
        }
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        let mut lines = text.lines();
        if lines.next() != Some("AUTOFACT_UI 1") {
            return;
        }
        if let Some(line) = lines.next() {
            let values: Result<Vec<u8>, _> = line.split_whitespace().map(str::parse).collect();
            if let Ok(values) = values {
                if values.len() == 10 && values.iter().all(|v| matches!(v, 1..=12 | 14)) {
                    self.quickbar.copy_from_slice(&values)
                }
            }
        }
        self.high_quality = lines.next() == Some("high_quality 1");
        // Pending until a successful map load. Never show a pin from another factory.
        let remainder = lines.collect::<Vec<_>>().join("\n");
        self.audio_muted = remainder.lines().any(|l| l == "AUDIO_MUTED 1");
        let remainder = remainder
            .lines()
            .filter(|l| !l.starts_with("AUDIO_MUTED "))
            .collect::<Vec<_>>()
            .join("\n");
        let (remainder, scale) = remainder
            .split_once("UI_SCALE 1\n")
            .map_or((remainder.as_str(), None), |(a, b)| (a, Some(b)));
        self.ui_scale = scale.and_then(decode_ui_scale).unwrap_or(100);
        let (hud, opts) = remainder
            .split_once("UI_OPTIONS 1\n")
            .map_or((remainder, None), |(a, b)| (a, Some(b)));
        self.navigation.pending = decode_hud(hud.trim_end());
        if let Some((large, mask)) = opts.and_then(decode_ui_options) {
            self.large_hud_text = large;
            self.muted_issues = mask;
        }
    }
    pub fn save_preferences(&self, path: &std::path::Path) -> std::io::Result<()> {
        let mut text = format!(
            "AUTOFACT_UI 1\n{}\nhigh_quality {}\n",
            self.quickbar
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(" "),
            u8::from(self.high_quality)
        );
        let saved = if !self.navigation.session_started {
            self.navigation.pending.clone()
        } else {
            self.lifecycle
                .as_ref()
                .and_then(|f| f.saved_world())
                .map(|world| SavedHud {
                    signature: hud_signature(world),
                    goal: self.navigation.goal,
                    destination: self.navigation.destination.clone(),
                    markers: self.navigation.markers.clone(),
                })
        };
        if let Some(saved) = saved {
            text.push_str(&encode_hud(&saved));
        }
        text.push_str(&encode_ui_options(self.large_hud_text, self.muted_issues));
        text.push_str(&encode_ui_scale(self.ui_scale));
        text.push_str(&format!("AUDIO_MUTED {}\n", u8::from(self.audio_muted)));
        crate::native_storage::write_atomic_bytes(path, text.as_bytes())
    }
    pub(super) fn stage_navigation_reload(&mut self) {
        if self.navigation.session_started {
            self.navigation.pending =
                self.lifecycle
                    .as_ref()
                    .and_then(|f| f.saved_world())
                    .map(|world| SavedHud {
                        signature: hud_signature(world),
                        goal: self.navigation.goal,
                        destination: self.navigation.destination.clone(),
                        markers: self.navigation.markers.clone(),
                    });
        }
    }
    pub(super) fn sync_navigation_world(&mut self) {
        let Some(flow) = &self.lifecycle else { return };
        let revision = flow.world_revision();
        if revision == self.navigation.observed_revision {
            return;
        }
        let signature = flow.saved_world().map(hud_signature);
        let pending = self.navigation.pending.take();
        self.startup = Default::default();
        self.receipt = ActionReceipt::default();
        self.construction = ConstructionTools::default();
        self.navigation = NavigationHud {
            observed_revision: revision,
            session_started: true,
            ..Default::default()
        };
        if let Some(saved) = pending.filter(|v| Some(v.signature) == signature) {
            self.navigation.goal = saved.goal;
            self.navigation.destination = saved.destination;
            self.navigation.markers = saved.markers;
        }
    }
    pub(super) fn reset_navigation_world(&mut self) {
        if let Some(flow) = &mut self.lifecycle {
            flow.begin_unsaved_world();
            self.sync_navigation_world();
        } else {
            self.startup = Default::default();
            self.navigation = NavigationHud::default();
            self.receipt = ActionReceipt::default();
            self.construction = ConstructionTools::default();
        }
    }
}
#[cfg(test)]
mod hud_preferences_tests {
    use super::*;
    use crate::{HudConfig, World};
    fn ui() -> DesktopUi {
        let mut u = DesktopUi::default();
        u.enable_native_lifecycle();
        u
    }
    fn saved() -> SavedHud {
        SavedHud {
            signature: 123,
            markers: vec![],
            goal: Some(BuildKind::Smelter),
            destination: Some(Destination {
                name: "Base José — EV-07".into(),
                x: -80.,
                y: 305.6,
            }),
        }
    }
    fn temp() -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!(
            "autofact-prefs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&p).unwrap();
        p
    }
    #[test]
    fn extension_roundtrip_unicode_and_negative_coordinates() {
        let a = saved();
        let b = decode_hud(&encode_hud(&a)).unwrap();
        assert_eq!(b.goal, a.goal);
        assert_eq!(
            b.destination.as_ref().unwrap().name,
            a.destination.as_ref().unwrap().name
        );
        assert_eq!(b.destination.unwrap().x, -80.);
    }
    #[test]
    fn truncated_or_corrupt_extension_is_rejected() {
        let a = encode_hud(&saved());
        for i in 0..a.len() - 1 {
            if a.is_char_boundary(i) {
                assert!(decode_hud(&a[..i]).is_none(), "prefix {i}")
            }
        }
        assert!(decode_hud(&a.replace("305.6", "306.6")).is_none());
    }
    #[test]
    fn invalid_coordinate_goal_or_name_is_rejected_even_with_valid_checksum() {
        for line in [
            "destination NaN 3 41",
            "destination inf 3 41",
            "destination 2000000 3 41",
            "destination 0 3 0a",
            "destination 0 3 zz",
        ] {
            let body = format!("HUD_NAV 1 01\ngoal 0\n{line}\n");
            assert!(decode_hud(&format!("{body}HUD_END {:016x}", hud_signature(&body))).is_none());
        }
        let body = "HUD_NAV 1 01\ngoal 200\ndestination none\n";
        assert!(decode_hud(&format!("{body}HUD_END {:016x}", hud_signature(body))).is_none());
    }
    #[test]
    fn old_preferences_are_loaded_without_a_nav_extension() {
        let p = temp();
        let f = p.join("ui.cfg");
        std::fs::write(&f, "AUTOFACT_UI 1\n11 10 8 7 6 5 4 3 2 1\nhigh_quality 1\n").unwrap();
        let mut u = ui();
        u.load_preferences(&f);
        assert_eq!(u.quickbar[0], 11);
        assert!(u.high_quality);
        assert!(u.navigation.pending.is_none());
        std::fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn hud_is_restored_only_after_loading_the_matching_saved_world() {
        let s = Session::new(World::new(), HudConfig::from_preset("immersive"), 1100, 820);
        let mut u = ui();
        let mut a = saved();
        a.signature = hud_signature(&s.world.save_to_string());
        u.navigation.pending = Some(a);
        u.sync_navigation_world();
        assert!(u.navigation.destination.is_none());
        u.lifecycle
            .as_mut()
            .unwrap()
            .mark_loaded(s.world.save_to_string());
        u.sync_navigation_world();
        assert!(u.navigation.destination.is_some());
        assert_eq!(u.navigation.goal, Some(BuildKind::Smelter));
    }
    #[test]
    fn another_map_never_receives_previous_waypoints() {
        let mut u = ui();
        u.navigation.pending = Some(saved());
        u.lifecycle
            .as_mut()
            .unwrap()
            .mark_loaded("another map".into());
        u.sync_navigation_world();
        assert!(u.navigation.destination.is_none());
        assert!(u.navigation.goal.is_none());
    }
    #[test]
    fn new_world_clears_current_and_pending_navigation() {
        let mut u = ui();
        u.navigation.pending = Some(saved());
        u.navigation.destination = Some(Destination::base());
        u.reset_navigation_world();
        assert!(u.navigation.pending.is_none() && u.navigation.destination.is_none());
        assert!(u.lifecycle.as_ref().unwrap().saved_world().is_none());
    }
    #[test]
    fn startup_exit_preserves_pending_and_writes_atomically() {
        let p = temp();
        let f = p.join("ui.cfg");
        let mut u = ui();
        u.navigation.pending = Some(saved());
        u.save_preferences(&f).unwrap();
        let mut next = ui();
        next.load_preferences(&f);
        assert!(next.navigation.destination.is_none());
        assert_eq!(next.navigation.pending.as_ref().unwrap().signature, 123);
        assert_eq!(std::fs::read_dir(&p).unwrap().count(), 1);
        std::fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn damaged_hud_does_not_destroy_legacy_quickbar() {
        let p = temp();
        let f = p.join("ui.cfg");
        std::fs::write(
            &f,
            "AUTOFACT_UI 1\n11 10 8 7 6 5 4 3 2 1\nhigh_quality 1\nHUD_NAV broken\n",
        )
        .unwrap();
        let mut u = ui();
        u.load_preferences(&f);
        assert_eq!(u.quickbar[0], 11);
        assert!(u.high_quality);
        assert!(u.navigation.pending.is_none());
        std::fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn reload_same_saved_map_retains_goal_but_external_replacement_does_not() {
        let mut u = ui();
        let world = World::new().save_to_string();
        u.lifecycle.as_mut().unwrap().mark_loaded(world.clone());
        u.sync_navigation_world();
        u.navigation.goal = Some(BuildKind::Smelter);
        u.navigation.destination = Some(Destination::base());
        u.stage_navigation_reload();
        u.lifecycle.as_mut().unwrap().mark_loaded(world);
        u.sync_navigation_world();
        assert_eq!(u.navigation.goal, Some(BuildKind::Smelter));
        u.stage_navigation_reload();
        u.lifecycle
            .as_mut()
            .unwrap()
            .mark_loaded("different world".into());
        u.sync_navigation_world();
        assert!(u.navigation.goal.is_none() && u.navigation.destination.is_none());
    }
    #[test]
    fn keyboard_new_world_clears_navigation_and_save_binding() {
        struct Memory;
        impl crate::SaveStorage for Memory {
            fn save(&mut self, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn load(&mut self) -> Result<String, String> {
                Err("unused".into())
            }
        }
        let mut u = ui();
        let mut s = Session::new(World::new(), HudConfig::from_preset("immersive"), 1100, 820);
        u.lifecycle.as_mut().unwrap().screen = Screen::Playing;
        u.lifecycle
            .as_mut()
            .unwrap()
            .mark_loaded(s.world.save_to_string());
        u.sync_navigation_world();
        u.navigation.goal = Some(BuildKind::Lab);
        u.update_native(
            &mut s,
            0.,
            1100,
            820,
            &FrameInput {
                new_starter_pressed: true,
                ..Default::default()
            },
            &mut Memory,
        );
        assert!(u.navigation.goal.is_none());
        assert!(u.lifecycle.as_ref().unwrap().saved_world().is_none());
    }
    #[test]
    fn system_menu_stays_above_navigation_panels() {
        let s = Session::new(World::new(), HudConfig::from_preset("immersive"), 1100, 820);
        let mut u = ui();
        u.lifecycle.as_mut().unwrap().screen = Screen::Playing;
        u.system = true;
        u.navigation.destination = Some(Destination::base());
        let mut pixels = vec![0; 1100 * 820];
        u.draw(&s, &mut pixels, 1100, 820);
        let hit = u
            .hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(50., 78.))
            .unwrap();
        assert_eq!(hit.action, Action::Save);
        assert!(hit.enabled);
    }
    #[test]
    fn global_options_persist_without_loading_a_world() {
        let dir = temp();
        let p = dir.join("ui.cfg");
        let mut u = ui();
        u.large_hud_text = true;
        u.muted_issues = 9;
        u.save_preferences(&p).unwrap();
        let mut back = ui();
        back.load_preferences(&p);
        assert!(back.large_hud_text);
        assert_eq!(back.muted_issues, 9);
        assert!(back.navigation.pending.is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn corrupted_global_options_do_not_destroy_map_bound_markers() {
        let dir = temp();
        let p = dir.join("ui.cfg");
        let mut u = ui();
        let mut hud = saved();
        hud.markers.push(Destination::base());
        u.navigation.pending = Some(hud);
        u.large_hud_text = true;
        u.muted_issues = 8;
        u.save_preferences(&p).unwrap();
        let text = std::fs::read_to_string(&p)
            .unwrap()
            .replace("muted_issues 8", "muted_issues 9");
        std::fs::write(&p, text).unwrap();
        let mut back = ui();
        back.load_preferences(&p);
        assert_eq!(back.navigation.pending.unwrap().markers.len(), 1);
        assert!(!back.large_hud_text);
        assert_eq!(back.muted_issues, 0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
