# Máscara de luces por instancia — prototipo GPU solo de tests

Estado actual: **candidato rechazado y retirado del render activo tras A/B/B/A**.
[Resultado y retirada](INSTANCE_MASK_ABBA_REJECTED.md). Este documento conserva
la evidencia histórica del prototipo en el commit `0bc0e3b`, no una ruta vigente.
No se aceptó una mejora de rendimiento ni se certifica hardware físico.

## Diseño histórico aislado (0bc0e3b)

La [auditoría de utilidad](LIGHT_CULLING_OPPORTUNITY.md) mostró que unir máscaras
por draw perdía casi todo el descarte individual. Este prototipo conserva cada
instancia y cada grupo de dibujo, sin compactar ni reordenar las luces.

- Se compila únicamente con `test`, `gpu-window`, Unix y no macOS (banco EGL).
- El shader de producción no se modifica: se genera una variante en memoria.
- Atributo entero separado en location 7, cuatro bytes por instancia y divisor 1.
  Varying `flat uint`: todos los vértices de una instancia transportan su máscara.
- Antes de evaluar una luz se comprueba su bit; el bucle y la acumulación siguen
  usando los slots originales en orden ascendente. No cambia PCF ni la fórmula
  de contribución de las luces conservadas.
- Las envolventes se cachean; el cálculo y la subida ocurren en cada frame del
  prototipo. No se introduce el atributo en el esquema de escena/WebAssembly.
- Las mallas transparentes conservan todos los bits. Geometría incierta conserva
  todas las luces; layout/esquema no admitido usa máscara completa. El modo no
  puede combinarse con ablaciones destructivas o el microbenchmark CPU anterior.
- No se insertan draws ni se modifica el pase de sombras. El atributo adicional
  es ignorado por el shader de sombras, pero mantiene offsets por instancia.

## Cuatro controles en la cámara base

Mismas seis fábricas 96/768/6144 entidades, día y noche. Ocho frames de
calentamiento y doce de muestra por caso, sin consultas temporales GL.

| Modo | Qué llega a GPU | Resultado RGBA/guardados |
|---|---|---|
| `off` | Referencia sin atributo nuevo | Igual byte a byte a la referencia anterior |
| `all` | Atributo real, todos los bits activos | Seis RGBA y seis guardados idénticos a `off` |
| `culled` | Máscaras conservadoras calculadas por instancia | Seis RGBA y seis guardados idénticos a `off` |
| `zero` | Cero luces puntuales, control deliberadamente destructivo | Cambia las seis imágenes; guardados idénticos |

En `culled` se conservaron 550/1910/1773 pares instancia-luz frente a
3887/26040/55680, según tamaño, con iguales recuentos día/noche y cero fallbacks
de escena. No se trata de un candidato que accidentalmente use todas las luces.

El control `zero` alteró 30 909/44 415 píxeles (96 día/noche), 86 582/107 320
(768) y 60 748/78 159 (6144). Confirma que la ruta de atributos/bits actúa de
verdad en GPU; nunca es una opción de calidad ni una optimización aceptable.

## Segunda cámara

Zoom `.75`, yaw `-.55`, pitch `1.02`, centro `(18,11)`, frente a la base de
zoom `.59092224`, yaw `.22`, pitch `.82`, centro `(14,9)`. Cambian frustum y luces:
249/939/1738 instancias visibles y 11/24/24 luces. Se comparan las mismas seis
fábricas entre `off` y `culled`: **seis RGBA y seis guardados exactos**.
Se conservan 434/1838/1841 pares respectivamente, con cero fallbacks de escena.

En total hay doce comparaciones de candidato/referencia exactas (seis por
cámara), más seis de transporte `all` y seis controles negativos activos. No
contar las 36 capturas finales como 36 comparaciones de candidato independientes.

## Regresiones automatizadas

- Contratos geométricos anteriores: límites conservadores, tangencias, negativos,
  interiores de triángulo, todas las mallas, precisión y huella LF/CRLF.
- Generación de shaders: anchors únicos, bit después del límite de slots y antes
  de cargar la luz, referencia sin cambios, errores explícitos por deriva.
- Máscaras completas de escena: offsets originales, transparencias y envolvente
  desconocida; el esquema de más de 24 luces no se acepta para descartar.
- Comparador: exige seis casos, telemetría activa, descarte real, guardados,
  igualdad de RGBA y control destructivo distinto. Cuatro tests sintéticos
  comprueban que no acepta un candidato modificado, un control inactivo ni
  todas las luces disfrazadas de culling.

## Reproducción

Estas órdenes solo aplican al checkout histórico limpio de **0bc0e3b**, no al
render actual. Usar salidas vacías fuera del workspace persistente:

```sh
for mode in off all culled zero; do
  python3 scripts/dev/profile_world_gl.py /var/tmp/masks/base/$mode \
    --samples 12 --no-queries --instance-mask "$mode"
done
for mode in off culled; do
  python3 scripts/dev/profile_world_gl.py /var/tmp/masks/rotated/$mode \
    --samples 12 --no-queries --world-view rotated --instance-mask "$mode"
done
python3 scripts/dev/compare_instance_masks.py /var/tmp/masks/base \
  --reference /ruta/a/referencia-congelada \
  --rotated /var/tmp/masks/rotated --output /var/tmp/masks/RESULTADO.json
```

## Límites y decisión

El resultado hace avanzar la prueba: ahora las máscaras se usan realmente en un
shader, no solo se cuentan en CPU. Se mantiene **solo de tests**. Los timings de
estas ejecuciones secuenciales no son A/B/B/A y no se comparan como ganancias:
el control `all`, la compilación del shader y las cargas del sandbox pueden
alterar los tiempos. Tampoco hay presentación/compositor/VSync en EGL.

Antes de cualquier activación: más estados/animaciones/edición de geometría,
validación del fallback en estados límite, A/B/B/A con coste completo de máscaras
y transporte, ruta nativa experimental y comparación aplicable en GPU física.
Abandonar o replantear si el coste completo es inconsistente. No se reducen luces
visibles, no se relaja la igualdad RGBA ni se promueve r9 por este banco.

## Incidencia de red, separada del experimento gráfico

La CI de 0b1e47d volvió a fallar en Windows, ahora por Winsock 10053 al rechazar
una fábrica sobredimensionada; la huella LF/CRLF ya pasó. La corrección
[de cierre ordenado LAN](LAN_GRACEFUL_REJECTION.md) tiene pruebas TCP locales
red/green y lectura terminal inyectada. El job Windows de 722990e terminó
**SUCCESS**, al igual que ambos macOS, sin saltarse ni reintentar pruebas.
El workflow completo y los commits posteriores se observan por separado: no se
hereda aprobación, no se declara resuelto todo fallo histórico de red y no se
confunde CI Windows con una prueba física de dos PCs.
