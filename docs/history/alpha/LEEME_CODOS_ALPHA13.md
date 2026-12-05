> Documento histórico conservado como contexto. Sus comandos y resultados no son la interfaz activa ni una ejecución actual de CI. Véase [documentación vigente](../../README.md).

# Autofact · escritorio nativo · alpha.13

## Qué cambia

**Puedes elegir cómo dobla un tramo de cintas y ver hacia dónde saldrá su última cinta.** No se añadieron máquinas ni se modificaron las reglas de producción o el formato de partidas. Alpha.12 se conserva como alternativa.

### Elegir el codo

1. Selecciona **Cinta [1]** y activa **Tramo: ACTIVADO**. El modo de tramo sigue siendo opcional: por defecto se conserva la colocación inmediata anterior.
2. En la misma tarjeta aparece **Codo: H primero**. Púlsalo para alternar a **Codo: V primero**.
3. Pulsa y arrastra en el mundo: H recorre primero el eje horizontal; V, el vertical. No se cobra ni construye mientras mantienes el botón.
4. **Mantén Shift durante el arrastre** para comparar temporalmente el otro codo. Soltar Shift restaura la preferencia del botón; soltar el ratón construye el trazado que esté previsualizado en ese momento.
5. Si hay una celda ocupada o no alcanza el presupuesto TOTAL, se rechaza todo el tramo, sin gasto ni colocación parcial. El otro codo puede estar libre, pero **no es búsqueda automática de rutas**.

Máximo 64 celdas. El trazado no gira ni sustituye cintas existentes. Cruzar la interfaz, Esc, redimensionar, cambiar herramienta o partida cancela el gesto completo; debes soltar el ratón antes de empezar otro.

### Ver el extremo de salida

- La última celda se identifica como **FIN** y la tarjeta muestra, por ejemplo: `FIN (10, 6) · salida S hacia (10, 7)`.
- La última cinta conserva la orientación elegida **antes de comenzar** el arrastre. Usa **R** antes de pulsar. Las demás apuntan a la siguiente celda del trazado, incluido el giro.
- La celda indicada es el destino geométrico de salida, **no una garantía de receptor, capacidad ni caudal**. Consulta las conexiones de la máquina si necesitas diagnosticar la cadena.

La preferencia H/V y las herramientas son temporales de la sesión; no se guardan en la partida. Una partida nueva/cargada reinicia las herramientas.

## Iniciar y conservar la partida

Extrae TODO el ZIP y abre `Autofact.exe`. Si OpenGL falla, `Iniciar-CPU.cmd` ofrece diagnóstico 2D, no el render 3D normal. No necesita navegador ni servidor.

**F5 guarda; F9 carga. No hay guardado automático.** Usa `Autofact.exe --paths` para consultar rutas y conserva tus `.map` y `.bak`. El diálogo de salida conserva la protección ante cambios pendientes. No borres partidas para actualizar.

Se mantienen los ajustes copiables sin inventarios, las conexiones fijadas, el diagnóstico productivo y las ayudas de orientación de alpha.12: consulta `docs/history/alpha/LEEME_CONSTRUCCION_ALPHA12.md`. **F4** mapa, **I** mochila/taller, **Espacio** pausa, **Q** inspección. Sistema → Ajustes permite escala 100/125/150 % con autoajuste para ventanas pequeñas.

## Pruebas ejecutadas

- **224** pruebas Rust Linux; **227** del target Windows ejecutadas bajo Wine con UTF-8. Se añadieron seis unidades para orden H/V, todos los cuadrantes, Shift reversible, obstáculos, coste/serialización y acceso al botón.
- Piloto nuevo: **35 comprobaciones × 3 configuraciones**, **12 procesos y 24 capturas** en Linux/OpenGL Mesa, Windows-Wine/OpenGL Mesa y Windows-Wine/CPU.
- En cada configuración se construyeron **ambos codos**: siete cintas por trazado, siete placas gastadas, ocho placas entregadas al silo y reapertura verificada. Cada escenario contiene un obstáculo que bloquea el otro codo, comprobado manteniendo Shift sin construir.
- Regresiones: construcción/copia/conexiones alpha.12 (32 checks Linux), guía anterior (24 Wine), escala (36 Wine/CPU) y ciclo de vida (seis procesos Wine, cinco GL y uno CPU).
- Replay: 186 estados/observaciones y ocho trazas iguales entre plataformas; trece deltas históricos acotados a generación/mineral.
- Hashes de binarios probados iguales a los empaquetados, ZIP verificado y SHA256 por miembro. Core y `Session` intactos frente a alpha.12 por hash de fuentes.

**Límites:** Wine no es Windows físico. No se certificaron GPU real, DPI del SO, IME ni rendimiento. No se ejecutó CI remoto ni QA del jugador. No se repitieron en alpha.13 todas las suites antiguas de diagnóstico, puertos, accesibilidad, atlas y HUD; la matriz exacta está en el informe. No instala un servicio permanente ni sincroniza partidas con Drive.
