# r7 — accesorios ensamblados y tránsito nocturno (experimental)

## Alcance

Corrección de geometría de presentación sin tocar simulación, prioridades, recetas, costes ni esquema de guardado. No Alpha14; Alpha13 y partidas personales no se modifican. Las capturas usan fixtures importadas aisladas; la prueba de partida nueva con costes es independiente.

### Geometría

- Barrena: radio de hélice de `0.08 + 0.075*t0` a `0.065 + 0.045*t0`; conserva la pieza giratoria.
- Crisol: bandas emisivas bajas de z 0.21–0.235 a 0.52–0.545, fuera de la garganta de cinta.
- Ventilador completo: offset local de (0.15, 0.72, 0.42) a (0.15, 0.96, 0.78), sin reducir el rotor ni cambiar su inclinación. Soporte de latón entre (0.15, 0.76, 0.78) y (0.15, 0.96, 0.78).
- Soldador, engranaje, pistón y cuerpos incluidos en la auditoría ensamblada, sin ajustes si no hay interferencia demostrada.
- Intento intermedio del ventilador en y 1.02: la suite detectó que el soporte excedía la huella; se corrigió a 0.96. Ese intento y sus capturas no cuentan como candidata final.

El test `r7_assembled_clearance_tests::r7_actual_assembled_parts_clear_sampled_port_throats` consume las instancias reales empaquetadas (12 floats), aplica escala → pitch Y → yaw Z → traslación como el shader y contrasta AABB conservadoras de triángulos con prismas de garganta. Son 320 poses: cinco tipos/tamaños × cuatro orientaciones × 16 fases. Antes: 2788 candidatos (360 barrena, 1280 crisol, 1148 ventilador); después: consultar JSON final generado. No son 2788 penetraciones exactas: AABB es una aproximación conservadora. Cero candidatos prueba separación de esos triángulos en esos prismas y poses, no todo interior, carga, fase continua, vista o sombra.

## Vídeos nativos

`scripts/review_assembled_r7.py BINARIO SALIDA` ejecuta 27 casos: extractor/horno/Mk.1 flujo al este, más Mk.2 y Mk.3 × E/S/O/N × flujo/bloqueo/competencia. Flujo: día y noche real en marcha, pausa y reanudación; salvo extractor, vista nocturna opuesta adicional. Las otras dos situaciones se graban de día. En competencia se espera al menos 11 s y hasta ocho entregas (máximo 45 s), se observan ambas entradas, se conservan las existencias finitas y ambos buffers se agotan. No se promete equidad de prioridades.

PNG nativo 1920×1080; GIF recortado 1280×720 con píxeles y tiempos reales, sin interpolación. El recorte de flujo privilegia las bocas y puede excluir HUD; el de bloqueo/competencia incluye el HUD para mostrar marcha/pausa. Los PNG siempre muestran el framebuffer completo. No confundir inmovilidad física correcta de una cinta bloqueada con un vídeo fabricado. Los estados QA preceden la lectura de imagen: no se afirma sincronización exacta estado/fotograma.

Sólo fixtures importadas con potencia desactivada e inventario inicial. El piloto usa entrada OS y QA de sólo lectura, no dispatch de acciones ni edición de inventario durante ejecución. F5 proporciona el guardado final para el balance finito; los guardados del jugador no se abren.

## Reproducción

Herramientas de sistema: Xvfb, xdotool, Python/Pillow, Wine, MinGW. Rust aislado mediante `scripts/setup_native_toolchain.sh` (1.100.1). Variables de entorno de toolchain descritas en ese script.

1. Antes de cambiar código, conservar el ELF r6 exacto como `EVIDENCIA/autofact-r6-exacto` (SHA256 `7adb58eaea573f03abb394c7003a7680917203c193ad2786008d91702d21db87`).
2. Xvfb :99 a 1800×1400 para regresiones, :100 a 2560×1440 para matriz. Opcional: :101 con la misma resolución para un grupo disjunto de capturas.
3. `sh scripts/validate_assembled_r7.sh EVIDENCIA`: tests Linux/Wine, builds exactos, Wasm, EGL y pilotos de pausa, estados y primera cadena en ambas plataformas. Consultar logs/resultados, no atribuir pases a intentos fallidos.
4. `python3 scripts/review_assembled_r7.py target/release/autofact EVIDENCIA/matriz`.
La matriz puede reanudarse con `AUTOFACT_R7_RESUME=1`: sólo reutiliza casos con observaciones finales y hash del ELF coincidente. `AUTOFACT_R7_CASES` filtra nombres separados por comas; `AUTOFACT_R7_DISPLAY` selecciona pantalla aislada (por defecto :100). Nunca ejecutar el mismo caso en dos procesos. Tras terminar grupos disjuntos, ejecutar de nuevo con RESUME y sin filtro para consolidar los 27 casos. Los intentos parciales sin observaciones finales se archivan fuera de matriz.

5. Sólo al terminar compiladores y capturas: `AUTOFACT_BENCH_LIVE=1 AUTOFACT_BENCH_SECONDS=30 python3 scripts/benchmark_factory_flow.py EVIDENCIA/autofact-r6-exacto target/release/autofact EVIDENCIA/benchmark-marcha`.
6. Empaquetar con `scripts/package_assembled_r7.py`, subir a Drive, contrastar metadatos en una llamada separada, registrar recibos y sólo entonces retirar generados locales. Las fuentes y los documentos se conservan.

## Límites no resueltos por r7

- Windows/GPU/DPI físico; Wine no lo sustituye. Wasm compila, no certifica render WebGL en navegador.
- Caída histórica −6.54 %: una comparación r6→r7 no recupera la referencia anterior ni demuestra su resolución.
- Certificación universal del interior completo, todas las cargas, fases continuas y sombras. No se infiere de capturas ni del test de garganta.
- Sin ampliar pruebas a edificios no pedidos, brazos, splitters, subterráneas, depósitos ni camiones.
- La candidata debe permanecer experimental hasta justificar promoción con hardware y rendimiento apropiados.

Los resultados numéricos finales, hashes y enlaces se incorporan a ESTADO_R7.json y a los recibos sólo tras las ejecuciones reales.

## Resultados de esta ejecución

- Suite final consolidada: 268 Linux / 271 Wine, cero fallos; un microperfil CPU opt-in ignorado por plataforma. Wasm compila; EGL60 aprobado.
- Pilotos nativos por plataforma: pausa11, estados9, primera cadena31 verificaciones. La primera cadena utiliza costes, potencia y vetas reales; no es la fixture visual sin potencia.
- Auditoría final: 320 poses / 0 candidatos conservadores para las once piezas enumeradas. El test previo de huella también pasa.
- ELF r7: `469c58662ec46ec412068e771ed26bba34bda1edb54f67f99db9d40440417af7`.
- EXE r7: `62df4aa01f1f61749edca544eaa4c2a33f71d14fa3947e5eab417ec6c8c86904`.
- Matriz principal: 27 casos / 70 checks. Los casos se ejecutaron por grupos disjuntos en :100/:101 y se consolidaron por observaciones completas y hash, no mediante una única ejecución ininterrumpida. No se cuentan pilotos descartados.
- Repetición visual específica: las cuatro vistas nocturnas opuestas de Mk.3 se reencuadran hacia arriba/izquierda porque el primer encuadre cortaba la base. Se registran otra vez desde fixture nueva (11 s), se conserva el primer intento fuera de la matriz final y se reemplaza sólo esa etapa. No se presentan como una continuación temporal de la misma ejecución anterior.
- Benchmark aislado en marcha r6→r7: medianas 3.3986487729245 → 3.398209249523111 FPS, −0.012932298414902732 %. Seis muestras de 30 s, sin compiladores ni capturas simultáneos. Diferencia orientativa prácticamente nula, no prueba estadística ni cierre de la caída histórica −6.54 %.

La opción `AUTOFACT_R7_REVERSE_ONLY=1` del capturador se limita a tomas opuestas nocturnas de flujo. No certifica por sí sola día+noche ni sustituye los checks de pausa del resto del caso; al integrar una retoma deben preservarse esas etapas originales y registrar el origen separado.
