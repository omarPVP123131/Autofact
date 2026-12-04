# Flujo4-r4 — origen real de las entregas

Candidata experimental, no alpha14. Alpha13 y partidas del jugador fuera del ámbito. Continúa r3 sólo en la ambigüedad de dos productores hacia una cinta. No remodela edificios ni HUD.

## Diseño

- `BeltTransfer` en core: identificadores generacionales de origen/destino, celda, dirección y tipo. Sólo se emite después de `try_accept_item == true` y si el receptor aceptado es cinta. Se instrumentan extractores, hornos y ensambladoras; nunca intentos fallidos ni receptores no cinta.
- `World::step` y `step_with_belt_transfers` comparten `step_observed`, con idéntico orden de sistemas: artesanía, potencia, cintas, subterráneas, brazos, splitter, ensambladora, investigación, horno, extractor y depósito/camión. El paso normal usa observador vacío; no se añade estado a World ni formato de persistencia.
- Session conserva/reutiliza un vector; se limpia en cada tick observado y al resetear historia. Pausa no ejecuta ticks ni cambia el registro/fase. No hay retención de eventos sin límite.
- `BeltMotion::after_step_with_transfers` conserva observación de cintas r3 pero reemplaza emisiones de máquina inferidas por hechos. Valida destino, tipo/estado de cinta, identidad generacional del origen, dirección y que la celda sea un puerto real de su huella. Se recuerda entrada desde esa boca aunque haya otro productor.
- El API anterior sin registro queda disponible para pruebas/llamadores de sistemas directos y conserva su fallback conservador. Session real usa el camino exacto. Sin evento no se anima una emisión de máquina por conjetura.
- No se predice el ganador, no se cambia ni garantiza equidad de la prioridad actual. Instrumentación de core sí; modificación deliberada de reglas no.

## Referencia independiente anterior a la edición

Binario Linux r3 recompilado antes de tocar código: SHA256 `bf962de88b15ff06d6b43860bba5fa76413dce58031107cc6044468d63f5f6b3`, idéntico al r3 entregado. Se preserva en la evidencia remota, no como regenerable local al terminar.

`crates/autofact-core/tests/support/systems_r3.rs` conserva la fuente original de sistemas r3; SHA256 `e9cf3a77e49dd5ce1065fa909b8553de74fe52ab306d6499052d2a6cea30c59b`. No se enlaza en producción. La prueba ejecuta el orden r3 sobre esta fuente original, no una segunda llamada al mismo observador nuevo.

`belt_transfers.rs`: demo, starter y fábrica construida para contiendas, hornos, brazo y ensambladoras de tres tamaños. 400 ticks por escenario, alternando deltas, activando/desactivando potencia, máquina, llenando cinta y girándola. En cada tick se compara estado serializado original r3 vs nuevo paso normal vs nuevo paso observado. Es una regresión diferencial concreta; no una demostración formal sobre todo el espacio de estados ni comprobación de campos no serializados.

También prueba ganador con creación invertida, primer productor deshabilitado, cero eventos con bloqueo, conservación mineral de una entrega, contabilidad salida+inventario para horno/tiers, ningún evento por entrega a silo o cinta ya ocupada por un brazo.

## Render y pilotos

- Prueba exacta: cuatro direcciones × extractor/horno/tres tiers × primer productor activo/deshabilitado. Cinco fases, pausa igual a marcha, ausencia de duplicado del slot previo vacío, siguiente tick bloqueado sin emisión.
- Rechazo de rotación/inventario editado, generación de cinta obsoleta y ausencia de hecho.
- Test de Session con teclado de pausa/reanudación ahora atraviesa el paso observado real.
- Fixture EGL ampliada: cinco fases × cuatro escenarios × marcha/pausa/reanudación = 60 renders reales. Veinte capturas. Entrada y salida r3, dos hornos hacia una cinta con ganador este y sur. Igualdad exacta de buffers de instancias de carga y estado World intacto; error GL cero. No afirma igualdad de todo el framebuffer ni certificación de todas las sombras.
- Piloto de pausa r4: fixture r3 más extractor adicional orientado hacia la cinta de salida del horno. Teclado nativo, cinco ciclos, muestreo QA por frame activado sólo para la prueba. Fixture importada; no presentarla como progreso del jugador.
- Matriz de estados y partida nueva con costes/primera cadena/expansión se repiten en Linux y Windows bajo Wine sobre binarios finales.
- `scripts/validate_render_r4.sh` ejecuta secuencialmente compilaciones/pruebas, EGL, pilotos, perfiles y benchmark; no se ejecutan otros pilotos/compilaciones en paralelo con las mediciones.

## Rendimiento y límites

Perfil: once etapas, submit y pared CPU+GL serializada mediante glFinish; no timestamps GPU. Benchmark: seis ventanas alternadas de 30 s más 3 s de calentamiento, demo en marcha, misma cámara/viewport/entidades. Referencia exacta r3 indicada arriba. La caída histórica −6.54 % sigue abierta: esta referencia es posterior, no pre-flujo4. Diferencias pequeñas sobre Mesa no se presentan como significación estadística ni garantía universal.

Pendiente: registro de brazos/splitters/subterráneas/depósitos/camiones; entradas físicas del horno y conexiones de otras máquinas; holgura por carcasa/vista/sombra/orientación; Windows/GPU/DPI físico y progresión completa. Las cuatro rotaciones de transferencia no prueban holgura geométrica de todas las máquinas. Sin identidad por objeto, reemplazar exactamente el mismo estado entre frames puede ser indistinguible.

## Entrega y limpieza

`package_render_r4.py` exige hashes exactos de pilotos y referencia, logs aprobados y archivo de sistemas r3 intacto. Produce HTML semántico con imágenes embebidas, estado JSON, ZIP Windows con lanzador aislado, fuentes y evidencia dividida cuando exceda el umbral. Las partes de evidencia se concatenan antes de abrir el ZIP; no son ZIPs independientes.

Subir a Drive, verificar mediante llamadas get_file separadas tamaño/MD5/parent contra local, conservar recibos de desarrollo y después eliminar evidencias/paquetes/target/toolchains regenerables. La verificación de metadata no equivale a re-descarga integral. Se mantiene sólo `/home/user/Reporte_Autofact.html` como excepción de visor solicitada previamente.

## Resultados de regresión

Gate r4: 262 tests Rust Linux / 265 Windows bajo Wine. En cada plataforma pasan 11 checks de pausa por teclado, 9 de estados y 31 de partida nueva/primera cadena/expansión. EGL aprueba los 60 renders descritos arriba. Se abrieron capturas GL de ambos ganadores (fase 1.0) y pausa nativa: la carga aparece en el puerto correspondiente. Esto no sustituye la revisión pendiente de carcasas/entradas/sombras en todas las vistas.

Medición final: r3 3.799441463 → r4 3.788093882 FPS de mediana, -0.2987 %. Seis ventanas de 30 s sobre software Mesa, orientativo; no demuestra significación estadística, no-regresión universal ni cierre histórico. Gate completo con exit 0 (`R4_VALIDACION_COMPLETA`).

Recibos de Drive: `diseno/RECIBOS_RENDER_R4.json`, se crea tras verificación independiente. Fuentes empaquetadas antes de emitir ese recibo para evitar autorreferencia.

SHA256 binarios finales:
- `target/release/autofact`: `2510821e32e4be69b19da049d9aa7dba5ad4623c8c9bf32e8b9a5e8a52fa64dc`
- `target/x86_64-pc-windows-gnu/release/autofact.exe`: `9f913ffb2e584aa47fab11432eb864f3745725fefd2b7d75860e8bd3916f6c38`
