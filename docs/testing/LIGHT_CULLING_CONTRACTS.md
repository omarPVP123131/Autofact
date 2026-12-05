# Contratos previos al descarte de luces

Estado: **prototipo solo de tests, no integrado en el render**. No se anuncia una
ganancia de FPS, culling listo para producción o certificación de GPU física.

[Las intervenciones de shader](WORLD_SHADER_INTERVENTIONS.md) priorizaron
iluminación, pero quitar luces visibles o muestras PCF incumple la apariencia.
Antes de cambiar listas/uniformes/shaders se necesitan contratos de geometría.

## Qué se implementa aquí

`light_bounds_contract.rs` y su módulo de tests solo se incluyen con `cfg(test)`.
El ejecutable, WebAssembly, paquete de escena, lista de luces, shaders y draw calls
no los utilizan. Tampoco se modifica simulación, guardados, autoridad LAN o VSync.

1. Una envolvente local toma todos los vértices indexados de cada malla.
2. Incluye el origen (aprones degenerados) y z=.078 (raíles bajados por conexiones).
3. Una caja mundial deliberadamente amplia usa la suma de máximos absolutos
   escalados. Evita depender de yaw/pitch particulares; soporta escalas negativas,
   cero y no uniformes, además del pitch especial de carga en cintas.
4. Un margen basado en epsilon f32 amplía la caja y la esfera de influencia.
5. Intersección esfera/caja: conservar tangencias y casos inciertos. No alcanza
   con comprobar si una luz ilumina alguno de los vértices: puede afectar al
   interior de un triángulo sin iluminar ninguno de ellos.
6. El radio mínimo es `.1`, igual al shader; radios cero o negativos no se tratan
   como esfera vacía. NaN, infinitos, datos fuera del dominio estudiado y más de
   24 luces requieren conservar la referencia, nunca descartar agresivamente.
7. La máscara propuesta conserva índices y orden originales. No compacta ni
   reordena la acumulación de iluminación.

El dominio de estudio está acotado a magnitudes inferiores a 1 000 000 unidades;
fuera de él hay fallback. Las envolventes demasiado grandes también conservan la
referencia. No se afirma una demostración formal de precisión de sin/cos/FMA de
todos los drivers: los márgenes y tests CPU son un **requisito previo**, no la
validación GPU que faltaría para activar el algoritmo.

## Pruebas

```sh
cargo test -p autofact-render light_bounds_contract --locked -- --nocapture
# Para el corpus optimizado, sin convertir el tiempo del test en benchmark:
cargo test --release -p autofact-render light_bounds_contract --locked -- --nocapture
```

Se ejercitan las **62 mallas** actuales y doce transformaciones: identidad,
giros/pitch, reflexión, escalas no uniformes/cero, conexiones 8..11 y carga
64..67. Se comprueban **932 364 casos de vértice indexado/transformación**, no
932 364 vértices únicos. La referencia CPU replica solo las operaciones de
posición de `mesh3d.vert.glsl`; no abre GPU ni certifica su salida.

También hay pruebas de tangencias, esquinas, radios mínimos, entradas inválidas,
límites de esquema, orden de bits, puntos afectados cerca de bordes, covariancia
de traslación y triángulo afectado solo en su interior.

Una huella de cambio del shader de vértices exige revisar el modelo si cambia la
fuente; no es un hash de seguridad ni se debe actualizar a ciegas para pasar CI.

## Lo que aún falta antes de activarlo

- [Utilidad y coste CPU ya medidos](LIGHT_CULLING_OPPORTUNITY.md): la unión por
  draw pierde casi todo el descarte; la vía por instancia sigue sin integrarse.
  Los recuentos geométricos no demuestran una ganancia de rendimiento.
- Cubrir interpolación/interior, clipping, animaciones y cambios de geometría con
  evidencia GPU y fallback; conservar todas las luces cuando haya incertidumbre.
- Comparación RGBA exacta referencia/candidato y repetición en estados/cámaras.
- Solo después, A/B/B/A sin esperas añadidas ni consultas y pruebas nativas.
- La validación en llvmpipe no sustituye hardware físico.

## Incidencia de CI observada durante este bloque

La CI de f24997d falló en pruebas Rust de macOS arm64 con estado 101. Las
anotaciones públicas originales no indicaban qué prueba; los logs exigían iniciar
sesión. No se atribuye a una causa inventada ni se declara aprobado ese run.

El commit de diagnóstico b2631e4 conserva exactamente `cargo test --workspace
--locked` y todos sus fallos. Añade únicamente una cola acotada en una anotación
pública de GitHub Actions y ocho tests del runner. No hay retries, skips nuevos ni
conversión de 101 a 0. Su ejecución remota se observa por separado: no constituye
por sí sola una corrección del fallo original.

## Validación local y observación remota

- Diez contratos nuevos correctos, incluyendo 932 364 casos indexados.
- Workspace debug mediante el runner estricto: 388 correctas, 0 fallidas y
  2 ignoradas (no se cuentan como correctas).
- Python: 15 publicación + 6 release + 8 runner = 29 correctas.
- Formato, layout/publicación, build release y check WebAssembly correctos.
- Confirmación EGL final de seis escenas: todos los RGBA/guardados idénticos a la
  línea base de a77444a. No se activó ninguna máscara de luces.

En b2631e4 el job macOS arm64 terminó SUCCESS con las mismas pruebas Rust,
sin reintentar ni omitir ninguna en el runner. El fallo anterior de f24997d no
se reprodujo en ese job, pero su causa histórica sigue sin determinarse. No se
presenta la mejora de observabilidad como una corrección probada ni se da por
aprobada toda la pipeline por el resultado de un solo job. La CI del commit de
estos contratos se observa por separado tras publicarlo.

**Actualización posterior:** la CI de 090e411 falló en Windows/macOS Intel; Linux
y macOS ARM pasaron. Paridad/publicación quedaron bloqueadas. La anotación Intel
identifica el test LAN de fábrica sobredimensionada, sin aserción completa.
4b65044 divide los diagnósticos bajo el límite de anotación y conserva el estado
de fallo; no es una corrección LAN probada. Véase la auditoría enlazada arriba.

El diagnóstico posterior de Windows en 4b65044 sí identificó una causa distinta:
la huella comparaba CRLF con LF. dc2006e normaliza únicamente CRLF, conserva el
valor esperado y añade un test que sigue detectando cambios reales de shader.
No se alteró el shader ni se atribuye el fallo LAN de Intel a esta causa.

El [A/B/B/A posterior por instancia](INSTANCE_MASK_ABBA_REJECTED.md) rechazó el
candidato por coste completo inconsistente. Sus hooks GPU se retiraron; estos
contratos y la auditoría CPU siguen disponibles sin activar culling.
