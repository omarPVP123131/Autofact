//! Resolve deferred depot links and trucks after all records and power refresh.
use super::*;

pub(super) fn resolve(
    next: &mut World,
    links: Vec<(EntityId, i32, i32)>,
    truck_lines: Vec<(usize, Vec<String>)>,
) -> Result<(), String> {
    for (id, x, y) in links {
        let target = next.depot_at(x, y);
        next.depots.get_mut(id).unwrap().target_depot = target;
    }
    for (ln, v) in truck_lines {
        if v.len() < 11 + ItemType::COUNT {
            return Err("TRUCK incompleto".into());
        }
        let h = next
            .depot_at(parse_i32(&v[0], ln, "hx")?, parse_i32(&v[1], ln, "hy")?)
            .ok_or("origen ausente")?;
        let t = next
            .depot_at(parse_i32(&v[2], ln, "tx")?, parse_i32(&v[3], ln, "ty")?)
            .ok_or("destino ausente")?;
        let state = match v[4].as_str() {
            "0" => TruckState::Loading,
            "1" => TruckState::ToTarget,
            "2" => TruckState::Unloading,
            "3" => TruckState::Returning,
            _ => return Err("estado inválido".into()),
        };
        let x = parse_f32(&v[5], ln, "x")?;
        let y = parse_f32(&v[6], ln, "y")?;
        let goal_id = if state == TruckState::Returning { h } else { t };
        let goal = next.truck_dock(goal_id);
        let route = if matches!(state, TruckState::Returning | TruckState::ToTarget) {
            goal.map(|g| next.compute_truck_route((x.floor() as i32, y.floor() as i32), g))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let mut cargo = ItemBag::new();
        for i in 0..ItemType::COUNT {
            cargo.counts[i] = v[11 + i].parse().map_err(|_| "carga inválida")?;
        }
        let id = next.entities.alloc();
        next.trucks.insert(
            id,
            CargoTruck {
                home_depot: h,
                target_depot: t,
                state,
                x,
                y,
                yaw: parse_f32(&v[7], ln, "yaw")?,
                wait_timer: parse_f32(&v[8], ln, "wait")?,
                wheel_spin: parse_f32(&v[9], ln, "wheel")?,
                on_highway: v[10] == "1",
                cargo,
                waypoints: route,
                wp_index: 0,
            },
        );
    }
    Ok(())
}
