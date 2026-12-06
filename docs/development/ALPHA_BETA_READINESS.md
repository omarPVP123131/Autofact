# Salida a alpha y beta: propuesta de alcance y criterios

## Evaluación, no etiqueta publicada

El ciclo extraer → fundir → fabricar → ampliar, la recogida, la reparación y la
persistencia tienen evidencia automatizada y pilotos nativos. Eso permite hablar
de **alpha técnica/interna**. Las referencias históricas Alpha.* no se renombran
ni equivalen a una certificación nueva; tampoco se promueve HUD r9.

El próximo entregable recomendado es una **alpha cerrada de alcance limitado**,
no más funciones indefinidamente. No se publica automáticamente una alpha o beta
por cumplir esta lista: hace falta revisar el candidato y autorizar su publicación.

## Alcance propuesto para la primera alpha cerrada

- Partida individual nativa: empezar, construir, producir, ampliar, guardar y volver.
- Ayuda mínima contextual; sin tutorial obligatorio o paneles nuevos para superar pruebas.
- LAN opcional y experimental, con sus límites declarados. No bloquear una mejora
  individual por ampliar transporte ni prometer estabilidad de una función no probada.
- No exigir nuevos edificios, biomas, campañas o reestructuraciones de arquitectura
  como condición de salida. Corregir bloqueadores del alcance elegido.

## Lista de salida a alpha cerrada

| Criterio | Evidencia actual / pendiente |
|---|---|
| Ciclo individual y reparación sin destruir carga | Pilotos desde nueva partida y escenarios de regresión existentes |
| Fábrica ampliada, bloqueo, falta de insumos y recuperación | Control de 32 líneas + piloto nativo de escala |
| Guardar/reanudar | Regresiones y reinicios nativos; pendiente sesión humana larga |
| CI correcto para el SHA exacto del candidato | Se verifica por revisión; un run pendiente o fallido NO cuenta |
| Paquete y checksum ligados a ese SHA | Publicación de desarrollo automatizada; verificar el candidato elegido |
| Sin fallos críticos abiertos del alcance | Revisar incidencias antes de congelar; tests verdes no prueban ausencia de bugs |
| Arrancar el paquete en un equipo físico objetivo | Pendiente: no sustituirlo por Xvfb, Mesa o runner virtual |
| Lectura externa de jugabilidad | Propuesta: dos personas, 30–60 min cada una, con ayuda mínima y registro de atascos |

Si aparece un crash repetible, corrupción/pérdida de partida o pérdida/duplicación
de materiales, se corrige antes de entregar ese candidato. Una mejora cosmética
no debe abrir otra fase de funciones. La falta de prueba física **no bloquea el
desarrollo**, pero impide afirmar que el paquete ya fue validado en ese equipo.

## Qué separa alpha de beta

Beta exige un alcance de juego acordado y esencialmente completo para esa versión,
no solo un bucle básico funcional. Antes de usar esa etiqueta se propone:

1. Cerrar funciones incluidas y diferidas; no prever reescrituras estructurales del ciclo.
2. Resolver fallos críticos/altos reportados por jugadores de la alpha.
3. Validar sesiones de 1–2 horas en los equipos objetivo, con expansión, reinicios y guardados.
4. Definir hardware mínimo y medir estabilidad, memoria y fluidez reales. El objetivo
   60 FPS/VSync no es una medición y no se certifica desde Mesa.
5. Declarar política de compatibilidad de partidas/actualizaciones y recuperación;
   verificarla para los formatos que se prometan soportar.
6. Si LAN forma parte del alcance beta, validar en dos equipos físicos y red real,
   incluida desconexión/reconexión; si no, mantenerla claramente experimental.

No hay una fecha fiable de beta sin fijar alcance y observar la alpha externa.
Para alpha cerrada, los próximos pasos son **congelar candidato → revisar CI/paquete
→ recoger esas pruebas externas → corregir bloqueadores**, no otra lista de edificios.
No se asigna un porcentaje de completitud ficticio.

## Control de fábrica ampliada

```sh
cargo run --release -p autofact-core --example factory_soak --locked -- .cache/factory-soak
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env AUTOFACT_TEST_CPU=1 LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_factory_soak.py
```

El ejemplo exige un directorio nuevo. Genera fixture y resultados, no cambia el
juego ni las partidas personales. El piloto utiliza `blocked.map` del ejemplo;
para otras rutas usar `AUTOFACT_SOAK_FIXTURE` y `AUTOFACT_TEST_OUTPUT`. Omitir
`AUTOFACT_TEST_CPU` para OpenGL.

- 32 líneas sintéticas de hierro; una salida ausente y una ensambladora adicional
  sin insumos. Requisitos eléctricos/vetas desactivados deliberadamente.
- 12.000 ticks a 20 TPS: 600 segundos **simulados**, ejecutados sin ventana.
- Cada tick comprueba hierro equivalente: mineral/placa = 1, engranaje = 2.
  La entrada nueva se cuenta por entregas observadas de mineros directamente a
  cintas. Este libro de conservación vale para esa fixture, no para todo escenario.
- Diez serializaciones/recargas con igualdad inmediata del guardado y conservación
  del inventario; reparar la primera salida a los 3.000 ticks permite volver a entregar.
- Piloto nativo corto y separado: diagnosticar salida llena e insumo ausente sin
  mutación, colocar un receptor, observar avance en al menos 20 líneas y productos
  en los 32 silos, guardar, salir 0, relanzar y conservar entidades/productos.

Esta evidencia no equivale a diez minutos humanos, balance/economía/energía de una
partida nueva, FPS, hardware físico, audio o prueba LAN de dos procesos. Las otras
regresiones conservan sus propios alcances. No se inventa una corrección si esta
prueba no descubre un defecto reproducible.
