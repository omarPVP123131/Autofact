> Documento histórico conservado como contexto. Sus comandos y resultados no son la interfaz activa ni una ejecución actual de CI. Véase [documentación vigente](../../README.md).

> **Revisión conservada alpha.4.** La entrega actual alpha.5 añade continuidad del HUD y copia `.bak`: [guía actual](LEEME_CONTINUIDAD_ALPHA5.md). Los límites que siguen describen alpha.4.

# Autofact · Windows x64 · alpha.4 — HUD y orientación

**Esta entrega implementa cambios en el juego nativo Rust/OpenGL. No es la maqueta HTML.** Extrae el ZIP completo y abre `Autofact.exe`. La entrega alpha.3 se conserva por separado para poder volver a ella.

## Qué cambia al jugar

### Encontrar al ingeniero y volver a orientarte

- El radar ahora diferencia el **ingeniero**, la **huella de cámara sobre el suelo**, la **base EV-07** y el **destino fijado**. Se mantiene norte-arriba aunque gires la cámara del mundo.
- Arriba a la izquierda aparece **Cámara libre** o **Siguiendo al ingeniero**.
- **Seguirme:** centra la cámara y activa seguimiento; no mueve al ingeniero.
- **Ver base:** muestra EV-07 con la cámara, sin abrir automáticamente investigación y sin teletransportar.
- **Guiarme a base EV-07:** fija la base como destino; muestra rumbo cardinal y distancia en celdas **desde el ingeniero**, no desde la cámara. No camina por ti ni promete una ruta libre de obstáculos.
- Si el ingeniero queda fuera de la vista utilizable, aparece un botón para recuperarlo.
- La X del pequeño panel de destino lo despeja. El destino informa al llegar a dos celdas o menos; permanece fijado hasta quitarlo.

### Entender qué está deteniendo la producción

Los avisos se agrupan por causa y muestran cuántas máquinas están afectadas. Pulsa **Localizar y ver causa** para centrar la cámara y abrir el inspector de una máquina. Al volver a pulsar el mismo grupo, recorre las máquinas afectadas en orden de coordenadas. También fija esa ubicación como destino de orientación.

Causas cubiertas en extractores, hornos, ensambladoras y laboratorios:

- Fuera de red, red sin generación o disyuntor saltado.
- Veta agotada/ausente o salida de extractor bloqueada.
- Salida llena de horno/ensambladora.
- Falta de mineral o insumos de receta.
- Laboratorio sin proyecto disponible o sin módulos científicos.

El inspector explica qué revisar y usa el mismo diagnóstico que los avisos para las máquinas cubiertas. **Una pausa manual no crea alarma.** Las salidas llenas y esperas pueden ser intencionadas: los avisos son información, no una obligación de corregir todo.

Los iconos `!` en el mundo destacan máquinas que necesitan revisión; se limita su cantidad visible para no cubrir la fábrica. Los avisos se actualizan cada quince fotogramas renderizados, también en pausa; al localizar uno se vuelve a consultar el estado real para no saltar a una máquina ya resuelta. Las tarjetas muestran hasta tres grupos y ofrecen páginas si hay más; el diseño reduce a dos grupos por página a alturas menores de 780 px.

### Construir con información

- La barra muestra cuántas unidades permite construir el **material accesible**. No significa que tengas esos edificios en la mochila ni garantiza terreno/tecnología. Los contadores comparten recursos: no son cantidades simultáneamente reservadas. `Libre` significa sandbox.
- La dirección de la barra cambia realmente con **R**, en vez de mostrar siempre Este.
- Al elegir un edificio aparece un panel con nombre, dirección, Costos/Sandbox, material disponible/requerido y resultado de validación de la ubicación.
- Si no se puede colocar, aparece el motivo del validador real del juego. No hay un segundo conjunto de reglas en la UI. La construcción final conserva su validación.
- **Fijar objetivo** mantiene visible la receta de un edificio; **Quitar objetivo** la retira. No consume materiales, no cambia investigación y no es una misión automática. En espacios reducidos se presenta una versión compacta.
- Se respeta la receta alternativa de postes con madera/cable cuando procede.
- Los nuevos paneles capturan el puntero: pulsarlos no debe construir ni disparar a través de ellos.

El resumen superior deja de presentar «20 TPS» como si fuera un medidor: indica **En marcha / Pausa**. Investigación muestra laboratorios con proyecto asignado, no inventa una investigación global. La energía sigue identificada como red principal, no como total de todas las redes.

### Dos correcciones de feedback

- La orientación de la barra ya no está fijada al texto Este.
- El inspector nativo de ensambladora usa capacidad y tamaño de lote reales para diagnosticar salida llena; no el antiguo umbral de seis productos.

## Partidas y controles

**No se cambia el formato de mapa ni se sobrescribe la partida al extraer el ZIP.** Continúa usando la carpeta estable:

```text
%LOCALAPPDATA%\Autofact\autofact.map
%LOCALAPPDATA%\Autofact\autofact-ui.cfg
```

Alternativa APPDATA si LOCALAPPDATA no es válida; `AUTOFACT_DATA_DIR` permite escoger otra carpeta. Haz una copia de la partida antes de probar una alfa nueva. La carpeta debe ser absoluta para independencia del lugar de lanzamiento.

- **F5:** guardar; **F9:** cargar.
- **I:** inventario y taller; **T:** investigación; **R:** girar.
- **M sigue cambiando Costos/Sandbox. No se ha convertido en Mapa.**
- **Esc:** cerrar la interfaz contextual/cancelar salida.
- X de ventana y Alt+F4 mantienen la confirmación Guardar/Descartar/Cancelar.
- No hay autoguardado. Cámara/posición de jugador siguen sin serializarse.
- **Destinos y objetivo de construcción son de la sesión**, no quedan guardados al cerrar el programa. Los marcadores personales persistentes todavía no están implementados.
- `Iniciar-CPU.cmd` abre el respaldo de diagnóstico 2D; no es visualmente equivalente al 3D.

## Pruebas ejecutadas para esta entrega

- **127 pruebas Rust Linux**: 32 core + 93 render + 2 CLI.
- **130 pruebas Rust del target Windows bajo Wine**: 32 core + 96 render + 2 CLI.
- **18 pruebas nuevas** frente a alpha.3: navegación sin teletransporte, destino independiente de cámara, diagnóstico compartido, pausa manual sin alarmas, capacidad de lote, energía por entidad, captura de clics y geometría de tarjetas, entre otras.
- **6 procesos de ciclo de vida Linux + 6 Windows PE/Wine**: guardar, cargar, errores, cancelar y salir; cinco OpenGL y uno CPU en cada batería.
- **3 procesos específicos del HUD**: Linux OpenGL, Windows PE/Wine OpenGL y Windows PE/Wine CPU. En cada uno: destino visible, seguimiento/cámara libre, objetivo fijado, aviso que abre inspector y mundo serializado sin cambios tras navegar en pausa. Capturas y resultados en `pruebas-hud/`.
- Pruebas de layout renderizado lógico a **1100×820, 1280×720 y 1920×1080**. El ejecutable sigue abriendo una ventana fija de **1100×820**; esos tests no habilitan redimensionado ni certifican DPI real.
- Comprobación CPU Windows y render sin backend de ventana; formato Rust; sonda Win32 de HWND/HINSTANCE/cierre.

Los recorridos gráficos usan X11 virtual, Mesa por software y Wine para el PE Windows. **No hay nueva certificación de Windows real, GPU física, rendimiento, accesibilidad completa ni paridad total con Factorio, Satisfactory o la web.** No se reutilizan los 186 checkpoints históricos de alpha.3 como prueba nueva de alpha.4.

Las comprobaciones visuales automatizadas verifican regiones de píxeles, presencia de paneles y ausencia de cambios en el mapa, no OCR ni equivalencia visual perfecta. Los diagnósticos y su coherencia también están cubiertos por pruebas Rust. `ESTADO.json` vincula los binarios y fuentes de esta entrega con los resultados.

## Pendiente deliberado

Este es el primer incremento funcional del rediseño, no todos los detalles de la maqueta: faltan mapa ampliado, marcadores editables persistentes, filtros/mute de avisos, lista de múltiples objetivos, escalado del HUD, botones con tooltips de disponibilidad más ricos y animaciones de producción/recogida. El inspector sigue siendo una ventana modal, no la tarjeta lateral no modal de la propuesta.

El HUD no incorpora audio nuevo, trazado de rutas, autoguardado, teletransporte ni cambios de balance. Las pantallas antiguas Nueva partida/Restaurar demo dentro de una sesión todavía carecen de confirmación de reemplazo en memoria. La entrega es portable sin firma digital ni instalador, con objetivo Windows 10/11 x64 y OpenGL 3.3, pendiente de comprobar esos sistemas y sus controladores reales.

Las licencias de fuentes y del backend modificado se incluyen en el ZIP. La evidencia de alpha.3 y la entrega Linux alpha.2 se preservan separadamente; los scripts de empaquetado de esas revisiones siguen ligados a sus fuentes originales y no deben usarse para empaquetar alpha.4.
