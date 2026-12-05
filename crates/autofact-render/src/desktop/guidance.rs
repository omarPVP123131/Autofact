use super::*;
// Alpha.10: read-only guidance and action receipts. Never issue movement/build commands.
#[derive(Default)]
pub(super) struct ActionReceipt {
    pub(super) observed_sfx: Option<u16>,
    pub(super) observed_beam: Option<(f32, f32, f32, u32)>,
    pub(super) title: String,
    pub(super) detail: String,
    pub(super) color: u32,
    pub(super) remaining: f32,
    pub(super) world_point: Option<(f32, f32)>,
}
#[derive(Clone, Debug)]
pub(super) struct GuideBeacon {
    pub(super) name: String,
    pub(super) point: (f32, f32),
    pub(super) arrow: (f32, f32),
    pub(super) offscreen: bool,
    pub(super) in_viewport: bool,
    pub(super) distance: f32,
    pub(super) label: Rect,
}
// Intersect a ray from the centre with a safe rectangle, preserving direction.
// Projection already clamps negative perspective depth, so points behind the eye
// retain camera-space left/right/up/down instead of flipping across the screen.
pub(super) fn bounded_beacon(
    area: Rect,
    point: (f32, f32),
) -> Option<((f32, f32), (f32, f32), bool)> {
    if !point.0.is_finite() || !point.1.is_finite() || area.w <= 0 || area.h <= 0 {
        return None;
    }
    let cx = area.x as f32 + area.w as f32 / 2.;
    let cy = area.y as f32 + area.h as f32 / 2.;
    let (dx, dy) = (point.0 - cx, point.1 - cy);
    let n = dx.hypot(dy);
    let arrow = if n > 0.01 {
        (dx / n, dy / n)
    } else {
        (0., -1.)
    };
    let factor = (area.w as f32 / 2. / dx.abs().max(0.001))
        .min(area.h as f32 / 2. / dy.abs().max(0.001))
        .min(1.);
    Some((
        (cx + dx * factor, cy + dy * factor),
        arrow,
        !area.contains(point.0, point.1),
    ))
}
#[derive(Clone, Debug)]
pub(super) struct BuildGuide {
    pub(super) anchor: (i32, i32),
    pub(super) valid: bool,
    pub(super) inputs: Vec<(i32, i32)>,
    pub(super) outputs: Vec<FlowExit>,
    pub(super) description: String,
}
pub(super) fn planned_build_guide(s: &Session, k: BuildKind, a: (i32, i32)) -> BuildGuide {
    let p = autofact_core::Position { x: a.0, y: a.1 };
    let dir = s.build_dir;
    let (dx, dy) = dir.delta();
    let mut inputs = Vec::new();
    let mut cells = Vec::new();
    let description=match k {
        BuildKind::Smelter|BuildKind::Assembler=>{
            let mut side=[(0,0);4];let n=machine_output_cells(p,k.footprint(),dir,&mut side);cells.extend_from_slice(&side[..n]);
            for face in [dir.opposite(),dir.ccw(),dir.cw()] {let n=machine_output_cells(p,k.footprint(),face,&mut side);inputs.extend_from_slice(&side[..n]);}
            if k==BuildKind::Assembler {"Receta inicial: Cable. E azul: admisión lateral; brazos por cualquier cara."}else{"E azul: admisión lateral; brazos por cualquier cara. Material de salida aún por definir."}
        },
        BuildKind::Belt=>{cells.push((a.0+dx,a.1+dy));"Cinta vacía: admite por cualquier cara. Flecha = dirección de transporte."},
        BuildKind::Inserter=>{inputs.push((a.0-dx,a.1-dy));cells.push((a.0+dx,a.1+dy));"E: recoge detrás. S: entrega delante. Material/filtro aún por definir."},
        BuildKind::Miner=>{cells.push((a.0+dx,a.1+dy));"Extrae de la veta bajo su celda. S: celda de entrega; material según veta."},
        BuildKind::Underground=>"Subterránea: entrada o salida según emparejamiento. E/S se comprueba tras colocar.",
        _=>"Dirección de la estructura; no implica una conexión logística por esa cara.",
    }.to_string();
    let outputs = cells
        .into_iter()
        .map(|(x, y)| FlowExit {
            cell: (x, y),
            accepts: if k == BuildKind::Assembler {
                receiver_accepts(&s.world, x, y, dir, ItemType::CopperWire, false)
            } else {
                None
            },
        })
        .collect();
    BuildGuide {
        anchor: a,
        valid: s.world.can_build(k, a.0, a.1, dir, s.build_mode).is_ok(),
        inputs,
        outputs,
        description,
    }
}
impl DesktopUi {
    pub(super) fn visible_build_guide(&self, s: &Session) -> Option<BuildGuide> {
        if self.modal(s)
            || self.system
            || self
                .hover
                .is_some_and(|(x, y)| self.hits.iter().any(|h| h.rect.contains(x, y)))
        {
            return None;
        }
        let Tool::Build(k) = s.tool else {
            return None;
        };
        let a = s.placement_anchor(k.footprint())?;
        Some(planned_build_guide(s, k, (a.x, a.y)))
    }

    pub(super) fn guide_beacon(&self, s: &Session, w: i32, h: i32) -> Option<GuideBeacon> {
        // A transient action receipt owns the same left-world lane. Keep its
        // card and the destination label from occluding each other's controls.
        if self.modal(s)
            || self.system
            || self.receipt.remaining > 0.
            || !matches!(s.tool, Tool::Inspect)
        {
            return None;
        }
        let d = self
            .navigation
            .destination
            .clone()
            .unwrap_or_else(Destination::base);
        let p = self.ui_project(s, d.x, d.y);
        let area = Rect::new(112, 266, (w - 470).max(100), (h - 494).max(60));
        let (point, arrow, offscreen) = bounded_beacon(area, p)?;
        let label = Rect::new(
            (point.0 as i32 - 94).clamp(16, w - 466),
            (point.1 as i32 + 20).clamp(252, h - 196),
            220,
            40,
        );
        Some(GuideBeacon {
            name: d.name.clone(),
            point,
            arrow,
            offscreen,
            in_viewport: Rect::new(0, 0, w, h).contains(p.0, p.1),
            distance: d.distance(s),
            label,
        })
    }
    pub(super) fn draw_guide_beacon(&mut self, s: &Session, c: &mut Canvas, w: i32, h: i32) {
        let Some(b) = self.guide_beacon(s, w, h) else {
            return;
        };
        let (x, y) = (b.point.0 as i32, b.point.1 as i32);
        let col = if b.distance <= 2. { GREEN } else { 0xff84e5e0 };
        if b.offscreen {
            let (dx, dy) = b.arrow;
            let (px, py) = (-dy, dx);
            let tip = (x + (dx * 14.) as i32, y + (dy * 14.) as i32);
            for sign in [-1., 1.] {
                qa_segment(
                    c,
                    tip.0,
                    tip.1,
                    x + (-dx * 8. + sign * px * 9.) as i32,
                    y + (-dy * 8. + sign * py * 9.) as i32,
                    col,
                );
            }
            qa_segment(
                c,
                x - (dx * 8.) as i32,
                y - (dy * 8.) as i32,
                tip.0,
                tip.1,
                col,
            );
        } else {
            for (a, z) in [
                ((x, y - 10), (x + 10, y)),
                ((x + 10, y), (x, y + 10)),
                ((x, y + 10), (x - 10, y)),
                ((x - 10, y), (x, y - 10)),
            ] {
                qa_segment(c, a.0, a.1, z.0, z.1, col);
            }
        }
        self.button(
            c,
            b.label,
            &format!(
                "{} · {:.0} celdas\n{}",
                b.name,
                b.distance,
                if !b.in_viewport {
                    "Fuera · clic: ver zona"
                } else {
                    "En vista · clic: ver zona"
                }
            ),
            Action::FocusDestination,
            false,
            true,
        );
    }
    pub(super) fn observe_action_receipt(&mut self, s: &Session) {
        if self.observe_belt_feedback(s) {
            return;
        }
        let beam = s.vfx.beam;
        let fingerprint = beam.map(|b| (b.x1, b.y1, b.age, b.color));
        let fresh_beam = match (fingerprint, self.receipt.observed_beam) {
            (Some(n), Some(old)) => n.0 != old.0 || n.1 != old.1 || n.3 != old.3 || n.2 < old.2,
            (Some(_), None) => true,
            _ => false,
        };
        self.receipt.observed_beam = fingerprint;
        let previous = self.receipt.observed_sfx.replace(s.sfx_seq);
        if previous.is_none() || previous == Some(s.sfx_seq) {
            return;
        }
        let kind = match s.sfx_kind {
            1 | 3 if fresh_beam && beam.is_some_and(|b| b.color == 0x38F2D6) => {
                Some(("COLOCADO", GREEN))
            }
            4 if fresh_beam && beam.is_some_and(|b| b.color == 0xFF6B4A) => {
                Some(("DESMONTADO", AMBER))
            }
            6 if s.status.starts_with("Orientación:") || s.status.contains(" rotado hacia ") => {
                Some(("ORIENTACIÓN ACTUALIZADA", 0xff8ed9ff))
            }
            2 if s.status.contains("reorientado") => Some(("REORIENTADO", 0xff8ed9ff)),
            7 => Some(("ACCIÓN NO COMPLETADA", 0xffff9b87)),
            _ => None,
        };
        let Some((title, color)) = kind else {
            return;
        };
        let is_place = title == "COLOCADO";
        self.receipt.title = title.into();
        self.receipt.color = color;
        self.receipt.remaining = 3.;
        self.receipt.detail = if is_place {
            match s.tool {
                Tool::Build(k) => format!("{} · {}", k.label_es(), direction_short(s.build_dir)),
                Tool::Slab => "Losa FICSIT".into(),
                _ => s.status.clone(),
            }
        } else {
            s.status.clone()
        };
        self.receipt.world_point = if matches!(title, "COLOCADO" | "DESMONTADO") {
            beam.map(|b| (b.x1, b.y1))
        } else if s.status.contains(" rotado hacia ") {
            s.selected_cell.or(s.hover_cell).map(|(x, y)| {
                (
                    (x as f32 + 0.5) * crate::CELL as f32,
                    (y as f32 + 0.5) * crate::CELL as f32,
                )
            })
        } else {
            None
        };
    }
    pub(super) fn draw_action_receipt(&mut self, s: &Session, c: &mut Canvas, w: i32, h: i32) {
        if self.receipt.remaining <= 0. || self.modal(s) || self.system {
            return;
        }
        let width = (w - 300).clamp(250, 480);
        let y = if h < 680 { 246 } else { 252 };
        let r = Rect::new(15, y, width, 74);
        self.hit(r, Action::Radar, "Confirmación de acción", false);
        c.rect(r, 0xf5111c27, 5);
        c.outline(r, self.receipt.color, 5);
        c.clip = Some(Rect::new(r.x + 10, r.y + 5, r.w - 20, r.h - 10));
        c.text(
            &self.receipt.title,
            r.x + 12,
            r.y + 22,
            12,
            true,
            self.receipt.color,
        );
        c.wrap(
            &self.receipt.detail,
            r.x + 12,
            r.y + 42,
            r.w - 24,
            11,
            15,
            false,
            TEXT,
        );
        c.clip = None;
        let fraction = (self.receipt.remaining / 3.).clamp(0., 1.);
        c.rect(
            Rect::new(
                r.x + 2,
                r.y + r.h - 3,
                ((r.w - 4) as f32 * fraction) as i32,
                2,
            ),
            self.receipt.color,
            0,
        );
        if let Some((wx, wy)) = self.receipt.world_point {
            let (x, y) = self.ui_project(s, wx, wy);
            if x > 30. && x < (w - 260) as f32 && y > 335. && y < (h - 190) as f32 {
                let n = (14. + (1. - fraction) * 12.) as i32;
                c.outline(
                    Rect::new(x as i32 - n, y as i32 - n, n * 2, n * 2),
                    self.receipt.color,
                    4,
                );
            }
        }
    }
    pub(super) fn draw_planned_ports(&self, s: &Session, c: &mut Canvas, k: BuildKind) {
        let Some(a) = s.placement_anchor(k.footprint()) else {
            return;
        };
        let d = planned_build_guide(s, k, (a.x, a.y));
        let saved = c.clip;
        c.clip = Some(Rect::new(
            20,
            240,
            self.viewport.0 - 280,
            self.viewport.1 - 440,
        ));
        for (i, (cell, input, accepts)) in d
            .inputs
            .iter()
            .map(|p| (*p, true, None))
            .chain(d.outputs.iter().map(|p| (p.cell, false, p.accepts)))
            .enumerate()
        {
            let (x, y) = self.ui_project(
                s,
                (cell.0 as f32 + 0.5) * crate::CELL as f32,
                (cell.1 as f32 + 0.5) * crate::CELL as f32,
            );
            if !x.is_finite() || !y.is_finite() {
                continue;
            }
            let col = if !d.valid {
                0xffff8e7d
            } else if input {
                0xff8ed9ff
            } else {
                match accepts {
                    Some(true) => GREEN,
                    Some(false) => AMBER,
                    None => MUTED,
                }
            };
            let label = if input {
                "E".into()
            } else {
                format!("S{}", i - d.inputs.len() + 1)
            };
            c.rect(
                Rect::new(x as i32 - 12, y as i32 - 12, 24, 24),
                0xd5111c27,
                2,
            );
            c.outline(Rect::new(x as i32 - 12, y as i32 - 12, 24, 24), col, 2);
            c.text(&label, x as i32 - 8, y as i32 + 4, 10, true, col);
        }
        let fp = k.footprint();
        let (cx, cy) = self.ui_project(
            s,
            (a.x as f32 + fp.w as f32 / 2.) * crate::CELL as f32,
            (a.y as f32 + fp.h as f32 / 2.) * crate::CELL as f32,
        );
        let (dx, dy) = s.build_dir.delta();
        let (ex, ey) = self.ui_project(
            s,
            (a.x as f32 + fp.w as f32 / 2. + dx as f32) * crate::CELL as f32,
            (a.y as f32 + fp.h as f32 / 2. + dy as f32) * crate::CELL as f32,
        );
        let vx = ex - cx;
        let vy = ey - cy;
        let n = vx.hypot(vy).max(0.01);
        let (ux, uy) = (vx / n, vy / n);
        let tip = (cx + ux * 26., cy + uy * 26.);
        let col = if d.valid { GREEN } else { 0xffff8e7d };
        qa_segment(c, cx as i32, cy as i32, tip.0 as i32, tip.1 as i32, col);
        for sign in [-1., 1.] {
            qa_segment(
                c,
                tip.0 as i32,
                tip.1 as i32,
                (tip.0 - ux * 9. - sign * uy * 6.) as i32,
                (tip.1 - uy * 9. + sign * ux * 6.) as i32,
                col,
            );
        }
        c.clip = saved;
    }
    pub(super) fn planned_connection_text(&self, s: &Session, d: &BuildGuide) -> String {
        if !d.valid {
            return "Huella bloqueada: no se promete ninguna conexión.".into();
        }
        let exits = d
            .outputs
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let target = if autofact_core::is_ev07_cell(e.cell.0, e.cell.1) {
                    "EV-07"
                } else {
                    s.world
                        .entity_at(e.cell.0, e.cell.1)
                        .and_then(|id| s.world.kind_of(id))
                        .map_or("sin receptor", |k| k.short_es())
                };
                let status = match e.accepts {
                    Some(true) => "acepta ahora",
                    Some(false) => "no acepta ahora",
                    None => "material por evaluar",
                };
                format!(
                    "S{} ({},{}): {} · {}",
                    i + 1,
                    e.cell.0,
                    e.cell.1,
                    target,
                    status
                )
            })
            .collect::<Vec<_>>()
            .join(" / ");
        if exits.is_empty() {
            d.description.clone()
        } else {
            format!("{exits}. No garantiza caudal.")
        }
    }
}
#[cfg(test)]
mod guidance_tests {
    use super::*;
    fn setup() -> (DesktopUi, Session) {
        (
            DesktopUi::default(),
            Session::new(
                World::new(),
                crate::HudConfig::from_preset("immersive"),
                1100,
                820,
            ),
        )
    }
    #[test]
    fn ray_beacon_is_finite_bounded_and_points_all_eight_ways() {
        let area = Rect::new(100, 200, 400, 200);
        for (dx, dy) in [
            (1., 0.),
            (1., 1.),
            (0., 1.),
            (-1., 1.),
            (-1., 0.),
            (-1., -1.),
            (0., -1.),
            (1., -1.),
        ] {
            let (p, a, off) = bounded_beacon(area, (300. + dx * 1e6, 300. + dy * 1e6)).unwrap();
            assert!(off && p.0 >= 100. && p.0 <= 500. && p.1 >= 200. && p.1 <= 400.);
            assert!((a.0.hypot(a.1) - 1.).abs() < 0.001);
            assert!(a.0 * dx + a.1 * dy > 0.);
        }
        assert!(!bounded_beacon(area, (300., 300.)).unwrap().2);
        assert!(bounded_beacon(area, (f32::NAN, 0.)).is_none());
        assert!(bounded_beacon(area, (0., f32::INFINITY)).is_none());
    }
    #[test]
    fn beacon_focus_and_render_preserve_world_and_player_at_every_scale() {
        let (mut u, mut s) = setup();
        let before = s.world.save_to_string();
        let player = (s.player_x, s.player_y);
        u.navigation.destination = Some(Destination {
            name: "Lejos".into(),
            x: -20000.,
            y: 18000.,
        });
        for scale in UI_SCALES {
            u.ui_scale = scale;
            u.draw(&s, &mut vec![0; 1100 * 820], 1100, 820);
            let b = u.guide_beacon(&s, u.viewport.0, u.viewport.1).unwrap();
            let r = u.physical_rect(b.label);
            assert!(r.x >= 0 && r.y >= 0 && r.x + r.w <= 1100 && r.y + r.h <= 820);
            assert!(b.offscreen);
            u.dispatch(&mut s, Action::FocusDestination);
            let focus = s.cam.focus_world_px();
            assert!((focus.0 + 20000.).abs() < 0.01 && (focus.1 - 18000.).abs() < 0.01);
            assert_eq!(before, s.world.save_to_string());
            assert_eq!(player, (s.player_x, s.player_y));
            s.pan_to_cell(0., 0., 1100, 820);
        }
    }
    #[test]
    fn preview_ports_match_new_machine_in_all_four_directions_without_mutation() {
        for k in [
            BuildKind::Smelter,
            BuildKind::Assembler,
            BuildKind::Belt,
            BuildKind::Inserter,
            BuildKind::Miner,
        ] {
            for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
                let (_, mut s) = setup();
                s.build_dir = dir;
                let before = s.world.save_to_string();
                let d = planned_build_guide(&s, k, (20, 20));
                assert_eq!(before, s.world.save_to_string());
                let id = s
                    .world
                    .build_structure(k, 20, 20, dir, crate::BuildMode::Sandbox)
                    .unwrap();
                let real = inspect_flow(&s.world, id).unwrap();
                assert_eq!(
                    d.outputs.iter().map(|e| e.cell).collect::<Vec<_>>(),
                    real.outputs.iter().map(|e| e.cell).collect::<Vec<_>>()
                );
                if matches!(k, BuildKind::Smelter | BuildKind::Assembler) {
                    assert_eq!(d.inputs, real.inputs);
                }
            }
        }
    }
    #[test]
    fn preview_distinguishes_known_material_unknown_material_and_blocked_footprint() {
        let (u, mut s) = setup();
        s.world.spawn_silo(22, 20);
        s.build_dir = Dir::East;
        let d = planned_build_guide(&s, BuildKind::Assembler, (20, 20));
        assert_eq!(d.outputs[0].accepts, Some(true));
        assert_eq!(d.outputs[1].accepts, Some(false));
        let d = planned_build_guide(&s, BuildKind::Smelter, (20, 20));
        assert!(d.outputs.iter().all(|e| e.accepts.is_none()));
        assert!(u
            .planned_connection_text(&s, &d)
            .contains("material por evaluar"));
        s.world.spawn_smelter(20, 20, Dir::East, 1.);
        let d = planned_build_guide(&s, BuildKind::Assembler, (20, 20));
        assert!(!d.valid);
        assert!(u
            .planned_connection_text(&s, &d)
            .contains("Huella bloqueada"));
    }
    #[test]
    fn receipts_confirm_real_build_rotation_and_removal_without_mutating_world() {
        let (mut u, mut s) = setup();
        u.observe_action_receipt(&s);
        s.tool = Tool::Build(BuildKind::Smelter);
        s.try_place_single(BuildKind::Smelter, 20, 20, Dir::East, false);
        u.observe_action_receipt(&s);
        assert_eq!(u.receipt.title, "COLOCADO");
        s.tool = Tool::Inspect;
        s.selected_cell = Some((20, 20));
        s.rotate_action();
        u.observe_action_receipt(&s);
        assert_eq!(u.receipt.title, "ORIENTACIÓN ACTUALIZADA");
        s.perform_demolish(20, 20, false);
        u.observe_action_receipt(&s);
        assert_eq!(u.receipt.title, "DESMONTADO");
        let before = s.world.save_to_string();
        u.draw(&s, &mut vec![0; 1100 * 820], 1100, 820);
        assert_eq!(before, s.world.save_to_string());
        u.update_native(&mut s, 4., 1100, 820, &FrameInput::default(), &mut NoSave);
        assert_eq!(u.receipt.remaining, 0.);
    }
    #[test]
    fn receipts_ignore_other_sounds_and_repeated_draws_and_reset_on_new_world() {
        let (mut u, mut s) = setup();
        u.observe_action_receipt(&s);
        s.tool = Tool::Build(BuildKind::Belt);
        s.try_place_single(BuildKind::Belt, 20, 20, Dir::East, false);
        u.observe_action_receipt(&s);
        assert_eq!(u.receipt.title, "COLOCADO");
        u.receipt.remaining = 1.;
        s.emit_sfx(3);
        u.observe_action_receipt(&s);
        assert_eq!(u.receipt.remaining, 1.);
        u.observe_action_receipt(&s);
        assert_eq!(u.receipt.remaining, 1.);
        u.reset_navigation_world();
        assert_eq!(u.receipt.remaining, 0.);
    }
    #[test]
    fn receipt_and_preview_never_claim_success_for_failed_placement() {
        let (mut u, mut s) = setup();
        u.observe_action_receipt(&s);
        s.build_mode = crate::BuildMode::Cost;
        s.tool = Tool::Build(BuildKind::Smelter);
        let before = s.world.save_to_string();
        s.try_place_single(BuildKind::Smelter, 20, 20, Dir::East, false);
        u.observe_action_receipt(&s);
        assert_eq!(u.receipt.title, "ACCIÓN NO COMPLETADA");
        assert_eq!(before, s.world.save_to_string());
        let d = planned_build_guide(&s, BuildKind::Smelter, (20, 20));
        assert!(!d.valid);
    }
    #[test]
    fn disappearing_receipt_captures_mouse_until_physical_release() {
        let (mut u, mut s) = setup();
        s.tool = Tool::Build(BuildKind::Belt);
        u.receipt.title = "COLOCADO".into();
        u.receipt.remaining = 0.2;
        let mut pixels = vec![0; 1100 * 820];
        u.draw(&s, &mut pixels, 1100, 820);
        let hit = u
            .hits
            .iter()
            .find(|h| h.label == "Confirmación de acción")
            .unwrap()
            .rect;
        let point = Some(((hit.x + hit.w / 2) as f32, (hit.y + hit.h / 2) as f32));
        let mut input = FrameInput {
            mouse_pos: point,
            left_pressed: true,
            left_down: true,
            ..Default::default()
        };
        assert!(u.input(&mut s, &mut input, Keys::default()));
        assert!(!input.left_down);
        u.receipt.remaining = 0.;
        u.draw(&s, &mut pixels, 1100, 820);
        let before = s.world.save_to_string();
        let mut held = FrameInput {
            mouse_pos: point,
            left_down: true,
            ..Default::default()
        };
        u.input(&mut s, &mut held, Keys::default());
        assert!(!held.left_down);
        assert!(!held.left_pressed);
        s.update(0., 1100, 820, &held, &mut NoSave);
        assert_eq!(before, s.world.save_to_string());
        u.input(&mut s, &mut FrameInput::default(), Keys::default());
        assert!(!u.suppress_pointer);
    }
    #[test]
    fn beacon_label_never_overlaps_radar_and_yields_to_action_receipt() {
        let (mut u, s) = setup();
        u.navigation.destination = Some(Destination {
            name: "Este".into(),
            x: 30000.,
            y: 100.,
        });
        for (w, h) in [(800, 600), (1100, 820), (1600, 1200)] {
            let b = u.guide_beacon(&s, w, h).unwrap();
            assert!(b.label.x + b.label.w <= w - 246);
        }
        u.receipt.remaining = 1.;
        assert!(u.guide_beacon(&s, 1100, 820).is_none());
    }
}

#[cfg(test)]
mod viewport_beacon_regression {
    use super::*;
    #[test]
    fn hud_clamping_is_not_claimed_as_destination_outside_view_at_all_scales() {
        let mut s = Session::new(
            World::new(),
            crate::HudConfig::from_preset("immersive"),
            1600,
            1200,
        );
        s.tool = Tool::Inspect;
        let before = s.world.save_to_string();
        for scale in UI_SCALES {
            let mut u = DesktopUi::default();
            u.ui_scale = scale;
            u.prepare_ui_viewport(1600, 1200);
            // Project a ground point into the left margin: outside arrow-safe
            // rectangle but inside the actual viewport, regardless of UI scale.
            let (wx, wy) = s.cam.screen_to_world(65., 600.);
            u.navigation.destination = Some(Destination {
                name: "Prueba".into(),
                x: wx,
                y: wy,
            });
            let b = u.guide_beacon(&s, u.viewport.0, u.viewport.1).unwrap();
            assert!(b.offscreen && b.in_viewport);
            let mut pixels = vec![0; u.viewport.0 as usize * u.viewport.1 as usize];
            let mut canvas = Canvas::new(&mut pixels, u.viewport.0 as usize, u.viewport.1 as usize);
            u.draw_guide_beacon(&s, &mut canvas, u.viewport.0, u.viewport.1);
            assert!(u.hits.iter().any(|h| h.label.contains("En vista")));
            assert!(!u.hits.iter().any(|h| h.label.contains("Fuera de pantalla")));
        }
        assert_eq!(before, s.world.save_to_string());
    }
}
