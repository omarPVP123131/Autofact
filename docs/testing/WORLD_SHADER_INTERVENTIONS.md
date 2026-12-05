# Mundo 3D: aislar materiales, luces puntuales y muestreo PCF

Continuación de [la atribución de etapas](WORLD_GL_PROFILING.md). No es una
optimización de calidad ni una certificación de GPU física.

## Aislamiento seguro

`gpu_world_diagnostic.rs` solo se compila en tests Unix no-macOS. El binario del
juego utiliza directamente el shader original y no lee el selector de diagnóstico.
Las fuentes GLSL compartidas con WebGL no se modifican.

`profile_world_gl.py --diagnostic` selecciona explícitamente:

- `reference`: shader original, bytes idénticos.
- `materials_off`: desactiva solo el bloque de desgaste/detalle de superficies;
  conserva los valores iniciales de suciedad/acero expuesto y la familia PBR.
  Cambia albedo y normales; puede alterar también decisiones posteriores de luz.
- `points_off`: desactiva el bucle de luces puntuales; conserva sus datos de escena.
- `pcf_off`: sustituye el resultado del muestreo de sombras por 1. El pase que
  genera el mapa de sombras se sigue dibujando: no se está midiendo quitarlo.

Estos tres últimos modos **cambian intencionadamente la imagen**, y solo existen
para medir intervenciones. No son opciones del juego, presets rápidos o ganancias
aceptadas. El compilador puede eliminar trabajo dependiente: las diferencias NO
son costes aditivos/aislados de componentes. Tampoco se suman CPU e intervalos GL.

La transformación exige anclas únicas y ordenadas; si cambia el shader base,
produce error en lugar de medir silenciosamente la referencia. Hay pruebas de
identidad de referencia, modos explícitos, anclas ausentes/duplicadas/invertidas.

## Protocolo y reproducción

Mismo banco EGL de seis casos: 96/768/6144 entidades, día/noche; 1280×720, sombras
2048², misma cámara y fábrica pausada, partículas activas. Mesa/llvmpipe software.
24 muestras por caso y ocho warmup. Cada ejecución usa un destino nuevo.
Compilar antes de medir y no ejecutar otros benchmarks en paralelo.

Orden simétrico: referencia, materiales, puntuales, PCF, PCF, puntuales,
materiales, referencia. Dos repeticiones por intervención; no es una estimación
estadística exhaustiva. P99 de este tamaño es exploratorio.

```sh
# CARGO_TARGET_DIR, TMPDIR, CARGO_HOME y caché Mesa deben estar fuera del repo.
i=0
for mode in reference materials_off points_off pcf_off pcf_off points_off materials_off reference; do
  i=$((i+1))
  python3 scripts/dev/profile_world_gl.py \
    "/var/tmp/world-interventions/attribution-$i-$mode" \
    --samples 24 --diagnostic "$mode"
done
python3 scripts/dev/compare_world_interventions.py \
  /var/tmp/world-interventions /var/tmp/world-interventions/report.json
```

El analizador exige las seis escenas, ocho etapas, 24 muestras, hashes de fuentes
iguales en los ocho runs y los mismos guardados/recuentos. Cada intervención debe
cambiar píxeles y repetir el mismo RGBA en sus dos ejecuciones. La referencia
inicial/final debe coincidir. Se verificó además contra los seis RGBA de la línea
base del commit anterior a77444a: todos idénticos. No se confundió ausencia de
partículas, una caída a CPU o un modo que no se aplicó con una mejora.

## Resultados: cambio del intervalo opaco

Porcentaje = media(p50 intervención 1, p50 intervención 2) /
media(p50 referencia inicial, p50 referencia final) − 1. No es p50 de todas las
muestras combinadas ni tiempo GPU ocupado puro. Negativo significa menor intervalo.

| Entidades/luz | Sin materiales | Sin puntuales | Sin muestreo PCF |
|---|---:|---:|---:|
| 96 día | −12.8% | −24.1% | −34.6% |
| 96 noche | −12.5% | −25.3% | −31.8% |
| 768 día | −6.8% | −31.5% | −32.8% |
| 768 noche | −4.8% | −29.7% | −29.6% |
| 6144 día | −8.9% | −31.7% | −30.0% |
| 6144 noche | −7.7% | −30.0% | −29.1% |

La media del bloque completado varía de forma distinta: sin materiales entre
−8.8% y +3.1%; sin puntuales entre −22.8% y −17.7%; sin PCF entre −20.1% y −10.1%.
No extrapolar el cambio del opaco a FPS global ni a otros drivers/hardware.

**Decisión:** priorizar iluminación/muestreo PCF antes que reescribir el detalle
procedural. No eliminar luces, PCF o materiales para aparentar una optimización.
Los CSV crudos y p50/p95/p99 por etapa se conservan en el respaldo de auditoría.

## Candidato descartado: nivel explícito para PCF

Tras el aislamiento se ensayó cambiar `texture(...)` a `textureLod(..., 0.0)`
solo en el muestreo PCF: mismas nueve coordenadas, comparaciones, suma, orden,
pesos, resolución, filtro NEAREST y sombras. El mapa actual solo tiene nivel 0.
El candidato existió únicamente en la transformación test-only; nunca se aplicó
al shader de producción/WebGL.

Piloto de seis casos: RGBA idénticos. A/B/B/A posterior, sin consultas, 48 muestras
por caso y ocho warmup: RGBA/guardados/recuentos idénticos en los cuatro runs.

| Caso | A1 / B1 / B2 / A2 media de bloque ms | Cambio candidato |
|---|---|---:|
| 96 día | 123.71 / 139.04 / 137.20 / 125.19 | +10.99% |
| 96 noche | 130.16 / 140.57 / 139.50 / 128.42 | +8.31% |
| 768 día | 224.81 / 245.55 / 247.91 / 227.53 | +9.09% |
| 768 noche | 229.25 / 254.58 / 257.93 / 233.41 | +10.78% |
| 6144 día | 335.80 / 371.13 / 365.90 / 372.90 | +4.00% |
| 6144 noche | 362.26 / 364.45 / 343.72 / 361.15 | −2.11% |

Cambio = media(B1,B2)/media(A1,A2)−1. Cinco de seis casos sin mejora y deriva
entre ejecuciones: **rechazado**. No es evidencia de una regresión universal de
11% ni de una ganancia en hardware físico. Se retiraron el modo candidato y su
opción CLI; solo se conservan en el respaldo para poder reproducir el descarte.

El siguiente cambio con mayor alcance requiere reducir trabajo de iluminación
que se pueda demostrar invisible (culling conservador), no borrar iluminación.
Antes de implementarlo se necesitan límites geométricos/transformaciones y
contratos de borde que impidan apagar una luz visible. Este bloque no lo da por
resuelto ni incorpora más complejidad sin esas garantías.

## Gates del bloque

378 pruebas Rust correctas, 0 fallidas y 2 ignoradas; 21 pruebas Python correctas.
Formato, layout/publicación (406 inputs), build release y check WebAssembly
correctos. Confirmación final de referencia: seis RGBA/guardados iguales a las
referencias medidas. El binario release no contiene el selector de intervención;
GLSL, sesión, núcleo y red no cambiaron. Las ablaciones no se habilitan en otros
tests sin solicitar también `AUTOFACT_WORLD_AUDIT`.

La entrega anterior a77444a quedó cerrada por separado: ambas workflows CI y los
seis jobs nativos SUCCESS; seis assets públicos descargados/verificados, identidad
de paquetes y CLI Linux (--version/--help/--paths) con salida 0 sin crear datos.
Esto no anticipa el resultado de la CI del nuevo commit.
