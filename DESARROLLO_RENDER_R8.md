# r8 — referencia histórica y perfil de fábrica en marcha

Estado de trabajo: investigación de rendimiento; no Alpha14 ni promoción a estable. No se tocan partidas del jugador ni Alpha13. Toda ejecución usa directorio de datos temporal aislado.

## Referencia recuperada

Se descargaron las tres partes del respaldo `autofact-flujo4-delta-con-evidencia.zip` desde Drive y se reconstruyó el archivo de 173046925 bytes, SHA256 `60017744cd6107e48acec1eb80a01dc9077b98ba65aed5a73dc8834739d66b0c`. Se comprobaron todos sus miembros contra SHA256SUMS.txt.

`benchmark-before/autofact` tiene SHA256 `8db28b9930bff97fcc473282804fb27d86a32a38a44fda3ab11148ebf41d1876`, idéntico al de las tres muestras «before» del resultado original `pruebas-flujo4/rendimiento-marcha/resultados.json`. El ejecutable «after» histórico era `57b0d19cf19620384b911ad4fa5ba8472955d43427f01d3a6531be46b006cabb`.

El resultado original fue −6.536210833959388 % (3.706372506970028→3.464116185622561 FPS), con ventanas reales de aproximadamente 8.08 segundos. No atribuirle retrospectivamente ventanas de 30 segundos. El registro crudo determina el método real.

Se recompiló la fuente r7 actual con Rust1.100.1 aislado. El ELF obtenido (`167f1d3214b187cacea42d6ecf1d8897e9e0ce7cdab3e90ac244f49664e9fd1c`) NO coincide byte a byte con el ELF r7 archivado (`469c58662ec46ec412068e771ed26bba34bda1edb54f67f99db9d40440417af7`); se llama r7 recompilada, no r7 exacta. No se atribuye una causa al cambio de hash sin comprobarla. La atribución de la optimización usa esa recompilación como baseline bajo el mismo entorno/toolchain, y la referencia histórica sí se recuperó byte-idéntica.

Comparación nueva histórica→r7 recompilada: seis ventanas balanceadas de 30 s, medianas 4.995042854036597→4.9935505114253305 FPS (−0.02987647263247295 %). La caída −6.54 % no se reproduce con esas medianas en este entorno. Eso no es prueba estadística ni certificación de recuperación en otros PCs, GPU/Windows físicos o fábricas mayores. No sumar porcentajes de sesiones distintas.

## Perfil inicial real en marcha

Dos modos opt-in: envío CPU y pared serializada con glFinish. El segundo cambia el solapamiento y NO mide timestamps GPU. Perfil de 30 s por modo después de calentamiento. Medianas del modo serializado:

- actualización0.153143 ms;
- preparación de escena0.417844 ms;
- subida de instancias0.018896 ms;
- sombras45.202307 ms;
- mundo147.361515 ms;
- partículas0.415839 ms;
- HUD CPU3.569046 ms, GL7.261878 ms.

Los ~97.8 ms atribuidos al envío HUD sin glFinish incluyen esperas pendientes: no son tiempo puro de dibujar el HUD. La simulación no es el cuello de botella observado en este demo/software.

## Experimentos dirigidos

1. Maquinaria antes de los tres suelos (FoundationPad, AlienTerrain, SlabTile). Rechazado por comparación exacta: 42/48 casos cambian, 129 píxeles en total, como máximo5 por caso. No se hizo pasar como equivalencia perfecta.
2. Sólo AlienTerrain al final. Rechazado: 48/48 casos cambian, 339 píxeles en total, máximo12 por caso. Se conserva el orden original.
3. Pase previo de profundidad opaca, shader mínimo y offset positivo provisional (factor1/unidad1), seguido del pase original PBR con LESS y mismo orden. El offset pone la profundidad provisional detrás de la superficie real; el pase de color conserva su prioridad y escribe su profundidad original. Se mantienen geometría, materiales, resolución, luces, partículas y sombras. Los marcadores translúcidos permanecen fuera de la precarga. En el código final queda desactivado por defecto y sólo se solicita con `AUTOFACT_R8_PREPASS=1`; no es una optimización promovida.

El primer control A/B/A de presentación detectó una caducidad de toast HUD en una repetición A→A (12503 píxeles), aunque A y B coincidían en las48 parejas. Se separó correctamente la comparación de escena real (FBO de mundo+partículas) del HUD con reloj de pared. No se toleran diferencias de escena para ocultar ese problema de arnés. La matriz final compara48 escenas a1920×1080, tres composiciones de fábrica, cuatro yaws, día/noche y dos zooms; exige escena empaquetada idéntica, framebuffer de escena idéntico, repetición A idéntica, World intacto y GL error0. Las imágenes de este test son renderizaciones de fixture sin HUD, no vídeos de una partida. Se deben acompañar de captura nativa real en marcha.

El pase previo es una hipótesis de optimización: conservarlo sólo si pasa equivalencia y mejora las mediciones aisladas. No asumir que siempre gana: añade trabajo geométrico y puede empeorar otra GPU/escena.

## Reproducción y límites

- `scripts/setup_native_toolchain.sh`; Xvfb :99,2560×1440, xdotool, Mesa, Python/Pillow.
- Sin compiladores ni otros pilotos durante mediciones.
- `AUTOFACT_BENCH_LIVE=1 AUTOFACT_BENCH_SECONDS=30 python3 scripts/benchmark_factory_flow.py REFERENCIA CANDIDATA SALIDA`.
- `AUTOFACT_PROFILE_SECONDS=30 python3 scripts/profile_render_native.py BINARIO SALIDA`.
- `AUTOFACT_DUMP_EGL=1 AUTOFACT_R8_EQUIVALENCE=SALIDA cargo test -p autofact-render --release egl_headless_phase2b1_verify -- --nocapture`.
- `AUTOFACT_R8_EQ_SMOKE=1` limita el mismo test a4 escenas; nunca contar el piloto como matriz48.

Ninguna de estas medidas certifica GPU/Windows/DPI físicos, navegador WebGL, diversión/progresión completa ni todas las vistas/fases del interior. Mantener experimental, conservar intentos fallidos y resultados crudos en Drive; subir→get_file independiente→borrar generados. La referencia recuperada ya tiene respaldo remoto: no dejar una segunda historia permanente local.

## Decisión tras medir

- Pase previo completo: 4.862551409176998→4.528148345222659 FPS (−6.877111125719438 %). Rechazado, aunque las48 parejas de escena eran idénticas. El pase mundo serializado subió a160.29008 ms.
- Pase previo selectivo de11 cuerpos opacos grandes: 4.925992854080433→4.994213081113489 FPS (+1.3849030856093458 %), con dispersión temporal relevante (ver seis muestras crudas). Mundo serializado140.558747 ms, pero también cambió el coste observado de sombras42.181136 ms; no atribuir causalidad a toda esa diferencia. Mejora no establecida de forma robusta: no se activa por defecto ni se emite una candidata nueva.
- Ambas variantes medidas tienen su ELF exacto, fuentes y hashes en evidencia; no confundirlos con el binario diagnóstico final, cuyo experimento es opt-in.
- Se conserva la candidata r7 Windows ya entregada. No hay nueva promoción ni sustitución de Alpha13. El código final sólo añade la herramienta experimental desactivada y su matriz de equivalencia/regresión.

Los IDs de los11 oclusores se expresan mediante MeshId en el código final, no como índices sueltos: extractor, horno, silo, cápsula, tres tiers de ensambladora, laboratorio, acople, generador y depósito. Esto no añade ni modifica edificios; únicamente selecciona mallas existentes para una prueba de dibujado opt-in. Los píxeles se comparan sin cambiar World y los marcadores/transparencias quedan fuera del pase previo.

Las capturas finales muestran la ruta conservada por defecto, no una mejora que se activó a escondidas. Son fixtures aisladas de horno y Mk.3 al este, con tránsito real día/noche/vista opuesta y pausa; no se repite toda la matriz r7 ni la progresión con costes. Las pruebas Wine de esta auditoría son suite Rust; no se atribuyen pilotos Windows físicos ni de partida nueva que no se ejecutaron.

## Puerta final y entregables

269tests Linux /272Wine, Wasm, EGL60 y48comparaciones nativas1920×1080 aprobados; pausa Linux11, estados9 y dos casos nativos reales de flujo (horno/Mk.3 E),6GIFs y12PNG. La matriz de equivalencia guarda96PPM originales de escena. El reporte principal selecciona8 de esas imágenes sin HUD y las diferencia de las12capturas nativas con HUD;20imágenes1920×1080 más6GIFs nativos1280×720. No hubo pilotos Windows de partida nueva en esta auditoría; no atribuirlos.

Se corrigió una aserción negada incorrectamente en el test nuevo que excluye suelo/rodillos/cables del conjunto de oclusores. El intento fallido se conserva fuera de los logs finales aprobados. El test también exige que la solicitud del experimento sea opt-in exacto y no se active con ausencia de variable,0 otrue.

El archivo de evidencia usa blobs deduplicados SHA256 e índice de todas las rutas originales/modos; se verifican hashes de todos los objetos y CRC. RESTAURAR.py recupera los bytes originales sin pérdida. Los paquetes/reportes no se conservan localmente después de verificar Drive; única excepción: HTML principal en raíz para visor.
