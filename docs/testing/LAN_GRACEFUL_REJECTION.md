# Rechazo LAN: cierre TCP ordenado y acotado

## Evidencia de partida

En el job Windows de la CI de `0b1e47d` (run 47545772875, job 145754029185),
`oversized_factory_explains_rejection_to_guest_and_preserves_both_local_worlds`
falló en la aserción del motivo de rechazo con Winsock **10053** (conexión
abortada). El test de huella LF/CRLF ya pasó: no es el mismo fallo.
Los jobs de ambos macOS pasaron; esto no convierte el run completo en éxito ni
prueba la causa histórica del fallo de Intel de 090e411.

El transporte anterior salía del worker y descartaba el socket inmediatamente
al enviar la última trama. Mantener el objeto Peer no mantenía vivo ese socket.
Cerrar TCP con bytes del cliente sin leer puede provocar un reset y perder el
motivo de rechazo. El código también devolvía errores de lectura antes de
procesar tramas completas recibidas antes del error en el mismo lote.

## Cambio

- Tras vaciar la cola final: `shutdown(Write)` envía FIN, mantiene la lectura y
  drena bytes del cliente hasta EOF o **un segundo**, sin ejecutar comandos.
- No hay I/O bloqueante en el render. Las colas, buffers y máximo de trama
  conservan sus límites; el host mantiene su límite exterior de dos segundos.
- `finish` sigue prohibiendo nuevos envíos. Un cliente que no cierre no retiene
  el worker indefinidamente. No se añaden reintentos ni se amplían los plazos.
- Un error de lectura se difiere hasta drenar las tramas completas previas, igual
  que EOF, conservando el error original cuando corresponde.

## Regresión y límites

El test TCP `finish_half_closes_then_drains_client_until_eof` falló con el código
anterior: FIN destruía también la mitad de lectura. Con el cambio, recibe la
trama final exacta, conserva el worker, drena bytes tardíos y termina al EOF del
cliente. Otro test exige que el cliente que no cierre deje de retener el worker.
Las primeras 17 pruebas de red y las dos de disrupción LAN pasaron localmente.
Un tercer test inyecta bytes de una trama completa seguidos de un aborto en el
mismo lote de lectura: comprueba que el motivo final se puede decodificar antes
de propagar el error. Con él, las **18 pruebas de red** pasan localmente.

Esto demuestra el defecto de cierre y su corrección en el contrato local; el
mecanismo exacto de Winsock no se demuestra en Linux. **La corrección del fallo
Windows debe verificarse en su CI**, sin contar un test local como Windows físico
ni asegurar que toda desconexión TCP permite entregar un último mensaje.
