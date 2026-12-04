# r9 — candidato experimental: consultas del radar/HUD

**Estado: cambio de fuentes validado localmente; NO versión promovida ni mejora certificada en Windows/RTX.** No se entrega un EXE nuevo en este hito. Los binarios r7 y Alpha13 y la carpeta corregida de pruebas del usuario permanecen intactos. No repetir los pilotos 00/01/02 existentes para medir este candidato: usan el EXE anterior.

## Motivo

El perfil físico del usuario mostró HUD CPU ≈2,87–2,90 ms en la escena recibida, pero no identifica por sí solo una función responsable dentro del HUD. La inspección y el A/B local detectaron un coste reducible en `Session::pack_minimap`: la rejilla de 64×44 consulta cuatro celdas por muestra, y para localizar flora/restos repetía búsquedas lineales en los props del chunk. No se atribuye todo el coste físico al radar.

## Cambio aislado

`crates/autofact-render/src/lib.rs`, método `pack_minimap`:

- Construye en cada llamada una tabla temporal acotada de 128×88 bytes (11 KiB) para los props de los chunks visibles y explorados.
- Recorre los props una vez por chunk en lugar de repetir la búsqueda lineal por celda.
- No conserva caché entre fotogramas: talar, construir, pavimentar, explorar, cargar o cambiar de mundo se refleja en la siguiente llamada.
- Conserva primer prop coincidente, tipos ignorados, coordenadas cosechadas, niebla, precedencia de entidades/recursos/losas/EV07 y superposición posterior de camiones. Maneja posiciones de chunk negativas y conserva el contrato de slices cortos y bytes sobrantes.
- No cambia arte, colores, tipografía, controles, simulación, guardados, sombras, geometría, VSync ni objetivo de 60 FPS.

La referencia original se conserva literalmente en `diseno/hud-r9/minimap_referencia_r8.rs.txt` y se compila exclusivamente en tests. El selector A/B y las funciones de referencia NO existen en builds normales del juego. Se compara fuente contra fuente en el mismo binario de tests; no se compara un EXE recompilado con el archivo histórico r7.

## Ensayo previo descartado

La rasterización de rectángulos por tramos/fila pasó 20.000 casos diferenciales, mezclas alfa y 432 comparaciones de UI, pero el ahorro fue pequeño e irregular en el benchmark local. Se restauró íntegramente el rasterizador original. Sus fragmentos y resultados quedan como evidencia del descarte, no como optimización incorporada.

## Medición CPU local — dibujo COMPLETO del HUD de fondo

Release, Linux x86_64, demo fija. 40 dibujos de calentamiento por camino; lotes de 60 dibujos; 16 lotes por camino y configuración, orden ABBA/BAAB alternante, dos rondas separadas. Cada valor es la mediana de los promedios de lote. No es un percentil de frames individuales ni FPS del juego.

| Ventana / escala | Ronda | Referencia ms | Candidato ms | Menos tiempo CPU |
|---|---:|---:|---:|---:|
| 1280×720 / 100% | 1 | 2,9402 | 1,8611 | 36,70% |
| 1280×720 / 100% | 2 | 2,6378 | 1,7400 | 34,04% |
| 1920×1080 / 100% | 1 | 3,3968 | 2,2449 | 33,91% |
| 1920×1080 / 100% | 2 | 2,7907 | 1,8544 | 33,55% |
| 1280×720 / 150% solicitado | 1 | 4,7130 | 3,6311 | 22,96% |
| 1280×720 / 150% solicitado | 2 | 4,6294 | 3,4386 | 25,72% |

La escala solicitada puede reducirse por ajuste automático a la ventana, como antes. Los tiempos absolutos varían con la máquina compartida. La tendencia se repite, sin reclamar significación estadística ni extrapolación al Ryzen del usuario. No aplicar estos porcentajes a sus 2,9 ms físicos ni a sus FPS.

## Validación realizada

- Suite release del workspace: **272 tests pasados, 0 fallidos, 2 ignorados** (benchmark opt-in y perfil de movimiento opt-in). El benchmark del HUD se ejecutó aparte; el perfil de movimiento no se ejecutó.
- **432 comparaciones exactas de capas UI**: 4 tamaños (640×480, 800×600, 1280×720, 1920×1080), 3 escalas solicitadas, 12 estados (juego, pausa, texto grande, ajustes, inventario, mapa, sistema, inicio, laboratorio, flujo, construcción y foco), fondo/primer plano/compositor CPU. Píxeles, hits y viewports iguales, mundo y cámara sin cambios por dibujar.
- **247 comparaciones directas del radar**: cinco semillas, orígenes negativos y bordes de chunk, niebla/exploración, construcción/demolición, recursos, losas, avance de simulación, guardado/carga y reemplazo de mundo. Test adicional de props duplicados, ignorados, cosechados, inválidos, losas, ocupación y EV07.
- **72 casos OpenGL de composición final completa**, A/B/A: 36 a 1280×720 y 36 a 1920×1080, escalas 100/125/150, día/noche y seis estados UI. **0 píxeles distintos y 0 diferencias al repetir referencia.** Backend: Mesa llvmpipe LLVM19.1.7, no la RTX física. Comprueba HUD final, a diferencia del antiguo gate r8 que comparaba sólo el FBO de escena.
- Gate EGL general con calidad alta: ejecutado explícitamente, error GL 0 y mundo sin cambios.
- `cargo check -p autofact-web --target wasm32-unknown-unknown --locked`: correcto. No equivale a ejecutar navegador/WebGL.

## Reproducir

Instalar Rust y el target `wasm32-unknown-unknown`; para EGL se necesitan Linux/Mesa/libEGL. Ejecutar sin otros benchmarks/compilaciones simultáneos:

```sh
sh scripts/validate_hud_r9.sh /ruta/absoluta/carpeta-vacia
```

Evidencia ejecutada en este hito: `diseno/hud-r9/RESULTADO.json` y `diseno/hud-r9/evidencia/`. El script de gate fue agregado tras las ejecuciones equivalentes manuales; no se afirma una segunda ejecución integral del wrapper.

## Condiciones pendientes para promover

1. Construir un par Windows referencia/candidato con el mismo compilador/configuración y un único cambio funcional.
2. Validar ejecución, cierre y equivalencia en Windows; preparar un kit A/B que conserve la corrección de handle del usuario.
3. Medir antes/después en el PC físico sin confundir límite de 60 FPS con capacidad libre. Mantener la batería normal como referencia; distinguir perfil diagnóstico de throughput.
4. Aceptar sólo si no hay regresiones visuales/funcionales y la reducción se reproduce. No ampliar todavía conclusiones a cualquier fábrica, interior o tamaño de mundo.

No se acepta todavía una mejora en el producto final ni se suman porcentajes con experimentos históricos.

## Hito posterior: kit A/B Windows construido y entregable

Ya se construyeron los dos EXE emparejados y se preparó `Autofact-HUD-AB-r9-piloto1.zip` (no confundir con el ZIP anterior sólo de fuentes). Detalles, hashes y límites: `diseno/hud-r9/windows-ab/`. Ambos juegos exactos pasaron arranque/demo/perfil/cierre0 con APIs Win32 bajo Wine y la suite Windows final dio275pasados/0fallos/2ignorados con localeUTF8. El piloto conserva el handlefix del usuario y fue comprobado con parser/C#/autopruebas/mocks en PS7Linux. La batería nueva16arranques en PS5.1/Windowsfísico sigue pendiente: A/Btodavía no aceptado.

La referencia A es una NUEVA recompilación emparejada, no el EXE histórico r7. OrdenABBABAAB por cada modalidad:8normales+8perfilesCPU,4repeticionesporvariante/modalidad. Demo/díafijo/marcha/Focus,5swarmup/≥30s. Mantiene límite60/VSync. No interpretar perfil como GPUtimers ni mezclarFPSnormales/perfil. No pedir al usuario que repita kitsanteriores; usar01_COMPARAR_HUD_AB.cmddelkitnuevo.
