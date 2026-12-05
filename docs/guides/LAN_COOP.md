# Cooperativo LAN · MVP de dos ingenieros

## Jugar

El protocolo actual es **LAN v2**, incompatible con el MVP v1. Usar **la misma compilación** en ambos equipos y la misma red local de confianza.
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

Sistema muestra el endpoint, conexión/espera y número de ingenieros. El invitado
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
- El anfitrión conserva las herramientas completas. Crafting, investigación, láser,
  losas, mochila, rutas de camiones, copiar/pegar configuración y trazado por lotes
  siguen bloqueados para el invitado. Los botones todavía visibles informan de esa
  limitación; no alteran una copia divergente de la fábrica.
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

Snapshots completos a aproximadamente **10 Hz**, movimientos enviados hasta 25 Hz,
tramas limitadas a **1 MiB**, canales y buffers acotados. Una fábrica que supere el
límite se desconecta con aviso; no se trunca ni modifica su guardado. Este enfoque
prioriza claridad de autoridad, no ancho de banda o fábricas grandes. El invitado
puede notar movimiento escalonado: aún no hay predicción, interpolación ni deltas.

Las pruebas automáticas usan procesos separados, sockets TCP/UDP y ventanas X11
con entrada del SO. Son una base reproducible de desarrollo, **no** certificación
de dos equipos físicos, latencia de Wi-Fi, audio escuchado, firewall Windows,
GPU física, DPI o recuperación Alt+Tab de todas las plataformas. Estos límites no
bloquean continuar desarrollando y no se presentan como pruebas ya realizadas.
