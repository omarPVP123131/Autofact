# Flujo4-r5 — conexiones físicas y evidencia visual 1080p

Candidata aislada, experimental, no alpha14. Alpha13 y partidas personales fuera del ámbito. Continúa r4 sin modificar core ni reglas, prioridades, recetas o formato de saves.

## Problemas encontrados y solución

1. La garganta trasera/lateral del horno y las bocas de ensambladora/extractor contenían piezas sólidas a la altura de la carga. Se conservan las carcasas/estructura pesada superior y se abren sólo corredores de transferencia en el perímetro inferior.
2. Las ensambladoras de 3×3/4×4 escalaban la carcasa 2×2 y sus dos bocas. Eso no corresponde a sus tres/cuatro celdas de salida y elevaba los puertos respecto a la cinta. Dos variantes opacas nuevas conservan el escalado del cuerpo superior, pero reconstruyen las bocas a separación real de una celda y altura fija del transporte.
3. Las entradas admitidas por reglas son tres caras; salida es la cara frontal. La malla del horno/ensambladora tiene gargantas por celda en las cuatro caras; el extractor sólo en su salida frontal. No se agregan edificios ni reglas de aceptación.

## Geometría y sombras

`build_ported_machine`: construye el modelo industrial original en un builder temporal; escala la carcasa de ensambladoras grandes, añade suelo bajo, jambas, dintel y pequeñas bandas ocres, y resta prismas de garganta mediante recorte de polígonos contra seis planos. Conserva atributos de vértice interpolados sin reaplicar pátina. Vuelve a triangular conservando orientación y elimina degenerados.

El recorte se calcula una vez al construir la biblioteca de mallas, no por frame. No agrega fragment-discard por boca, buffers por objeto ni nuevos pases. Mundo y sombras comparten la malla opaca resultante. La altura/canal de entrada no depende del tamaño del tier.

Importante: los marcos de puertos vecinos también pasan por el recorte. Un primer intento los añadía después y una jamba lateral invadía el corredor de otra cara; el test lo detectó. Se corrigió antes de la validación final.

La prueba de holgura es conservadora: exige separación del AABB de cada triángulo del prisma de garganta de carga a z=.181..419, ancho ±.245 y profundidad .39. Se aplica a cada celda de los cinco cuerpos (extractor, horno y tres tiers de ensambladora), en cuatro rotaciones. También exige geometría finita, estructura superior y partición opaca coherente. No certifica el interior completo, crisol, ventilador, barrena, soldador u otros accesorios separados, todos los objetos, ni ausencia universal de clipping en cada vista. En particular, el ventilador lateral y las canaletas del crisol deben incluirse en una revisión futura de volumen interior; esta prueba sólo garantiza los cinco cuerpos principales enumerados, no toda la máquina ensamblada.

Se añaden `AssemblerBodyMk2/AssemblerBodyMk3` antes de las mallas translúcidas. MESH_COUNT pasa de 60 a 62; FIRST_TRANSLUCENT de 57 a 59; cabecera interna de escena de 244 a 246 floats. Nativo la deriva de COUNTS_OFFSET+MESH_COUNT; plantilla web actualizada, con test de coincidencia y compilación Wasm. No equivale a validar WebGL en navegador.

## Referencia

Se recompiló r4 antes de editar. ELF SHA256 `2510821e32e4be69b19da049d9aa7dba5ad4623c8c9bf32e8b9a5e8a52fa64dc`, idéntico al r4 entregado. Mallas y render lib previos preservados en evidencia. Referencia posterior a flujo4; no cierra caída histórica −6.54 %.

## Evidencia visual: requisito del usuario

No basta texto. Cada cambio visual debe mostrarse con capturas grandes y GIFs dentro del HTML. Capturas nativas 1920×1080, sin ampliar pequeñas; cámara macro real (zoom hasta 4.5), edificio encuadrado y controles para tamaño nativo/desplazamiento/descarga. Las imágenes del HTML mantienen resolución nativa en JPEG calidad alta, sin reducción; PNG originales en evidencia.

`review_physical_ports_r5.py` opera el juego nativo por entrada del SO sobre DISPLAY=:100 (Xvfb 2560×1440) y datos temporales aislados. No inyecta comandos de simulación por QA. Fixture importada con potencia desactivada y buffers iniciales válidos; nunca presentarla como partida nueva con costes.

Matriz: extractor, horno y ensambladora Mk.1 × cuatro orientaciones; Mk.2/Mk.3 al este: 14 casos. Captura producto final en silo, carga visual en movimiento, congelación de World en pausa y actividad al reanudar. Graba cada frame observado durante ~8 s, con tiempos de captura. Para horno/ensambladoras al este, cámara opuesta y ~6 s adicionales de entrada. Día y noche se capturan a 1920×1080.

GIFs: recorte nativo 1280×720 de esa ventana, sin ampliar ni interpolar. Paleta compartida de 256 colores para evitar ruido de paleta temporal; intervalos de captura cuantizados a 10 ms. El HTML incluye siete fragmentos de hasta 4.5 s (tres máquinas y tres tamaños de ensambladora al este, más entrada de horno/Mk.1); conserva velocidad/cadencia de los frames seleccionados. Clips completos de 18 vistas en evidencia. Son grabaciones reales, no barridos de fases.

Primer encuadre de prueba recortaba parte del edificio por inercia de arrastre. No se presenta como toma final. Se implementó arrastre lento sobre terreno vacío y comprobación de posición antes de grabar. Logs y capturas de intentos se conservan en evidencia, fuera de la matriz final.

## Gate y entrega

`validate_render_r5.sh`: tests Linux, release Linux/Windows, tests Windows bajo Wine, helper, EGL, pausa/estados/partida nueva con costes Linux/Wine, compilación Wasm, matriz nativa 1080p, perfiles de once etapas y seis ventanas alternadas de 30 s en marcha frente a r4. Secuencial: sin otras compilaciones o pilotos durante benchmark.

La regresión diferencial de r4 frente a los sistemas originales r3 sigue en suite, al igual que contienda/bloqueo/conservación. EGL conserva 60 renders de entrada/salida y dos ganadores de contienda con igualdad de instancias de carga marcha/pausa/reanudación, World intacto y GL error cero. No se afirma igualdad de todo framebuffer ni de todas las sombras.

`package_render_r5.py` exige hashes exactos de los pilotos y referencia, 14 casos/32 capturas y siete GIFs embebidos. HTML semántico, sin Markdown literal. Lanzador Windows usa partidas-candidata en carpeta nueva. Genera fuentes limpias y evidencia dividida si excede límite. Subir → verificar tamaño/MD5/parent mediante get_file separado → limpiar target/capturas/logs/staging/toolchains regenerables. Mantener código/assets/docs y sólo el HTML del visor como excepción.

## Límites pendientes

Windows/GPU/DPI físico; validación WebGL real; referencia histórica pre−6.54 %; interior completo de máquinas, todas las vistas/objetos y sombras; vídeo de tiers grandes en cuatro orientaciones. Registro de r4 no amplía cobertura a brazos/splitters/subterráneas/depósitos/camiones. Fixtures de detalle no prueban costes/progresión; piloto independiente de partida nueva sólo hasta cadena y ampliación.

## Incidencia de compilación Wasm y repetición exact-bin

El primer gate llegó a los pilotos Linux/Wine aprobados y se detuvo al comprobar Wasm: `production_diagnosis` importaba `hud_feedback`, pero ese módulo de diagnóstico de sólo lectura estaba excluido por `cfg` de Wasm. Se hizo compartido; Wasm compila. Esto no cambia reglas ni añade acceso del navegador al SO.

Al recompilar, el ELF Linux permaneció byte a byte idéntico; el EXE Windows cambió de hash. Por eso `continue_render_r5.sh` repite tests y todos los pilotos nativos Windows en el EXE final, conserva los anteriores en `antes-fix-wasm-pilotos`, y continúa con la matriz 1080p y las mediciones. No se usan pilotos de un EXE anterior para aprobar el empaquetado final. Se conserva el log del gate interrumpido, sin contarlo como gate aprobado.

Resultados finales: 265 tests Linux / 268 Windows bajo Wine. Por plataforma: 11 checks de pausa, 9 estados y 31 partida nueva/costes. Matriz 1080p: 14 casos, 28 checks, 32 PNG nativos 1920×1080 y 18 grabaciones GIF 1280×720. Reporte con siete fragmentos de grabación real y las 32 capturas. Gate final reanudado exit 0 (`R5_VALIDACION_COMPLETA`), Wasm compila, EGL 60 renders aprobado.

Mediana r4 4.187323908 → r5 4.256908173 FPS, +1.6618 %. Dato orientativo sobre Mesa, no significación estadística ni cierre de −6.54 % histórica.

Recibos: `diseno/RECIBOS_RENDER_R5.json`, emitido después de verificación independiente. Las fuentes empaquetadas preceden al recibo final para evitar autorreferencia.

Binarios finales:
- `target/release/autofact`: SHA256 `7adb58eaea573f03abb394c7003a7680917203c193ad2786008d91702d21db87`
- `target/x86_64-pc-windows-gnu/release/autofact.exe`: SHA256 `6028cc37c8f694b272b084ad5d59b40ad41e78056226c3248c1d5dd85d74eb85`
