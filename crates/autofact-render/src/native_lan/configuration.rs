//! Absolute, compare-and-set settings. Never borrows or changes the host selection.
use crate::{BuildKind, Dir, ItemType, Session, World};
use autofact_net::{Command, Setting};
pub(crate) fn wire_kind(k: BuildKind) -> u8 {
    use BuildKind::*;
    match k {
        Belt => 1,
        Underground => 2,
        Inserter => 3,
        Splitter => 4,
        Miner => 5,
        Smelter => 6,
        Assembler => 7,
        Silo => 8,
        Lab => 9,
        PowerPole => 10,
        CoalGenerator => 11,
        Depot => 14,
    }
}
pub(crate) fn read(w: &World, x: i32, y: i32, setting: Setting) -> Option<u8> {
    let id = w.entity_at(x, y)?;
    Some(match setting {
        Setting::Direction => w
            .belts
            .get(id)
            .map(|m| m.dir)
            .or_else(|| w.undergrounds.get(id).map(|m| m.dir))
            .or_else(|| w.inserters.get(id).map(|m| m.dir))
            .or_else(|| w.splitters.get(id).map(|m| m.dir))
            .or_else(|| w.miners.get(id).map(|m| m.dir))
            .or_else(|| w.smelters.get(id).map(|m| m.dir))
            .or_else(|| w.assemblers.get(id).map(|m| m.dir))
            .or_else(|| w.labs.get(id).map(|m| m.dir))
            .or_else(|| w.coal_generators.get(id).map(|m| m.dir))
            .or_else(|| w.depots.get(id).map(|m| m.dir))? as u8,
        Setting::Filter => {
            let f = if let Some(m) = w.inserters.get(id) {
                m.filter
            } else {
                w.splitters.get(id)?.filter_left
            };
            f.map_or(0, |it| it.index() as u8 + 1)
        }
        Setting::SmelterMode => w.smelters.get(id)?.mode as u8,
        Setting::Recipe => w.assemblers.get(id)?.recipe as u8,
        Setting::UndergroundExit => u8::from(w.undergrounds.get(id)?.is_exit),
        Setting::Enabled => u8::from(!w.disabled_entities.contains(&id)),
    })
}
pub(crate) fn queue(s: &mut Session, cell: (i32, i32), setting: Setting, value: u8) -> bool {
    if s.remote_engineer.is_none() {
        s.set_status("Espera a recibir la fábrica del anfitrión");
        return false;
    }
    let (x, y) = cell;
    let Some(id) = s.world.entity_at(x, y) else {
        return false;
    };
    let Some(kind) = s.world.kind_of(id) else {
        return false;
    };
    let Some(expected) = read(&s.world, x, y, setting) else {
        return false;
    };
    if !setting.valid(value) || s.lan_commands.len() >= 8 {
        return false;
    }
    s.lan_commands.push(Command::Configure {
        kind: wire_kind(kind),
        x,
        y,
        setting,
        expected,
        value,
    });
    s.set_status("Ajuste enviado al anfitrión; esperando confirmación");
    true
}
pub(super) fn apply(s: &mut Session, c: Command) -> bool {
    let Command::Configure {
        kind,
        x,
        y,
        setting,
        expected,
        value,
    } = c
    else {
        return false;
    };
    if !setting.valid(expected) || !setting.valid(value) {
        return false;
    }
    let Some(id) = s.world.entity_at(x, y) else {
        return false;
    };
    if s.world.kind_of(id).map(wire_kind) != Some(kind)
        || read(&s.world, x, y, setting) != Some(expected)
    {
        return false;
    }
    let w = &mut s.world;
    match setting {
        Setting::Direction => {
            let d = [Dir::North, Dir::East, Dir::South, Dir::West][value as usize];
            macro_rules! set_dir { ($($field:ident),+) => { $(if let Some(m) = w.$field.get_mut(id) { m.dir = d; })+ }; }
            set_dir!(
                belts,
                undergrounds,
                inserters,
                splitters,
                miners,
                smelters,
                assemblers,
                labs,
                coal_generators,
                depots
            );
        }
        Setting::Filter => {
            let f = if value == 0 {
                None
            } else {
                ItemType::from_index(value as usize - 1)
            };
            if let Some(m) = w.inserters.get_mut(id) {
                m.filter = f;
            } else if let Some(m) = w.splitters.get_mut(id) {
                m.filter_left = f;
            }
        }
        Setting::SmelterMode => {
            let m = w.smelters.get(id).unwrap();
            // A guest cannot discard a running cycle or transfer machine inventories.
            if value != expected && (m.input_ore > 0 || m.output_plates > 0 || m.timer > 0.) {
                return false;
            }
            w.set_smelter_mode(id, autofact_core::SmelterMode::ALL[value as usize]);
        }
        Setting::Recipe => {
            let r = [
                crate::RecipeId::CopperWire,
                crate::RecipeId::IronGear,
                crate::RecipeId::TelemetryModule,
            ][value as usize];
            let m = w.assemblers.get(id).unwrap();
            if m.tier < r.def().min_tier
                || (value != expected
                    && (m.in_a > 0 || m.in_b > 0 || m.in_c > 0 || m.out_count > 0 || m.timer > 0.))
            {
                return false;
            }
            w.set_assembler_recipe(id, r);
        }
        Setting::UndergroundExit => w.undergrounds.get_mut(id).unwrap().is_exit = value != 0,
        Setting::Enabled => {
            if value == 0 {
                w.disabled_entities.insert(id);
            } else {
                w.disabled_entities.remove(&id);
            }
            w.refresh_power();
        }
    }
    true
}

pub(crate) fn cycle(s: &mut Session) {
    let Some(cell) = s.selected_cell.or(s.hover_cell) else {
        return;
    };
    for (setting, count) in [
        (Setting::Filter, 10),
        (Setting::UndergroundExit, 2),
        (Setting::SmelterMode, 3),
        (Setting::Recipe, 3),
    ] {
        if let Some(v) = read(&s.world, cell.0, cell.1, setting) {
            queue(s, cell, setting, (v + 1) % count);
            return;
        }
    }
}
