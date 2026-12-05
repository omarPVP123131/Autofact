# Utilidad y coste CPU del descarte conservador

Estado: **auditoría de solo lectura; máscaras sin integrar al shader**.
Se mantiene la referencia en producción, sin modificar luces, PCF, apariencia,
orden de acumulación, agrupación de dibujos, escenas o simulación.

## Método

- Mismas seis fábricas congeladas, cámara y horario de
  [la atribución original](WORLD_SHADER_INTERVENTIONS.md): 96/768/6144 entidades,
  día y noche. No confundir entidades totales con instancias visibles.
- Dos ejecuciones secuenciales optimizadas en el sandbox (llvmpipe), sin consultas
  temporales GL, con 8 frames de calentamiento y 12 frames de render por escena.
- Después de leer el RGBA final, calcular máscaras con las envolventes de
  [los contratos geométricos](LIGHT_CULLING_CONTRACTS.md): 8 cálculos de
  calentamiento y 128 muestras CPU por escena y ejecución (1536 muestras total).
- Se cachean envolventes y layout; se reutiliza memoria para máscaras. El tiempo
  incluye cajas, intersecciones luz/caja, escritura de máscaras y OR por malla.
  Excluye construcción de mallas, parsing/layout, asignaciones iniciales, subidas
  GPU, coste de atributos, ramas de shader y presentación. No es coste total de
  una futura integración ni se extrapola a otro procesador.
- Máscara individual: un bit por slot original de luz. Máscara por draw: OR de
  las instancias de esa malla, sin subdividir grupos, reordenar ni nuevos draws.
- Se estudia únicamente la partición opaca. Fallback mantiene todas las luces;
  ningún fallback apareció en estas seis capturas. No se altera la referencia.

## Resultado geométrico reproducido en ambas ejecuciones

Día/noche tienen iguales recuentos geométricos, no necesariamente igual coste.
«Descarte» es porcentaje de **pares instancia-luz**, no porcentaje de iluminación,
fragmentos, tiempo GPU o FPS. Los índices ponderados tampoco son píxeles: no
modelan área proyectada, oclusión, overdraw ni retornos tempranos del material.

| Entidades | Instancias opacas | Luces | Pares originales | Descarte por instancia | Descarte por draw | Ahorro individual perdido al unir |
|---:|---:|---:|---:|---:|---:|---:|
| 96 | 299 | 13 | 3887 | 85,85 % | 11,32 % | 86,81 % |
| 768 | 1085 | 24 | 26040 | 92,67 % | 3,00 % | 96,76 % |
| 6144 | 2320 | 24 | 55680 | 96,82 % | 3,69 % | 96,19 % |

Ponderando por índices de geometría: descarte individual de 68,89/82,85/91,49 %;
por draw de 7,97/3,56/6,02 %. Sigue siendo una aproximación geométrica, no GPU.
Se observan 23 grupos opacos no vacíos por escena. La unión deja cero luces en
0/2/2 grupos respectivamente. Máscaras individuales hipotéticas: 1196/4340/9280
bytes a cuatro bytes por instancia, sin considerar alineación ni transporte GPU.

## Coste CPU observado, milisegundos

Cada celda muestra el rango entre las dos ejecuciones, no intervalo de confianza.
No se ejecutaron compilaciones ni regresiones simultáneas a estos benchmarks.

| Escena | p50 CPU | p95 CPU |
|---|---:|---:|
| 96 día | 0,04890–0,04917 | 0,06259–0,08654 |
| 96 noche | 0,04891–0,04921 | 0,06238–0,07378 |
| 768 día | 0,28464–0,31118 | 0,31046–0,34547 |
| 768 noche | 0,28508–0,28613 | 0,31540–0,32029 |
| 6144 día | 0,62060–0,75365 | 0,64780–0,91143 |
| 6144 noche | 0,64957–0,87136 | 0,98597–1,05886 |

Hay variación apreciable en la escena grande. No se vende como coste fijo ni como
prueba de caber en 60 FPS; el sandbox no certifica hardware físico o VSync.
Los tiempos de render de estas ejecuciones **no son un A/B** ni se comparan como
ganancia con archivos históricos. El benchmark CPU está fuera del bloque render.

## Integridad y decisión

- Las seis capturas RGBA y seis guardados coinciden byte a byte con la referencia
  geométrica anterior, ya contrastada con a77444a, en ambas ejecuciones.
- Recuentos de máscaras, pares e índices idénticos entre ejecuciones.
- Dos nuevos tests verifican unión por draw/fallback y rechazo de layout inválido.
- El resumidor exige seis escenas, 128 muestras distintas por caso, sumas de
  grupos y orden de magnitudes. Controles negativos: rechaza RGBA alterado,
  muestra CPU faltante y recuentos divergentes.

**No integrar una máscara única por draw:** borra casi todo el descarte individual
justo en las escenas medianas y grandes. Esto no demuestra que toda variante
por draw sea más lenta: no se midió un candidato GPU.

El resultado por instancia justifica estudiar un prototipo **solo de tests**, con
un atributo separado y fallback, sin romper instancing ni reordenar luces. Antes
de activar nada faltan equivalencia RGBA usando realmente las máscaras,
variaciones de cámara/estado, coste de transporte/ramas, A/B/B/A y presentación
nativa. La igualdad actual solo confirma que esta auditoría no altera el render.
No se ha obtenido ni aceptado una mejora de rendimiento.

## Reproducción

Usar directorios vacíos fuera del workspace para regenerables. Ejecutar dos veces
sin otras cargas de compilación/pruebas, cambiando `run1` por `run2`:

```sh
python3 scripts/dev/profile_world_gl.py /var/tmp/autofact-opportunity/run1 \
  --samples 12 --no-queries --light-opportunity
python3 scripts/dev/profile_world_gl.py /var/tmp/autofact-opportunity/run2 \
  --samples 12 --no-queries --light-opportunity
python3 scripts/dev/summarize_light_opportunity.py \
  --reference /ruta/a/referencia-congelada \
  --output /var/tmp/autofact-opportunity/SUMMARY.json \
  /var/tmp/autofact-opportunity/run1 /var/tmp/autofact-opportunity/run2
```

La primera ejecución registrada antes de añadir la opción CLI empleó
`AUTOFACT_LIGHT_OPPORTUNITY=1`; la segunda usa la opción explícita. La CLI actual
limpia esa variable heredada y solo activa el diagnóstico con su opción.
Los CSV `light-opportunity-{cases,meshes,cpu}.csv` conservan los datos crudos;
el archivo meta separa el coste inicial de cacheado de envolventes.

## Estado CI separado

La CI de 090e411 terminó en fallo: Windows/macOS Intel no pasaron las pruebas
Rust; Linux/macOS ARM sí. Paridad y publicación quedaron bloqueadas. La anotación
Intel identifica el test de rechazo LAN de fábrica sobredimensionada, pero truncó
la aserción. El seguimiento 4b65044 divide anotaciones escapadas en bloques de
menos de 2400 bytes y expone primero el final. Conserva el comando, códigos de
salida y todas las pruebas: no es una corrección LAN ni aprobación de la CI.


El seguimiento 4b65044 reveló en Windows la aserción completa de huella de shader:
LF produce `5541410869406487775` (`0x4ce70bd3797654df`); CRLF produce
`14334125070406721905`, exactamente el valor de la CI. dc2006e normaliza solo
CRLF→LF antes del hash, sin cambiar la huella esperada ni el shader. Una regresión
exige igualdad LF/CRLF y desigualdad para cambiar `.078`→`.079` o añadir CR suelto.
Esto corrige el fallo de representación reproducido, no el incidente LAN Intel:
el job Intel de 4b65044 pasó sin una corrección LAN, lo cual no prueba su solución.
La CI de los commits siguientes se debe comprobar aparte; no se hereda el verde.

La [prueba GPU por instancia](INSTANCE_LIGHT_MASK_PROTOTYPE.md) ya superó su
equivalencia inicial con dos cámaras y controles de transporte/cero. Después,
el [A/B/B/A de coste completo](INSTANCE_MASK_ABBA_REJECTED.md) no mostró una
ganancia consistente: el candidato se rechazó y se retiró del render activo.
