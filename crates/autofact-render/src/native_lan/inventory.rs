//! One shared backpack/queue. Host serializes requests against current resources.
use super::*;
use autofact_net::Command;
pub(crate) fn queue_hash(s: &Session) -> u64 {
    autofact_net::delta::hash(&format!("{:?}", s.world.hand_craft.queue))
}
pub(crate) fn enqueue(s: &mut Session, c: Command) -> bool {
    if s.remote_engineer.is_none() || s.lan_commands.len() >= 8 {
        s.set_status("LAN: espera sincronización o espacio en la cola");
        return false;
    }
    s.lan_commands.push(c);
    s.set_status("Solicitud de mochila/taller enviada al anfitrión");
    true
}
pub(crate) fn selected(s: &mut Session, deposit: bool) {
    let Some(id) = s.selected_entity_id() else {
        s.set_status("Selecciona una máquina para transferir materiales");
        return;
    };
    let Some(k) = s.world.kind_of(id) else { return };
    let Some(p) = s.world.positions.get(id).copied() else {
        return;
    };
    enqueue(
        s,
        Command::Inventory {
            kind: super::configuration::wire_kind(k),
            x: p.x,
            y: p.y,
            deposit,
        },
    );
}
pub(super) fn apply(s: &mut Session, c: Command) -> bool {
    match c {
        Command::Craft { recipe } => {
            let Some(r) = autofact_core::HandRecipeId::from_index(recipe as usize) else {
                return false;
            };
            s.world.enqueue_hand_craft_bounded(r, 1, 64) > 0
        }
        Command::CancelCraft { slot, expected } => {
            if slot >= 64 || queue_hash(s) != expected {
                return false;
            }
            s.world.cancel_hand_craft(slot as usize, true) > 0
        }
        Command::Inventory {
            kind,
            x,
            y,
            deposit,
        } => {
            let Some(id) = s.world.entity_at(x, y) else {
                return false;
            };
            if s.world.kind_of(id).map(super::configuration::wire_kind) != Some(kind) {
                return false;
            }
            if deposit {
                s.world.deposit_backpack_to_machine(id) > 0
            } else {
                s.world.collect_entity_to_backpack(id) > 0
            }
        }
        Command::ClaimCargo => s.world.claim_pod_cargo() > 0,
        _ => false,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn session() -> Session {
        Session::new(crate::World::new(), HudConfig::immersive(), 800, 600)
    }
    #[test]
    fn competing_craft_cannot_spend_twice_and_stale_cancel_cannot_refund_twice() {
        let mut s = session();
        s.world.backpack = Default::default();
        s.world.pod_cargo = Default::default();
        s.world.backpack.add(crate::ItemType::Plate, 2);
        // Find the manual gear recipe, rather than relying on a recipe index.
        let r = (0..6)
            .find(|i| {
                autofact_core::HandRecipeId::from_index(*i as usize)
                    .unwrap()
                    .def()
                    .short_es
                    .contains("Engranaje")
            })
            .unwrap();
        assert!(apply(&mut s, Command::Craft { recipe: r }));
        assert!(!apply(&mut s, Command::Craft { recipe: r }));
        let cancel = Command::CancelCraft {
            slot: 0,
            expected: queue_hash(&s),
        };
        assert!(apply(&mut s, cancel));
        let before = s.world.save_to_string();
        assert!(!apply(&mut s, cancel));
        assert_eq!(s.world.save_to_string(), before);
    }
    #[test]
    fn bounded_planner_rejects_before_spending_and_preserves_canonical_plan() {
        let mut s = session();
        s.world.backpack.add(crate::ItemType::Plate, 100);
        let r = autofact_core::HandRecipeId::from_index(0).unwrap();
        let before = s.world.save_to_string();
        assert_eq!(s.world.enqueue_hand_craft_bounded(r, 1, 0), 0);
        assert_eq!(s.world.save_to_string(), before);
        assert!(!apply(&mut s, Command::Craft { recipe: 255 }));
    }
    #[test]
    fn selected_inventory_transfers_once_preserve_selection_and_conserve_items() {
        let mut s = session();
        s.world.procedural_planet = false;
        let id = s.world.spawn_smelter(10, 10, crate::Dir::East, 60.);
        s.world.smelters.get_mut(id).unwrap().output_plates = 3;
        s.selected_cell = Some((-3, 9));
        let sel = s.selected_cell;
        let c = Command::Inventory {
            kind: 6,
            x: 10,
            y: 10,
            deposit: false,
        };
        let before = s.world.backpack.get(crate::ItemType::Plate);
        assert!(apply(&mut s, c));
        assert!(!apply(&mut s, c));
        assert_eq!(s.world.backpack.get(crate::ItemType::Plate), before + 3);
        assert_eq!(s.selected_cell, sel);
    }
}
