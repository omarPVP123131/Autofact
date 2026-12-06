# Cola de fabricación accesible

Corrección de una fricción reproducida en una partida nueva, con el juego nativo:
pausar, abrir inventario, recoger el kit y encolar engranaje, cable y chip.
Antes, el inventario ancho mostraba solo `Cancel(0)`; desplazar con la rueda no
revelaba los otros trabajos porque la cola estaba anclada al borde inferior.
El límite de desplazamiento, además, crecía con su propio valor.

Ahora recetas y cola comparten un único contenido desplazable. La cola sigue a
las seis recetas y el límite depende solo de su altura y el área visible, nunca
del desplazamiento actual. Al reducirse la cola, se limita de nuevo la posición.
Los controles respetan el recorte y no tapan recetas. No hay otro panel, tutorial,
misión ni gesto nuevo: se usa la rueda del inventario que ya existía.

## Alcance y capas

`desktop/craft_queue` contiene geometría y dibujo; `view_inventory` utiliza su
extensión y el scroll modal existente. La variante compacta mantiene su diseño.
No se guardan índices de trabajos entre frames. La vista no reserva materiales,
no cancela automáticamente y no emite comandos de transporte. `check_layers.py`
protege esa frontera.

Se conservan recetas, cantidades, tiempos, reserva, reembolso, persistencia v11
y wire v8. **La cancelación inteligente ya existente puede cancelar el conjunto
de trabajos reservados en staging**, no solo la fila pulsada. Esta corrección no
cambia esa política. Los lotes importados no-staged mantienen su cancelación por
índice y el reembolso completo del lote.

## Verificación

```sh
cargo test --workspace --locked
python3 scripts/ci/check_layers.py
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env AUTOFACT_TEST_CPU=1 LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_craft_queue.py
```

Omitir `AUTOFACT_TEST_CPU` para OpenGL. El piloto empieza con Nueva partida, sin
importar un fixture: tres trabajos visibles, diez alcanzables, reembolsos existentes
exactos, cola vacía, nueva fabricación completada y guardado real. Las pruebas Rust
recorren 24 trabajos en 1100×820, 1600×1200 y 800×600 a escala 100/125/150; comprueban
límites estables, ausencia de solapamiento/mutación, réplica invitada sin comandos
y cancelación exacta de un lote legacy posterior.
Xvfb/Mesa no certifica GPU física, audio, Windows ni FPS.
