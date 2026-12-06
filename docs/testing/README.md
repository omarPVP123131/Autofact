# Pruebas vigentes

Ejecutar desde la raíz. No requieren resultados históricos descargados.

```sh
python3 scripts/ci/check_layout.py
python3 scripts/ci/check_repository.py
python3 scripts/ci/test_repository_tools.py
cargo fmt --all -- --check
cargo test --workspace --locked
cargo build --release -p autofact-game --locked
```

Los verificadores Python requieren 3.11+ (`tomllib`).

## Ventanas Linux aisladas

Después del build release, con Xvfb, Mesa, xdotool y Pillow instalados:

```sh
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_desktop.py
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_route_order.py
```

`test_native_inspector_navigation.py` valida cambio de selección y pegado explícito
con eventos OS; `test_native_lan.py` comprueba el mismo flujo como invitado.

`test_native_machine_signals.py` verifica estado al apuntar y píxeles de luces CPU;
el piloto de diagnóstico contrasta las señales con el inspector y reparación real.

También se conservan pilotos funcionales actuales en `scripts/tests/test_native_*.py`:
HUD, escalado, accesibilidad, atlas, puertos, diagnóstico, guía y construcción.
`test_native_placement_feedback.py` comprueba la anotación mínima con entrada OS
y mochila vacía (CPU o GL); ver [contrato](../guides/PLACEMENT_FEEDBACK.md).
Los resultados se generan fuera de las fuentes, en rutas ignoradas `pruebas-*`.

`test_native_first_person.py` comprueba F6 y los controles de mirada compartidos
con entrada OS en OpenGL; ver [uso y alcance](../guides/FIRST_PERSON_CAMERA.md).

`test_native_lan_responsiveness.py` abre dos ventanas con la misma fábrica antes
y después de conectar, comprueba reloj compartido, detiene temporalmente el proceso
anfitrión para exigir movimiento local antes del ACK y verifica convergencia al
reanudarlo. Admite `AUTOFACT_TEST_CPU=1`; GL prueba además F6. Las observaciones de
cuadros son diagnósticas, no certificación de FPS físicos ni de VPN.

## Fábrica ampliada y salida a alpha

[Control de 32 líneas, conservación por tick y criterios alpha/beta](../development/ALPHA_BETA_READINESS.md).
El ejemplo `factory_soak` genera la fixture controlada; el piloto nativo la usa
con eventos OS y reinicio real. Tiempo simulado y tiempo de juego humano no se
confunden. No certifica energía, rendimiento físico o LAN.

## Windows nativo

En Windows PowerShell 5.1, tras compilar MSVC:

```powershell
./scripts/tests/test_windows_key_input.ps1
./scripts/tests/test_windows_native.ps1 -Executable target/release/autofact.exe
```

El helper tiene 9 escenarios deterministas de mensajes/ExitCode. El piloto
acepta la destrucción de HWND entre KEYDOWN y KEYUP solo en acciones marcadas
para salir y con ExitCode 0; no relaja los cierres inesperados.

Usa datos temporales aislados, conserva el cacheo del handle del proceso y exige
ExitCode 0. Comprueba el ciclo de vida CPU/Win32, no el rendimiento de OpenGL físico.

## Replay y refactorizaciones

`scripts/tests/functional_cases.py` genera 24 escenarios/186 checkpoints sintéticos.
`prepare_windows_replay.py` prepara el replay para cada plataforma. El CI compara
las salidas actuales con `scripts/ci/compare_current_replays.py`; no las confunde
con la referencia histórica web ni considera igualdad sinónimo de corrección total.

`cargo run -p autofact-render --example scene_snapshot -- /ruta/vacia` genera
paquetes 3D, radar, guardado y píxeles Canvas en 60 casos deterministas para comparar
antes/después. Son datos sintéticos; no abre una ventana ni mide GPU física.


## Corpus de frame y persistencia

```sh
mkdir -p .cache/refactor-contracts
cargo run -p autofact-core --example persistence_snapshot --locked -- .cache/refactor-contracts/persistence.txt
cargo run -p autofact-render --example session_sequence --locked -- .cache/refactor-contracts/sequence
```

En PowerShell, crear el directorio con `New-Item -ItemType Directory -Force`.
Usar destinos **nuevos**: las herramientas rechazan sobreescribir evidencia.
El primer corpus ejecuta 317 casos y comprueba el rechazo atómico; el segundo
recorre 480 frames sintéticos con memoria de guardado aislada. Ambos se ejercitan
en CI, pero la comparación antes/después requiere conservar una ejecución previa:
no se declara equivalencia por generar dos veces la salida del mismo código.
Ver [contratos y alcance](../architecture/FRAME_AND_SAVE_REFACTOR.md).

## Foco, audio y cooperativo LAN

El gate de foco exige soltar todas las teclas/botones antes de una pulsación nueva.
`native_pilot.py` espera ese estado después de `windowfocus`; no despacha acciones
por QA ni convierte pruebas de SO en pruebas sintéticas.

```sh
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env AUTOFACT_TEST_CPU=1 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_focus.py
xvfb-run -a --server-args="-screen 0 2400x1100x24" \
  env AUTOFACT_TEST_CPU=1 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_lan.py
cargo test -p autofact-net --locked
cargo test -p autofact-render native_lan --locked
```

Omitir `AUTOFACT_TEST_CPU=1` prueba el backend OpenGL. Cada intento requiere un
`AUTOFACT_TEST_OUTPUT` vacío; conservar los fallos separados. Congelar el binario y
pasar `AUTOFACT_TEST_EXECUTABLE` permite conservar su hash sin recompilar debajo de
un proceso en ejecución. LAN usa puertos 45834/UDP y 45835/TCP: no ejecutar dos
pilotos LAN simultáneos. Son dos procesos de una misma máquina, no dos PC físicos.
La síntesis PCM y el descarte de eventos silenciados se prueban en Rust; un equipo
sin salida de sonido solo verifica la degradación a silencio, no audio escuchado.

## Atribución de render

- [HUD y blur](HUD_GL_PROFILING.md): límites de CPU/GL y equivalencia exacta.
- [Mundo 3D y presentación](WORLD_GL_PROFILING.md): seis fábricas congeladas,
  control sin consultas y ventanas nativas; no certificación de GPU física.

- [Intervenciones de shader del mundo](WORLD_SHADER_INTERVENTIONS.md): materiales,
  luces puntuales y PCF en tests, sin modos de calidad destructivos en el juego.

## Diagnóstico de fallos Rust en CI

`python scripts/ci/run_rust_tests.py` ejecuta exactamente `cargo test --workspace
--locked`, sin reintentos ni exclusiones. Conserva el estado no cero y, en GitHub
Actions, añade una anotación con la cola acotada del fallo. Esto permite observar
el detalle sin convertir un 101 en éxito ni depender únicamente de logs que exigen
autenticación. `python scripts/ci/test_rust_test_runner.py` verifica estos contratos.

- [Contratos de descarte de luces](LIGHT_CULLING_CONTRACTS.md): prototipo geométrico
  solo de tests, fallback conservador y límites antes de cualquier integración GPU.
- [Utilidad y coste CPU de máscaras](LIGHT_CULLING_OPPORTUNITY.md): dos ejecuciones
  de solo lectura; la unión por draw pierde casi todo el descarte individual.

- [Máscaras por instancia en GPU](INSTANCE_LIGHT_MASK_PROTOTYPE.md): evidencia
  histórica de dos cámaras exactas y controles; candidato actualmente retirado.
- [Rechazo LAN con cierre ordenado](LAN_GRACEFUL_REJECTION.md): half-close TCP,
  drenaje acotado y pruebas de lectura terminal, sin bloquear el render.
- [A/B/B/A de máscaras rechazado](INSTANCE_MASK_ABBA_REJECTED.md): coste completo
  inconsistente; retirada de hooks y reproducción desde el commit histórico.
