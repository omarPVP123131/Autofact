//! World: research responsibility.
use super::*;

impl World {
    pub fn set_lab_project(&mut self, id: EntityId, project: Option<TechId>) -> bool {
        if project.map_or(false, |t| !self.research.can_research(t)) {
            return false;
        }
        let Some(lab) = self.labs.get_mut(id) else {
            return false;
        };
        if lab.project != project {
            lab.timer = 0.0;
            lab.project = project;
        }
        true
    }
    pub fn deposit_backpack_to_machine(&mut self, id: EntityId) -> u32 {
        let Some(p) = self.positions.get(id).copied() else {
            return 0;
        };
        let dir = self
            .smelters
            .get(id)
            .map(|m| m.dir)
            .or_else(|| self.assemblers.get(id).map(|m| m.dir))
            .or_else(|| self.depots.get(id).map(|m| m.dir))
            .unwrap_or(Dir::East);
        if self.miners.get(id).is_some() || self.power_poles.get(id).is_some() {
            return 0;
        }
        let mut moved = 0;
        for it in ItemType::ALL {
            let n = self.backpack.get(it).min(80);
            for _ in 0..n {
                if !systems::try_accept_item(self, p.x, p.y, dir, it) {
                    break;
                }
                self.backpack.take(it, 1);
                moved += 1;
            }
        }
        self.refresh_power();
        moved
    }
}
