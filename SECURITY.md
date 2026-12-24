# Seguridad / Security

Cómo se desarrolla y cómo comprobarlo por tu cuenta: [docs/ciclo-seguro.md](docs/ciclo-seguro.md).

## Qué puede hacer la versión 0.6

- Consulta dispositivos con `cfgmgr32` y eventos con `wevtapi`. De esas bibliotecas solo importa funciones de lectura, y la integración continua lo comprueba en cada subida.
- Para saber el modelo de cada disco lo abre sin permiso de lectura ni de escritura (`CreateFileW` con acceso 0) y hace una única consulta, `IOCTL_STORAGE_QUERY_PROPERTY`. No lee su contenido.
- Pregunta a Windows Update qué drivers ofrece, con la API de Windows (`IUpdateSearcher::Search`). Buscar no descarga ni instala nada.
- Para cambiar un driver, y solo cuando lo pides, se abre como administrador un segundo proceso que descarga e instala esa única actualización, guarda antes una copia con `pnputil` y pide un punto de restauración. El diario y las copias están en `%ProgramData%\Enchufa`, donde solo escriben los administradores. Los detalles y el riesgo conocido, en [docs/drivers-de-terceros.md](docs/drivers-de-terceros.md).
- Lee del registro de Windows los programas instalados de Gigabyte, y ningún otro.
- `acciones` es la única parte que ejecuta algo. Antes de lanzar un instalador de fabricante comprueba que la descarga no venga de otro sitio, que Windows dé por buena la firma (contenido, cadena y revocación), que el titular sea exactamente el esperado, que sea ese producto y que la versión no tenga el fallo conocido. El fichero queda bloqueado contra cambios desde antes de comprobarlo hasta que termina. Si algo no cuadra, no hay forma de seguir.
- Antes de lanzar un instalador apunta la operación en `operaciones.json`, en la carpeta de datos de la app. Si no puede apuntarla, no instala. Guarda la versión de antes y la esperada, el firmante, la huella SHA-256, el código de salida, si hubo que reiniciar y la versión que enseña Windows después.
- La lista de fallos de seguridad va dentro del programa y se compara en tu PC. No se envía qué drivers tienes.
- La ventana no pide permisos de administrador. Solo los pide, con el aviso de Windows, el proceso que cambia un driver.
- La ventana se conecta a GitHub al abrirse para ver si hay una versión nueva. No envía datos de tu equipo. La línea de comandos solo usa la red con `--drivers`, para preguntar a Windows Update.
- Escribe un informe solo cuando lo pides.

## Actualizaciones

La app solo instala paquetes firmados con la clave cuya parte pública lleva dentro, y solo si la versión es más nueva. Una compilación sin clave no puede actualizarse.

## Datos

El informe oculta los números de serie, salvo con `--completo` en la línea de comandos. Los nombres de dispositivos y los eventos se tratan como no fiables: se muestran como texto, y la interfaz solo ejecuta su propio código.

## Avisar de un fallo

Usa «Report a vulnerability» en la pestaña Security del repositorio. No abras una incidencia pública. Se piden 90 días para corregirlo antes de publicarlo.

La [licencia](LICENSE) permite compilar y probar el programa para auditarlo, y publicar lo que encuentres.

## English

Version 0.5 runs without administrator rights and installs no drivers. The only program it can start, with your permission, is a manufacturer installer whose signature it has checked. The window contacts GitHub to check for updates and Windows Update to look for drivers; the command line only goes online with `--drivers`. The [license](LICENSE) allows building and testing the program to audit it. Updates must be signed. Please report vulnerabilities privately through the repository's Security tab.
