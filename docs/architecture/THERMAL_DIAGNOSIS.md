# Claridad de producción: generadores térmicos

## Hueco corregido

Los extractores, hornos, ensambladoras y laboratorios ya tenían diagnósticos de
requisitos. El generador térmico quedaba fuera: el inspector compartido podía
mostrar `SIN CARBON` y presentar 15 MW como actividad aun estando en espera.

Ahora el diagnóstico distingue pausa manual, disyuntor saltado, falta de
combustible, brasa activa, espera de demanda, combustible disponible y red aún
sin evaluar. Las reservas muestran **Carbón O Xeno-Madera**, mochila y segundos
del bloque actual. No calcula autonomía total ni afirma potencia entregada.

## Responsabilidades

- `generator_status.rs`: consulta de solo lectura sobre `World`. Utiliza
  `CoalGenerator::has_fuel` (incluye madera y brasa) y **node_network**, no el mapa
  de consumidores ni la red principal. Las pruebas viven en su submódulo `tests`.
- `hud_feedback`: integra la fuente en condiciones y alertas existentes. Sin
  combustible usa `Input`; fusible saltado usa `Power`. La pausa manual suprime
  la alarma primaria sin ocultar pendientes en la explicación.
- `production_diagnosis`: conserva el contrato estructurado, sin inventar dos
  requisitos simultáneos para combustibles alternativos ni un inventario de MW.
- Inspector nativo, badge de mundo, color de estado y resumen compartido de
  `Session`: consumen esa consulta; no modifican la simulación.

El estado de espera no demuestra una conexión útil a consumidores: se muestra la
red local, su demanda, capacidad, postes y generadores para ayudar a revisarla.
Una brasa encendida sigue consumiéndose sin carga según las reglas ya existentes;
pausa manual, pausa global y fusible son motivos distintos de detención.

## Compatibilidad y límites

Sin nuevas dependencias, cambios en el núcleo, recetas, economía, combustión,
formato v11 o máscara persistida de seis tipos de alerta. Las acciones nativas
siguen siendo depositar materiales compatibles, pausar/reanudar y rearmar red.
No se modifica el HUD DOM ni se certifica paridad visual completa con la web.
El resumen compartido compila también para WASM; eso no certifica sus interacciones.

No es una promoción de r9, certificación de Windows físico, macOS, GPU, DPI o
rendimiento. La validación física continúa pendiente sin bloquear desarrollo.

## Regresión

Siete contratos nuevos cubren carbón/madera/brasa y umbral, prioridad de pausa y
fusible con pendientes simultáneos, red local separada de otra averiada, ausencia
de caché de red, ciclo real de madera con retirada de carga y agotamiento,
energía opcional, alertas/color/inspector y guardado observacional byte a byte.

`scripts/tests/test_native_diagnosis.py` mantiene la regresión existente de
hornos, ensambladoras y laboratorio y añade una fuente vacía: localizar alerta,
pausar/reanudar, reparar con **solo madera**, esperar demanda y comprobar que
consultas/desplazamiento no alteran guardado ni jugador. El workflow nativo
lo ejecuta en Linux con entrada OS real sobre Xvfb/Mesa; no es una prueba física.

```sh
cargo test --workspace --locked
cargo build --release -p autofact-game --locked
cargo check -p autofact-web --target wasm32-unknown-unknown --locked
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_diagnosis.py
```

El piloto requiere un directorio de salida vacío; para repetir, establecer
`AUTOFACT_TEST_OUTPUT` a otro destino. La evidencia de cada intento se conserva
fuera del árbol publicado, incluidos los fallos, sin contarlos como aprobados.
