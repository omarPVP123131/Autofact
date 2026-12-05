# Arquitectura

## Dependencias de producción

```text
autofact-game ──► autofact-render ──► autofact-core
      │                 │
      └─────────────────┴────────► autofact-assets

autofact-web ───► sesión/core/assets (sin backend nativo)
```

El backend nativo también depende de `autofact-net` (solo `std`); el core
continúa sin dependencias. CPAL vive detrás de `window` y fuera de Wasm.
Ver [foco, audio y LAN](NATIVE_LAN_AUDIO_FOCUS.md) y el
[contrato desacoplado de acciones de cintas](BELT_ACTION_RESULTS.md).

`autofact-core` no depende del render ni de la UI. No introducir dependencias
inversas. Los frontends comparten `Session`; no duplican reglas de producción.
Los módulos internos no añaden una segunda simulación ni cambian la API pública.

## Señales de máquina de solo lectura

`factory_motion` traduce `hud_feedback::condition` sin repetir requisitos de receta,
capacidad, veta o proyecto. `machine_signal` unifica la señal de texto/color y
`draw/signals`/`desktop/machine_signal` la presentan sin comandos ni transporte.
[Alcance, colores y límites](../guides/MACHINE_SIGNALS.md).

## Navegación local del inspector

`desktop/inspector_navigation` cambia exclusivamente la selección entre anclas
del mismo tipo; no emite comandos ni depende de transporte. Consulta el mundo
vigente en cada acción y conserva el portapapeles sin aplicar sus ajustes.
[Contrato y pruebas](../guides/INSPECTOR_NAVIGATION.md).

## Construcción contextual de solo lectura

`placement_preview` consulta las reglas de core y localiza el bloqueador;
`desktop/placement` dibuja la anotación sin capturar entrada ni emitir comandos.
Ambas capas tienen guardas contra dependencias de transporte. No se cambian
simulación, autoridad, costes ni persistencia.
[Alcance y pruebas](../guides/PLACEMENT_FEEDBACK.md).

## Arranque guiado de solo lectura

`startup_guide` observa actividad sin comandos ni dependencias de transporte.
`desktop/startup` presenta los pasos y mueve solo la cámara al localizar.
La sesión expone continuidad del mundo instalado, no DTOs.
[Uso, evidencia muestreada y límites](../guides/STARTUP_GUIDE.md).
No se modifica core, protocolo v8 ni guardado v11.

## Simulación: `autofact-core/src/world/`

`mod.rs` define el estado y los contratos. Las implementaciones viven en
`initialization`, `terrain`, `entities`, `research`, `crafting`, `inventory`,
`construction`, `queries`, `power`, `simulation` y `persistence`.
Las regresiones están en `world/tests/`, separadas del código de producción.
No se cambian el formato de guardado ni el orden de los ticks.

`persistence/` separa escritor v11, lector transaccional, conversores de campos,
familias de registros, referencias diferidas y defaults de versiones anteriores.
Los registros se procesan en orden; solo se publica el World temporal al finalizar.

## Sesión: `autofact-render/src/session/`

`lib.rs` mantiene los tipos y exports públicos. `session/` agrupa ciclo de vida,
navegación, acciones de máquinas, investigación, crafting, inspector, minimapa,
física, construcción, estado solar, update y dibujo. Los métodos privados
compartidos mantienen visibilidad interna al crate, no se convierten en API pública.
Las pruebas generales están en `src/session_tests/`.

`update/` es un pipeline pequeño con fases explícitas de frame, movimiento, comandos,
hover/zoom/punteros, láser, cámara, almacenamiento y ticks. Sus contratos de orden
están en `update/tests.rs`; no es una segunda simulación.

### Ensamblado 3D: `session/scene3d/`

`mod.rs` orquesta fases explícitas en el **mismo orden**:
cabecera → terreno → máquinas/transporte → infraestructura → ingeniero →
overlays → empaquetado de instancias/luces → partículas.

Cada fase tiene su archivo y método. `helpers.rs` contiene funciones geométricas
puras; las luces mantienen su buffer fijo de 24 entradas y la prioridad original.
No es una fragmentación con `include!` ni macros de expansión textual.

`overlays/` separa cobertura eléctrica, diagnóstico de flujo, herramienta/construcción,
modelo CAD, geometría de puertos y selección/telemetría, en el orden original.

## UI: `autofact-render/src/desktop/`

`mod.rs` conserva el estado y la API pública `desktop_ui` por compatibilidad.
`view_*` separa input, dispatch, layout, HUD, inventario e inspector; los módulos
funcionales implementan mapa, investigación, navegación, accesibilidad, etc.
`canvas.rs` concentra rasterización y tipografía. Las pruebas viven en `tests/`.

Los antiguos `include!("desktop_*.rs")` se sustituyeron por **módulos Rust reales**,
con imports y visibilidad explícitos. Solo los atlas de código generados mantienen
su inclusión de recursos. No mover reglas económicas a la UI.

## Límites y deuda

Esta separación elimina los agregadores monolíticos principales, no pretende que
toda función histórica sea pequeña. Quedan la geometría procedural `mesh3d.rs`,
backends gráficos y partes de shaders grandes. El frame, overlays y parser de guardado ya tienen una segunda extracción
por responsabilidad, con [contratos y comparación antes/después](FRAME_AND_SAVE_REFACTOR.md).
No reagruparlos en un solo archivo cuando crezcan. El gate de estructura impide volver a concentrar esas responsabilidades
en `lib.rs`, `world/mod.rs` o `desktop/mod.rs` y limita los módulos reorganizados.

No mezclar documentos de producto (`design/`), fixtures de código (`tests/fixtures/`)
y resultados efímeros (`target/`, `.cache/`, `pruebas-*`).
