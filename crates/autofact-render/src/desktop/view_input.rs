//! Desktop UI responsibility: input.
use super::*;

impl DesktopUi {
    /// Returns true when the UI owns the pointer. Modals still advance simulation,
    /// but NEVER leak a pressed/released mouse, movement or laser into the world.
    pub(super) fn route_input(
        &mut self,
        s: &mut Session,
        input: &mut FrameInput,
        keys: Keys,
    ) -> bool {
        self.hover = input.mouse_pos.map(|(x, y)| self.ui_pointer(x, y));
        if self.lifecycle_open() {
            self.lifecycle_input(s, input, keys);
            return true;
        }
        if self.construction_gesture(s, input, keys) {
            return true;
        }
        if keys.escape && !self.modal(s) {
            self.construction.pinned_flow = None;
        }
        if keys.map {
            self.dispatch(s, Action::Map);
            *input = FrameInput::default();
            return true;
        }
        if self.atlas.open {
            self.map_input(s, input, keys);
            return true;
        }
        if input.new_starter_pressed && self.lifecycle.is_some() {
            input.new_starter_pressed = false;
            self.request_replace(s, Choice::New);
            *input = FrameInput::default();
            return true;
        }
        // T remains a UI toggle for research, never a world command behind another panel.
        if input.tech_tree_pressed
            && !self.inventory
            && !self.settings
            && !self.system
            && (s.selected_cell.is_none() || is_research(s))
        {
            self.dispatch(s, Action::Command(29));
            input.tech_tree_pressed = false;
        }
        self.inspector_collect_key(s, input, keys);
        if keys.inventory {
            self.dispatch(s, Action::Inventory);
        }
        if keys.escape && (self.modal(s) || self.system) {
            self.close(s);
            self.system = false;
            input.escape_pressed = false;
        }
        if keys.tab && self.modal(s) {
            let count = self.hits.len();
            if count > 0 {
                let mut idx = self
                    .focused
                    .unwrap_or(if keys.shift { 0 } else { count - 1 });
                for _ in 0..count {
                    idx = if keys.shift {
                        (idx + count - 1) % count
                    } else {
                        (idx + 1) % count
                    };
                    if self.hits[idx].enabled {
                        self.focused = Some(idx);
                        break;
                    }
                }
            }
            input.toggle_flow_overlay_pressed = false;
        }
        if keys.activate {
            if let Some(hit) = self
                .focused
                .and_then(|i| self.hits.get(i))
                .filter(|h| h.enabled)
                .cloned()
            {
                self.dispatch(s, hit.action);
                input.toggle_pause_pressed = false;
            }
        }
        if let Some(slot) = keys.digit.filter(|&d| d < 10) {
            if self.inventory && self.catalog {
                if let Some(a) = self.hover.and_then(|(x, y)| {
                    self.hits
                        .iter()
                        .find(|h| h.rect.contains(x, y))
                        .map(|h| h.action)
                }) {
                    if let Action::Tool(t) = a {
                        self.quickbar[slot] = t;
                    }
                }
            } else if !self.modal(s) {
                input.tool_hotkey = Some(self.quickbar[slot]);
            }
        }
        let was_modal = self.modal(s);
        let clicked = input.left_pressed;
        let under = self.hover.and_then(|(x, y)| {
            self.hits
                .iter()
                .rev()
                .find(|h| h.rect.contains(x, y))
                .cloned()
        });
        let owns = was_modal || under.is_some() || self.system;
        // Capture the whole gesture, even if a transient toast expires or a
        // button closes its panel while the physical mouse is still held.
        if clicked && owns {
            self.suppress_pointer = true;
        }
        if clicked {
            if let Some(h) = &under {
                if h.enabled {
                    if h.action == Action::Radar {
                        if let Some((x, y)) = self.hover {
                            let (ox, oy) = s.minimap_origin();
                            s.pan_to_cell(
                                ox as f32 + (x - h.rect.x as f32) / 3.0 * 2.0,
                                oy as f32 + (y - h.rect.y as f32) / 3.0 * 2.0,
                                self.physical_viewport.0 as usize,
                                self.physical_viewport.1 as usize,
                            );
                        }
                    } else {
                        self.dispatch(s, h.action);
                    }
                }
            } else if was_modal {
                if self.hover.map_or(false, |(x, y)| {
                    !self
                        .panel_rect(s, self.viewport.0, self.viewport.1)
                        .contains(x, y)
                }) {
                    self.close(s);
                }
            }
        }
        if was_modal && input.scroll_y != 0.0 {
            let over_routes = self
                .hover
                .is_some_and(|(x, y)| self.depot_viewport.is_some_and(|r| r.contains(x, y)));
            let over_research = self.hover.is_some_and(|(x, y)| {
                self.research_tree_viewport
                    .is_some_and(|r| r.contains(x, y))
            });
            if over_research {
                self.research_tree_scroll = (self.research_tree_scroll
                    - (input.scroll_y * 45.0) as i32)
                    .clamp(0, self.research_tree_max_scroll);
            } else if over_routes && self.depot_max_scroll > 0 {
                self.depot_scroll = (self.depot_scroll - (input.scroll_y * 45.0) as i32)
                    .clamp(0, self.depot_max_scroll);
            } else {
                self.scroll =
                    (self.scroll - (input.scroll_y * 45.0) as i32).clamp(0, self.max_scroll);
            }
        }
        if owns {
            input.mouse_pos = None;
            input.left_down = false;
            input.left_pressed = false;
            input.right_down = false;
            input.scroll_y = 0.0;
            input.laser_held = false;
            input.orbit_yaw_delta = 0.;
            input.orbit_pitch_delta = 0.;
        }
        if was_modal && input.pipette_pressed {
            self.dispatch(s, Action::Command(3));
            // Web KeyQ closes machine windows; the copy BUTTON intentionally
            // keeps a general machine inspector open. Do not conflate them.
            self.close(s);
        }
        if was_modal || self.modal(s) {
            input.move_x = 0.0;
            input.move_y = 0.0;
            input.orbit_yaw_delta = 0.0;
            input.orbit_pitch_delta = 0.0;
            input.tool_hotkey = None;
            input.pipette_pressed = false;
            input.cycle_filter_pressed = false;
            input.new_starter_pressed = false;
            input.toggle_mode_pressed = false;
        }
        owns
    }
}

#[cfg(test)]
#[path = "tests/input_boundary_tests.rs"]
mod input_boundary_tests;
