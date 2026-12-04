//! Binario headless (en el crate core): corre la simulación SIN gráficos
//! y verifica que el mineral fluye del minero a la fundición 2×2, se refina en placas,
//! pasa por el splitter y llega a los silos.
//!
//! Ejecutar:  cargo run -p autofact-core --bin autofact-headless

use autofact_core::{Dir, ItemType, World, TICK_DT};

fn main() {
    let mut w = World::new();

    // Minero (0,0) -> Cinta (1,0) -> Fundición 2x2 en (2,0..3,1) -> Cinta (4,0) -> Splitter (5,0) -> 2 Silos
    w.spawn_miner(0, 0, 0.5, ItemType::Ore);
    w.spawn_belt(1, 0, Dir::East);
    w.spawn_smelter(2, 0, Dir::East, 1.0);
    w.spawn_belt(4, 0, Dir::East);
    w.spawn_belt(4, 1, Dir::North); // reencamina el segundo puerto frontal hacia la cinta principal
    w.spawn_splitter(5, 0, Dir::East);
    w.spawn_silo(5, -1); // salida izquierda (North)
    w.spawn_silo(6, 0); // salida frontal (East)

    let ticks = 600; // 30s de simulación a 20 TPS
    for _ in 0..ticks {
        w.step(TICK_DT);
    }

    let plates: u32 = w.silos.iter().map(|(_, s)| s.plate_count).sum();
    let total: u32 = w.silos.iter().map(|(_, s)| s.total()).sum();

    println!("Ticks simulados     : {}", ticks);
    println!("Placas refinadas    : {}", plates);
    println!("Items totales silos : {}", total);
    println!("Entidades vivas     : {}", w.entities.alive);

    assert!(
        plates > 0,
        "¡Ninguna placa llegó a los silos! La cadena metalúrgica falla."
    );
    println!(
        "OK ✓ cadena completa Minero -> Fundición 2×2 -> Splitter -> Silos (0 deps externas)."
    );
}
