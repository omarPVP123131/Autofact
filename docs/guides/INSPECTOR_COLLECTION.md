# Recoger desde el inspector con G

`G` en el mundo conserva la recogida contextual existente. Ahora, con un inspector
de máquina abierto, `G` activa **el mismo comando que su botón de recoger**, aunque
ese botón esté fuera de la zona visible por el desplazamiento del contenido.
El botón existente muestra `[G]`; no se añade panel, tutorial ni objetivo.

## Fricción reproducida

En una partida nueva se construyó con costes y energía reales:
minero → cinta → fundición → cinta → ensambladora de engranajes. Con productos
terminados, abrir el inspector y pulsar `G` no transfería nada: la frontera modal
eliminaba esa orden antes de llegar a Session. La información de diagnóstico
empujaba el botón de recogida por debajo del área inicial visible.

## Política de entrada

- `inspector_collection.rs` determina la misma elegibilidad viva para botón y tecla.
- Fundición y ensambladora necesitan productos terminados; no se retiran insumos.
- Los otros inspectores conservan los tipos y transferencias del botón existente.
- Solo se usa la selección actual válida. No se recurre al hover ni a un barrido
  cerca del ingeniero cuando la selección está vacía, obsoleta o sin productos.
- La tecla se consume en UI. No se deja pasar un comando de mundo tras el inspector.
- No recoge detrás de inventario, ajustes, sistema, mapa/texto, investigación o
  inicio/confirmación. Tampoco en el frame de Escape, I, F4, activación, pipeta o
  clic de otra acción. Los demás atajos siguen filtrados por defecto.
- No depende de hitboxes viejos, controles visibles o scroll. No mueve ingeniero
  ni cámara, no cierra el inspector y no cambia la pausa global.

## Capas y compatibilidad

La vista reutiliza `Action::Command(21)` mediante el dispatcher existente. No
importa transporte, no añade mensajes, autoridad ni predicción del inventario.
El invitado utiliza exactamente la solicitud que ya emitía el botón y espera al
anfitrión; se prueba equivalencia sin edición especulativa del mundo. La frontera
se comprueba en `scripts/ci/check_layers.py`.

Sin cambios de recetas, costes, transferencia de materiales, guardado v11, wire v8,
redes eléctricas, dependencias o reglas de juego. No requiere cambios en LAN.

## Reproducción y regresiones

```sh
cargo test --workspace --locked
cargo build --release -p autofact-game --locked
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env AUTOFACT_TEST_CPU=1 LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_first_factory.py
```

Omitir `AUTOFACT_TEST_CPU` para OpenGL. Cada ejecución necesita un destino vacío
en `AUTOFACT_TEST_OUTPUT`. El piloto no importa una fábrica preparada ni despacha
comandos QA: utiliza Nueva partida, kit y entrada real del sistema. Construye,
alimenta eléctricamente, configura, produce, recoge, amplía hasta un silo,
verifica costes y transferencias exactas, prueba un modal ajeno y ventana 800×600,
guarda y sale con código 0. La observación QA y la lectura del guardado no editan
el mundo. Su proyección de puntero distingue TopDown de Orbit3D.

Seis regresiones Rust cubren equivalencia con el botón, selección exclusiva,
repetición sin duplicado, productores sin salida, otros paneles/transiciones,
selección obsoleta, invitado sincronizado/no sincronizado y escalas 100/125/150.
El piloto de frontera modal también comprueba la nueva recogida explícita de la
fundición antes de comprobar que el resto de órdenes siguen bloqueadas.

Xvfb/Mesa no certifica GPU física, FPS, audio, DPI ni Windows/macOS físicos.
