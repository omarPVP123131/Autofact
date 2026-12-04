> **PASADA VIGENTE: FLUJO 4.** Ver `pruebas-flujo4/REVISION_FLUJO4.html`; candidata experimental, no alpha.14. Estados inferiores históricos.

> **PASADA VIGENTE: ENTORNO 3.** Árboles, menas, suelo, calor y empalmes. Ver `pruebas-entorno3/REVISION_ENTORNO3.html`. Los estados inferiores son históricos; no se publica alpha.14.

> **PASADA VIGENTE: INDUSTRIAL 2.** El jugador aprobó la mejora tosca y pidió continuar. Se añadieron placas estructurales a máquinas existentes, vista general real de base que respeta HUD/escala y ajuste nocturno. Estado y capturas: `pruebas-industrial2/REVISION_INDUSTRIAL2.html`. QA 229 Linux / 232 Windows bajo Wine; 35 rutas por plataforma. No es alpha.14.

> **ESTADO ACTUAL:** ya existe una primera implementación de la dirección tosca, probada en Linux nativo. Ver `pruebas-industrial/REVISION_INDUSTRIAL.html`. El contenido inferior es historial del estudio limpio descartado. No se ha publicado alpha.14.

> **CORRECCIÓN DE DIRECCIÓN DEL JUGADOR:** el objetivo NO es limpio, minimalista ni plano. Quiere una fábrica tosca, pesada y usada, con referencias visuales de Satisfactory y Factorio. El estudio limpio de este documento queda como historial descartado, no como objetivo. Se restauraron los dos archivos visuales al código oficial alpha.13, verificados por SHA256, y se conservó el estudio anterior. La dirección vigente es `diseno/DIRECCION_INDUSTRIAL.md`. No se ha publicado una versión nueva.

# Autofact · cambio de prioridad: pulir, no añadir

## Lectura del gameplay

Que el jugador se haya entretenido es evidencia favorable para el bucle de extraer → transportar → transformar → ampliar. No demuestra que todos lo encuentren divertido ni que la duración, progresión y presentación estén resueltas. Las pruebas automáticas verifican funcionamiento, no disfrute. El agente no debe afirmar que experimentó diversión humana.

**Decisión:** se pausa la propuesta de cuentagotas, nuevos atajos y nuevas funciones de alpha.14. Se conserva la base jugable y se inicia pulido por coherencia de arte, legibilidad de producción y composición del espacio. No se rellenará el mapa con obstáculos para disimularlo.

## Diagnóstico visual observado en ventanas reales

1. El suelo anterior tenía relieve de frecuencia alta amplificado, con aspecto de grava fotográfica. Los árboles y máquinas, en cambio, tienen superficies facetadas amplias.
2. Las losas combinaban juntas de 1/2/5 celdas, estrías, agujeros y pasillos generados por coordenadas. A distancia parecían un mosaico ruidoso y competían con las cintas.
3. La copa turquesa muy luminosa competía con los acentos cian de máquinas/interfaz.
4. La niebla dependía de la distancia a una antigua plataforma fija 30×20, no del punto de vista. Esto podía oscurecer el exterior independientemente de la cámara. Cambiarla no elimina la niebla de exploración del minimapa ni revela terreno.
5. La vista «Ver base» encuadra la cápsula, no toda la fábrica: en la demo deja parte de las máquinas bajo el radar y fuera del borde derecho. Cambiar solo texturas no arregla esta composición.
6. De noche sigue habiendo zonas demasiado difíciles de leer. La revisión diferencia Auto, Mediodía fijo y Noche fija; una primera captura erróneamente nombrada «noche» era mediodía y no se acepta como evidencia nocturna.

## Primera pasada implementada — ESTUDIO, no entrega final

- Terreno mineral mate, de tonos tierra apagados, relieve menos exagerado, variación amplia y placas discretas a una escala coherente con las rocas existentes.
- Losas satinadas de juntas simples; sin rejillas/estrías aleatorias ni pasillos falsos. Solo se dibujan donde ya hay losas reales. Se conserva la señalización existente del acceso EV-07.
- Copas de vegetación existente menos saturadas. Mismos modelos, cantidad, ubicaciones, recursos y colisiones.
- Niebla atmosférica dependiente de distancia de visión, no de proximidad al origen.
- Primera iteración descartada por quedar demasiado lisa; la segunda recupera estructura de terreno a escala mayor sin volver al ruido inicial.

Solo cambiaron `mesh3d.frag.glsl` y tres colores de copa en `mesh3d.rs`. Ningún cambio en core, Session, controles, recetas, guardado, generación o balance. El ejecutable conserva la versión interna alpha.13 y se distribuye únicamente dentro de un respaldo de estudio identificado como experimental. **No reemplaza la entrega oficial alpha.13 ni se anuncia como alpha.14 terminada.**

## Qué falta antes de llamar a esto «pulido»

1. **Composición de arranque y cámara:** encuadrar mejor ingeniero, cápsula y primera zona productiva, sin que HUD/radar oculten el foco. Auditar Nueva partida además de Demo. No teletransportar ni alterar el mundo por mover cámara.
2. **Jerarquía de materiales e iluminación:** seguir ajustando el contacto con el suelo, respuesta de pintura/metal y vegetación; reducir el aspecto plástico sin añadir microtexturas a todo. La noche necesita lectura suficiente sin convertirla en día.
3. **Sensación de espacio habitado:** aprovechar agrupaciones y elementos existentes, claros de construcción y puntos reconocibles. No añadir basura decorativa, recursos gratuitos ni obstáculos invisibles.
4. **Claridad del bucle:** revisar visualmente cuándo una máquina está trabajando, esperando o entregando; observar una sesión más larga de inicio, primera cadena y primera ampliación. No inventar resultados de ritmo/retención a partir de unos segundos de demo.
5. **Consistencia final:** escalas 100/125/150 %, zoom y distancias, distintos materiales/biomas y estabilidad al desplazarse. No se ha certificado rendimiento ni GPU física.

## Validación realizada para este estudio

- 224 pruebas Rust Linux y 227 del target Windows bajo Wine, en UTF-8.
- Piloto de codos existente: 35 checks Linux/OpenGL Mesa y 35 Windows-Wine/OpenGL Mesa. Ambos codos colocan siete cintas, cobran siete placas, entregan ocho al silo y sobreviven al reinicio.
- Comparación antes/después: misma demo, cámara, cantidad de entidades y posición del ingeniero en las primeras escenas pausadas. La huella canónica puede diferir entre lanzamientos por el avance de producción antes de pulsar pausa; no se afirma identidad byte a byte entre ambos procesos. Mediodía y noche se confirman por el estado real del juego.
- Observación adicional de cinco segundos de demo en marcha; no equivale a probar toda la progresión ni a una valoración humana de diversión.
- No se repitió aquí la matriz completa de alpha.13, el modo CPU no recibe estos cambios de shader, y no se ejecutó CI remoto.

La entrega estable alpha.13, sus fuentes respaldadas y sus partidas quedan preservadas. El respaldo de estudio contiene los dos archivos completos modificados, diff, scripts de revisión, evidencia, binarios experimentales y manifiesto; se restaura sobre el respaldo completo alpha.13 en una carpeta nueva.


## Pulido de entorno 3 — árboles, menas, suelo, calor y empalmes

Se conserva la maquinaria pesada aprobada. Árboles ramificados y menas rocosas; juntas/patches de pavimento; material térmico condicionado a operación y empalmes laterales abiertos. 233 pruebas Linux / 236 Windows GNU bajo Wine, 35 rutas y 10 verificaciones de entorno por plataforma. Biblioteca 43830→42097 vértices, 56982→54795 índices; 60 mallas y cero pases/texturas adicionales. Medición llvmpipe acotada, sin garantía de GPU física ni costo cero. Informe y límites: `pruebas-entorno3/REVISION_ENTORNO3.html`. Core/saves/release alpha.13 preservados. No es alpha.14.


## Flujo 4 — movimiento, estados y partida nueva

Se implementó interpolación 3D de cintas con un tick de demora, inferencia conservadora de entradas laterales y relojes mecánicos que se congelan al detenerse. Estados según requisitos/capacidades reales, luz nocturna ambiental y etiqueta que diferencia viewport de margen HUD. Partidas nuevas reales Linux/Wine hasta primera ampliación: 31 checks cada una. Candidata final: 241/244 Rust, matriz nativa y 35 rutas cada plataforma. Los últimos ajustes de etiqueta/rotación se validan en la candidata final; hashes separados de las partidas nuevas anteriores. Core/saves/release estable sin cambios. Informe: `pruebas-flujo4/REVISION_FLUJO4.html`. No alpha.14, sin certificación GPU física/costo cero ni diversión.
