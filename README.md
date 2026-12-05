# Autofact

Juego experimental de automatización industrial en **Rust + OpenGL**, con
simulación determinista a 20 TPS. Autor y mantenedor:
[Omar Palomares Velasco (@omarPVP123131)](https://github.com/omarPVP123131).

## Empezar

Con Rust estable y los prerrequisitos de plataforma instalados:

```sh
cargo test --workspace --locked
cargo run --release -p autofact-game --locked
```

[Compilar en Linux o Windows](docs/guides/BUILD.md) ·
[Documentación](docs/README.md) · [Arquitectura](docs/architecture/ARCHITECTURE.md) ·
[Contribuir](docs/CONTRIBUTING.md)

## Cooperativo LAN y sonido nativo

Desde **Sistema**: alojar la fábrica actual, buscar partidas o conectar por IP.
Dos ingenieros comparten una fábrica autoritativa; solo el anfitrión guarda.
El invitado puede moverse, construir estructuras y demoler; crafting, láser, losas,
configuración y rutas por lotes quedan a cargo del anfitrión en este MVP.
Sonido procedural nativo, silenciable; sin dispositivo, el juego sigue funcionando.
[Uso, puertos y límites del MVP](docs/guides/LAN_COOP.md).

## Organización

```text
crates/       código de producción, recursos de compilación y pruebas Rust
  autofact-core/      simulación y persistencia
  autofact-net/       protocolo LAN, TCP y descubrimiento UDP (solo std)
  autofact-render/    sesión, interfaz, escena y backends
  autofact-assets/    sprites y generación de recursos
  autofact-game/      ejecutable nativo
  autofact-web/       frontend WebAssembly conservado
scripts/      herramientas activas, agrupadas por función
  ci/         higiene, estructura y comparación entre plataformas
  tests/      fixtures y pilotos nativos aislados
  packaging/  construcción/empaquetado experimental A/B
  dev/        toolchain y perfilado
  assets/     exportadores de recursos
  windows/    pilotos PowerShell y lanzadores Windows
  web/        empaquetado del frontend web
  design/     comprobación de la maqueta HTML
docs/        guías, arquitectura, desarrollo, pruebas, licencias e historia
design/      documentos de producto y prototipos; no código de producción
vendor/      minifb modificado con sus licencias originales
```

Los recursos incluidos al compilar, los shaders y `Cargo.lock` se versionan.
No se versionan builds, cachés, partidas personales, evidencias ni credenciales.
Los empaquetadores de versiones congeladas se retiraron del árbol activo;
siguen recuperables en Git. No hay un segundo árbol de herramientas obsoletas.

## Estado y validación

El escritorio es el foco activo; la variante HUD r9 sigue experimental, sin
promoción automática. CI compila/prueba Linux y Windows MSVC/PowerShell 5.1 y
compara replays actuales. Un runner virtual no certifica rendimiento, DPI o
paridad visual de una GPU física. Se conservan 60 FPS/VSync y los datos aislados.

[Pruebas vigentes](docs/testing/README.md) ·
[Auditoría de reorganización](docs/architecture/REPOSITORY_AUDIT.md) ·
[Git y respaldos](docs/development/GITHUB.md)

[Descargas automáticas Windows/Linux/macOS](docs/guides/AUTOMATIC_RELEASES.md) ·
[Releases de desarrollo](https://github.com/omarPVP123131/Autofact/releases)

## Licencia

El código original está disponible a elección del receptor bajo **MIT O Apache-2.0**:
[MIT](LICENSE-MIT) · [Apache-2.0](LICENSE-APACHE).
El material ajeno conserva sus derechos y licencias:
[avisos de terceros](docs/legal/THIRD_PARTY_NOTICES.md).
