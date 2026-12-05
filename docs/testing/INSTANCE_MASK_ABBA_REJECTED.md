# Máscara por instancia: A/B/B/A rechazado

**Decisión: no aceptar ni activar el candidato; hooks retirados del render activo.**
Se conserva el prototipo completo en Git, commit
`0bc0e3bf770a0e4ca0b8e4dddd8914de1b21600a`, y en su respaldo verificado. No se
elimina la corrección LAN ni los contratos geométricos/diagnóstico CPU útiles.

## Experimento y criterio registrado antes de medir

Orden secuencial **A1/B1/B2/A2**, referencia sin atributo frente al prototipo
con máscara conservadora. Seis escenas congeladas, misma cámara base, día/noche,
96/768/6144 entidades; 48 muestras por escena/pasada y ocho warmup. Total:
**24 bloques, 1152 frames medidos**, además del calentamiento.

- Sin consultas temporales GL, sincronización añadida por frame ni cambios de
  luces, PCF o geometría. Se conserva la instrumentación CPU común a ambos.
- La medida principal es tiempo de bloque completado dividido entre 48. Incluye
  el drenaje final de cola preexistente al final del bloque, no un `finish` por
  frame. No es tiempo GPU ocupado ni FPS de presentación.
- Incluye el coste completo del candidato: layout, cajas, intersecciones,
  máscaras, streaming del buffer, binding del atributo y rama del shader.
- No se ejecutaron otras compilaciones/regresiones durante las medidas; cada
  invocación comprueba el build antes del bloque, fuera de su tiempo medido.
- Criterio de cribado: las seis escenas deben mejorar en ambas parejas, reducción
  media mínima del 2 % y deriva absoluta entre repeticiones A y B no mayor al
  5 %. Es una regla conservadora de decisión, no significación estadística.
- Incluso pasar el cribado solo autorizaría pruebas nativas, no activar el juego.
  Estos umbrales no se ajustaron al ver los resultados.

`PLAN.json` precede las ejecuciones. El script exacto al ejecutarlas y su SHA-256
se conservan en la evidencia. Las fuentes render/contratos/shaders fueron iguales
en las cuatro pasadas. El repo estaba marcado dirty por los dos scripts nuevos
de medición/tests; no por un cambio de shader entre A y B.

## Resultado de tiempo completado

Porcentajes positivos = **más lento**. La media compara las sumas B1+B2 con
A1+A2; no es el promedio de porcentajes de las parejas.

| Escena | B1/A1 | B2/A2 | Cambio medio | Deriva referencia A2/A1 |
|---|---:|---:|---:|---:|
| 96 día | +2,70 % | −2,75 % | −0,15 % | +9,04 % |
| 96 noche | +5,93 % | +11,64 % | +8,74 % | −3,09 % |
| 768 día | +7,42 % | +11,45 % | +9,44 % | +0,22 % |
| 768 noche | +6,83 % | +9,64 % | +8,25 % | +1,26 % |
| 6144 día | +1,80 % | −8,20 % | −3,46 % | +10,78 % |
| 6144 noche | +0,46 % | −4,52 % | −2,10 % | +5,78 % |

Ninguna escena cumple el cribado completo. Tres son más lentas en ambas parejas;
las otras no mejoran en ambas y la referencia deriva más del límite. **No hay
una ganancia consistente que justifique transportar esta versión al nativo.**
No se concluye que toda técnica de culling sea universalmente más lenta, ni que
el mismo resultado se reproduzca en otra GPU. Es un rechazo de este candidato
con este coste completo y este banco llvmpipe/EGL.

## Integridad

- Los seis RGBA y seis guardados fueron idénticos byte a byte en las cuatro
  pasadas, además de tener hashes y recuentos iguales.
- B1 y B2 ejercitan máscaras reales: pares conservados 550/1910/1773 frente a
  3887/26040/55680; cero fallbacks de escena. A1/A2 no tienen atributo nuevo.
- Se mantienen las [pruebas anteriores de dos cámaras y controles activos](INSTANCE_LIGHT_MASK_PROTOTYPE.md)
  como evidencia histórica de equivalencia, no como prueba de ganancia.
- Las pruebas sintéticas del comparador rechazan cambios de píxeles, muestras
  incorrectas, fuentes distintas, consultas GL, una pareja invertida, deriva y
  ganancias insuficientes. Un resultado positivo nunca marca activación/perf
  aceptada sin la validación posterior.

## Retirada y reproducción histórica

Se quitan del código activo el módulo GPU experimental, atributo, varyings,
hooks de subida/binding, selección por entorno y las opciones exclusivas del
experimento. No se dejan ramas de candidato en el ejecutable ni en los tests de
render actuales. El esquema de escena y shaders originales no se modifican.
La auditoría CPU de oportunidad y contratos conservadores siguen siendo de tests.

Para repetir, restaurar un checkout **limpio** del commit del prototipo fuera del
workspace persistente. El runner actual exige ese commit explícito; no reinyecta
el candidato ni modifica la rama de trabajo:

```sh
git clone /ruta/al/history.bundle /var/tmp/autofact-prototype
git -C /var/tmp/autofact-prototype checkout 0bc0e3bf770a0e4ca0b8e4dddd8914de1b21600a
python3 scripts/dev/profile_instance_mask_abba.py /var/tmp/repeat-masks \
  --source-root /var/tmp/autofact-prototype
```

La evidencia del primer run se obtuvo antes de retirar el prototipo, usando las
mismas fuentes de ese commit; conserva su runner original exacto. El runner
actual cambia solo la selección explícita del checkout histórico, no el criterio.

## CI anterior cerrada por separado

La CI de 0bc0e3b (47547772819) terminó **SUCCESS** en las cuatro plataformas,
paridad y publicación. El respaldo automático de historial 47547772777 también
pasó. Se descargaron independientemente los seis assets publicados: tamaños,
SHA-256, manifiestos, identidad de paquetes y tag al commit exacto correctos.
Esto no certifica GPU física, dos PCs o audio, ni hereda aprobación al commit de
retirada. La release anterior no incluye el culling de tests en su ejecutable.

## Próxima prioridad

Cerrar esta vía sin otro microcambio de shader a ciegas. El coste completo no
respaldó la utilidad geométrica. Volver a mejoras de uso del juego (p. ej. copiar
configuración de máquinas o rutas cooperativas por lotes), con contratos de
simulación, guardado y autoridad antes de ampliar la UI. No se implementan aquí
nuevas funciones ni se cambia la jugabilidad para fabricar una ganancia.

## Higiene del banco local después de medir

El primer gate posterior a la retirada falló ejecutando un artefacto debug
obsoleto de la prueba roja: enumeraba 17 tests de red, sin `read_batch`, y su
archivo de dependencias tampoco incluía `transport_read.rs`, aunque el árbol
actual sí lo contiene. El checkout antiguo del control rojo había compartido
`CARGO_TARGET_DIR`. No se contó ese fallo como un pase ni como una ejecución del
código de red actual. Se preservaron su log y archivo de dependencias.

Se limpiaron únicamente los artefactos de `autofact-net` y se reconstruyó: ahora
se enumeran las 18 pruebas y pasa la de lectura terminal que faltaba. Se repitió
el gate completo, sin omitir/reintentar automáticamente pruebas ni tocar la red.
El reproductor histórico usa un target Cargo propio dentro de su salida externa,
para no volver a mezclar revisiones. Este incidente debug ocurrió después del
A/B/B/A y no altera sus cuatro juegos de fuentes ni la telemetría GPU verificada.
No se presenta como un fallo de LAN nuevo ni como un diagnóstico general de Cargo.
