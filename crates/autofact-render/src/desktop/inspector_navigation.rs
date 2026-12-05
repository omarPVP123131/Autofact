//! Local inspector selection only. No construction, configuration or transport commands.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Neighbors {
    pub index: usize,
    pub count: usize,
    pub previous: (i32, i32),
    pub next: (i32, i32),
}
pub(super) fn neighbors(s: &Session) -> Option<Neighbors> {
    let id = s.selected_entity_id()?;
    let kind = s.world.kind_of(id)?;
    let pos = s.world.positions.get(id)?;
    let current = (pos.y, pos.x);
    let (mut first, mut last) = (current, current);
    let (mut previous, mut next) = (None, None);
    let (mut index, mut count) = (0, 0);
    // One entity per anchor; never scan the multi-cell spatial index or retain replica IDs.
    for (id, p) in s.world.positions.iter() {
        if s.world.kind_of(id) != Some(kind) {
            continue;
        }
        let cell = (p.y, p.x);
        count += 1;
        first = first.min(cell);
        last = last.max(cell);
        if cell < current {
            index += 1;
            previous = Some(previous.map_or(cell, |v| cell.max(v)));
        }
        if cell > current {
            next = Some(next.map_or(cell, |v| cell.min(v)));
        }
    }
    let xy = |(y, x)| (x, y);
    Some(Neighbors {
        index,
        count,
        previous: xy(previous.unwrap_or(last)),
        next: xy(next.unwrap_or(first)),
    })
}
impl DesktopUi {
    pub(super) fn inspector_neighbor(&mut self, s: &mut Session, next: bool) {
        if self.inventory
            || self.settings
            || self.system
            || self.atlas.open
            || self.lifecycle_open()
            || is_research(s)
        {
            return;
        }
        let Some(n) = neighbors(s).filter(|n| n.count > 1) else {
            return;
        };
        s.selected_cell = Some(if next { n.next } else { n.previous });
        // Drop per-target view state immediately, never the shared configuration clipboard.
        self.context = s.selected_cell;
        self.scroll = 0;
        self.max_scroll = 0;
        self.focused = None;
        self.depot_choosing = false;
        self.depot_scroll = 0;
        self.depot_max_scroll = 0;
        self.depot_viewport = None;
        self.research_choice = s.selected_project().map(|t| t.index() as u8);
        self.hits.clear();
    }
    pub(super) fn inspector_navigation(
        &mut self,
        s: &Session,
        c: &mut Canvas,
        x: i32,
        y: i32,
        width: i32,
    ) {
        let Some(n) = neighbors(s).filter(|n| n.count > 1) else {
            return;
        };
        if width < 440 {
            return;
        }
        let x = x + width - 244;
        self.button(
            c,
            Rect::new(x, y, 78, 28),
            "Anterior",
            Action::InspectorNeighbor(false),
            false,
            true,
        );
        c.text(
            &format!("{}/{}", n.index + 1, n.count),
            x + 85,
            y + 18,
            11,
            false,
            MUTED,
        );
        self.button(
            c,
            Rect::new(x + 148, y, 96, 28),
            "Siguiente",
            Action::InspectorNeighbor(true),
            false,
            true,
        );
    }
}
#[cfg(test)]
#[path = "inspector_navigation_tests.rs"]
mod tests;
