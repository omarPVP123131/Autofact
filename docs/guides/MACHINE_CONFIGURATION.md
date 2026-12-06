# Copiar y pegar ajustes de máquinas

## Uso en el cliente nativo

1. Selecciona un brazo, divisor, fundición o ensambladora y abre su inspector.
2. Pulsa **Copiar ajustes**. No es «Construir otra [Q]»: copiar no selecciona herramienta,
   construye, gira ni consume materiales. Pegar sí aplica la orientación copiada.
3. Selecciona un destino del mismo tipo y pulsa **Pegar ajustes**. El inspector
   permanece abierto. Los botones están en el área desplazable del panel.
4. Puedes reutilizar la copia en otros destinos. El origen puede cambiar o desaparecer:
   el portapapeles contiene valores, no referencias a una entidad viva.

| Máquina | Ajustes copiados |
|---|---|
| Brazo insertador | Filtro (incluido sin filtro), orientación y encendido |
| Divisor | Filtro izquierdo (incluido sin filtro), orientación y encendido |
| Fundición | Modo Auto/Hierro/Cobre, orientación y encendido |
| Ensambladora | Receta, orientación y encendido; sujeto al nivel del destino |

No copia **inventarios, objetos sostenidos/buffer, combustible, temporizadores,
progreso, velocidad, nivel/mejoras, rutas ni proyectos**. No transfiere
recursos a la mochila. Los demás tipos no muestran estos controles. El pegado entre
brazo y divisor también se considera incompatible, aunque ambos tengan filtro.

Cambiar receta/modo exige destino vacío de entradas y salidas y temporizador cero.
Si no se cumple, **se rechaza todo**, incluidos orientación y encendido. Pegar la misma receta/modo
sí permite pausar/reanudar un lote ocupado sin tocarlo. Un filtro u orientación puede cambiar con un
objeto sostenido: ese objeto y su progreso de movimiento se conservan. En una fundición vacía al
cambiar modo solo se normaliza la etiqueta del mineral del lote ya terminado; no se
crea ni elimina material.

El botón de pegar usa la misma validación de core con el estado visible: tipo, nivel
y ocupación. No promete que el estado siga igual al ejecutar en el host. La barra de estado confirma el resultado o explica el rechazo.
El portapapeles es local y temporal: no se guarda y se limpia al cargar/iniciar mundo.
Los ajustes aplicados usan el guardado v11 existente, sin migración de formato.
No se añaden atajos de teclado ni botones DOM/web en esta entrega; la API compartida
reserva las acciones 38 (copiar) y 39 (pegar), sin renumerar las anteriores. Los botones nativos conservan las acciones existentes
`CopyConfiguration`/`PasteConfiguration`; no se duplican controles ni portapapeles.
La copia local anterior de receta/modo y orientación se integra aquí y conserva su
orientación; además ahora incluye filtros, encendido y autoridad LAN.

## Autoridad LAN v7 (pegado introducido en v5)

Ambos equipos deben usar la misma compilación v7; versiones anteriores se rechazan
al conectar. El invitado copia los valores recibidos y envía **un solo comando** de
pegado, nunca varios cambios parciales de receta/filtro, orientación y encendido. No modifica especulativamente su réplica.
El anfitrión resuelve celda/tipo y compara todos los ajustes copiados observados del
destino antes de validar/aplicar. La secuencia de la conexión impide ejecutar dos
veces el mismo pedido. La cola de UI sigue limitada a ocho comandos.

El mensaje contiene únicamente coordenadas y dos configuraciones acotadas; no acepta
inventarios, costes, progreso, nivel ni IDs locales de entidades. No cambia la selección,
herramienta o posición del anfitrión. El guardado y la simulación siguen a cargo del host.

La comparación es de ajustes por celda/tipo, **no identidad persistente** de una máquina
reconstruida en el mismo sitio ni una revisión histórica: cambios que vuelven exactamente
al mismo valor no se distinguen. La ocupación/progreso se revisa en el host al ejecutar.
Ante corte sin ACK no hay reenvío automático; revisa el destino antes de repetir.

## Responsabilidades y pruebas

- `autofact-core/world/configuration`: snapshot tipado y preflight completo; no usa
  los setters de UI que devuelven inventarios o reinician temporizadores.
- `autofact-net/machine_settings` y `protocol`: dominio estricto, comando 10, protocolo 5,
  truncamientos/bytes extra/valores inválidos rechazados; sin dependencia de core.
- `autofact-render/session/configuration`: portapapeles y resultados locales.
- `autofact-render/native_lan/paste`: conversión explícita, cola y aplicación autoritativa.
- `autofact-render/desktop/configuration_clipboard`: controles y compatibilidad visual.

Las regresiones comprueban conservación de estados dinámicos, rechazo sin mutación,
reutilización sin origen, guardado/carga, filtros/recetas/modos válidos, cola acotada,
réplica de fábrica sin ejecución especulativa, IDs locales distintos, TCP loopback, secuencia duplicada,
rechazo de handshake anterior y controles desplazables/escalados.
Son pruebas de desarrollo, no certificación de dos PC físicos ni de GPU/audio/entrada
nativa en todas las plataformas.
