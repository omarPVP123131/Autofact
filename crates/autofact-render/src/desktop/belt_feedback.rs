//! Localized presentation of application results. No protocol codes or socket knowledge.
use super::*;
use crate::action_feedback::{Entry, State};
use autofact_core::{BeltActionError, BeltActionKind};
pub(super) fn error_text(e: BeltActionError) -> String {
    use BeltActionError::*;
    match e {
        Invalid=>"Solicitud inválida; no se aplicó el tramo.".into(),
        ModeChanged=>"Cambió el modo de construcción; revisa antes de repetir.".into(),
        TooLong=>"El tramo supera 64 celdas; no se aplicó nada.".into(),
        Occupied{cell:(x,y)}=>format!("({x}, {y}): espacio ocupado; no se colocó ninguna cinta."),
        Pod{cell:(x,y)}=>format!("({x}, {y}): celda reservada por EV-07; no se colocó ninguna cinta."),
        Terrain{cell:(x,y)}=>format!("({x}, {y}): obstáculo protegido; no se colocó ninguna cinta."),
        Materials{item,needed,available}=>format!("Material insuficiente: {needed} {} necesarios, {available} disponibles. No se colocó nada.",ITEM_NAMES[item.index()]),
        Changed=>"Selección antigua o cinta cambiada; no se retiró nada. Vuelve a seleccionar.".into(),
        NotBelt{cell:(x,y)}=>format!("({x}, {y}): falta una cinta normal vacía; no se retiró ninguna."),
        Loaded{cell:(x,y)}=>format!("({x}, {y}): cinta con objetos; no se retiró ninguna."),
        RefundOverflow=>"La devolución excedería el saldo permitido; no se retiró nada.".into(),
    }
}
pub(super) fn phase(state: State) -> &'static str {
    match state {
        State::Pending => "Pending",
        State::Finished(Ok(_)) => "Applied",
        State::Finished(Err(_)) => "Rejected",
        State::Unknown => "Unknown",
        State::NotSent => "NotSent",
    }
}
pub(super) fn describe(e: Entry) -> (String, String, u32) {
    let verb = match e.kind {
        BeltActionKind::Build => "CONSTRUCCIÓN",
        BeltActionKind::Remove => "RETIRADA",
    };
    let suffix = match e.state {
        State::Pending => "PENDIENTE",
        State::Finished(Ok(_)) => "APLICADA",
        State::Finished(Err(_)) => "RECHAZADA",
        State::Unknown => "SIN CONFIRMAR",
        State::NotSent => "NO ENVIADA",
    };
    let title = format!("{verb} #{id} · {suffix}", id = e.id);
    let detail=match e.state {
        State::Pending=>"Solicitud enviada. Esperando decisión del anfitrión; todavía no confirma ejecución.".into(),
        State::NotSent=>"No se envió esta solicitud. No se reintentará automáticamente.".into(),
        State::Unknown=>"Resultado desconocido: el anfitrión pudo ejecutarla antes del corte. Revisa su fábrica antes de repetir; no se reenviará.".into(),
        State::Finished(Err(error))=>error_text(error),
        State::Finished(Ok(applied))=>{
            let items=ItemType::ALL.into_iter().filter_map(|i| {let n=applied.materials[i.index()];(n>0).then(||format!("{n} {}",ITEM_NAMES[i.index()]))}).collect::<Vec<_>>().join(" + ");
            let action=match e.kind {BeltActionKind::Build=>"colocadas",BeltActionKind::Remove=>"retiradas"};
            let economic=if items.is_empty() {"Sin cobro ni devolución de materiales.".into()} else {format!("{}: {items}.",if e.kind==BeltActionKind::Build {"Materiales cobrados"}else{"Materiales devueltos"})};
            format!("{} cintas {action}. {economic}",applied.count)
        },
    };
    (
        title,
        detail,
        if matches!(e.state, State::Finished(Ok(_))) {
            GREEN
        } else {
            AMBER
        },
    )
}
impl DesktopUi {
    pub(super) fn draw_belt_history(&mut self, s: &Session, c: &mut Canvas) {
        if s.belt_feedback.latest().is_none() {
            return;
        }
        let height = (self.viewport.1 - 490).clamp(0, 225);
        if height < 100 {
            return;
        }
        let r = Rect::new(235, 480, (self.viewport.0 - 250).clamp(200, 820), height);
        c.rect(r, PANEL, 0);
        c.outline(r, EDGE, 0);
        self.hit(r, Action::Radar, "Resultados recientes de tramos", false);
        c.text(
            "RESULTADOS RECIENTES · solo lectura",
            245,
            499,
            11,
            true,
            TEXT,
        );
        c.clip = Some(r);
        for (i, &e) in s.belt_feedback.recent().rev().take(3).enumerate() {
            let (title, detail, color) = describe(e);
            let y = 520 + i as i32 * 61;
            c.text(&title, 245, y, 11, true, color);
            c.wrap(&detail, 245, y + 15, r.w - 20, 10, 13, false, TEXT);
        }
        c.clip = None;
    }

    pub(super) fn observe_belt_feedback(&mut self, s: &Session) -> bool {
        let Some(e) = s.belt_feedback.visible() else {
            return false;
        };
        if self.belt_feedback_seen == Some(e) {
            return false;
        }
        self.belt_feedback_seen = Some(e);
        let (title, detail, color) = describe(e);
        self.receipt = ActionReceipt {
            title,
            detail,
            color,
            remaining: if matches!(e.state, State::Unknown) {
                8.
            } else {
                5.
            },
            observed_sfx: Some(s.sfx_seq),
            ..Default::default()
        };
        true
    }
}
#[cfg(test)]
#[path = "belt_feedback_tests.rs"]
mod tests;
