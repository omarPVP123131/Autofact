> Documento histórico conservado como contexto. Sus comandos y resultados no son la interfaz activa ni una ejecución actual de CI. Véase [documentación vigente](../README.md).

# Autofact · alfa nativa independiente

**El desarrollo activo se centra en la aplicación de escritorio Rust/OpenGL.**

- **Entrega actual Windows alpha.6:** [mapa F4, marcadores y construcción](alpha/LEEME_MAPA_ALPHA6.md) · `releases/autofact-native-alpha.6-windows-x86_64.zip`. [QA autónomo](testing/AUTONOMOUS_QA.md): ventana real, entrada del SO, capturas, estado y regresión. 158 pruebas Linux / 161 Windows-Wine. [Descarga en Drive](#archivo-historico). Escalado general del HUD/filtros y hardware real siguen pendientes.

- **Entrega anterior Windows alpha.5 — continuidad y protección:** [guía](alpha/LEEME_CONTINUIDAD_ALPHA5.md) · `releases/autofact-native-alpha.5-windows-x86_64.zip`. Destino/objetivo restaurables para el mapa coincidente; copia anterior `.bak`; 146 pruebas Windows/Wine + 143 Linux. QA del jugador pendiente.
- **Drive:** [autofact](#archivo-historico), con artifacts por versión y respaldos de fuentes/evidencia. No hay sincronización automática ni acceso a partidas del PC del jugador.

- **Entrega anterior Windows alpha.4 — HUD y orientación:** [guía y novedades](alpha/LEEME_HUD_ALPHA4.md) · `releases/autofact-native-alpha.4-windows-x86_64.zip`. Radar con ingeniero/cámara diferenciados, regreso visual a base, avisos localizables y objetivo de construcción. 130 pruebas Windows/Wine + 127 Linux; no Windows real certificado.
- **La maqueta de diseño ya tiene un primer incremento implementado en Rust/OpenGL**, sin WebView. Capturas reales y evidencia: `pruebas-hud/`. Los enlaces alpha.3/.2 de abajo se conservan como entregas anteriores.

- **Windows x64 alpha.3:** [guía, controles y límites](guides/WINDOWS.md) · `releases/autofact-native-alpha.3-windows-x86_64.zip`.
- **Windows: evidencia acotada:** 112 pruebas Rust bajo Wine, 6 procesos de ventana (5 OpenGL + 1 CPU), 186 estados iguales a Linux y 8 checkpoints de simulación. No se certifica Windows real ni paridad total.
- **Linux alpha.2 conservada / compilar / recuperar partidas:** [docs/guides/NATIVE.md](guides/NATIVE.md).
- **Evidencia congelada Linux alpha.2:** `pruebas-nativas/` (107 pruebas de biblioteca + 2 CLI; 6 recorridos de ventana real en X11 virtual).
- **Ejecutable Linux conservado:** `releases/autofact-native-alpha.2-linux-x86_64.tar.gz`.
- **Archivo de entregas y evidencia visual antigua:** `../archivo-historico/`; restauración mediante `python3 scripts/restore_legacy_evidence.py`.

La web y sus auditorías quedan conservadas como referencia histórica. No se exige paridad visual para avanzar el producto nativo. Las funciones nativas actuales, límites y próximos pasos están en el documento de entrada anterior.

---

## Documentación anterior de la versión web y transición

# Autofact · v0.9 web / escritorio nativo en desarrollo

Juego de automatización industrial 3D en Rust, con simulación determinista a 20 TPS, inspirado en Factorio y Satisfactory. Esta entrega pule la maquinaria existente: inventario de un clic, ventanas de máquina, investigación explícita y vetas finitas. Conserva las estaciones y los camiones autónomos de v0.8.

> **Escritorio nativo:** reconstrucción iniciada sobre Rust/OpenGL, sin nuevas dependencias de ejecución. **La paridad visual total todavía no está aprobada.** Estado, ejecutable Linux de desarrollo, evidencias y pendientes: [`docs/architecture/NATIVE_DESKTOP.md`](NATIVE_DESKTOP.md).

## Jugar

Descarga **`jugar_autofact.html`** y ábrelo en un navegador moderno con WebGL2. Es autónomo: incluye simulación, gráficos y respaldo JavaScript; no necesita servidor ni recursos externos.

- **I → Crear objetos:** un clic fabrica el objeto y prepara automáticamente sus ingredientes intermedios, si tienes materiales suficientes.
- **I → Construir:** elige una tarjeta y coloca el edificio en el mundo.
- **Clic en máquina:** abre su configuración; los controles disponibles dependen de la máquina.
- **Laboratorio:** elige una tarjeta científica y confirma **Investigar**. Abrir la ventana o cargar Chips no inicia nada. Al terminar, espera una nueva elección.
- **Vetas:** las reservas son por celda y se comparten entre láser y extractor. Al agotarse, busca otra ubicación; las reservas lejanas son mayores.
- **Camiones:** construye dos estaciones, abre el origen → Enviar carga → elige destino. El camión viene incluido y trabaja automáticamente.

## Controles

| Acción | Control |
|---|---|
| Mover al ingeniero | WASD / flechas / joystick táctil |
| Inventario, creación y catálogo | I |
| Investigación inicial en EV-07 | T |
| Seleccionar máquina | Clic izquierdo |
| Cursor / pipeta contextual | Q |
| Láser manual | V mantenida o clic mantenido sobre un recurso en modo cursor |
| Elegir edificio rápido | 1–0, barra reasignable |
| Rotar | R o botones de dirección de la máquina |
| Recoger objetos | G o botón de recogida |
| Desmontar | X / Supr, o botón de la máquina |
| Cerrar ventana | Esc / botón X / clic en el fondo |
| Pausar la simulación completa | Espacio fuera de un botón de un modal |
| Guardar / cargar | F5 / F9, o menú Sistema |
| Nueva partida / Sandbox-Costos | N / M, o menú Sistema |

Los laboratorios tienen proyecto propio, pero comparten progreso y descubrimientos. El botón Pausar máquina no equivale a pausar toda la partida.

## Guardados

Formato **`.map v11`**: conserva recursos restantes y agotados, asignaciones científicas, pausas, estaciones, vehículos y fabricación en curso. Se leen los formatos anteriores. Al migrar una partida antigua se conservan avances y materiales, pero hay que volver a elegir explícitamente los proyectos de investigación. Exporta una copia del `.map` antes de migrar.

## Arquitectura

- `autofact-core`: ECS generacional, producción, electricidad, planeta procedural, investigación, fabricación manual, camiones/A* y persistencia. Sin dependencias externas.
- `autofact-assets`: recursos y paleta compartidos.
- `autofact-render`: mallas CAD, cámara orbital, escena 3D, HUD nativo e interacción.
- `autofact-game`: aplicación nativa OpenGL 3.3, con respaldo CPU.
- `autofact-web`: FFI WebAssembly, WebGL2, interfaz HTML y servidor HTTP opcional.

El núcleo y las acciones contextuales son compartidos. La reconstrucción nativa de las ventanas está en curso; no se presenta como idéntica al DOM hasta superar los gates visuales.

## Compilar y verificar

```bash
cargo test --workspace                         # 52 pruebas: 32 core + 20 render
cargo run -p autofact-core --bin autofact-headless
cargo run -p autofact-game
python3 scripts/web/bundle_web.py                  # WASM release + HTML autónomo
node scripts/verify_v08.cjs                    # fabricación y transporte existentes
node scripts/verify_v09.cjs                    # investigación, pausa y vetas
```

El empaquetador necesita el target Rust `wasm32-unknown-unknown` y `wasm2js` de Binaryen (véanse las rutas configuradas en `scripts/web/bundle_web.py`). El recorrido de interfaz usa Playwright/Chromium:

```bash
node scripts/verify_browser_v09.cjs             # interfaz y capturas WebGL2
SCREENSHOTS=0 node scripts/verify_browser_v09.cjs
```

El segundo modo omite draw calls después de los dos primeros fotogramas para evitar bloqueos intermitentes del renderizador de software en CI; sigue ejecutando la escena, la simulación y el HUD.

Ver **`design/GAME_DESIGN.md`**, **`design/ROADMAP.md`** y **`design/UX_REFERENCES.md`** para comportamiento vigente, alcance pendiente y fuentes consultadas. Trenes, planos y más tecnologías no forman parte de esta entrega.
