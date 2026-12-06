//! Contextual inspector shortcut; reuse the existing selected-machine button action.
//! Eligibility is live, not based on clipped/stale hit boxes. Never a nearby sweep.
use super::*;

pub(super) const COLLECT_LABEL: &str = "Recoger objetos a tu mochila [G]";
pub(super) fn inspector_collectable(s: &Session) -> bool {
    let Some(id) = s.selected_entity_id() else {
        return false;
    };
    if let Some(a) = s.world.assemblers.get(id) {
        return a.out_count > 0;
    }
    if let Some(sm) = s.world.smelters.get(id) {
        return sm.output_plates > 0;
    }
    (0..2).any(|flow| (0..ItemType::COUNT).any(|i| s.machine_item(i as u32, flow) > 0))
}
impl DesktopUi {
    pub(super) fn inspector_collect_key(
        &mut self,
        s: &mut Session,
        input: &mut FrameInput,
        keys: Keys,
    ) {
        if !input.collect_pressed
            || self.inventory
            || self.settings
            || self.system
            || self.atlas.open
            || self.lifecycle_open()
            || is_research(s)
            || s.selected_entity_id().is_none()
            || s.compute_machine_ui().is_none()
            || keys.escape
            || keys.inventory
            || keys.map
            || keys.activate
            || input.left_pressed
            || input.pipette_pressed
            || input.tech_tree_pressed
        {
            return;
        }
        input.collect_pressed = false;
        if inspector_collectable(s) {
            self.dispatch(s, Action::Command(21));
        }
    }
}
#[cfg(test)]
#[path = "inspector_collection_tests.rs"]
mod tests;
