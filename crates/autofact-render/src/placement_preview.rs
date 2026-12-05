//! Read-only placement query. Core decides validity; this layer only locates its reported blocker.
use autofact_core::{is_ev07_cell, BuildKind, BuildMode, Dir, PlaceError, World};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Preview {
    pub kind: BuildKind,
    pub anchor: (i32, i32),
    pub dir: Dir,
    pub result: Result<(), PlaceError>,
    pub blocker: Option<(i32, i32)>,
    pub reorient: bool,
}
pub(crate) fn inspect(
    w: &World,
    kind: BuildKind,
    anchor: (i32, i32),
    dir: Dir,
    mode: BuildMode,
) -> Preview {
    let result = w.can_build(kind, anchor.0, anchor.1, dir, mode);
    let fp = kind.footprint();
    let blocker = (0..i32::from(fp.h))
        .flat_map(|y| (0..i32::from(fp.w)).map(move |x| (anchor.0 + x, anchor.1 + y)))
        .find(|&(x, y)| match result {
            Err(PlaceError::Occupied(id)) => w.entity_at(x, y) == Some(id),
            Err(PlaceError::ReservedByPod) => is_ev07_cell(x, y),
            Err(PlaceError::BlockedByProp(kind)) => {
                w.prop_at_cell(x, y).is_some_and(|p| p.kind == kind)
            }
            _ => false,
        });
    // can_build already approved the existing canonical same-kind reorientation path.
    let reorient = result.is_ok()
        && matches!(
            kind,
            BuildKind::Belt | BuildKind::Underground | BuildKind::Inserter
        )
        && w.entity_at(anchor.0, anchor.1)
            .is_some_and(|id| w.kind_of(id) == Some(kind));
    Preview {
        kind,
        anchor,
        dir,
        result,
        blocker,
        reorient,
    }
}
#[cfg(test)]
#[path = "placement_preview_tests.rs"]
mod tests;
