//! Bounded elbow routes: pure geometry/preflight, then one infallible commit phase.
use super::*;

pub const MAX_BELT_ROUTE: usize = 64;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeltRoute {
    pub start: (i32, i32),
    pub end: (i32, i32),
    pub last: Dir,
    pub vertical_first: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeltRouteError {
    TooLong,
    Blocked {
        cell: (i32, i32),
        reason: PlaceError,
    },
    Materials {
        item: ItemType,
        needed: u32,
        available: u32,
    },
}
impl BeltRoute {
    /// Difference/length in i64, before allocating or stepping, even for hostile i32 endpoints.
    pub fn cells(self) -> Result<Vec<(i32, i32, Dir)>, BeltRouteError> {
        let distance = (i64::from(self.start.0) - i64::from(self.end.0)).abs()
            + (i64::from(self.start.1) - i64::from(self.end.1)).abs()
            + 1;
        if distance > MAX_BELT_ROUTE as i64 {
            return Err(BeltRouteError::TooLong);
        }
        let mut points = vec![self.start];
        let (mut x, mut y) = self.start;
        for vertical in [self.vertical_first, !self.vertical_first] {
            if vertical {
                while y != self.end.1 {
                    y += (self.end.1 - y).signum();
                    points.push((x, y));
                }
            } else {
                while x != self.end.0 {
                    x += (self.end.0 - x).signum();
                    points.push((x, y));
                }
            }
        }
        Ok(points
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| {
                let dir = points
                    .get(i + 1)
                    .map(|&(nx, ny)| {
                        if nx > x {
                            Dir::East
                        } else if nx < x {
                            Dir::West
                        } else if ny > y {
                            Dir::South
                        } else {
                            Dir::North
                        }
                    })
                    .unwrap_or(self.last);
                (x, y, dir)
            })
            .collect())
    }
}
impl World {
    /// Read-only validation against CURRENT occupancy, terrain and aggregate resources.
    /// Existing belts are occupied too: a route can never reorient or erase their contents.
    pub fn validate_belt_route(
        &self,
        route: BeltRoute,
        mode: BuildMode,
    ) -> Result<Vec<(i32, i32, Dir)>, BeltRouteError> {
        let cells = route.cells()?;
        for &(x, y, _) in &cells {
            self.check_rect_free(x, y, Footprint::ONE)
                .map_err(|reason| BeltRouteError::Blocked {
                    cell: (x, y),
                    reason,
                })?;
        }
        if mode == BuildMode::Cost {
            for c in BuildKind::Belt.build_costs() {
                let needed = c.amount * cells.len() as u32;
                let available = self.available_for_build(c.item);
                if available < needed {
                    return Err(BeltRouteError::Materials {
                        item: c.item,
                        needed,
                        available,
                    });
                }
            }
        }
        Ok(cells)
    }
    /// No ticks, callbacks or fallible placement between preflight and completion.
    /// Material reservation uses the canonical backpack/silo order once per resource.
    /// Distinct prevalidated 1x1 cells then use the same clearing/spawn primitives as
    /// single placement. This is not a persistence/crash-recovery transaction.
    pub fn build_belt_route(
        &mut self,
        route: BeltRoute,
        mode: BuildMode,
    ) -> Result<Vec<EntityId>, BeltRouteError> {
        let cells = self.validate_belt_route(route, mode)?;
        if mode == BuildMode::Cost {
            for c in BuildKind::Belt.build_costs() {
                assert!(
                    self.spend_item(c.item, c.amount * cells.len() as u32),
                    "route preflight reserved full cost"
                );
            }
        }
        let mut placed = Vec::with_capacity(cells.len());
        for (x, y, dir) in cells {
            self.clear_construction_props(x, y, Footprint::ONE, mode);
            placed.push(self.spawn_belt(x, y, dir));
        }
        self.refresh_power();
        Ok(placed)
    }
}
#[cfg(test)]
#[path = "belt_routes_tests.rs"]
mod tests;
