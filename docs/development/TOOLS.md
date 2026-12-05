# Herramientas activas

No hay scripts operativos sueltos en la raíz de `scripts/`.

| Directorio | Responsabilidad |
|---|---|
| `scripts/ci/` | higiene, estructura, comparación de replays y regresiones de herramientas |
| `scripts/tests/` | fixtures reproducibles y pilotos de ventana/entrada del SO |
| `scripts/dev/` | toolchain, perfiles y benchmark aislado |
| `scripts/packaging/` | pareja y paquete HUD A/B experimental, smoke Wine explícito |
| `scripts/assets/` | exportadores de atlas; opcionales, no necesarios para compilar |
| `scripts/windows/pc/` | piloto de medición Windows r7 conservado con la corrección del handle |
| `scripts/windows/hud-ab/` | piloto Windows HUD A/B experimental |
| `scripts/web/` | empaquetado del frontend WebAssembly |
| `scripts/design/` | comprobación opcional del prototipo HTML |

Ejecutar las herramientas desde la raíz. Las Python resuelven la raíz por su
ubicación; las rutas de scripts activos en workflows apuntan a estos directorios.
Los exportadores JavaScript necesitan Playwright instalado por el desarrollador;
no se distribuye Node ni un navegador con el juego. No se regeneraron atlas ni se
cambiaron las fuentes tipográficas durante esta reorganización.

## Paquete A/B

`build_hud_ab_windows.py` sustituye únicamente el método en
`crates/autofact-render/src/session/minimap.rs`, usa la referencia de
`crates/autofact-render/tests/fixtures/minimap_reference.rs.txt` y restaura el candidato
en `finally`. No modifica la simulación ni promueve el experimento.

`package_hud_ab_windows.py` exige `AUTOFACT_AB_EVIDENCE_DIR`, una ruta externa con
los recibos de preparación verificados y sus logs. No inventa evidencia ausente.
`AUTOFACT_AB_BUILD_DIR` y `AUTOFACT_AB_PACKAGE_DIR` permiten rutas de staging nuevas;
por defecto usa caché local. No hay salidas ni recibos mutables bajo `design/`.

Los empaquetadores congelados alpha/r2–r8, ensambladores de reportes viejos y
reparadores puntuales de una entrega se eliminaron del árbol activo. Su versión
original está en Git, no en una carpeta `legacy` de scripts que haya que mantener.
