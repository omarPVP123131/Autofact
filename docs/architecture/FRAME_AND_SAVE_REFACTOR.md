# Segunda extracción: frame, overlays y guardados

Base de comparación: `172c9aa4e2917c77723c4f2f0afb310d46dfaaab`.
Se trata de una refactorización de responsabilidades, **no una nueva versión del
formato de partidas ni un cambio de comportamiento**.

## Límites nuevos

| Antes | Ahora |
|---|---|
| `session/update.rs`: 904 líneas | `update/mod.rs`: pipeline explícito; módulos de frame, movimiento, cámara, comandos, punteros, láser, almacenamiento y ticks |
| `scene3d/overlays.rs`: 1.601 líneas | `overlays/mod.rs`: orden explícito; energía, flujo, construcción, modelo CAD, puertos y selección/telemetría |
| `world/persistence.rs`: 990 líneas más helpers en World | Fachada de persistencia, escritor v11, lector transaccional, conversores, familias de registros, resolución de referencias y defaults heredados |

No se usan includes de fragmentos de implementación. Los módulos internos no se
convierten en API pública; los métodos públicos de Session/World no cambian.

## Contratos que no se deben reordenar

### Frame

Se conserva delta visual limitado a `0..0.10`, inercia/colisión/exploración del
ingeniero antes de comandos y simulación, y el instante en que se captura la
presencia de UI para hit-testing. La exploración procedural también puede actuar
con `dt=0`; no se considera un tick de producción.

Guardado y carga se procesan **en ese orden y antes de los ticks**. Pausa y modo
solar mantienen su posición en el pipeline. Los ticks siguen siendo de 1/20 s;
los efectos de cada tick, las métricas y las partículas mantienen su orden.

### Overlays

Cobertura eléctrica → diagnóstico global de flujo → herramienta/construcción →
selección y telemetría. No cambia la prioridad de instancias, los slots del paquete
GPU ni el orden de los chevrons. El helper de puertos recibe el World de solo lectura,
no duplica las reglas de huellas o construcción.

### Persistencia

El escritor sigue emitiendo **v11**, con el mismo orden de líneas y formato numérico.
El lector conserva el orden original de registros y los mensajes con su número de
línea. Valida en un World temporal: solo reemplaza el mundo activo al terminar sin
error, incluso cuando el error aparece al resolver un camión diferido.

`migration.rs` solo aísla las políticas ya existentes: planeta legado sin tag y
reinicio de investigación en formatos anteriores a v11. No añade migraciones,
rechazos nuevos ni una supuesta validación más estricta. La compatibilidad existente
incluye ciertas tolerancias históricas; endurecerlas debe ser otro cambio explícito.

## Evidencia antes/después

Las herramientas se añadieron y ejecutaron **antes** de modificar producción:

- `scene_snapshot`: 60 combinaciones, **240 archivos** de escenas, radares, guardados
  y píxeles Canvas CPU.
- `session_sequence`: **480 frames** en tres escenarios con movimiento, mouse,
  arrastres, zoom, selección de herramientas, pausa, cambio de viewport, nueva
  partida y guardado/carga correcta, fallida o corrupta; **141 archivos** de trazas,
  escenas y radar.
- `persistence_snapshot`: **317 casos** sintéticos de compatibilidad v1–v11,
  registros truncados, tokens inválidos y errores diferidos; compara aceptación,
  mensajes, mundo serializado, rechazo atómico y continuación tras cargar.

Las salidas antes/después se comparan byte a byte. Los manifiestos y logs son
respaldo externo, no archivos generados dentro del árbol de fuentes.

Se añaden **13 contratos Rust** (6 de frame, 7 de persistencia). Se ejecutaron también
contra las fuentes originales `172c9aa`: pasan sin adaptar el comportamiento del
juego para satisfacerlos. Los límites de módulo y el rechazo a reintroducir los
tres archivos monolíticos tienen regresiones Python.

CI ejercita los dos corpus nuevos en Linux y Windows además de la suite completa,
pilotos de OS y paridad actual. No compara funciones trigonométricas de paquetes
visuales entre sistemas como si fueran una certificación de GPU física.

## Alcance pendiente

Geometría procedural y backends gráficos siguen siendo áreas grandes. Esta fase no
los mezcla con persistencia ni impone una reescritura completa del motor. La
validación física Windows/OpenGL/DPI/rendimiento sigue separada; r9 no se promueve.

## Validación local del estado final

- **285 pruebas Rust aprobadas, 2 ignoradas**, sin fallos.
- **15 regresiones Python** de herramientas/estructura aprobadas.
- Build Linux release y check WebAssembly aprobados.
- Igualdad byte a byte final: 240 archivos de escenas/UI, 141 de secuencias y
  salida completa de los 317 casos de persistencia.
- Los 13 contratos Rust nuevos también aprobaron contra el código original.
- CI remoto y respaldo del nuevo commit se verifican después de publicarlo;
  estos resultados locales no se presentan como prueba de Windows físico.
