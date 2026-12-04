# Flujo4-r6 — auditoría finita de bloqueo y competencia

## Alcance y estado

Revisión de evidencia y pruebas sobre la candidata r5, no una nueva versión estable ni un cambio de reglas/render. Sólo se añaden tests bajo `cfg(test)` y scripts/documentación. No se añaden edificios, recetas ni atajos. Alpha13 y partidas personales fuera del ámbito. Validación final completa: 267 tests Linux / 270 Wine, Wasm compila, EGL60 y 24 casos nativos con 72 comprobaciones aprobados. Un microperfil CPU opt-in ignorado por plataforma; no se ejecuta un benchmark r6. Recibos se emiten tras la verificación de subidas.

La compilación Linux recuperada coincide byte a byte con la r5 entregada:
`7adb58eaea573f03abb394c7003a7680917203c193ad2786008d91702d21db87`.

No se recompila ni redistribuye como nuevo el EXE Windows de la candidata: sigue disponible la r5, SHA256 `6028cc37c8f694b272b084ad5d59b40ad41e78056226c3248c1d5dd85d74eb85`, archivo privado de entregas. Las nuevas pruebas Windows son ejecutables de test construidos aparte, no una recertificación de un EXE diferente.

## Pruebas nuevas: cantidades, hechos y presentación separados

`factory_motion::r6_transport_conservation`:

- 40 escenas de competencia: cuatro direcciones × cinco cuerpos (extractor, horno, ensambladora Mk.1/Mk.2/Mk.3) × primer productor habilitado/deshabilitado. 240 ticks por escena, 9 600 ticks en total. Cada tick exige conservación de existencias finitas (reserva/salida + cinta + silo), como máximo una aceptación por receptor y origen coherente con los hechos reales de transferencia. Ambos productores entregan sus cuatro unidades si están habilitados; deshabilitar el primero obliga a ganar al segundo.
- Cinco fases de presentación por tick, con igualdad de carga en marcha/pausa/reanudación sin tiempo transcurrido, y World intacto tras muestrear. Esto no afirma igualdad de todos los píxeles o sombras.
- 20 escenas bloqueadas: cinco cuerpos × cuatro direcciones, 40 ticks bloqueados y 160 tras conectar un silo. La cinta llena no inventa llegada ni avanza, el productor conserva sus cuatro unidades, y al desbloquear llegan las cinco unidades iniciales al silo sin pérdida/duplicado.
- Recuperación al desbloquear: prueba determinista, no se presenta como grabación nativa de construcción de un silo.

## Evidencia nativa de alta resolución

`review_transport_r6.py`: matriz final de 24 casos (extractor/horno/ensambladora Mk.1 × E/S/W/N × bloqueo/competencia). Ventana real 1920×1080 en Xvfb 2560×1440 y Mesa/llvmpipe. Cámara cercana mediante teclado/ratón del SO; ningún comando QA muta la simulación. QA sólo publica observaciones.

Cada fixture tiene cuatro unidades en la reserva de cada extractor o salida de cada máquina, sin ingredientes para fabricar más. Bloqueo: una cinta llena sin salida, cinco unidades totales invariables. Competencia: dos productores perpendiculares comparten una sola cinta y silo; ocho unidades totales invariables. Potencia desactivada en las fixtures, no se afirma progreso del jugador ni costes de construcción.

La cámara se prepara con el juego pausado y se recarga el save inicial mediante F9 ordinario. Se graban al menos ~11 s de pared, incluida pausa real alrededor de 3 s y reanudación alrededor de 5 s. En competencia se extiende la ventana hasta observar ocho unidades en silo, con límite de 45 s. Los tiempos reales dependen de la cadencia y están en observaciones. Se comprueba transición al último estado móvil publicado (firma de World, fase y carga), mantenimiento durante pausa, y conservación al finalizar mediante guardado real F5. Competencia exige observar las dos direcciones de entrada y exactamente ocho unidades en silo; bloqueo exige reserva/salida y carga inmóviles tras reanudar.

Cuatro PNG por caso: día, pausa, final y noche, todos nativos 1920×1080, sin ampliar. Los GIFs son recortes originales 1280×720, sin interpolar ni cambiar velocidad, con duraciones basadas en capturas y cuantizadas a 10 ms. El recorte incluye el indicador REAL EN MARCHA/PAUSA del HUD y la cinta compartida; puede cortar la base de la máquina. Los PNG completos muestran el edificio entero. En bloqueo los píxeles de la escena pueden ser idénticos: GIF puede fusionar frames iguales preservando su duración; no se inventa movimiento. La paleta común de 256 colores reduce ruido temporal.

El muestreo QA precede al readback de pantalla; no se afirma simultaneidad exacta entre un estado JSON y un frame. Ausencia de saltos/clipping visual se revisa a través de la grabación y geometría previa, no se certifica universalmente mediante conteos.

## Intentos no válidos, conservados como evidencia

1. Primer test Rust no compiló por reutilizar un `CargoVisual` no Copy; se corrigió pasando referencias, sin alterar código de producción.
2. Primera prueba Windows se detuvo porque el entorno temporal no tenía `dlltool`/MinGW/Wine. Se restauran dependencias antes de repetir la suite; el fallo de entorno no cuenta como pase.
3. Primer fixture de competencia de horno tenía otro puerto frente al silo, permitiendo evitar la cinta compartida. La exigencia de observar ambas entradas lo detectó, pese a conservar ocho unidades. Se desplaza el segundo horno para que sólo pueda entregar a la cinta. No se cuenta ese intento como competencia aprobada.
4. El primer recorte de GIF excluía el HUD. En bloqueo, donde no debe moverse nada, el GIF quedaba estático y no mostraba la pausa. Se descarta la matriz parcial y se repite incluyendo el indicador nativo del HUD. No se añaden overlays ni animación sintética.

5. Una ventana fija de 11 s no bastó para vaciar las reservas del extractor durante compilación/render concurrentes; conservación sí pasaba, entrega completa aún no. Se exige una condición observable de finalización (ocho unidades en silo), con límite de 45 s, y se repite la matriz. No se cuenta una entrega incompleta como pase.

## Límites que siguen abiertos

- Windows/GPU/DPI físico; WebGL en navegador (compilación no equivale a runtime).
- Las nuevas grabaciones son Linux sobre Mesa. Las pruebas de Windows bajo Wine no sustituyen hardware físico.
- Vídeo de ensambladoras Mk.2/Mk.3 en cuatro orientaciones: pendiente; esta revisión sí añade conservación determinista en las cuatro.
- Interior ensamblado completo, accesorios (crisol, barrena, ventilador, soldador), todas las cargas/vistas y sombras no reciben garantía universal. La garganta de cuerpos principales conserva el alcance geométrico de r5.
- No hay nuevo benchmark en r6: el ejecutable/render no cambia. La caída histórica del −6.54 % sigue abierta. El +1.66 % orientativo r5/r4 no la cierra.
- Las tomas nocturnas son posteriores al guardado final y en pausa; en competencia la cinta ya está vacía. No se añade evidencia de tránsito nocturno en esta matriz.
- Sin ampliación de cobertura a brazos, splitters, subterráneas, depósitos o camiones.

## Entrega

Reporte HTML semántico autocontenido, con medios grandes y acceso al tamaño nativo. PNG/GIF completos y registros en evidencia. Fuentes limpias sin target/capturas/logs. Subir → verificar mediante `get_file` separado (tamaño, MD5, parent) → retirar regenerables locales. Conservar código/assets/documentación y `/home/user/Reporte_Autofact.html` como excepción para el visor. Recibos: `diseno/RECIBOS_RENDER_R6.json`.


## Resultado final y trazabilidad

Se ejecutaron los pasos por separado, con los fallos de preparación y la matriz incompleta archivados. La matriz nativa final terminó exit 0 (`R6_MATRIZ_VISUAL_COMPLETA`); Windows/Wasm/EGL terminaron exit 0 (`R6_REGRESIONES_EXTRA_OK`). `validate_transport_r6.sh` consolida la reproducción, no se afirma una ejecución única del wrapper.

96 PNG 1920×1080, 24 GIFs 1280×720 y 1385 muestras de imagen reales en los 24 clips finales. Los 12 casos de competencia observaron ambas direcciones y entregaron ocho unidades; los 12 bloqueados conservaron la cinta y las cuatro unidades del productor. Todas las escenas conservaron sus cantidades finitas antes/después mediante F5 real.
