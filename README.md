# Autofact

Autor y mantenedor: [Omar Palomares Velasco (@omarPVP123131)](https://github.com/omarPVP123131).

Juego experimental de automatización industrial en **Rust**, con simulación
determinista a 20 TPS y aplicación de escritorio **OpenGL**, sin WebView.

> Estado: desarrollo experimental. El candidato HUD r9 no está promovido; una
> compilación o prueba en CI no certifica rendimiento ni paridad visual en GPU física.
> Este repositorio se prepara como una importación del estado actual, no como una
> recuperación del historial Git anterior.

## Compilar y ejecutar

Instalar Rust estable con Cargo y un compilador/enlazador nativo. Desde la raíz:

```sh
cargo test --workspace --locked
cargo build --release -p autofact-game --locked
cargo run --release -p autofact-game --locked
```

En Windows utilizar Rust **MSVC x64** con Visual Studio Build Tools y el componente
C++ de escritorio. El ejecutable queda en `target/release/autofact.exe`.
No hace falta instalar Python ni Node para jugar o para las pruebas unitarias Rust.

En Ubuntu/Debian, instalar los prerrequisitos de ventana y OpenGL:

```sh
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libx11-dev libxcursor-dev \
  libxrandr-dev libxinerama-dev libxi-dev libxkbcommon-dev libwayland-dev \
  libegl1-mesa-dev libgl1-mesa-dev
```

Para los pilotos de ventana Linux se necesitan además `xvfb`, `xdotool`,
`x11-xserver-utils` y `python3-pil`. CI usa una pantalla virtual aislada;
no ejecutar inyección de teclado/ratón sobre una sesión personal de escritorio.

## Estructura

- `crates/autofact-core`: simulación y persistencia.
- `crates/autofact-render`: sesión, interfaz y backend de escritorio.
- `crates/autofact-assets`: sprites y herramientas de generación.
- `crates/autofact-game`: ejecutable nativo.
- `crates/autofact-web`: implementación web histórica.
- `vendor/minifb`: dependencia modificada, necesaria para compilar.
- `scripts`: pruebas, empaquetado y herramientas de desarrollo.
- `diseno` y documentos `DESARROLLO_*` / `LEEME_*`: diseño y notas históricas.

Los atlas `.png`, `.rgba`, `.alpha` y shaders que incluye el programa se versionan.
Los binarios, evidencias y paquetes generados no. `Cargo.lock` sí se versiona.
Las referencias históricas a carpetas de evidencias o `releases/` pueden requerir
restaurarlas de los respaldos; no forman parte de un clon limpio.

## Pruebas y GitHub

[Preparación y publicación](docs/GITHUB.md) · [Contribuciones](CONTRIBUTING.md) ·
[Mantenimiento](MANTENIMIENTO.md) · [Estado r9](DESARROLLO_RENDER_R9.md)

GitHub Actions configura builds/pruebas Linux y Windows nativo MSVC; el smoke de
Windows usa PowerShell 5.1 y Win32 con el renderizador CPU. No certifica OpenGL,
DPI o velocidad en un PC físico. Los resultados de Actions solo existen tras
publicar y ejecutar los workflows; no se atribuye una ejecución remota previa.

Para controles y contexto de versiones anteriores: [documentación histórica](docs/README_LEGACY.md).

## Licencia

Las contribuciones originales de Autofact están disponibles, a elección del
receptor, bajo **MIT O Apache License 2.0** (`MIT OR Apache-2.0`):
[LICENSE-MIT](LICENSE-MIT) y [LICENSE-APACHE](LICENSE-APACHE).

El material de terceros conserva su propia licencia. Consultar
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), incluidos los avisos y límites
de procedencia de los atlas tipográficos. No se relicencian fuentes ajenas.
