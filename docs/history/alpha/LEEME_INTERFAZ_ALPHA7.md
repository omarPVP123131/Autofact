> Documento histórico conservado como contexto. Sus comandos y resultados no son la interfaz activa ni una ejecución actual de CI. Véase [documentación vigente](../../README.md).

# Autofact · alpha.7 — avisos, legibilidad y nombres

Extrae el ZIP completo y abre **Autofact.exe**. Juego de escritorio independiente Rust/OpenGL 3.3, sin navegador ni servidor. `Iniciar-CPU.cmd` abre el respaldo diagnóstico 2D. Alpha.6 se conserva como alternativa; no se sobrescribe su paquete.

## Novedades

Abre **Sistema → Gráficos e interfaz**:

- **Texto HUD: GRANDE** aumenta textos contextuales de orientación, avisos y construcción. No escala toda la interfaz, no cambia cámara ni rectángulos de clic. No es escalado global/DPI.
- **Avisos visibles** permite ocultar individualmente seis categorías: sin energía, sin mineral, salida llena, faltan insumos, sin proyecto y sin módulos científicos. Los filtros afectan tarjetas e iconos de aviso; no reparan ni cambian las máquinas. Su estado sigue disponible en el inspector.
- **Mostrar todos los avisos**, también accesible desde el HUD cuando hay filtros, recupera todas las categorías con un clic. No hay sonido de alarma nuevo ni mezclador de audio: “ocultar” es filtrado visual.
- Preferencias locales guardadas al salir normalmente. No cambian materiales ni reglas. Se conservan al reiniciar, independientemente de la partida; los marcadores siguen asociados a su mundo guardado.

**F4** sigue abriendo el mapa; **M** sigue siendo Costos/Sandbox. En el mapa, selecciona un marcador y pulsa **Renombrar**:

- El nombre usa texto del sistema operativo, ya no una tabla de teclas físicas estadounidenses. Se ha verificado exactamente **Minería José ñ**, incluida su restauración al abrir otro proceso.
- Máximo 32 caracteres Unicode escalares; Backspace borra un escalar, Enter confirma y Esc cancela. No hay cursor de selección, pegado ni certificación de composición IME o grafemas. Las fuentes no prometen representar todos los alfabetos o emoji.
- Escribir N o M dentro del editor no debe disparar acciones del mundo.

Consulta `docs/history/alpha/LEEME_MAPA_ALPHA6.md` para mapa, construcción y confirmaciones de guardado. Su párrafo histórico sobre letras físicas/sin acentos queda reemplazado por este documento. Resto de controles y formato de mapa sin cambios.

## Guardados y compatibilidad

Se mantienen `autofact.map`, su copia previa `.bak` y las ubicaciones establecidas por el juego (o `AUTOFACT_DATA_DIR`). No se incluye una partida del usuario en el ZIP. **Haz copia de tu carpeta de datos antes de alternar versiones.** No hay autosave: F5 guarda el mundo. La cámara y la posición del jugador no se serializan en el mapa.

`autofact-ui.cfg` añade una extensión independiente `UI_OPTIONS 1` con checksum. Si esa extensión está dañada, se usan opciones seguras sin descartar por ello los marcadores válidos del bloque asociado al mapa. Es una comprobación contra corrupción accidental, no autenticación ni garantía contra un corte de energía. La compatibilidad de lectura de opciones nuevas por versiones anteriores no está certificada; conserva tu copia antes de volver atrás.

## Verificación y límites

- 169 pruebas Rust en Linux; 172 del target Windows x64 ejecutadas bajo Wine.
- Nuevo recorrido: 16 comprobaciones en cada uno de Linux/OpenGL, Windows-PE/Wine/OpenGL y Windows-PE/Wine/CPU; tres procesos y cinco capturas por configuración.
- Regresión de mapa/juego: 16 comprobaciones por configuración, seis procesos en total. Continuidad HUD: seis procesos. Ciclo de vida: doce procesos. Replay: 186 estados iguales entre plataformas y ocho checkpoints de traza iguales.
- Evidencia y hashes exactos en `ESTADO.json`, `INFORME_QA.html`, `pruebas/` y `SHA256SUMS.txt`.

**Wine y Mesa software no son Windows real ni GPU física.** No se certifican hardware, controladores, DPI, rendimiento, todos los métodos de entrada ni ausencia de bugs. No se ejecutó CI remoto ni QA del jugador. El piloto actúa solo en partidas sintéticas y un escritorio virtual de desarrollo durante una sesión activa del asistente; no observa tu PC ni queda trabajando como servicio al terminar.

## Pendientes explícitos

Escalado global/DPI de toda la interfaz; señales de puertos más claras sobre máquinas existentes; edición IME/selección/pegado; validación en Windows y GPU físicos. Este incremento no los presenta como terminados.
