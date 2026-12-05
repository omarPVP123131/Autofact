> **Actualización de implementación:** el primer incremento de esta propuesta ya está integrado en el juego nativo alpha.4. Véase [docs/history/alpha/LEEME_HUD_ALPHA4.md](../docs/history/alpha/LEEME_HUD_ALPHA4.md) para alcance real y pruebas. La maqueta HTML y el informe de investigación siguientes se conservan como propuesta; no todos sus elementos están implementados.

# Autofact · HUD industrial y orientación

**Estado:** investigación, auditoría de código y propuesta de interacción. No integrada en el ejecutable alpha.3. La maqueta `propuesta-hud.html` utiliza datos ficticios y un mundo esquemático, no capturas ni telemetría del juego. No se han validado aún estos cambios con jugadores.

## Diagnóstico

Comentario del jugador: la base del juego es entretenida, hay bugs y falta feedback visual; resulta fácil perderse. Hay que separar dos problemas: **perder la posición** y **perder el siguiente paso**. No se resuelven añadiendo solamente un minimapa o agrandando textos.

### Hallazgos verificables en el código actual

- `desktop_ui.rs::hud`: ya existen barra rápida, energía, investigación, radar, controles de zoom y botón EV07. Hay que hacerlos más útiles, no duplicarlos.
- `Session::minimap_origin` en `lib.rs`: el radar está centrado en el **foco de cámara**, no necesariamente en el ingeniero. `cam_follow` puede estar desactivado y `pan_to_cell` lo desactiva. Esto permite una desconexión que el HUD debería explicar. Es una hipótesis sobre la desorientación del jugador, no una causa probada en un estudio.
- `Action::Focus` centra en la cápsula; no representa un viaje ni un regreso físico del personaje. Separar «Ver base» de «Guiarme a base».
- `desktop_ui.rs::issues`: agrega extractores agotados, laboratorios sin proyecto y máquinas desactivadas en una cadena de texto. No ofrece entidades individuales que localizar. Una máquina pausada voluntariamente no debería competir con un fallo de producción.
- El HUD muestra «TECH / Elegir [T]» en vez de resumir la investigación realmente activa. El modelo admite asignaciones individuales de laboratorio: no imponer artificialmente una investigación global.
- La rotación en la barra muestra literalmente «R / ESTE»: debe mostrar la orientación real. El botón de pausa muestra «20 TPS» cuando corre: no presentarlo como una medición de rendimiento; distinguir velocidad de simulación y FPS.
- `status` aparece en texto pequeño encima de la barra; conviene distinguir una confirmación fugaz de un problema que sigue sin resolverse.
- Hay coordenadas de HUD fijadas para la franja superior y quince controles en una barra de ancho máximo 795 px. Antes de añadir paneles hacen falta reglas de reflujo, escala y zonas seguras.
- Conflicto de atajos importante: **M ya cambia Costos/Sandbox**; **F filtra**, **H cambia el HUD**, **Home restablece zoom**. No copiar teclas de otros juegos sin auditar y permitir reasignación. La maqueta usa botones y no redefine teclas del juego.

## Qué aprender de las referencias

### Factorio: comprender la fábrica y actuar

1. **Atajos estables, no un segundo inventario.** La quickbar conserva sus accesos aunque se agoten los objetos y relaciona selección con disponibilidad. Para Autofact, cuyos edificios se construyen con materiales, el contador debe significar «puedes construir N con los recursos actualmente accesibles», no inventar unidades almacenadas. Si varios edificios comparten recursos, esos N son alternativas, no cantidades simultáneamente garantizadas. Fuente: [Friday Facts #278 — The new quickbar](https://factorio.com/blog/post/fff-278).
2. **Mostrar consecuencias antes de confirmar.** El trabajo sobre trenes muestra rutas, motivos de inaccesibilidad y relaciones entre acciones. Adaptación: orientación y entradas/salidas de una máquina, coste y motivo de bloqueo antes de construir; no solo un fantasma rojo. Fuente: [Friday Facts #280 — Visual Feedback is the king](https://factorio.com/blog/post/fff-280).
3. **Problema global → ubicación concreta → causa local.** Sus alertas se pueden localizar y se conectan con avisos del mundo y mapa. Adaptación: agrupar por causa y permitir recorrer las entidades afectadas. Fuente: [Factorio Wiki — Alerts](https://wiki.factorio.com/Alerts).

### Satisfactory: conservar el rumbo y una intención

1. **Referencias persistentes de orientación.** Su HUD combina brújula, barra rápida y accesos; el compás señala referencias como el HUB y vehículos. Adaptación: referencias nombradas y distancias, no una cinta de brújula decorativa si la cámara de Autofact no la necesita. Fuente: [Satisfactory Wiki — HUD](https://satisfactory.wiki.gg/wiki/HUD).
2. **Marcadores con identidad y filtros.** El mapa permite marcadores, búsqueda y controlar visibilidad en mapa y compás. Adaptación: base, yacimiento y destino fijado con nombre, símbolo, distancia y acciones diferenciadas. No copiar la restricción de desbloquear orientación básica: en Autofact debe estar disponible desde el inicio. Fuente: [Satisfactory Wiki — Map](https://satisfactory.wiki.gg/wiki/Map).
3. **Lista de intención, no un muro de misiones.** Su HUD documenta una To Do List. Adaptación: un objetivo elegido con requisitos y progreso, plegable y sin forzar una secuencia única. Fuente: [Satisfactory Wiki — HUD, To Do List](https://satisfactory.wiki.gg/wiki/HUD#To_Do_List).

**No copiar:** texturas, iconos, branding, densidad completa del endgame, restricciones de progresión ni un HUD de primera persona sobre una cámara estratégica. Conservar identidad propia y las reglas del juego.

## Composición propuesta

```text
┌ Sistema · modo/cámara ─── Destino fijado: Base · dirección/distancia ─┐
│ Energía: demanda/capacidad                   Radar norte-arriba     │
│                                             Ingeniero ≠ cámara      │
│                                             Ver base / Seguirme     │
│                                             Objetivo fijado         │
│                                                                    │
│                  MUNDO Y CONSTRUCCIÓN                              │
│             Estado local · entrada → proceso → salida               │
│                                                                    │
│ Inspector contextual             Avisos agrupados → Localizar       │
│                                                                    │
│ Confirmación breve          Herramienta · giro · coste · motivo      │
│                  Barra rápida estable + accesos                     │
└────────────────────────────────────────────────────────────────────┘
```

### Jerarquía

- **Siempre visible:** herramienta/modo, barra rápida, orientación básica y pausa si está activada. Una sola línea operativa de energía/investigación cuando proceda. No repetir todos los materiales.
- **Contextual:** inspector de máquina seleccionada; coste al construir; causa cuando una acción falla. Colocar junto al foco de atención sin cubrir el objeto.
- **A demanda:** inventario/catálogo, investigación completa, producción e historial. Una pantalla principal, no varias ventanas compitiendo.
- En pantalla pequeña se pliegan objetivo y resumen de avisos. El inspector puede sustituir al objetivo; no apilar tarjetas ilimitadamente. Preferir modo de inspección anclado si no cabe una tarjeta flotante.

## Orientación: primer incremento prioritario

1. **Identidades distintas:** ingeniero = triángulo; cámara = marco de visión; base = casa/baliza; destino = rombo. Nunca depender solo del color. Radar norte-arriba con N y escala en celdas.
2. **Estado de cámara explícito:** «Siguiendo al ingeniero» / «Cámara libre». Si el ingeniero sale de pantalla, indicador de borde + «Centrar ingeniero». No teletransportar ni cambiar seguimiento en silencio.
3. **Dos acciones de base:** «Ver base» mueve solo la cámara; «Guiarme a base» fija un destino para el ingeniero y muestra rumbo/distancia. No promete ruta caminable ni movimiento automático.
4. **Destino activo único en el HUD:** nombre y distancia desde el ingeniero; mantenerlo aunque muevas la cámara. Aclarar unidades: celdas, no metros inventados. Al llegar, «Destino alcanzado» y opción de despejar. Sin vibración cuando la distancia oscila cerca del umbral.
5. **Marcadores personales:** posteriormente nombre/icono y guardado versionado. No guardar coordenadas de pantalla. Base se deriva de EV-07; no fijarla al lugar de cámara al cargar.
6. **Mapa ampliado posterior:** arrastre, zoom coherente, filtros y retorno al ingeniero. No reutilizar M mientras sea el interruptor de sandbox.

## Feedback: de «no funciona» a «sé qué hacer»

| Situación | Feedback local | HUD/acción |
|---|---|---|
| Falta materia prima | Símbolo de entrada vacía + texto | «Horno: falta mineral» → localizar |
| Salida llena | Símbolo de atasco + salida destacada | «Salida bloqueada»; inspeccionar salida |
| Sin energía | Icono de conexión/energía, según causa real | Ver red de esa máquina, no una red global elegida arbitrariamente |
| Veta agotada | Símbolo de recurso agotado | Fijar ubicación / buscar otra veta |
| Pausa manual | Símbolo de pausa, sin alarma insistente | Estado informativo; reactivar explícitamente |
| Laboratorio sin proyecto | Icono de investigación sin asignar | Abrir ese laboratorio; no asignar por abrir |
| Construcción inválida | Contorno + símbolo de error + motivo | «Faltan 2 placas» / «Celda ocupada» / «Bloqueado por tecnología» |
| Construcción correcta | Contorno breve y descuento visible | Confirmación discreta; sin modal |
| Recoger/fabricar | Cantidad junto al objeto o cola | +N reales; cola con progreso, no duración inventada |
| Guardado correcto/fallido | Confirmación o error distinguible | Éxito puede desaparecer; fallo sigue disponible en historial |

Prioridad de estados propuesta: pausa manual se trata como intención; después causas bloqueantes observables, operación y espera normal. Precisar por máquina si hay múltiples bloqueos y permitir verlos en el inspector. Una espera con almacenamiento lleno puede ser normal: no convertir toda la fábrica en alarmas.

Avisos: agrupar por causa, mostrar contador, limitar tres grupos visibles, expandir detalles. Pulso solo al aparecer un problema nuevo; no crear un toast por tick. Evitar parpadeo con estabilización temporal. «Localizar» selecciona y centra cámara; «Fijar destino» orienta al ingeniero. No confundirlos.

## Lenguaje visual

- Panel carbón, bordes sobrios, acento ámbar para selección; cian para navegación; verde + símbolo para activo; ámbar + triángulo para atención; rojo + aspa para bloqueo/error.
- No todo naranja ni todo rojo. Iconos originales y consistentes; estados con texto accesible y formas.
- Tipografía principal legible, números tabulares; jerarquía de título/dato/ayuda. Un objetivo orientativo de texto de lectura de 16 px lógicos a escala 100 %, sujeto a prueba en el renderer real. No reutilizar tamaños inexistentes en el atlas actual sin ampliarlo.
- Animaciones cortas de confirmación, sin pulsos perpetuos; opción reducir movimiento y fondo HUD más opaco. Foco de teclado inequívoco, tooltips también por foco, controles escalables.
- Comprobar 1100×820 actual, 1280×720 y 1920×1080, además de DPI Windows 100/125/150/200 %. No aprobar escalado por observar una maqueta de navegador.

## Implementación incremental sin tocar la simulación para maquillar estados

### A — No perderse

Radar con símbolos/leyenda, marco de cámara, modo explícito y botones separados para ingeniero/base. Destino a EV-07 con distancia real. Esto usa datos existentes; primero cerrar la ambigüedad de orientación.

### B — Comprender las paradas

Modelo de lectura compartido `EntityStatus` con causa, severidad, ubicación y datos de entrada/salida. Reutilizarlo en icono del mundo, inspector y avisos para evitar diagnósticos contradictorios. Aprovechar consultas existentes de máquina; no duplicar reglas en la UI. Índice/cache de avisos, no escaneo completo por cada widget/fotograma. Medir antes de optimizar.

### C — Construir con confianza

Mismo resultado de validación para preview y acción final; orientación real en barra; coste y disponibilidad; barra estable con tooltips. Mantener validación final por si el estado cambia entre preview y clic.

### D — Elegir el siguiente paso

Objetivo fijable y componentes pendientes a partir de recetas reales. Para investigación por laboratorio: un proyecto elegido para seguir y resumen «N laboratorios trabajando», no progreso global inventado. Fijar objetivo no consume materiales ni cambia investigación.

Persistencia de marcadores/objetivos necesita diseño versionado independiente y migraciones. No alterar a escondidas el mapa existente; conservar partidas y ajustes de alpha.3. El HTML de esta propuesta es solo una herramienta de diseño; la implementación seguirá siendo Rust/OpenGL nativo, sin WebView.

## Criterios de aceptación propuestos, todavía no alcanzados

- Al alejar cámara, distinguir su posición de la del ingeniero y recuperarlo con una acción. Probar coordenadas negativas, destinos fuera de pantalla y radar en límites de chunk.
- «Ver base» no mueve ingeniero; «Guiarme a base» no mueve cámara. La distancia no cambia al desplazar únicamente la cámara.
- Cada aviso lleva a una entidad que aún presenta la causa; si desapareció, actualizar sin seleccionar un ID reutilizado. Al corregirse, retirar el aviso sin spam.
- Preview y acción coinciden para ocupado, coste, giro, tecnología y huella. Mensaje erróneo no queda pegado tras éxito.
- HUD no filtra clics al mundo ni atraviesa modales de inicio/salida; navegación por teclado y retorno de foco predecibles.
- Ninguna superposición a resoluciones/DPI objetivo; textos y tooltips permanecen dentro de viewport.
- Pruebas reales Windows además de lógica Linux/Wine; comparar rendimiento del mismo guardado antes/después. No atribuir a esta investigación una nueva certificación.
- Prueba con jugadores: localizar al ingeniero, volver a orientarse hacia base, diagnosticar una máquina parada y fijar una siguiente tarea sin indicaciones externas. Medir tiempo y errores; ajustar umbrales después de una línea base, no inventar una mejora porcentual.

## Entregables de esta revisión

- Este informe con fuentes y auditoría del código.
- `propuesta-hud.html`: maqueta interactiva autocontenida para explorar orientación, aviso localizable, construcción y objetivo. Datos y estados simulados; no calcula rutas ni produce partidas.
- No se sustituyó el ZIP Windows ni se modificaron reglas, guardados o renderer del juego. El siguiente paso de producto recomendado es **A — No perderse**, antes de una renovación estética completa.

### Verificación de la maqueta

Se ejecutó el HTML en Chromium headless: interacciones de cámara/destino, ver base, localizar/inspeccionar/fijar avería, causa de construcción inválida y restablecimiento, sin errores JavaScript. Se verificó ausencia de desbordamiento horizontal a anchos 1440, 1280, 1100, 700 y 390 px; a anchos de 700 px en adelante también se comprobó que la columna derecha no invadiera la barra rápida. Se ajustó el plegado del objetivo al encontrar una superposición en la primera revisión. Evidencia: `pruebas-maqueta.json` y `propuesta-hud.png`. Esto no equivale a comprobar todas las colisiones posibles, accesibilidad completa, DPI nativo o gameplay.

Para repetir: instalar Playwright y Chromium, y ejecutar `PLAYWRIGHT_MODULE=/ruta/a/node_modules/playwright node design/probar_maqueta.cjs`. El script utiliza `file://`, no necesita servidor ni conexión durante la ejecución de la maqueta.
