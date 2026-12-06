# Cooperativo LAN · MVP de dos ingenieros

## Jugar

El protocolo actual es **LAN v9**, incompatible con v1/v2/v3/v4/v5/v6/v7/v8. Usar **la misma compilación** en ambos equipos y la misma red local de confianza.
No se necesitan cuenta, servidor externo, navegador ni servicios de Internet.
El transporte de este MVP es IPv4, sin cifrado ni autenticación: **no abrir los
puertos al exterior ni reenviarlos en el router**. No usarlo en una red pública.

1. El anfitrión inicia o carga su fábrica normalmente.
2. Abre **Sistema → Alojar cooperativo LAN**. Puede seguir jugando.
3. El invitado abre **Sistema → Buscar partidas LAN** y pulsa **Unirse** en una
   partida detectada. Se buscan anuncios durante cinco segundos; la lista conserva
   las respuestas recientes hasta quince segundos. Volver a buscar actualiza la lista.
4. Si el router bloquea broadcasts o hay aislamiento Wi-Fi, usar **Conectar por
   IP…**: escribir la IPv4 local del anfitrión, opcionalmente `:puerto`, y Enter.
5. **Sistema → Desconectar LAN** termina la conexión. El invitado recupera su
   sesión local anterior completa, sin copiar la fábrica recibida sobre su guardado.
6. Tras un corte o intento fallido, **Sistema → Reintentar LAN** usa la última IP
   y puerto, sin volver a escribirlos. Es un intento explícito, no un bucle automático.
   Puede cancelarse con Desconectar LAN mientras conecta. Al fallar se restaura la
   sesión local actual, incluso si la modificaste entre intentos. El endpoint solo
   vive en memoria; no hay credenciales ni identidad de ingeniero persistente.

Sistema distingue **Conectando → Recuperando mundo → Listo**, junto al endpoint y
número de ingenieros. El RTT no oculta ese estado. Mientras se recupera la base,
las acciones se suspenden; un handshake no basta para estar listo. El invitado
muestra además **RTT** medido por ida y vuelta, no latencia de un solo sentido.
Una medida anterior se descarta al desconectar o si caduca la sonda.

Firewall del anfitrión, **solo perfil de red privada**:

| Uso | Puerto |
|---|---|
| Partida autoritativa | TCP 45835 |
| Descubrimiento | UDP 45834 |

No se modifica el firewall automáticamente. Algunas redes bloquean la comunicación
entre clientes aunque compartan SSID; la IP manual no evita ese aislamiento.
Se aceptan IPv4 privadas, link-local y loopback de pruebas; no direcciones públicas,
nombres DNS, IPv6, NAT traversal, relay ni VPN como prestación certificada.

Alternativa de línea de comandos:

```sh
# Aloja la fábrica de prueba inicial, sin pasar por la pantalla de inicio:
autofact --lan-host
# Se puede combinar con --cpu para diagnóstico:
autofact --lan-join 192.168.1.20
```

Para alojar una partida guardada propia, usar el menú después de cargarla;
`--lan-host` no carga automáticamente el slot ni lo sobrescribe.

## Qué comparte este MVP

- Una sola simulación, reloj, economía, inventario de fábrica y mochila **compartida**.
- Dos ingenieros independientes, visibles en CPU y OpenGL; el remoto lleva equipo
  cian en 3D. No hay inventarios personales separados ni identidad persistente.
- El anfitrión valida y ejecuta toda construcción, sus costos y demoliciones.
  El invitado coloca estructuras con clic individual, `R` cambia la orientación de
  colocación y `X` + clic solicita demolición. No hay construcción especulativa local.
- El invitado puede configurar **orientación**, filtros de brazos/divisores,
  entrada/salida subterránea, modo de horno, receta de ensambladora y activación
  individual de máquinas desde el inspector. `R` en modo inspección solicita una
  rotación; `F` sin ventana modal cicla el ajuste compatible bajo selección/cursor.
  Cambiar receta/metal requiere máquina vacía y sin ciclo en curso, y nivel válido.
  No se transfieren inventarios como efecto de configurar.
- Cada ajuste lleva tipo de estructura y valor observado. El anfitrión rechaza un
  cambio si ese campo ya cambió: revisa el resultado antes de repetir. Pulsaciones
  rápidas sobre el mismo snapshot pueden rechazarse; no se predicen localmente.
  Los ajustes son absolutos, no toggles retransmitidos. La validación es por celda,
  tipo y campo, no identidad persistente de una máquina reconstruida en el mismo sitio.
- **Mochila y taller compartidos:** el invitado puede pedir crafting por clic,
  reclamar la bodega de EV-07, recoger o depositar materiales de una máquina
  seleccionada y cancelar un lote de la cola compartida. `G` pide recogida solo
  de la selección; no recoge automáticamente máquinas cercanas. Cada petición se
  ejecuta en el anfitrión sobre los recursos disponibles en ese momento. El mismo
  planificador canónico reserva insumos y pasos previos antes de producir.
  El presupuesto de crafting invitado es de 64 trabajos; si no cabe el plan se
  rechaza antes de gastar. Cancelar exige que la cola observada siga vigente;
  si avanzó/cambió, revisa y repite. No hay mochilas personales ni propiedad por jugador.
- **Investigación compartida:** `T` abre EV-07; elegir proyecto, iniciarlo/detenerlo
  y cargar módulos envía solicitudes dirigidas al anfitrión. También funcionan
  los laboratorios seleccionados, con proyectos independientes y progreso global
  compartido. El proyecto observado debe seguir vigente; un cambio concurrente o
  un prerrequisito incumplido se rechaza. No se regalan tecnologías ni módulos.
- **Más operaciones dirigidas:** cargar combustible de la mochila al generador,
  mejorar una ensambladora Mk.1 a Mk.2 y rearmar la red de la selección. El
  anfitrión comprueba tecnología/coste/espacio según su modo de construcción.
  `E` invitado no rearma todas las redes ni busca otra máquina como sustituta.
- **Copiar/pegar ajustes:** los botones del inspector copian filtros de brazos/divisores,
  modo de fundición o receta de ensambladora, orientación y encendido, solo entre máquinas del mismo
  tipo. El invitado envía una única solicitud atómica con los ajustes observados del
  destino; el anfitrión valida compatibilidad, nivel, lote vacío si cambia receta/modo y
  ausencia de cambios concurrentes antes de aplicar nada. No copia objetos, combustible,
  progreso ni mejoras. [Uso y contratos](MACHINE_CONFIGURATION.md).
- **Tramos cooperativos de cintas:** activa «Tramo» con la herramienta de cintas,
  arrastra y suelta para solicitar hasta 64 celdas en un único pedido. Puedes elegir
  codo horizontal/vertical primero o invertirlo mientras mantienes Shift. La vista
  previa no coloca ni reserva materiales. El anfitrión valida todas las celdas,
  el coste total y el modo observado antes de colocar/gastar nada. Un obstáculo,
  cinta existente o presupuesto insuficiente rechaza TODO el tramo; no se reorientan
  cintas existentes. [Uso, límites y cancelaciones](COOPERATIVE_BELT_ROUTES.md).
- **Retirada por tramo:** con `X` (Demoler) activa «Retirar: ACTIVADO».
  Solo admite hasta 64 cintas vacías; rechaza el lote entero ante carga, huecos,
  máquinas o cambios desde la selección. No predice retirada ni devolución en
  el invitado. [Contrato y límites](COOPERATIVE_BELT_REMOVAL.md).
- Láser, losas y rutas de camiones siguen a cargo del anfitrión.
- Solo el anfitrión guarda. Mientras LAN esté activa no se permite sustituir la
  fábrica por otra carga/nueva partida. Primero hay que desconectar.
- Al desaparecer la conexión, el anfitrión continúa su fábrica y el invitado
  recupera la suya. Una nueva conexión crea un nuevo ingeniero junto al anfitrión.
  No se reenvían acciones pendientes de una sesión anterior ni se afirma que una
  acción sin confirmación no llegó: el anfitrión pudo ejecutarla antes del corte.
  Tras reconectar, inspecciona la fábrica recibida antes de repetirla.

## Foco de ventana y sonido

Cambiar a otra ventana o minimizar cancela movimiento activo, láser y gestos.
**No pausa automáticamente la simulación.** Al volver hay que soltar teclas y
botones; el primer frame neutro rearma los controles. Esto evita que el clic usado
para recuperar el foco construya, demuela o gire la cámara accidentalmente.

Los efectos procedurales usan el dispositivo nativo de salida mediante CPAL.
**Sistema → Silenciar sonido / Activar sonido** guarda la preferencia global.
No se reproducen eventos acumulados al volver al foco o quitar el silencio.
Sin un dispositivo compatible se registra el problema y el juego funciona sin audio.
No incluye música, voz, mezclador avanzado ni reconexión automática de dispositivo.

## Límites deliberados y validación

Estados de mundo a aproximadamente **10 Hz** (full o delta), entradas de movimiento a pasos de **20 ms** (hasta 50 Hz) y estado ligero de ingenieros/reloj hasta **25 Hz**,
tramas limitadas a **1 MiB**, canales y buffers acotados. Una fábrica que supere el
límite recibe un aviso con tamaño y máximo permitido antes de cerrar la conexión
si el transporte permite entregarlo. El anfitrión sigue disponible; no se trunca ni
modifica su guardado. Este enfoque
mantiene el límite de fábrica, no promete capacidad ilimitada. La sincronización
introducida en v4 compara el tamaño codificado: envía reemplazos de líneas del guardado canónico
solo si ahorran al menos 20 % frente al snapshot. Cada dos segundos envía uno
completo, y también al entrar o recuperar una base. Los deltas llevan tick base y
hashes; una base incorrecta nunca se instala parcialmente y solicita resíncronización.
Se sigue serializando el mundo completo para comparar. El parser del invitado
trabaja fuera del hilo de cuadros, con colas acotadas y publicación atómica; no
reconstruye textos idénticos al último aprobado. No se promete menor CPU total ni
alcanzar 60 FPS con cualquier mapa. [Mediciones y fases](../architecture/LAN_PHASES.md).

La recuperación tiene un plazo de 10 s. Se descartan pedidos de UI y se admite un
máximo de 32 acciones sin confirmar; no hay reenvío automático. Un corte puede
ocurrir después de ejecutar pero antes de observar ACK: la UI avisa de acciones
sin confirmar, sin afirmar que fueron deshechas. Revisa el mundo del anfitrión
antes de repetirlas manualmente.

El ingeniero remoto del invitado se interpola visualmente en 100 ms, por el arco
angular corto, sin extrapolar. Saltos grandes o muestras tardías se ajustan de golpe.
El ingeniero propio ahora usa **predicción local y reconciliación por ACK de movimiento**:
no espera una réplica de fábrica para responder al teclado. Reutiliza el mismo motor
de desplazamiento/colisiones, con pasos de 20 ms. Al llegar la posición y velocidad
autoritativas se aplican de nuevo sólo las entradas todavía no procesadas; nunca se
simula la fábrica, se exploran chunks ni se gastan materiales desde esa predicción.
El anfitrión sigue decidiendo posiciones y colisiones definitivas. El historial y
la cola del anfitrión admiten hasta 64 entradas; sin confirmaciones se limita la
predicción, no crece indefinidamente ni se reenvían acciones de construcción.

Los datos de ingenieros, ACK, pausa, hora solar, modo día/noche y tiempo visual se
envían en una trama ligera independiente de la decodificación del mundo. Comparten
el mismo TCP: no se promete evitar el bloqueo de un paquete grande en tránsito.
El reloj solar lo controla el anfitrión; el invitado no puede imponer un día/noche
local con L. Al desconectar se recupera la sesión local, incluido su reloj anterior.

El presupuesto de movimiento del anfitrión reconoce hasta 500 ms de tiempo real
por cuadro lento, con un máximo de 25 pasos por cuadro; no descarta automáticamente
la mitad de las entradas al superar 100 ms de render. Tampoco acumula segundos de
crédito estando inactivo. Esto evita una cola permanente de movimiento cuando las
ventanas tienen ritmos distintos, sin autorizar velocidad ilimitada al invitado.
No cambia el timestep de fábrica, VSync ni el límite de 60 FPS. Las correcciones de
posición siguen pudiendo ser visibles con pérdida de conexión, cambios de
colisiones o un equipo saturado. No es rollback de la simulación compartida.

Sistema muestra bytes TCP reales por segundo, presión de cola, tamaño de mundo,
conteos full/delta y tiempos de serialización/aplicación. QA expone contadores
acumulados de solo lectura. Las cifras pertenecen a la conexión actual e incluyen
prefijos TCP, pero no cabeceras Ethernet/IP/TCP, ni son un benchmark de Wi-Fi.

Las pruebas automáticas usan procesos separados, sockets TCP/UDP y ventanas X11
con entrada del SO. Son una base reproducible de desarrollo, **no** certificación
de dos equipos físicos, latencia de Wi-Fi, audio escuchado, firewall Windows,
GPU física, DPI o recuperación Alt+Tab de todas las plataformas. Estos límites no
bloquean continuar desarrollando y no se presentan como pruebas ya realizadas.

## Binarios automáticos

[Releases de Windows, Linux y macOS](AUTOMATIC_RELEASES.md): usa los paquetes del
mismo commit en ambos jugadores. Son prelanzamientos de desarrollo, no pruebas físicas.

Resultados, historial y separación de capas: [contrato de acciones](../architecture/BELT_ACTION_RESULTS.md).
