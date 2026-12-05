# Material de terceros

La elección `MIT OR Apache-2.0` cubre las contribuciones originales de Autofact.
No cambia las licencias, titulares ni obligaciones de material de terceros.

## minifb modificado, incluido como código fuente

`vendor/minifb/` es una copia local usada por `[patch.crates-io]`.
Se conservan sus manifiestos, avisos y textos `LICENSE`, `LICENSE-MIT` y
`LICENSE-APACHE`, con el copyright original de Daniel Collin. No retirar esta
carpeta ni reemplazarla por una descarga de crates.io sin revisar los cambios
locales necesarios para el backend nativo.

## Tipografía / atlas prerasterizados

`crates/autofact-render/ui-assets/FONT-LICENSE.txt` conserva los avisos de
DejaVu / Bitstream Vera. Debe acompañar las redistribuciones correspondientes.
Los archivos `.alpha`, `.rgba` y sus manifiestos de procedencia son entradas
necesarias de compilación, no basura regenerable que se pueda omitir del repo.

Los exportadores históricos usan pilas tipográficas de fallback del navegador
(véanse `*reference.json` y `scripts/export_native_*.cjs`). Esas listas de familias
no demuestran qué fuente produjo cada glifo. Esta preparación no certifica la
procedencia tipográfica completa ni relicencia fuentes ajenas; antes de una
publicación comercial o de regenerar los atlas, verificar la fuente realmente
utilizada y conservar su licencia. No se han regenerado ni cambiado los atlas.

## Dependencias descargadas por Cargo

`Cargo.lock` fija las versiones. Cada dependencia conserva su licencia; las
licencias raíz no la sustituyen. Para preparar una distribución binaria, generar
y revisar un inventario de dependencias y sus avisos para el target distribuido
(por ejemplo con `cargo metadata` y una herramienta de inventario de licencias).
No se afirma aquí una auditoría legal completa de dependencias transitivas.

## Audio nativo

CPAL 0.15.3 está fijado por `Cargo.lock` bajo Apache-2.0; conserva sus titulares
y licencias transitivas de plataforma (ALSA/WASAPI/CoreAudio). Los efectos se
sintetizan en el juego: no se han incorporado grabaciones, música ni bancos de
sonidos ajenos. El inventario de redistribución debe incluir también esta nueva
rama de dependencias; no se certifica aquí una auditoría legal completa.
