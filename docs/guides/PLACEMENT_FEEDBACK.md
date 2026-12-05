# Construcción: ayuda mínima contextual

La anotación de la pieza sustituye «BLOQUEADO» por el motivo que devuelve
`World::can_build`: celda ocupada, zona EV-07, obstáculo, veta necesaria,
tecnología o materiales disponibles/necesarios. Solo se marca una celda
cuando el error canónico es espacial. No se simulan reglas nuevas.

La cruz resalta la primera intersección con el bloqueador reportado,
dentro de la huella propuesta, no necesariamente el ancla de la máquina existente.
El rótulo indica orientación y `R`; se separa de la huella y sus puertos,
respeta el HUD y se omite si no cabe. El detalle inferior permanece disponible.
No captura clics, no aparece sobre modales/HUD y no sustituye el modo de tramos.
Las flechas y conexiones existentes se conservan; su aceptación es instantánea,
no una garantía de alimentación, caudal o capacidad futura.

Un giro aprobado por core de cinta, subterránea o brazo existente se indica
«Girar sin coste», incluso con mochila vacía; apuntar con la misma orientación
continúa mostrando el rechazo canónico. No cambian costes, guardado v11 ni wire v8.
La guía de arranque sigue opcional y plegada: sin misiones, apertura automática,
recompensas o nuevos pasos obligatorios. El jugador descubre la fábrica probando.

## Capas y autoridad

- `placement_preview`: consulta inmutable sin imports de transporte; localiza
  la celda del error sin repetir la validación de construcción.
- `desktop/placement`: texto, proyección y dibujo. No emite comandos.
- Core y aplicación conservan las decisiones de construcción y autoridad.
  En invitado se observa la réplica instalada; la aceptación final sigue en host.
- `check_layers.py` protege ambas fronteras con pruebas de regresión.

## Validación reproducible

```sh
cargo test --workspace --locked
python3 scripts/ci/check_layers.py
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env AUTOFACT_TEST_CPU=1 LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_placement_feedback.py
```

El piloto usa ventana nativa, estado QA de solo lectura y eventos xdotool;
verifica bloqueo/celda, cuatro orientaciones, inventario insuficiente, veta,
giro sin gasto, ausencia de mutación al apuntar y ocultación sobre UI. Para GL
omitir `AUTOFACT_TEST_CPU`; se requiere una carpeta de salida vacía por ejecución.
Xvfb/Mesa no certifica GPU física, Windows, audio ni 60 FPS/VSync.

## Corrección independiente del test entre procesos

El CI del commit `ca1e031` falló en Windows al leer `host-final` tras observar
solo su existencia; `fs::write` publicaba el nombre antes de terminar los bytes.
El test publica ahora `addr`, `done` y `host-final` mediante temporal cerrado y
rename en el mismo directorio. Se retira el archivo `built` sin lectores.
Se mantienen todas las aserciones de cooperación y se añade una prueba de
publicación íntegra. No cambia el transporte ni el guardado del juego.
La confirmación Windows corresponde al nuevo CI, no a las pruebas Linux.
