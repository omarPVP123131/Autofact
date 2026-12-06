use super::*;
// Opt-in, local, read-only observation bridge. No socket, commands, cheats or external I/O.
pub(super) fn qa_json(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
fn qa_number(value: f32) -> String {
    if value.is_finite() {
        value.to_string()
    } else {
        "null".into()
    }
}
impl DesktopUi {
    pub(crate) fn qa_snapshot(&mut self, s: &Session) {
        let Some(dir) = std::env::var_os("AUTOFACT_QA_DIR") else {
            return;
        };
        self.qa_tick = self.qa_tick.wrapping_add(1);
        if self.qa_tick % 2 != 1 && std::env::var_os("AUTOFACT_QA_EVERY_FRAME").is_none() {
            return;
        }
        let screen = self
            .lifecycle
            .as_ref()
            .map(|f| format!("{:?}", f.screen))
            .unwrap_or("Playing".into());
        let hits = self
            .hits
            .iter()
            .map(|h| {
                let r = self.physical_rect(h.rect);
                format!(
                    "{{\"label\":{},\"action\":{},\"enabled\":{},\"rect\":[{},{},{},{}]}}",
                    qa_json(&h.label),
                    qa_json(&format!("{:?}", h.action)),
                    h.enabled,
                    r.x,
                    r.y,
                    r.w,
                    r.h
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let markers = self
            .navigation
            .markers
            .iter()
            .map(|d| {
                format!(
                    "{{\"name\":{},\"x\":{},\"y\":{}}}",
                    qa_json(&d.name),
                    d.x,
                    d.y
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let dest = self
            .navigation
            .destination
            .as_ref()
            .map(|d| qa_json(&d.name))
            .unwrap_or("null".into());
        let build = if let Tool::Build(k) = s.tool {
            s.placement_anchor(k.footprint())
                .map(
                    |a| match s.world.can_build(k, a.x, a.y, s.build_dir, s.build_mode) {
                        Ok(()) => "OK".into(),
                        Err(e) => s.format_place_error(e),
                    },
                )
                .unwrap_or("no pointer".into())
        } else {
            "not building".into()
        };
        let text=format!("{{\"schema\":1,\"pid\":{},\"frame\":{},\"screen\":{},\"atlas_open\":{},\"editing_marker\":{},\"marker_draft\":{},\"markers\":[{}],\"destination\":{},\"paused\":{},\"player\":[{},{}],\"entities\":{},\"world_signature\":\"{:016x}\",\"status\":{},\"placement\":{},\"hits\":[{}]}}\n",std::process::id(),self.qa_tick,qa_json(&screen),self.atlas.open,self.atlas.editing,qa_json(&self.atlas.name),markers,dest,s.paused,s.player_x,s.player_y,s.world.positions.iter().count(),hud_signature(&s.world.save_to_string()),qa_json(&s.status),qa_json(&build),hits);
        let error = self
            .lifecycle
            .as_ref()
            .map(|f| f.error.as_str())
            .unwrap_or("");
        let mut text = text;
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail, &format!(",\"lifecycle_error\":{}", qa_json(error)));
        let tail = text.rfind('}').unwrap();
        text.insert_str(
            tail,
            &format!(
                ",\"large_hud_text\":{},\"muted_issues\":{}",
                self.large_hud_text, self.muted_issues
            ),
        );
        let diagnosis_id = s
            .selected_entity_id()
            .or_else(|| s.hover_cell.and_then(|(x, y)| s.world.entity_at(x, y)));
        let diagnosis = diagnosis_id
            .and_then(|id| {
                crate::production_diagnosis::inspect(&s.world, id).map(|d| {
                    let needs = d
                        .needs
                        .iter()
                        .map(|n| {
                            format!(
                                "{{\"item\":{},\"available\":{},\"required\":{},\"missing\":{}}}",
                                qa_json(ITEM_NAMES[n.item.index()]),
                                n.available,
                                n.required,
                                n.missing()
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(",");
                    format!(
                        "{{\"primary\":{},\"issue\":{},\"explanation\":{},\"needs\":[{}]}}",
                        qa_json(d.primary),
                        d.issue
                            .map(|i| qa_json(&format!("{:?}", i)))
                            .unwrap_or("null".into()),
                        qa_json(&production_explanation(&s.world, id).unwrap_or_default()),
                        needs
                    )
                })
            })
            .unwrap_or("null".into());
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail, &format!(",\"production_diagnosis\":{}", diagnosis));
        let tail = text.rfind('}').unwrap();
        text.insert_str(
            tail,
            &format!(
                ",\"build_mode\":{}",
                qa_json(&format!("{:?}", s.build_mode))
            ),
        );
        let action = s
            .belt_feedback
            .visible()
            .map(|e| {
                let (title, detail, _) = super::belt_feedback::describe(e);
                format!(
                    "{{\"id\":{},\"kind\":{},\"phase\":{},\"title\":{},\"detail\":{}}}",
                    e.id,
                    qa_json(&format!("{:?}", e.kind)),
                    qa_json(super::belt_feedback::phase(e.state)),
                    qa_json(&title),
                    qa_json(&detail)
                )
            })
            .unwrap_or("null".into());
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail, &format!(",\"belt_action_feedback\":{action}"));
        let route=self.construction.route.as_ref().map(|g|{let p=belt_plan(s,g);format!("{{\"start\":[{},{}],\"end\":[{},{}],\"cells\":[{}],\"cost\":{},\"error\":{},\"blocked\":{}}}",g.start.0,g.start.1,g.end.0,g.end.1,p.cells.iter().map(|&(x,y,d)|format!("[{}, {}, {}]",x,y,qa_json(cardinal(d)))).collect::<Vec<_>>().join(","),qa_json(&p.cost),p.error.as_ref().map(|e|qa_json(e)).unwrap_or("null".into()),p.blocked.len())}).unwrap_or("null".into());
        let exit = self
            .construction
            .route
            .as_ref()
            .map(|g| {
                let (dx, dy) = g.direction.delta();
                format!("[{},{}]", g.end.0 + dx, g.end.1 + dy)
            })
            .unwrap_or("null".into());
        let tail = text.rfind('}').unwrap();
        text.insert_str(
            tail,
            &format!(
                ",\"belt_vertical_first\":{},\"route_vertical_first\":{},\"route_exit\":{}",
                self.construction.vertical_first,
                self.construction
                    .route
                    .as_ref()
                    .map(|g| g.vertical_first)
                    .unwrap_or(self.construction.vertical_first),
                exit
            ),
        );
        let config = selected_configuration(s)
            .map(|c| qa_json(&configuration_label(c)))
            .unwrap_or("null".into());
        let paste = s
            .machine_clipboard
            .map(|_| qa_json(paste_rejection(s).unwrap_or("OK")))
            .unwrap_or("null".into());
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail,&format!(",\"belt_route_mode\":{},\"belt_route\":{},\"copied_configuration\":{},\"selected_configuration\":{},\"paste_reason\":{},\"configuration_result\":{},\"connections_pinned\":{}",self.construction.route_mode,route,s.machine_clipboard.map(|c|qa_json(&configuration_label(c))).unwrap_or("null".into()),config,paste,qa_json(&self.construction.configuration_result),self.construction.pinned_flow.is_some()));
        let probes = [
            (2, 6),
            (6, 4),
            (6, 5),
            (6, 6),
            (7, 6),
            (10, 6),
            (8, 4),
            (10, 4),
            (12, 4),
            (14, 4),
            (8, 8),
            (12, 8),
            (20, 6),
            (6, 8),
            (7, 8),
            (8, 8),
            (10, 8),
            (10, 9),
            (11, 9),
            (12, 9),
            (12, 10),
            (7, 7),
        ]
        .iter()
        .map(|&(x, y)| {
            let (sx, sy) = s.cam.world_to_screen(
                (x as f32 + 0.5) * crate::CELL as f32,
                (y as f32 + 0.5) * crate::CELL as f32,
            );
            format!(
                "{{\"cell\":[{},{}],\"screen\":[{},{}]}}",
                x,
                y,
                qa_number(sx),
                qa_number(sy)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail, &format!(",\"construction_probes\":[{}]", probes));
        let inspected = s
            .selected_entity_id()
            .and_then(|id| inspect_flow(&s.world, id))
            .or_else(|| self.visible_flow(s));
        let flow = inspected
            .map(|d| {
                format!(
                    "{{\"title\":{},\"input\":{},\"diagnosis\":{},\"inputs\":{},\"outputs\":[{}]}}",
                    qa_json(&d.title),
                    qa_json(&d.input),
                    qa_json(&d.diagnosis),
                    format!("{:?}", d.inputs)
                        .replace('(', "[")
                        .replace(')', "]"),
                    d.outputs
                        .iter()
                        .map(|e| {
                            let (x, y) = s.cam.world_to_screen(
                                (e.cell.0 as f32 + 0.5) * crate::CELL as f32,
                                (e.cell.1 as f32 + 0.5) * crate::CELL as f32,
                            );
                            format!(
                                "{{\"cell\":[{},{}],\"screen\":[{},{}],\"accepts\":{}}}",
                                e.cell.0,
                                e.cell.1,
                                x as i32,
                                y as i32,
                                e.accepts.map(|v| v.to_string()).unwrap_or("null".into())
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(",")
                )
            })
            .unwrap_or("null".into());
        let detailed_motion = std::env::var_os("AUTOFACT_QA_MOTION").is_some();
        let targets = s
            .world
            .spatial_entries()
            .filter_map(|(p, id)| {
                let stored = s
                    .world
                    .silos
                    .get(id)
                    .map(|silo| silo.total().to_string())
                    .unwrap_or("null".into());
                let (x, y) = s.cam.world_to_screen(
                    (p.x as f32 + 0.5) * crate::CELL as f32,
                    (p.y as f32 + 0.5) * crate::CELL as f32,
                );
                if !detailed_motion {
                    return Some(format!("{{\"cell\":[{},{}],\"screen\":[{},{}],\"stored\":{}}}",p.x,p.y,x as i32,y as i32,stored));
                }
                let kind=if s.world.belts.get(id).is_some(){"belt"}else if s.world.miners.get(id).is_some(){"miner"}else if s.world.smelters.get(id).is_some(){"smelter"}else if s.world.assemblers.get(id).is_some(){"assembler"}else if s.world.labs.get(id).is_some(){"lab"}else{"other"};
                let visual=s.belt_motion.sample(&s.world,id,p,s.acc/crate::TICK_DT,s.paused).map(|(it,entry,t)| {
                    let dir=s.world.belts.get(id).unwrap().dir;
                    let (wx,wy)=crate::draw::belt_item_world_center(p,entry,dir,t);
                    format!("{{\"item\":{},\"entry\":{},\"progress\":{},\"point\":[{},{}]}}",qa_json(&format!("{:?}",it)),qa_json(&format!("{:?}",entry)),t,wx/crate::CELL as f32,wy/crate::CELL as f32)
                }).unwrap_or("null".into());
                let cargo=[s.belt_motion.visual(&s.world,id,p,s.acc/crate::TICK_DT,s.paused),
                    s.belt_motion.arrival_visual(&s.world,id,p,s.acc/crate::TICK_DT,s.paused)].into_iter().flatten()
                    .map(|v|format!("[{}, {}, {}, {}]",v.item.index(),v.x,v.y,v.progress)).collect::<Vec<_>>().join(",");
                Some(format!(
                    "{{\"cell\":[{},{}],\"screen\":[{},{}],\"stored\":{},\"kind\":{},\"machine_state\":{},\"motion_clock\":{},\"belt_visual\":{},\"cargo_visual\":[{}]}}",
                    p.x,p.y,x as i32,y as i32,stored,qa_json(kind),qa_json(&format!("{:?}",crate::factory_motion::machine_state(&s.world,id))),s.machine_motion.get(&id).copied().unwrap_or(0.0),visual,cargo
                ))
            })
            .collect::<Vec<_>>()
            .join(",");
        let tail = text.rfind('}').unwrap();
        text.insert_str(
            tail,
            &format!(
                ",\"flow\":{},\"flow_visible\":{},\"world_targets\":[{}]",
                flow,
                self.visible_flow(s).is_some(),
                targets
            ),
        );
        let tail = text.rfind('}').unwrap();
        text.insert_str(
            tail,
            &format!(",\"motion_phase\":{}", s.acc / crate::TICK_DT),
        );
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail,&format!(",\"ui_scale\":{},\"effective_scale\":{},\"logical_viewport\":[{},{}],\"physical_viewport\":[{},{}],\"settings_scroll\":{}",self.ui_scale,self.effective_percent(),self.viewport.0,self.viewport.1,self.physical_viewport.0,self.physical_viewport.1,self.scroll));
        let tail = text.rfind('}').unwrap();
        text.insert_str(
            tail,
            &format!(",\"camera\":{}", qa_json(&format!("{:?}", s.cam))),
        );
        let beacon=self.guide_beacon(s,self.viewport.0,self.viewport.1).map(|b|{
            let rect=self.physical_rect(b.label);let (x,y)=(b.point.0*self.physical_viewport.0 as f32/self.viewport.0 as f32,b.point.1*self.physical_viewport.1 as f32/self.viewport.1 as f32);
            format!("{{\"name\":{},\"offscreen\":{},\"distance\":{},\"screen\":[{},{}],\"arrow\":[{},{}],\"rect\":[{},{},{},{}]}}",qa_json(&b.name),b.offscreen,b.distance,x,y,b.arrow.0,b.arrow.1,rect.x,rect.y,rect.w,rect.h)
        }).unwrap_or("null".into());
        let planned=self.visible_build_guide(s).map(|d|{
            let outputs=d.outputs.iter().map(|e|{let (x,y)=s.cam.world_to_screen((e.cell.0 as f32+0.5)*crate::CELL as f32,(e.cell.1 as f32+0.5)*crate::CELL as f32);format!("{{\"cell\":[{},{}],\"screen\":[{},{}],\"accepts\":{}}}",e.cell.0,e.cell.1,qa_number(x),qa_number(y),e.accepts.map(|v|v.to_string()).unwrap_or("null".into()))}).collect::<Vec<_>>().join(",");
            format!("{{\"anchor\":[{},{}],\"valid\":{},\"inputs\":{},\"outputs\":[{}],\"description\":{},\"connections\":{}}}",d.anchor.0,d.anchor.1,d.valid,format!("{:?}",d.inputs).replace('(',"[").replace(')',"]"),outputs,qa_json(&d.description),qa_json(&self.planned_connection_text(s,&d)))
        }).unwrap_or("null".into());
        let receipt = if self.receipt.remaining > 0. {
            format!(
                "{{\"title\":{},\"detail\":{},\"remaining\":{},\"visible\":{}}}",
                qa_json(&self.receipt.title),
                qa_json(&self.receipt.detail),
                self.receipt.remaining,
                !self.modal(s) && !self.system
            )
        } else {
            "null".into()
        };
        let tail = text.rfind('}').unwrap();
        text.insert_str(
            tail,
            &format!(
                ",\"beacon\":{},\"planned_build\":{},\"receipt\":{},\"tool\":{}",
                beacon,
                planned,
                receipt,
                qa_json(&format!("{:?}", s.tool))
            ),
        );
        let probes = [(10, 4), (8, 6), (4, 8)]
            .iter()
            .map(|&(cx, cy)| {
                let (x, y) = s.cam.world_to_screen(
                    (cx as f32 + 0.5) * crate::CELL as f32,
                    (cy as f32 + 0.5) * crate::CELL as f32,
                );
                format!(
                    "{{\"cell\":[{},{}],\"screen\":[{},{}]}}",
                    cx,
                    cy,
                    qa_number(x),
                    qa_number(y)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail, &format!(",\"placement_probes\":[{}]", probes));
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail,&format!(",\"lan_active\":{},\"lan_host\":{},\"lan_client\":{},\"lan_status\":{},\"remote_engineer\":{},\"audio_muted\":{}",self.lan.active(),self.lan.hosting(),s.lan_client,qa_json(&self.lan.status),s.remote_engineer.map(|p|format!("{:?}",p)).unwrap_or("null".into()),self.audio_muted));
        let settings = [
            autofact_net::Setting::Direction,
            autofact_net::Setting::Filter,
            autofact_net::Setting::SmelterMode,
            autofact_net::Setting::Recipe,
            autofact_net::Setting::UndergroundExit,
            autofact_net::Setting::Enabled,
        ]
        .iter()
        .filter_map(|&setting| {
            let (x, y) = s.selected_cell?;
            crate::native_lan::configuration::read(&s.world, x, y, setting)
                .map(|v| format!("\"{}\":{}", setting as u8, v))
        })
        .collect::<Vec<_>>()
        .join(",");
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail,&format!(",\"lan_rtt_ms\":{},\"lan_detail\":{},\"lan_can_retry\":{},\"lan_selected_settings\":{{{}}}",self.lan.latency_ms.map(|n|n.to_string()).unwrap_or("null".into()),qa_json(&self.lan.connection_detail()),self.lan.can_retry(),settings));
        let tail = text.rfind('}').unwrap();
        text.insert_str(
            tail,
            &format!(",\"lan_metrics\":{}", self.lan.metrics_json()),
        );
        let tail = text.rfind('}').unwrap();
        let bag = |b: &autofact_core::ItemBag| {
            ItemType::ALL
                .iter()
                .map(|it| b.get(*it).to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        text.insert_str(
            tail,
            &format!(
                ",\"shared_inventory\":{{\"backpack\":[{}],\"cargo\":[{}],\"craft_jobs\":{}}}",
                bag(&s.world.backpack),
                bag(&s.world.pod_cargo),
                s.world.hand_craft.queue.len()
            ),
        );

        let tail = text.rfind('}').unwrap();
        text.insert_str(tail,&format!(",\"shared_research\":{{\"active\":{},\"pod_modules\":{},\"progress\":{:?},\"unlocked_mask\":{}}}",s.world.research.active_tech.map(|t|(t as u8).to_string()).unwrap_or("null".into()),s.world.pod_lab.modules,s.world.research.progress,s.world.research.unlocked_mask));
        let tail = text.rfind('}').unwrap();
        text.insert_str(
            tail,
            &format!(",\"lan_sync_state\":{}", qa_json(self.lan.sync_state())),
        );
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail, &format!(",\"focus_ready\":{}", self.focus_ready));
        let tail = text.rfind('}').unwrap();
        text.insert_str(
            tail,
            &format!(
                ",\"startup_guide\":{{\"expanded\":{},\"done\":{:?},\"current\":{},\"target\":{}}}",
                self.startup.expanded,
                self.startup.tracker.done,
                self.startup
                    .tracker
                    .current()
                    .map(|v| qa_json(&format!("{:?}", v)))
                    .unwrap_or("null".into()),
                self.startup_target(s)
                    .map(|(x, y)| format!("[{x},{y}]"))
                    .unwrap_or("null".into())
            ),
        );
        let placement=self.visible_placement(s).map(|p|format!("{{\"anchor\":[{},{}],\"direction\":{},\"valid\":{},\"reorient\":{},\"blocker\":{},\"reason\":{},\"chip_rect\":{}}}",p.anchor.0,p.anchor.1,qa_json(cardinal(p.dir)),p.result.is_ok(),p.reorient,p.blocker.map(|(x,y)|format!("[{x},{y}]")).unwrap_or("null".into()),qa_json(&super::placement::short_reason(p)),self.placement_chip(s,p).map(|r|{let r=self.physical_rect(r);format!("[{},{},{},{}]",r.x,r.y,r.w,r.h)}).unwrap_or("null".into()))).unwrap_or("null".into());
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail, &format!(",\"placement_feedback\":{placement}"));
        let selection = s
            .selected_cell
            .map(|(x, y)| format!("[{x},{y}]"))
            .unwrap_or("null".into());
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail, &format!(",\"inspector_selection\":{selection}"));
        let signal = self
            .hovered_machine_signal(s)
            .map(|((x, y), v)| {
                format!(
                    "{{\"anchor\":[{x},{y}],\"label\":{},\"color\":{},\"paused\":{}}}",
                    qa_json(v.label),
                    v.color,
                    v.globally_paused
                )
            })
            .unwrap_or("null".into());
        let tail = text.rfind('}').unwrap();
        text.insert_str(tail, &format!(",\"hovered_machine_signal\":{signal}"));
        let tail = text.rfind('}').unwrap();
        text.insert_str(
            tail,
            &format!(
                ",\"solar\":{{\"mode\":{},\"phase\":{},\"night\":{},\"sim_time\":{}}}",
                s.solar_mode.code(),
                s.solar_phase,
                s.night_mode,
                s.sim_time
            ),
        );
        let path = std::path::Path::new(&dir);
        if let Err(e) = std::fs::create_dir_all(path).and_then(|_| {
            crate::native_storage::write_atomic_bytes(&path.join("state.json"), text.as_bytes())
        }) {
            if self.qa_tick == 1 {
                eprintln!("QA snapshot unavailable: {e}");
            }
        }
    }
}
