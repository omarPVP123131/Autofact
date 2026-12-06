# Mantenimiento

- Una sola organización activa: código en `crates/`, documentación en `docs/`,
  producto/prototipos en `design/` y herramientas categorizadas en `scripts/`.
- `README.md` es la única Markdown de primer nivel; las dos licencias siguen en raíz.
- No versionar resultados, recibos operativos, cachés, binarios ni credenciales.
- No borrar guardados personales ni usarlos como fixtures de CI.
- Conservar atlas, shaders, `Cargo.lock`, `vendor/minifb` y avisos de terceros.
- Los atlas canónicos están en `autofact-assets/sprites` y se incluyen al compilar;
  no restaurar copias huérfanas en `autofact-web/static/sprites`.
- La fixture HUD de código pertenece a `crates/autofact-render/tests/fixtures/`.
- Eliminar herramientas congeladas; Git conserva su historia sin cargar el árbol actual.
- Cambios de comportamiento separados de refactorizaciones mecánicas; nunca marcar
  un intento fallido como aprobado ni promover r9 por pasar CI.
- Ejecutar los gates y la suite de [pruebas vigentes](../testing/README.md).
- Respaldar commits reales según [GitHub](GITHUB.md), no solo snapshots ZIP.
