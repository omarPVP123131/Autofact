//! Inventory queue geometry and drawing. The existing inventory wheel owns one content lane.
//! No crafting/reservation/refund rules, stored queue indexes or transport dependencies.
use super::*;
const RECIPES_HEIGHT: i32 = 342;
fn queue_height(jobs: usize) -> i32 {
    68.max(34 + 38 * jobs.min((i32::MAX / 38 - 1) as usize) as i32)
}
pub(super) fn craft_lane_extent(jobs: usize, viewport: i32) -> i32 {
    RECIPES_HEIGHT
        .saturating_add(queue_height(jobs))
        .saturating_sub(viewport)
        .max(0)
}
impl DesktopUi {
    pub(super) fn inventory_craft_queue(
        &mut self,
        s: &Session,
        c: &mut Canvas,
        x: i32,
        top: i32,
        width: i32,
    ) {
        let y = top + RECIPES_HEIGHT - self.scroll;
        let jobs = &s.world.hand_craft.queue;
        let panel = Rect::new(x, y, width, queue_height(jobs.len()));
        c.rect(panel, 0xff0a0f14, 0);
        c.outline(panel, EDGE, 0);
        c.text("Preparando tus objetos", x + 10, y + 19, 12, true, MUTED);
        if jobs.is_empty() {
            c.text("Sin tareas", x + width - 82, y + 19, 12, true, 0xffffa52a);
            c.text(
                "Elige un objeto arriba. Los pasos previos se hacen solos.",
                x + 10,
                y + 53,
                10,
                false,
                MUTED,
            );
        }
        for (i, j) in jobs.iter().enumerate() {
            self.button(
                c,
                Rect::new(x, y + 26 + i as i32 * 38, width, 32),
                &format!(
                    "{} ×{}    ·    Cancelar ✕",
                    ITEM_NAMES[j.recipe.def().output.0.index()],
                    j.count
                ),
                Action::Cancel(i),
                false,
                true,
            );
        }
    }
}
#[cfg(test)]
#[path = "craft_queue_tests.rs"]
mod tests;
