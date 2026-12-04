use autofact_core::{Dir, ItemType, World};
fn main() {
    let mut w = World::demo();
    let a = w.spawn_depot(32, 16, Dir::East);
    let b = w.spawn_depot(42, 16, Dir::East);
    w.depots
        .get_mut(a)
        .unwrap()
        .storage
        .add(ItemType::Plate, 12);
    w.set_depot_target(a, b);
    let p = std::env::args()
        .nth(1)
        .unwrap_or("auditoria/partida.map".into());
    std::fs::write(p, w.save_to_string()).unwrap();
}
