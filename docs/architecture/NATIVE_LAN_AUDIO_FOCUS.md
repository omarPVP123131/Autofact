# Frontera nativa: foco, audio y autoridad LAN

## Responsabilidades

| Módulo | Responsabilidad |
|---|---|
| `autofact-net/protocol.rs` | Payloads binarios versionados, tamaño máximo, validación estricta y roundtrip |
| `autofact-net/settings.rs` | Dominio cerrado y rangos de los seis ajustes de máquina |
| `autofact-net/transport.rs` | TCP en worker, framing parcial, backpressure y desconexión |
| `autofact-net/discovery.rs` | Consulta broadcast y respuestas UDP; IP tomada del datagrama |
| `autofact-render/native_lan/` | Ciclo anfitrión/invitado, validación de autoridad y réplica |
| `native_lan/configuration.rs` | Lectura, cola acotada y compare-and-set autoritativo sin selección del anfitrión |
| `native_lan/recovery.rs` | Reintento explícito, endpoint y sondas RTT descartables |
| `desktop/lan_machine.rs` | Allowlist del inspector invitado → solicitudes de ajuste |
| `desktop/lan.rs` | Menú, conexión IPv4 manual y política de acciones del invitado |
| `session/update/lan_client.rs` | Cámara/herramientas observacionales; solicitudes, nunca ticks o disco |
| `native_focus.rs` | Gate común anterior a UI/Session para CPU y OpenGL |
| `native_audio.rs` | Síntesis, colas acotadas y dispositivo CPAL fuera del hilo de juego |
| `session/scene3d/remote_engineer.rs` | Segundo ingeniero, sin efectos en el mundo |

El core sigue determinista, sin dependencias. No se modifican las reglas económicas,
el escritor/lector v11 ni el orden del pipeline normal. Wasm no depende del runtime
nativo, CPAL ni de la red. No hay un segundo árbol de simulación para el invitado.

## Autoridad y aislamiento

El anfitrión mantiene un único `World`. Los comandos recibidos usan sus métodos
canónicos `build_structure` / `demolish_at`, su modo y sus materiales actuales.
El invitado envía ejes normalizados y comandos, **nunca** posiciones autoritativas,
costos, inventarios ni un World. Paquetes del rol incorrecto cierran la conexión.
Secuencias monótonas evitan reaplicar solicitudes antiguas.

La cinemática del invitado se ejecuta en el anfitrión con las mismas colisiones,
cintas, losas y exploración que la local. Se intercambia temporalmente el World
autorizado con el estado cinemático auxiliar, sin copiar ni hacer ticks extra.
Un movimiento nulo corta su velocidad activa; sin movimiento reciente durante
350 ms se deja de aplicar dirección. No se prometen predicción ni rollback.

El invitado conserva su Session original en memoria y recibe una réplica temporal.
El lector transaccional existente instala snapshots válidos; una carga inválida no
publica un mundo parcial. Al desconectar se restaura la Session original; el frame
de desconexión no procesa entrada sobre ella. No se llama a SaveStorage desde el
update del invitado. Las acciones UI mutantes permitidas se convierten en solicitudes;
el resto se deniega explícitamente.

## Ajustes y recuperación v3

`Configure` contiene celda, tipo de estructura, campo, valor esperado y deseado.
No cruza la red ningún comando UI/ABI genérico. Se valida dominio en decoder y
aplicación, compatibilidad, estado esperado, nivel y máquina vacía para receta/modo.
No se cambian selección, cámara, herramienta ni ingeniero del anfitrión. Las
secuencias evitan duplicados; compare-and-set impide pisar un campo cambiado desde
el snapshot. No es identidad persistente: reconstruir el mismo tipo con idéntico
campo en esa celda no se distingue, ni hay bloqueo por jugador o transacciones multiajuste.
Las confirmaciones describen aceptación, no sustituyen el snapshot del mundo.

Reintentar conserva únicamente la última dirección válida. Cada intento guarda la
Session local actual en un nuevo backup y descarta la réplica al fallar/cancelar.
Se reinician secuencias, snapshot y sonda; no se persiste ni reproduce la cola vieja.
Un corte puede perder la confirmación de una acción ya ejecutada: no se garantiza
exactly-once entre conexiones. Se consulta la fábrica nueva antes de repetirla.
Ping/Pong usa un token separado de secuencias de acciones; una sonda por segundo,
una pendiente, descarte a los tres segundos y reset al conectar/desconectar. La
medida incluye cola e hilo de aplicación, no es latencia de red pura ni unilateral.

## Presupuestos de red v3

- TCP con prefijo `u32` LE y payload de hasta 1 MiB; Hello exige versión 4.
- Canales de ocho paquetes por sentido, máximo dieciséis paquetes de aplicación
  por frame y lecturas/escrituras no bloqueantes en un worker cancelable.
- Buffer de recepción limitado a dos tramas máximas más prefijos; permite que
  una lectura traiga el final de una trama y el principio de la siguiente.
- Conexión con timeout de dos segundos, handshake de cuatro y silencio de seis.
- Snapshot completo aproximadamente cada 100 ms; movimiento cada 40 ms como máximo.
- UDP: hasta dieciséis datagramas por poll y dieciséis anuncios visibles, consultas
  repetidas durante cinco segundos. El protocolo no confía en direcciones de texto
  suministradas por anuncios y solo acepta IPv4 locales/privadas/link-local.
- No autenticación, cifrado, envío de rutas de archivos, ejecución remota, cuentas,
  DNS, Internet, relay ni apertura automática del firewall.

Los límites evitan colas y asignaciones de trama ilimitadas. No equivalen a una
auditoría de seguridad ni convierten una red hostil en confiable. La serialización
completa ocurre en el hilo de juego: tiene costo proporcional al tamaño de fábrica,
por eso no se promete 60 FPS en cualquier mapa por mantener el target/VSync de 60.

## Foco antes de enrutamiento

Ambos hosts consultan `Window::is_active`. Al perder foco se limpian las teclas del
frame, texto, scroll, gestos de UI/construcción, latches y velocidades activas.
OpenGL descarta además el origen físico de middle/Alt-drag. `P` y `Home` no pueden
saltar por fuera del gate. El resize sigue sincronizando dimensiones antes del
hit-test y preserva su contrato anterior. Ambos backends acotan la superficie de
dibujo a un mínimo de 64×64: Win32 puede notificar 0×0 al minimizar; no se envían
dimensiones nulas al framebuffer ni al contexto GL.

Para rearmar se exige un frame enfocado con todas las teclas y botones liberados;
ese frame todavía se consume. La pausa explícita no se cambia. Los pilotos que
hacen `windowfocus` esperan ese estado observable antes de una **nueva** pulsación;
no se relajaron los asserts de UI ni se inyectan comandos internos para probarlo.

## Audio

CPAL solo pertenece al feature nativo `window`. El hilo de dispositivo abre su
salida predeterminada y mantiene el stream; el hilo de juego nunca espera al driver.
Se soportan muestras f32/i16/u16, ocho voces sintetizadas, cola de dieciséis eventos,
envolvente corta y límite de amplitud. Se usan los IDs SFX existentes, sin cambiar
la ABI web. La entrega coalesce el último evento por frame, igual que el contador
existente; no se afirma un bus de audio sin pérdidas.

Mute/foco se comunican por atómico. Los eventos silenciados actualizan el contador
pero no se acumulan para después. La preferencia global se conserva sin cambiar el
formato de fábrica. La falta de dispositivo/configuración no aborta el juego.

## Pruebas y límites

`cargo test --workspace --locked` incluye truncación exhaustiva de payloads de
muestra, floats no finitos, límites, framing fragmentado, TCP real, autoridad de
costos, rechazo de snapshot, aislamiento del invitado, segundo ingeniero render-only,
preferencias, síntesis acotada y un contrato de cooperación con **dos procesos**.
Los pilotos nuevos de foco/LAN usan X11 y observación QA de solo lectura. La prueba
LAN por menú recorre descubrimiento UDP, conexión TCP, construcción en ambos sentidos,
movimiento separado, ajustes por inspector, guardado protegido, reconexión manual,
reintento fallido/exitoso, RTT y restauración local. Contratos adicionales comprueban
estado obsoleto, tipo/campo inválido, máquina ocupada, nivel y no replay entre intentos.

Las tentativas fallidas se conservan en el archivo de auditoría y no cuentan como
passes. El binario final probado se copia a una ruta de evidencia inmutable para no
confundir el ejecutable que ya está corriendo con uno recompilado en el mismo path.
No se certifican dos PC físicos, audio oído, macOS, Windows físico, GPU/DPI ni Wi-Fi.
La variante r9 no se promociona por estos cambios.


## Replicación parcial y métricas (v3)

`autofact-net/delta.rs` define reemplazos ordenados de líneas, tick base en el
paquete y hashes FNV64 de base/resultado (integridad accidental, no autenticación).
Se limita a 65.536 líneas, 1 MiB de texto y una aplicación transaccional. Índices,
orden, líneas agregadas, UTF-8, longitud y hashes se verifican antes de publicar.
`native_lan/replication.rs` mide payloads codificados y selecciona delta solo con
ahorro >=20 %; fuerza full cada dos segundos y tras Resync. La base enviada solo
avanza cuando el canal acepta el paquete; no se aplican bases/ticks desconocidos.
No es un ECS de componentes replicados: aún se serializa y parsea el guardado
completo. No se alteró el formato v11 ni se usan deltas para guardar en disco.

`transport` cuenta bytes efectivamente leídos/escritos, tramas completas y presión
de cola con atómicos relajados. `native_lan/metrics.rs` muestra tasas por intervalo,
tamaños y tiempos diagnósticos. Estas métricas no participan de decisiones de la
simulación y se reinician al conectar. El ejemplo `lan_sync_measure` compara
fábricas sintéticas de 100/1.000/5.000 cintas; no certifica FPS ni redes físicas.

`interpolation.rs` mantiene una pareja de poses de presentación con progreso por
dt, interpolación de 100 ms y ángulos modulares. No interpola World, jugador local,
cámara, ticks ni colisiones. El anfitrión ya dibuja al invitado a frecuencia de
simulación local; el suavizado se aplica al remoto recibido en el invitado.

## Operaciones concurrentes de mochila y taller

Comandos cerrados Craft/CancelCraft/Inventory/ClaimCargo, nunca inventarios
suministrados por cliente. `inventory.rs` valida tipo/celda y llama métodos
canónicos sobre el único World del anfitrión. Pedidos simultáneos se ordenan con
las acciones locales; el segundo observa materiales ya gastados. Crafting usa
el mismo planificador smart, con límite de trabajos comprobado antes de reservar.
El método original conserva su presupuesto sin límite adicional para modo local.
Cancelar requiere hash de la cola (sin timer, que cambia cada tick); no se garantiza
identidad persistente si se reconstruye una cola idéntica, como en los ajustes CAS.
Las secuencias impiden repetir un paquete en una conexión, pero no exactly-once
entre conexiones. Ninguna de estas solicitudes se ejecuta especulativamente.

### Medición sintética reproducible

Ejecutar `cargo run --release -p autofact-render --example lan_sync_measure --locked`.
Muestra local en sandbox Linux, diez orientaciones cambiadas y fábrica detenida:

| Cintas | Snapshot codificado | Delta codificado | Reducción del payload |
| ---: | ---: | ---: | ---: |
| 100 | 2.887 B | 415 B | 85,6 % |
| 1.000 | 27.187 B | 415 B | 98,5 % |
| 5.000 | 135.187 B | 415 B | 99,7 % |

Son tamaños de mensajes de esa muestra, sin prefijo de cuatro bytes, snapshots
periódicos, otras acciones ni cabeceras de red. No representan bytes/s reales,
una fábrica produciendo, FPS o una prueba física. Los contadores TCP en Sistema
permiten medir la conexión efectiva; los tiempos varían por máquina/carga.


## Evolución v4 por fases

El comportamiento vigente del parser invitado, los plazos/estados de recuperación,
la entrega de Error antes de EOF y los comandos dirigidos de investigación y
operación están descritos en [LAN_PHASES.md](LAN_PHASES.md). Las secciones v3
anteriores documentan el punto de partida; el guardado sigue siendo v11. No se
mueve simulación autoritativa a trabajadores ni se ejecutan ticks invitados.
