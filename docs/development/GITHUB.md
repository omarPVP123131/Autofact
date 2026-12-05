# GitHub y respaldos

Repositorio: [omarPVP123131/Autofact](https://github.com/omarPVP123131/Autofact).
Autor/committer de los cambios solicitados: **Omar Palomares Velasco**,
`119919033+omarPVP123131@users.noreply.github.com`. GitHub vincula esa identidad a
su cuenta/avatar. La importación inicial no es el historial anterior recuperado.

La deploy key se guarda **fuera del repo** y no se incluye en bundles, paquetes,
Drive, ejemplos o documentación. El remoto no contiene tokens. No desactivar la
verificación del host SSH ni usar force-push para esta reorganización.

## CI

`native.yml` ejecuta Linux y Windows MSVC/PowerShell 5.1 de forma independiente;
la comparación entre plataformas espera ambos. Incluye higiene, estructura, formato,
tests, build, pilotos aislados y replays generados desde las fuentes actuales.
No descarga evidencias privadas ni considera Wine una prueba Windows nativa.

`git-history.yml` obtiene historia sin shallow, crea un bundle, lo clona en un
mirror temporal, ejecuta fsck y comprueba HEAD. Los artefactos tienen caducidad
(builds: 14 días; bundle: hasta 90 días): no son copia permanente en Drive.
No hay subida automática a Drive ni credenciales de Drive en Actions.

## Respaldo real

```sh
git bundle create ../Autofact-history.bundle --all
git bundle verify ../Autofact-history.bundle
git clone --mirror ../Autofact-history.bundle ../Autofact-verify.git
git -C ../Autofact-verify.git fsck --full
```

Verificar HEAD y hashes del bundle, subirlo al respaldo externo y confirmar sus
metadatos con una lectura independiente antes de retirar copias temporales.
Un ZIP de fuentes sin `.git` no conserva commits. Los ZIP previos a la publicación
pueden estar desactualizados: el remoto y los bundles verificados son la historia.
