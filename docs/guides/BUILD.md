# Compilar y ejecutar

## Común

Instalar Rust estable con Cargo y un compilador/enlazador de la plataforma.
El repositorio usa `Cargo.lock`; compilar desde la raíz, sin restaurar archivos
históricos de Drive ni instalar Node/Python para jugar.

```sh
cargo test --workspace --locked
cargo build --release -p autofact-game --locked
cargo run --release -p autofact-game --locked
```

`vendor/minifb` es una dependencia modificada; no borrarla. Atlas `.png`, `.alpha`,
`.rgba` y shaders son entradas de compilación, no resultados descartables.

## Windows x64

Usar el target Rust MSVC con Visual Studio Build Tools y C++ de escritorio.
Ejecutable: `target/release/autofact.exe`. OpenGL 3.3 para el backend gráfico;
`--cpu` es un diagnóstico 2D, no paridad visual con OpenGL.

El CI usa Windows 2022, MSVC y Windows PowerShell 5.1. No requiere Wine ni MinGW.
Los pilotos de `scripts/windows/` son experimentales y trabajan con datos aislados;
no ejecutar un EXE experimental sobre la única copia de una partida.

## Ubuntu/Debian

```sh
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libasound2-dev libx11-dev libxcursor-dev \
  libxrandr-dev libxinerama-dev libxi-dev libxkbcommon-dev libwayland-dev \
  libegl1-mesa-dev libgl1-mesa-dev
```

Para los pilotos con entrada del SO: `xvfb xdotool x11-utils x11-xserver-utils python3-pil`.
Ver [pruebas](../testing/README.md). No inyectar entrada en un escritorio personal.

El instalador opcional `scripts/dev/setup_native_toolchain.sh` usa cachés
regenerables fuera del árbol de fuentes; no introduce credenciales en Git.

## Audio nativo y LAN

Linux necesita ALSA (`libasound2-dev` al compilar; `libasound.so.2` en ejecución).
Windows usa WASAPI a través de CPAL; no se añade un proceso de audio externo.
La ausencia de dispositivo no impide jugar. Ver [cooperativo LAN](LAN_COOP.md).
