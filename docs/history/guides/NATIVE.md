# Autofact · alfa nativa independiente 0.9-alpha.2

**El escritorio es la línea principal de desarrollo.** No necesita navegador ni servidor y ya tiene un ciclo de inicio y salida propio. La web permanece como referencia histórica, no como requisito de igualdad visual.

## Nuevo en esta entrega

### Al iniciar

- **Continuar [F9]:** carga la partida de la ubicación estable del usuario. El botón está deshabilitado si no hay un archivo. Si está dañado, permanece el inicio y muestra el error; no se reemplaza el mundo ni se reescribe el archivo.
- **Nueva partida [N]:** inicia el mundo de progresión. No modifica la partida anterior del disco hasta que guardes explícitamente.
- **Fábrica de prueba:** abre la demo industrial para experimentar.
- **Salir:** cierra desde el inicio sin crear una partida.

El mundo y la simulación esperan mientras estás en el inicio. Tab cambia la opción; Enter la confirma. Por defecto Enter elige Continuar cuando hay archivo, o Nueva partida cuando no lo hay. F5 no escribe desde el inicio.

### Al cerrar la ventana o elegir Salir en Sistema

Si el mundo coincide con el último guardado/carga correctos, sale directamente. Si hay cambios del mundo serializado o es una partida nueva sin guardar, aparece:

1. **Guardar y salir [F5]** — solo sale si el guardado termina correctamente.
2. **Salir sin guardar** — descarta los cambios de la sesión sin tocar el archivo anterior.
3. **Cancelar [Esc]** — vuelve a la misma ventana y sesión, conservando su estado de pausa.

Enter sin una selección explícita cancela: no descarta por defecto. Mientras decides o si falla el guardado, la simulación queda detenida. El error se muestra en el diálogo, que permanece abierto para reintentar o cancelar. Se puede cancelar un cierre y volver a pulsar el cierre del sistema: la petición se restablece correctamente.

**No hay autoguardado.** La posición del jugador y la cámara no forman parte de este formato de partida; no activan por sí solas el aviso. La detección compara el mundo serializado al solicitar salir, no lo serializa continuamente cada fotograma. Las acciones antiguas Nueva partida / Restaurar demo del menú durante una sesión aún no tienen confirmación de reemplazo del mundo en memoria: guarda antes de usarlas. El aviso nuevo protege la salida, no todos los reinicios posibles.

## Ejecutar

Extrae `releases/autofact-native-alpha.2-linux-x86_64.tar.gz` y ejecuta:

```sh
./autofact --help
./autofact --paths
./autofact
```

Opcionales: `--hq` para sombras mayores; `--cpu` para el respaldo de diagnóstico 2D. Requiere una sesión gráfica y bibliotecas del sistema X11/Wayland/OpenGL. Si falla OpenGL se intenta el respaldo CPU. La versión principal es 3D; el respaldo 2D no es visualmente equivalente.

En juego: **F5 guarda; F9 carga**, I abre inventario, T investigación, V láser y Esc cierra la interfaz. La simulación normal puede generar nuevos cambios inmediatamente después de guardar: en ese caso es correcto que se vuelva a pedir confirmación al salir.

## Partidas y preferencias estables

| Plataforma | Carpeta por defecto |
|---|---|
| Linux | `$XDG_DATA_HOME/autofact`; alternativa `$HOME/.local/share/autofact` |
| macOS | `$HOME/Library/Application Support/Autofact` |
| Windows | `%LOCALAPPDATA%\Autofact`; alternativa `%APPDATA%\Autofact` |

Dentro están `autofact.map` y `autofact-ui.cfg`. Menú y atajos usan la misma partida en ambos backends. Las reglas de macOS/Windows están implementadas, pero **esta entrega solo se compiló y probó en Linux/X11**; no se certifican esas plataformas ni Wayland.

```sh
AUTOFACT_DATA_DIR=/ruta/absoluta/a/mis-partidas ./autofact
```

`--paths` consulta sin abrir ventana ni crear datos. Una carpeta absoluta es independiente del directorio de lanzamiento. Si eliges un override relativo, se resuelve respecto de ese directorio de forma explícita. Si no hay carpeta estable válida, se muestra un error.

### Importar una partida anterior

```sh
./autofact --import-legacy /ruta/anterior/autofact.map
./autofact
# Elige Continuar
```

Valida antes de publicar, conserva el original y nunca reemplaza un destino existente, incluso ante importaciones simultáneas. La importación termina sin abrir ventana. Si el destino ya existe, conserva una copia segura y decide cuál utilizar, o selecciona otra carpeta con `AUTOFACT_DATA_DIR`. Las preferencias antiguas no se migran automáticamente.

Se mantiene temporal+sync de archivo+rename e integridad de longitud/CRC32/cierre. La importación crear-sin-reemplazar usa enlace duro desde un temporal del mismo sistema de archivos; si este no lo admite, falla sin usar un fallback que sobrescriba. Los mapas antiguos sin marcas siguen siendo compatibles, pero sus truncamientos entre registros completos no se pueden distinguir de mapas parciales intencionados. CRC32 no es autenticación ni garantía frente a todo daño. No hay copia rotatoria ni garantía contra cortes de energía.

## Verificación actual

- **107 pruebas de biblioteca aprobadas:** 32 core + 75 render.
- **2 pruebas CLI adicionales:** **109 pruebas Rust** en total.
- **10 pruebas nuevas de ciclo de vida/UI:** inicio congelado, errores de Continuar sin reemplazo, continuidad limpia, Nueva partida sin escritura, cierre/cancelación repetibles, fallo y éxito de Guardar y salir, seguimiento de guardado/carga por teclado, fallo de guardado conservando cambios, botones/input exclusivos del inicio, guardado/carga desde menú registrando el estado limpio.
- **6 procesos reales de ventana**, incluidos OpenGL/Mesa y CPU:
  1. Demo nueva → cerrar → cancelar → cerrar de nuevo → guardar y salir.
  2. Continuar desde otra carpeta de lanzamiento → guardar → salida limpia.
  3. Partida corrupta → error visible → Nueva partida sin sobrescribir → salir descartando.
  4. Fallo real de guardado contra un directorio no vacío → error visible y sesión abierta → cancelar → descartar.
  5. Salir desde el inicio sin crear partida.
  6. Mismo recorrido de inicio/cancelación/guardar y salir en el backend CPU.

Ventanas en **Xvfb/X11 virtual y Mesa por software**, no GPU/monitor físicos. Teclado y ratón automatizados; no una partida larga humana ni un benchmark. Se envían mensajes reales `WM_DELETE_WINDOW`, no SIGTERM para simular el cierre. Los errores se comprueban también por su banda de texto visible en la captura, además de comprobar los archivos y la supervivencia del proceso. Los tiempos de inyección dejan margen para el render por software; no son una medición de rendimiento.

Resultados: `pruebas-nativas/ventana-resultados.json`, `estado.json`, `pruebas-rust.txt` y `ventana.log`. Capturas actuales: `inicio-nativo.png`, `salida-nativa.png`, `error-continuar.png`, `error-guardar.png`. No se repitió la batería de paridad web; su evidencia sigue siendo histórica, no una certificación de esta revisión.

### Biblioteca de ventanas

Se incluye `vendor/minifb`, versión 0.27 con una modificación pequeña y documentada: consumir/restablecer peticiones de cierre sin destruir la ventana antes de que el jugador decida. El bucle de la aplicación sale solo tras aprobarlo. Se conservan licencias MIT/Apache. `vendor/minifb/AUTOFACT-PATCH.md` describe el cambio. Linux/X11 se probó; las ramas Windows/macOS/Wayland no se certifican.

## Compilar y reproducir

```sh
cargo test --workspace --locked
cargo build --release -p autofact-game --locked
cargo run -p autofact-game
# En una pantalla aislada, con Xvfb, xdotool y Pillow:
xvfb-run -a env LIBGL_ALWAYS_SOFTWARE=1 python3 scripts/tests/test_native_desktop.py
```

El script mueve el ratón y controla el teclado de DISPLAY: úsalo en una pantalla aislada, no en tu escritorio personal. El workflow Linux ahora prueba el producto nativo y estos recorridos, sin exigir las capturas web archivadas. El workflow se ha actualizado; no se afirma que ya se haya ejecutado en un servicio CI remoto.

## Workspace

Código y desarrollo activo: `/home/user/autofact/`. Entregas anteriores y evidencia: `/home/user/archivo-historico/`. La alfa.1 y sus resultados se conservaron allí. Se retiran compilaciones generadas tras empaquetar y se mantiene una sola entrega actual en `releases/`.

Las referencias visuales históricas se pueden recuperar, sin sobrescribir archivos modificados, mediante:

```sh
python3 scripts/restore_legacy_evidence.py
```

La limpieza anterior verificó por SHA-256 169 archivos antes de retirarlos del árbol activo. El inventario de restauración está junto a los archivos históricos. No se borran partidas de usuario ni fuentes. Las herramientas y dependencias quedan en caché de sesión excluida del snapshot.

## Próximas prioridades

1. Inventario, construcción e investigación probados de principio a fin en la ventana nativa.
2. Resoluciones pequeñas, escalado, foco y navegación por teclado. Esta pantalla se verificó en la ventana inicial de 1100×820, no en todos los tamaños.
3. Confirmación al reiniciar/cambiar el mundo durante una sesión; después copia de seguridad y recuperación.
4. Partidas largas, rendimiento, GPU física y empaquetado por plataforma.

Estas prioridades no se presentan como funciones ya implementadas. No se certifica paridad universal ni igualdad de píxeles con HTML.
