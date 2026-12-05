# Auditoría de organización y mantenibilidad

Base auditada: importación `157e78d6ff1835b583b6a95eaa73eaabccf96c6d`.

## Hallazgos y correcciones

| Hallazgo | Corrección |
|---|---|
| Markdown de guías, producto y versiones mezclados en raíz | Solo README y licencias en raíz; guías/arquitectura/desarrollo/historia en `docs/`; producto en `design/` |
| Carpeta `diseno/`, fixtures y resultados mezclados | `design/`; referencia de código trasladada a tests; resultados fuera del árbol |
| 121 scripts sueltos y empaquetadores de entregas congeladas | Herramientas activas categorizadas; 94 archivos obsoletos/resultados retirados, recuperables en Git |
| `autofact-render/src/lib.rs`: 10.404 líneas | Tipos/exports y runtime; implementación de Session separada por responsabilidad |
| Un solo `pack_3d_scene`: 4.475 líneas | Orquestador pequeño con fases en módulos Rust y helpers geométricos explícitos |
| `autofact-core/src/world.rs`: 5.645 líneas | `world/mod.rs` y módulos de terreno, entidades, energía, inventario, persistencia, etc. |
| UI de 2.731 líneas más 17 includes de fragmentos | Módulos Rust reales en `desktop/`, vistas por responsabilidad y Canvas separado |
| Scripts y CI dependientes de ubicación anterior | Rutas/imports/fixtures y referencias de workflow actualizados; sin aliases de scripts viejos |
| Sin límites de regresión estructural | `scripts/ci/check_layout.py` ejecutado por CI en Linux y Windows |

## Comprobación de comportamiento

Se generaron capturas sintéticas antes de mover código: 60 combinaciones de mundo,
modo solar, herramienta y pausa. Tras separar Session/World/escena se compararon
**180 archivos** byte a byte (paquetes 3D, radares y guardados).

La conversión de UI se verificó por separado con **240 archivos** antes/después:
los mismos 60 casos, agregando los píxeles CPU Canvas completos. Las cuatro salidas
coincidieron byte a byte. No es certificación OpenGL físico, DPI ni rendimiento.
Los manifiestos/logs detallados son evidencia externa, no basura bajo `design/`.
La suite Rust y pilotos se ejecutan después; su estado remoto debe consultarse en
Actions, no inferirse de que exista un YAML.

## No ocultar deuda restante

No se dividieron artificialmente archivos por número de líneas ni se sustituyó
lógica por includes. Cada extracción tiene una responsabilidad. Aun así, quedan
geometría procedural y backends grandes; overlays, update y el parser de guardado
requieren una siguiente extracción si se amplían. Los recursos generados de atlas
no son código de negocio para refactorizar ni deben borrarse por su tamaño.

No se cambiaron reglas económicas, formato de guardado, VSync, límite de FPS,
recursos gráficos ni la corrección del handle del piloto Windows. No se promueve r9.

## Validación local posterior a la separación

- `cargo test --workspace --locked`: **272 aprobadas, 2 ignoradas**, cero fallos.
- Formato, higiene, enlaces de navegación y presupuestos de módulos: aprobados.
- Regresiones Python de herramientas: **13 aprobadas**.
- Build Linux release: aprobado.
- Check del frontend `wasm32-unknown-unknown`: aprobado.
- Ciclo de vida en Xvfb/Mesa: **6 casos, 6 procesos** (5 OpenGL, 1 CPU), aprobado.
- Construcción/codos con entrada real X11: **35 comprobaciones, 4 procesos**, aprobado.
- Replay actual Linux: **24 casos, 186 checkpoints** y traza de 8 checkpoints generados.
- Sustitución del módulo de referencia A/B: compila y restaura el candidato exacto.
  No se reconstruyó ni distribuyó un par Windows con esta reorganización.

El primer CI de la importación anterior aprobó Linux pero falló en el piloto
Windows de ciclo de vida; la comparación multiplataforma quedó omitida. No se
presenta ese intento como aprobado. El piloto ahora preserva diagnóstico/transcript
ante fallos. El resultado del nuevo commit debe verificarse por separado en Actions.

### Carrera del piloto Windows identificada en CI

El intento de reorganización `1f1d04e` volvió a aprobar los gates de estructura,
formato y tests en ambos hosts, pero el piloto Windows rechazó `WM_KEYUP` tras
ordenar F5/guardar y salir: HWND ya podía haberse destruido al procesar KEYDOWN.
El transcript y `failure.json` permitieron distinguirlo de un fallo de guardado.

La corrección separa el helper de entrada y marca explícitamente las únicas teclas
que pueden cerrar el proceso. Si desaparece HWND se exige salida real y ExitCode 0;
se siguen rechazando error de KEYDOWN, fallo de KEYUP con proceso vivo, cierre
inesperado y salida no cero. Se agregan 9 escenarios mock, aprobados localmente en
PowerShell 7/Linux (no equivalen a Windows/5.1); CI los ejecuta de nuevo en 5.1 antes
del piloto Win32. No se modificó código Rust ni la corrección del handle cacheado.
