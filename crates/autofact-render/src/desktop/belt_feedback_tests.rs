use super::*;
use crate::{HudConfig, World};
use autofact_core::{BeltActionError as E, BeltApplied};
fn setup() -> (DesktopUi, Session) {
    (
        DesktopUi::default(),
        Session::new(World::new(), HudConfig::immersive(), 1100, 820),
    )
}
#[test]
fn pending_final_and_old_reply_present_only_latest_action_without_mutation() {
    let (mut ui, mut s) = setup();
    let before = s.world.save_to_string();
    let first = s.belt_feedback.start(BeltActionKind::Build);
    ui.observe_action_receipt(&s);
    assert!(ui.receipt.title.contains("#1"));
    assert!(ui.receipt.title.contains("PENDIENTE"));
    let next = s.belt_feedback.start(BeltActionKind::Remove);
    ui.observe_action_receipt(&s);
    s.belt_feedback
        .finish(first, State::Finished(Err(E::Occupied { cell: (41, 40) })));
    ui.observe_action_receipt(&s);
    assert!(ui.receipt.title.contains("#2"));
    assert!(ui.receipt.title.contains("PENDIENTE"));
    let mut materials = [0; 9];
    materials[1] = 5;
    s.belt_feedback.finish(
        next,
        State::Finished(Ok(BeltApplied {
            count: 5,
            materials,
        })),
    );
    ui.observe_action_receipt(&s);
    assert!(ui.receipt.title.contains("APLICADA"));
    assert!(ui.receipt.detail.contains("5 cintas retiradas"));
    assert!(ui
        .receipt
        .detail
        .contains("Materiales devueltos: 5 Placa de Hierro"));
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn errors_localized_and_uncertain_execution_never_called_rejected() {
    for e in [
        E::ModeChanged,
        E::Occupied { cell: (41, 40) },
        E::Loaded { cell: (42, 40) },
        E::Materials {
            item: ItemType::Plate,
            needed: 5,
            available: 3,
        },
        E::Changed,
    ] {
        let (mut ui, mut s) = setup();
        let id = s.belt_feedback.start(BeltActionKind::Build);
        s.belt_feedback.finish(id, State::Finished(Err(e)));
        ui.observe_action_receipt(&s);
        assert!(ui.receipt.title.contains("RECHAZADA"));
        assert!(!ui.receipt.detail.contains("Loaded"));
    }
    let (mut ui, mut s) = setup();
    s.belt_feedback.start(BeltActionKind::Build);
    let unsent = s.belt_feedback.start(BeltActionKind::Remove);
    s.belt_feedback.finish(unsent, State::NotSent);
    s.belt_feedback.disconnect();
    ui.observe_action_receipt(&s);
    assert!(ui.receipt.title.contains("SIN CONFIRMAR"));
    assert!(ui.receipt.detail.contains("Resultado desconocido"));
    assert!(!ui.receipt.detail.contains("rechaz"));
}
#[test]
fn readonly_recent_history_card_and_local_submission_use_domain_receipt() {
    let (mut ui, mut s) = setup();
    let a = autofact_core::BeltAction::Build {
        route: autofact_core::BeltRoute {
            start: (40, 40),
            end: (42, 40),
            last: Dir::East,
            vertical_first: false,
        },
        observed_mode: s.build_mode,
    };
    assert!(matches!(
        s.submit_belt_action(a),
        crate::session::belt_actions::Submission::Finished(Ok(_))
    ));
    let before = s.world.save_to_string();
    let mut pixels = vec![0; 1100 * 820];
    let mut c = Canvas::new(&mut pixels, 1100, 820);
    ui.draw_belt_history(&s, &mut c);
    assert!(ui
        .hits
        .iter()
        .any(|h| h.label == "Resultados recientes de tramos"));
    assert_eq!(s.world.save_to_string(), before);
}

#[test]
fn a_new_journal_with_same_ticket_and_result_still_refreshes_receipt() {
    let (mut ui, mut s) = setup();
    s.belt_feedback.start(BeltActionKind::Build);
    assert!(ui.observe_belt_feedback(&s));
    s.belt_feedback = Default::default();
    s.belt_feedback.start(BeltActionKind::Build);
    assert!(ui.observe_belt_feedback(&s));
}
#[test]
fn refused_guest_submission_is_recorded_not_sent_without_mutating_world() {
    let (_, mut s) = setup();
    s.lan_client = true;
    let before = s.world.save_to_string();
    let a = autofact_core::BeltAction::Build {
        route: autofact_core::BeltRoute {
            start: (40, 40),
            end: (42, 40),
            last: Dir::East,
            vertical_first: false,
        },
        observed_mode: s.build_mode,
    };
    assert!(matches!(
        s.submit_belt_action(a),
        crate::session::belt_actions::Submission::NotSent
    ));
    assert_eq!(s.belt_feedback.latest().unwrap().state, State::NotSent);
    assert!(s.lan_commands.is_empty());
    assert_eq!(s.world.save_to_string(), before);
}
