# Diseño de producto

Este directorio contiene especificaciones, decisiones visuales y prototipos;
**no contiene lógica de producción, fixtures Rust ni resultados de pruebas**.

- [Diseño del juego](GAME_DESIGN.md)
- [Plan de producto](ROADMAP.md)
- [Dirección visual](VISUAL_DIRECTION.md)
- [Dirección industrial](DIRECCION_INDUSTRIAL.md)
- [HUD y orientación](HUD_ORIENTACION.md)
- [Referencias UX](UX_REFERENCES.md)
- [Prototipo de HUD](propuesta-hud.html): maqueta, no el ejecutable Rust.
- `referencias-industriales/fuentes.json`: enlaces de referencia, no texturas del juego.

La comprobación opcional de la maqueta está en
`scripts/design/check_hud_prototype.cjs`; sus salidas van a `.cache/`, nunca aquí.
La referencia de código del experimento HUD está en
`crates/autofact-render/tests/fixtures/`, no mezclada con el diseño de producto.
Las especificaciones históricas no sustituyen las pruebas del código actual.
