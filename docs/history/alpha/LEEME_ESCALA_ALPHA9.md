> Documento histórico conservado como contexto. Sus comandos y resultados no son la interfaz activa ni una ejecución actual de CI. Véase [documentación vigente](../../README.md).

# Autofact · escritorio nativo alpha.9

## Iniciar

Extrae el ZIP completo y abre `Autofact.exe`. Es una aplicación nativa, sin navegador, servidor ni instalación. OpenGL 3.3 es el render principal; `Iniciar-CPU.cmd` abre el diagnóstico 2D si el principal no funciona. Alpha.8 se conserva por separado.

## Nuevo: escala general de interfaz

Entra a **Sistema → Gráficos e interfaz** y elige **100 %, 125 % o 150 %**. Crecen juntos paneles, botones, iconos y tipografía. El ratón usa la misma transformación que el render; la cámara, la selección de celdas y el mundo siguen trabajando en píxeles físicos.

La preferencia se guarda al salir normalmente, independientemente de la partida. Se conserva el ajuste de texto HUD grande como refuerzo adicional y los filtros de avisos existentes.

### Ajuste automático para no ocultar controles

La escala solicitada se limita cuando no cabe un área lógica de 800 × 600. Ajustes muestra tanto **solicitada** como **efectiva**. Por ejemplo, al pedir 150 %:

| Ventana interior | Escala efectiva aproximada |
|---|---:|
| 1600 × 1200 | 150 % |
| 1200 × 900 | 150 % |
| 1100 × 820 | 137 % |
| 800 × 600 | 100 % |
| 640 × 480 | 80 % |

Agrandar la ventana permite recuperar la escala solicitada. Por debajo de 800 × 600 la interfaz se reduce para conservar acceso; no se promete legibilidad cómoda en ventanas tan pequeñas.

- **Ajustes:** rueda para recorrer todo el contenido; cerrar permanece fijo.
- **Inventario compacto:** materiales y botones principales fijos; rueda sobre el panel de recetas/edificios para llegar a las últimas opciones y la cola. Las categorías permanecen visibles.
- **Mapa:** los botones de crear, guiar, renombrar y borrar se mantienen dentro de la ventana. En alturas pequeñas, “Más marcadores” permite recorrer los doce.
- **HUD:** distribución compacta y menos avisos por página cuando falta espacio.
- **CPU:** ahora también redimensiona su framebuffer, en lugar de estirar una imagen fija.

## Partidas y compatibilidad

Se mantiene la ruta nativa de partidas existente. `F5` guarda y `F9` carga. Los cambios de interfaz no alteran recetas, costes, producción ni formato de mapa. Los ajustes incorporan una sección `UI_SCALE 1` con suma de comprobación independiente. Si se corrompe solo esa sección, la escala vuelve a 100 % y se conservan las demás opciones válidas.

**Precaución al volver a alpha.8:** entiende las partidas, pero no la nueva escala. Si alpha.8 vuelve a escribir las preferencias puede descartar la escala y sus opciones de interfaz posteriores; conserva una copia del `.cfg` si alternas versiones. No borres tus partidas para cambiar escala.

## Verificación y límites

Ver `INFORME_QA.html`, `ESTADO.json` y `docs/testing/AUTONOMOUS_QA.md` incluidos. Se comprobó el binario Windows x64 bajo Wine con OpenGL/Mesa y CPU, además del binario Linux. No es certificación sobre Windows físico, GPU física, monitores de alta densidad ni cambios de DPI entre monitores. El escalado es rasterizado por vecino más cercano: puede verse pixelado. No se certifican rendimiento, IME ni portapapeles.

No hay observación de tu PC, sincronización automática de partidas con Drive ni servicio que siga jugando cuando termina la sesión del agente.
