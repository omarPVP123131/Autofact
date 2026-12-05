> **Windows alpha.4:** [HUD y orientación implementados](../history/alpha/LEEME_HUD_ALPHA4.md). Estado actual y límites en esa guía; las revisiones descritas debajo son históricas.

> **Windows alpha.3:** primera entrega PE x64 GUI. Estado, pruebas y pendientes: [`docs/guides/WINDOWS.md`](guides/WINDOWS.md). 112 pruebas bajo Wine + 6 procesos de ventana; no Windows real ni paridad total certificados. La entrega Linux alpha.2 se conserva sin alterar.

> **Alfa nativa .2:** inicio Continuar/Nueva partida/Demo y confirmación de salida Guardar/Descartar/Cancelar ya implementados. 107 pruebas de biblioteca + 2 CLI y seis procesos de ventana verificados (OpenGL/Mesa y CPU en X11 virtual). Estado y límites actuales: [`docs/guides/NATIVE.md`](guides/NATIVE.md). Las secciones siguientes son historia de revisiones anteriores, no la certificación actual.

> **Documento histórico de transición y paridad.** El estado de desarrollo nativo independiente se encuentra ahora en [`docs/guides/NATIVE.md`](guides/NATIVE.md). Las cifras y rutas de entregas siguientes corresponden a revisiones anteriores; sus archivos se conservaron en `../archivo-historico/`. Para la revisión actual: 97 pruebas de biblioteca + 2 CLI, rutas estables de usuario e importación explícita sin sobrescritura. La prueba de ventana nativa real usa X11 virtual/Mesa software, no GPU física.

# Escritorio nativo — reconstrucción en curso

**Estado: desarrollo, no aprobado como paridad total con la web.**

Decisión del proyecto: Rust nativo y acceso directo a OpenGL. No Electron, WebView, navegador embebido, motor de juego generalista ni nuevas dependencias de ejecución en esta entrega. La web v0.9 sigue siendo la referencia; no se han rediseñado sus pantallas para facilitar el port.

## Implementado y comprobado

- Se conservan `minifb` para ventana/entrada, `glutin` para contexto y `glow` para OpenGL 3.3. `Cargo.toml` no añade bibliotecas. El núcleo continúa sin dependencias externas.
- Se extrajeron las 38 acciones de máquina y las consultas de proyecto/materiales/estado a `autofact-render/src/controls.rs`. La FFI web y la interfaz nativa llaman a la misma implementación, no a reglas duplicadas.
- Compositor nativo con atlas de texto e iconos derivados de la web, sin parser SVG ni motor de fuentes/navegador en ejecución. Los recursos se incluyen en el ejecutable. Playwright solo se usa en herramientas de desarrollo para capturar la referencia y regenerar assets.
- Ventanas nativas de inventario, creación de un clic, catálogo, investigación y todas las clases de máquinas; carga/recogida, recetas, filtros, dirección, pausa y enlaces de estaciones. El laboratorio mantiene selección y confirmación separadas.
- Captura de entrada por modales; Escape cierra la interfaz sin terminar el proceso, V dispara el láser. Tab/Enter permiten recorrer/activar controles. La barra rápida permite reasignación desde el catálogo y guarda sus preferencias en `autofact-ui.cfg`.
- Mismos modelos CAD y shaders GLSL de mundo. Calidad de referencia: sombras 2048; opción nativa 4096 en Sistema → Gráficos de escritorio o `--hq`. La asignación se valida antes de reemplazar la textura anterior; si falla, se conserva la calidad previa. La calidad no cambia el mundo ni las reglas.
- Prueba real de OpenGL/EGL sin ventana ejecutada con Mesa llvmpipe: render 3D, composición del HUD, framebuffer válido, sombras 4096 y retorno a 2048, sin errores GL en la comprobación. Es una prueba con controlador de software, **no un benchmark de GPU dedicada** ni una prueba de la ventana interactiva en Windows/macOS.

## Evidencia disponible

- `cargo test --workspace`: **52 pruebas** (32 core + 20 render), sin fallos en la ejecución registrada. Las ocho nuevas pruebas del cliente comprueban inventario/catálogo, confirmación científica, captura de entrada, Escape, estaciones, controles contextuales, foco/barra y cobertura de assets.
- Replay nativo/WASM: **ocho guardados canónicos idénticos byte a byte**, incluyendo espera sin proyecto, cápsula, laboratorio local, pausa, segunda rama, recogida y recarga. Esto acredita esos checkpoints de estado; no se presenta como igualdad de toda la memoria ni como identidad visual.
- Siguen pasando `verify_v08.cjs` y `verify_v09.cjs` sobre el WASM recompilado.
- Capturas de mundo nativo en `verification/gpu/`; fixtures de UI y sus hitboxes en `verification/native-ui/`.
- Referencia web capturada con la misma investigación, existencias y viewport 1100×820 en `verification/reference/`.
- **El gate visual estricto NO pasa**: `verification/research-pixel-parity.json` registra **111 633 píxeles distintos de 826 800 (13,50%)** en el recorte 1060×780 de investigación. No hay tolerancia, reescalado ni umbral relajado. Los demás paneles todavía no tienen certificación de igualdad píxel a píxel.

### Compilación medida en este entorno

Con dependencias ya disponibles, la ejecución registrada tardó 15,55 s en compilar el ejecutable optimizado; 1,805 s en una compilación de desarrollo con cambios y 0,055 s al repetirla sin cambios. El ejecutable Linux medido ocupó aproximadamente 4,25 MB antes de empaquetar. Son observaciones de esta máquina, **no garantías de compilación limpia en otros equipos**. Véase `verification/build-times.json`.

## Qué falta para cumplir «sin ninguna discrepancia»

1. **Cerrar el gate visual:** tipografía/pesos/espaciado, rasterización y tamaño de iconos, bordes, botones, distribución y desplazamiento de paneles. El atlas actual es una reconstrucción, no un motor CSS completo.
2. **Completar la equivalencia del HUD:** telemetría eléctrica, progreso científico, indicadores, marcadores/herramientas del radar, avisos, textos y menús deben auditarse uno a uno. El HUD nativo actual no reproduce todavía todos los detalles del DOM.
3. **Auditar todas las interacciones:** importación/exportación y errores de archivos, zoom/foco al redimensionar, estados vacíos/llenos/bloqueados, atajos y foco, controles de cámara, accesibilidad y tamaños de ventana. Tener una acción compartida no certifica que todas las rutas de entrada sean equivalentes.
4. **Audio:** la presentación sonora web no ha sido trasladada en esta iteración.
5. **Windows y macOS:** el workflow de compilación/pruebas está preparado en `.github/workflows/native.yml`, pero no se ha ejecutado aquí. No hay binarios verificados para esas plataformas y faltan sesiones interactivas reales, empaquetado, firma y distribución.
6. **Calidad/rendimiento reales:** medir en GPU integrada y dedicada. El modo CPU sigue siendo un respaldo diagnóstico con mundo 2D, no una representación idéntica al cliente 3D.

Hasta cerrar estos puntos, el ejecutable se etiqueta **`v0.9-native-dev`**, no v0.10 terminada ni «paridad total». El tutorial/progresión v0.10 queda después de esta unificación, no mezclado con ella.

## Ejecutar

```bash
cargo run -p autofact-game
cargo run --release -p autofact-game -- --hq
cargo run -p autofact-game -- --help
```

El binario Linux incluido es x86-64, construido en este entorno; requiere un escritorio y controladores OpenGL 3.3 compatibles. Usa las bibliotecas de ventanas/gráficos del sistema, cargadas por los backends existentes. No se afirma compatibilidad con todas las versiones de glibc o distribuciones. En otros sistemas, compilar desde el código o usar los artefactos de CI una vez ejecutado.

Partida: `autofact.map`, compatible con `.map v11`. Preferencias: `autofact-ui.cfg`. Se escriben en el directorio de ejecución. F5/F9 guarda/carga; cerrar la ventana del sistema sale del juego.

## Reproducir verificaciones

```bash
cargo fmt --all -- --check
cargo test --workspace --locked
cargo check -p autofact-render --no-default-features
cargo check -p autofact-render --no-default-features --features window
cargo check --target wasm32-unknown-unknown -p autofact-web --lib

python3 scripts/check_native_reference.py
cargo run -p autofact-render --example parity_trace -- verification/trace
python3 scripts/web/bundle_web.py
node scripts/verify_native_web_trace.cjs
node scripts/verify_v08.cjs
node scripts/verify_v09.cjs

AUTOFACT_DUMP_EGL=1 LIBGL_ALWAYS_SOFTWARE=1 cargo test -p autofact-render egl_headless_phase2b1_verify -- --nocapture
cargo run -p autofact-render --example native_ui -- verification/native-ui
```

Las capturas del ejemplo nativo salen como PPM, para no añadir un codificador de imágenes al juego. Las herramientas de desarrollo pueden convertirlas con Pillow. `scripts/capture_native_reference.cjs` captura el modal web autoritativo y su geometría DOM; `scripts/compare_ui_pixels.py` produce la diferencia y devuelve código 1 mientras exista cualquier píxel distinto. El gate de procedencia de assets es independiente del gate visual: pasar el primero nunca significa pasar el segundo.


## Nueva auditoría completa: seis escenas

Véase `auditoria/LEEME_AUDITORIA.md` y el comparador autónomo `auditoria/comparador.html`.
Se capturaron la página HTML real y el framebuffer OpenGL nativo real (EGL fuera de pantalla, no ventana del sistema), antes/después de correcciones de inventario, catálogo, HUD y paleta del radar.

Las **seis escenas siguen fallando** el gate visual de tolerancia cero. El MAE RGB de pantalla completa del inventario bajó de 16.7127 a 7.6554; investigación quedó prácticamente igual y empeoró ligeramente (10.0267 a 10.0306). No equivale a un porcentaje de paridad aprobado.
Ensambladora y estación mantienen diferencias grandes de distribución; faltan desenfoque, tipografías, hito y herramientas completas del radar, entre otros detalles. Las 54 pruebas de biblioteca pasan (32 core + 22 render); las seis capturas adicionales pasan comprobaciones GL. El ejecutable Linux fue recompilado, pero no se certifica una sesión interactiva ni Windows/macOS.

Reproducibilidad: `scripts/capture_audit_web.cjs`, ejemplo `audit_fixture`, modo de auditoría del test EGL y `scripts/build_visual_audit.py --check` (sale 1 mientras falle la paridad). El ZIP de evidencia conserva originales, geometrías DOM, hitboxes, métricas y hashes; el ZIP de fuentes actualizado contiene las herramientas, pero no duplica las imágenes. Los informes previos corresponden a otra captura y no deben compararse directamente sin igualar resolución y recorte.


## Iteración 2 · ensambladora y estación

El estado actual está en `auditoria/LEEME_AUDITORIA.md`. Se corrigieron distribución y controles de las dos máquinas, layout según contenidos, tipografía monoespaciada, exclusión de hitboxes del HUD oculto y scroll independiente/recorte de destinos. No se cambiaron reglas del core ni la referencia HTML.

- Ensambladora: MAE pantalla completa de 12.1275 en la entrega anterior a **3.8421**.
- Estación: de 11.1862 a **3.1119**.
- Inventario: de 7.6554 a **6.2518**.
- Geometría: 13 controles de ensambladora a ≤0.578125 px del DOM; 12 de estación a ≤0.5 px. Esto NO es igualdad subpíxel ni un gate visual aprobado.
- **59 pruebas de biblioteca** (32 core + 27 render), 0 fallos; seis capturas EGL actuales sin errores GL. Linux recompilado.
- **Las seis escenas siguen fallando el gate de píxeles de tolerancia cero**. Persisten desenfoque/sombras/antialiasing, pesos de fuentes, HUD/radar, investigación y más estados/interacciones. Otras máquinas aún requieren su propia unificación de layout.

Las capturas nativas son framebuffers reales mediante EGL fuera de pantalla, no capturas de ventanas del sistema. Sin certificación interactiva Linux/Windows/macOS. El comparador permite ahora seleccionar también «Entrega anterior» en las dos máquinas para revisar la mejora sin confundirla con el antes inicial.


## Iteración 3 · composición nativa de modales

Se separaron el fondo y el primer plano de la UI. OpenGL compone mundo + HUD, aplica desenfoque Gaussiano separable (3 px en inventario/catálogo, 5 px en máquina/investigación), y superpone tinte, sombra y panel nítido. Las sombras se cachean con aproximación de tres filtros de caja. No se certifica identidad con Skia ni se añade dependencia de ejecución.

- Ensambladora: MAE 3.8421 → **2.3987**. Estación: 3.1119 → **1.9392**.
- Inventario: 6.2518 → **5.6698**. Investigación: 10.0306 → **9.2743**.
- La comparación nativo→nativo contra los PNG de la iteración 2 conserva exactamente el mundo sin modal y los interiores opacos de los cinco modales. Esto no es equivalencia HTML→nativo.
- **61 pruebas de biblioteca aprobadas** (32 core + 29 render). Auditoría EGL: seis capturas; verificación exacta de píxeles opacos del primer plano, color constante bajo ambos sigmas, impulso simétrico y redimensionado de targets. Smoke GL adicional de escenas/calidad 2048/4096 aprobado. Comprobación WASM y procedencia de assets aprobadas.
- Dos texturas temporales RGBA8 (6.88 MiB a 1100×820), reutilizadas. Coste y FPS en GPU física aún no medidos; no se prometen cifras de rendimiento.
- **Todas las escenas siguen fallando la igualdad exacta de píxeles.** Pendientes: rasterización/antialiasing y pesos de fuentes, ajuste de filtros/sombras, investigación, HUD/radar, más máquinas/estados, audio y validación interactiva de las tres plataformas.

Capturas: presentación OpenGL/EGL fuera de pantalla en Linux, no ventanas del sistema operativo. El comparador y `auditoria/LEEME_AUDITORIA.md` contienen el estado vigente; se conserva el informe anterior como `LEEME_AUDITORIA_ITERACION2.md`.


## Iteración 4 · investigación y tipografía

Se tomaron nuevamente las seis capturas reales del HTML y los seis framebuffers nativos. Investigación usa ahora pesos CSS 550/600/650, kerning y espaciado medidos, atlas de cuatro fases horizontales y SVG al tamaño de referencia. Se corrigieron selección, contador, mochila, recompensas, Investigar y mantenimiento en dos columnas; árbol y resumen tienen scroll independiente y hitboxes recortados. Sin dependencias nuevas de ejecución, sin modificar la referencia HTML.

- Investigación: MAE RGB de pantalla completa **9.2743 → 1.3776** (aproximadamente 85.1 % menos error). No es porcentaje de paridad.
- Las otras cinco escenas nativas permanecen **idénticas** a la iteración 3, 0 píxeles cambiados.
- Investigación: 9 controles comparados, máximo 0.8125 px de diferencia en x/y/ancho/alto frente al DOM visible.
- **64 pruebas de biblioteca** aprobadas (32 core + 32 render), seis capturas EGL adicionales y comprobaciones del compositor aprobadas, release Linux y check WASM aprobados.
- Comparador probado en Chromium: seis escenas por tres versiones, superposición/diferencias/originales y cero errores JS.
- **Las seis escenas siguen fallando la paridad de tolerancia cero.** Investigación aún tiene un 13.803 % de píxeles distintos; quedan rasterización, contornos, sombras, adaptación estrecha, HUD/radar y otras máquinas/estados.

Capturas nativas EGL fuera de pantalla, no ventanas del sistema. No se certifican todavía Windows/macOS, GPU física, audio ni sesión interactiva. Véase `auditoria/LEEME_AUDITORIA.md`; el informe de la entrega previa se conserva como `LEEME_AUDITORIA_ITERACION3.md`. El gate de regresión actual es `check_research_regression.py`; el anterior test de composición permanece histórico.


## Iteración 5 · contornos y líneas base de investigación

Se incorporó cobertura subpíxel de curvas/bordes, coordenadas fraccionarias y recorte de las esquinas del modal contra el fondo real. Se corrigió el orden de redondeo de líneas base CSS y se midieron seis casos DOM de forma independiente. Sin cambiar el HTML, reglas del core ni dependencias de ejecución.

- Investigación: MAE **1.3776 → 0.5617** (59.2 % menos error medio).
- **Advertencia:** los píxeles distintos subieron **13.803 % → 13.982 %**, aunque baja su magnitud media. La igualdad exacta sigue FALLANDO; no se presenta el MAE como porcentaje de paridad.
- Las otras cinco escenas nativas permanecen idénticas a la entrega previa, 0 píxeles cambiados.
- **68 pruebas** aprobadas (32 core + 36 render), seis capturas EGL actuales y smoke EGL adicionales, release Linux y check WASM aprobados.
- Geometría de investigación sin regresión: 9 controles, máximo 0.8125 px; seis líneas base DOM/nativas coinciden en píxeles de dispositivo. Comparador probado sin errores JS.

Los contornos son una aproximación de cobertura muestreada, no una afirmación de rasterización idéntica a Skia. No se han medido FPS de GPU física ni certificado ventanas/interacción Windows/macOS/Linux. Estado actual y pasos de reproducción en `auditoria/LEEME_AUDITORIA.md`; capturas nativas OpenGL/EGL fuera de pantalla. **Las seis escenas siguen sin aprobar el criterio exacto.**

## Auditoría funcional comparativa · posterior a iteración 5

**No hay equivalencia funcional completa.** Se ejecutaron 22 escenarios y 178 checkpoints contra la UI DOM/WASM y el harness real DesktopUi/input: 161 conformes, 12 divergentes y 5 controles no ejercitados por estar ausentes en ambos clientes. 175 guardados canónicos coinciden byte a byte; eso no equivale a memoria ni interfaz completas iguales.

Hallazgos aún NO corregidos:

1. **Alta:** cancelar un lote persistido no-staged de tres unidades cancela una en nativo, pero todas en web: devuelve 2 placas frente a 6 y deja dos tareas frente a ninguna. Tres checkpoints divergentes, incluido guardar/cargar.
2. **Media:** al copiar ocho tipos de máquina, nativo cierra/deselecciona el inspector y web lo conserva abierto. Ocho checkpoints con estado de interfaz diferente, aunque el guardado coincida.
3. **Baja:** Recoger en horno aparece con condiciones diferentes (entradas frente a salidas). Un checkpoint de disponibilidad distinto, sin mutación de partida en el clic ensayado.

Las 68 pruebas de biblioteca pasan, la traza adicional nativo/WASM de ocho checkpoints coincide y las regresiones WASM v0.8/v0.9 pasan. No bastaban para detectar estas discrepancias. Informe vigente: `auditoria-funcional/informe.html`; evidencia y reproducción: `auditoria-funcional/LEEME.md` y `/home/user/autofact_auditoria_funcional.zip`.

No se cambió el juego durante la auditoría. Web ensayada mediante manejadores DOM programáticos, con draw calls suprimidos y dt controlado; nativo mediante input/hitboxes sin ventana. Selección del mundo por proyección e input Session/WASM. Persistencia en memoria, no disco/diálogos F5/F9. Las sesiones OS Windows/macOS/Linux, audio, GPU física, partidas largas y cobertura completa de controles siguen pendientes.

## Correcciones de la auditoría funcional · estado vigente

Se corrigieron los tres grupos encontrados en la auditoría anterior, limitando los cambios del juego a `desktop_ui.rs`: cancelación de todo el lote; conservar inspector al copiar máquinas generales (mantener el cierre especial de laboratorio); ofrecer Recoger en horno solo con salida producida. HTML, core, WASM publicado y assets permanecen sin cambios.

**Batería actual: 24 escenarios, 186 puntos; 180 conformes, 0 divergentes, 6 no ejercitados. Los 186 guardados canónicos coinciden.** Se retuvieron los 178 puntos anteriores y se añadieron 8. El sexto no ejercitado es el botón del horno sin salida, ahora ausente en ambos; un caso positivo nuevo sí recoge placas y verifica después su desaparición. Se corrigió el oráculo previo de copiar a `modal=true`, el comportamiento HTML ya observado, sin quitar de la comparación exacta selección, herramienta ni modal.

- **72 pruebas de biblioteca aprobadas** (32 core + 40 render). Cuatro regresiones nuevas, con evidencia roja antes del arreglo y verde después.
- Traza core nativo/WASM de ocho checkpoints idénticos y regresiones WASM v0.8/v0.9 aprobadas.
- Release Linux recompilado y check WASM aprobados.
- Seis capturas EGL nativas de control conservadas exactamente frente a la entrega visual anterior; no equivale a aprobar paridad de píxeles con HTML.
- Gate funcional de esta batería: salida **0**. Gate visual estricto: sigue fallando, no se cambió su tolerancia.

Véase `auditoria-funcional/informe.html` y `LEEME.md`. La auditoría previa y sus 12 divergencias se conservan como historial, no como estado actual. **Esto no certifica paridad funcional universal, ventanas/interacción Linux/Windows/macOS, guardado real en disco, audio, GPU física ni partidas largas.** La cobertura debe seguir ampliándose.


## Revisión 2 · persistencia real y teclado · estado vigente

La sección anterior documenta la entrega funcional previa. Se amplía ahora a disco real Linux mediante un adaptador compartido por GPU, CPU y menú: temporal exclusivo en el mismo directorio, escritura, sync de archivo y rename; sin promesa de resistencia absoluta a cortes eléctricos. Q copia y cierra como la web; el botón Copiar conserva su comportamiento anterior.

- **82 pruebas de biblioteca (32 core + 50 render)**: 9 pruebas nuevas del adaptador de disco y 1 regresión de Q, con evidencia roja/verde.
- **7 escenarios / 30 puntos nuevos comparados: 30 conformes, 0 divergentes, 0 no ejercitados, 30 guardados idénticos.**
- Batería previa repetida: **24/186, 180 conformes, 0 divergentes, 6 no ejercitados, 186 guardados iguales**; traza nativo/WASM y regresiones v0.8/v0.9 aprobadas.
- F9 con slot web vacío desde init y 6 importaciones WASM caracterizadas. La web usa memoria; no se afirma persistencia después de cerrar el navegador.
- Release Linux recompilado, check WASM y seis controles EGL nativos exactos aprobados. **Gate visual estricto HTML aún fallido.**

**Riesgo pendiente confirmado:** el parser admite mapas parciales; archivos vacíos, solo cabecera o truncados entre registros completos pueden reemplazar el mundo con éxito. Los errores sintácticos reconocidos ensayados conservan el mundo. No se cambió core, HTML ni WASM publicado. Informe actual de la ampliación: `auditoria-persistencia/informe.html`; alcance y reproducción: su `LEEME.md`. Sin ventana OS, pruebas físicas de energía/disco lleno, Windows/macOS ni paridad universal certificadas.


## Revisión 3 · integridad de archivos nativos · estado vigente

Se refuerza únicamente `native_storage.rs` respecto de la revisión 2. Los nuevos guardados incluyen versión, longitud en bytes, CRC32 IEEE y cierre en comentarios compatibles con `.map`. El adaptador valida antes de entregar el mapa al parser. Se rechazan archivos vacíos o solo comentarios, nuevos y antiguos. Se mantiene temporal+sync de archivo+rename; un guardado vacío fallido no sustituye el anterior.

**89 pruebas de biblioteca (32 core + 57 render), 16 del adaptador de disco, incluidas 7 nuevas de integridad.** La matriz de archivos reales tiene **11 casos que cumplen la política: 3 compatibles y 8 diferencias protectoras intencionadas**. La web acepta esos ocho archivos rechazados por el escritorio; no se presenta esta divergencia explícita de validación como paridad. Se verifica ida/vuelta nativo→WASM publicado→export web→carga nativa con mapa idéntico.

Se repitieron 24/186 (180 conformes, 0 divergentes, 6 no ejercitados) y 7/30 conformes; las ocho diferencias anteriores pertenecen a una matriz independiente. Traza core y WASM v0.8/v0.9 aprobados. Release Linux, check WASM y seis controles EGL exactos aprobados. HTML, plantilla web, WASM publicado y core siguen sin cambios. **El gate visual estricto HTML sigue fallando.**

Límites: los mapas antiguos/web sin marcas y con registros se admiten por compatibilidad; sus truncamientos entre registros completos no pueden distinguirse de mapas parciales intencionados. CRC32 detecta daños accidentales, no es autenticación ni protección contra todo daño posible. Exportar desde web elimina las marcas; guardar después en nativo vuelve a añadirlas. Sin garantía física de energía, fsync de directorio, copia rotatoria, diálogos/ventana OS, Windows/macOS, GPU física, audio ni partidas largas. Informe actual: `auditoria-integridad/informe.html`; alcance, política y reproducción: su `LEEME.md`.
