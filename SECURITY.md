# Seguridad / Security

## Qué puede hacer la versión 0.2

- Consulta dispositivos con `cfgmgr32` y eventos con `wevtapi`. De esas bibliotecas solo importa funciones de lectura, y la integración continua lo comprueba en cada subida.
- Para saber el modelo de cada disco lo abre sin permiso de lectura ni de escritura (`CreateFileW` con acceso 0) y hace una única consulta, `IOCTL_STORAGE_QUERY_PROPERTY`. No lee su contenido.
- Pregunta a Windows Update qué drivers ofrece, con la API de Windows (`IUpdateSearcher::Search`). Solo busca: no descarga ni instala.
- Lee del registro de Windows los programas instalados de Gigabyte, y ningún otro.
- `acciones` es la única parte que ejecuta algo. Antes de lanzar un instalador de fabricante comprueba que la descarga no venga de otro sitio, que Windows dé por buena la firma (contenido, cadena y revocación), que el titular sea exactamente el esperado, que sea ese producto y que la versión no tenga el fallo conocido. El fichero queda bloqueado contra cambios desde antes de comprobarlo hasta que termina. Si algo no cuadra, no hay forma de seguir.
- No pide permisos de administrador.
- La ventana se conecta a GitHub al abrirse para ver si hay una versión nueva. No envía datos de tu equipo. La línea de comandos no usa la red.
- Escribe un informe solo cuando lo pides.

## Actualizaciones

La app solo instala paquetes firmados con la clave cuya parte pública lleva dentro, y solo si la versión es más nueva. Una compilación sin clave no puede actualizarse.

## Datos

El informe oculta los números de serie, salvo con `--completo` en la línea de comandos. Los nombres de dispositivos y los eventos se tratan como no fiables: se muestran como texto, y la interfaz solo ejecuta su propio código.

## Avisar de un fallo

Usa «Report a vulnerability» en la pestaña Security del repositorio. No abras una incidencia pública.

## English

Version 0.2 is read-only and unprivileged. The window contacts GitHub only to check for updates; the command line is offline. Updates must be signed. Please report vulnerabilities privately through the repository's Security tab.
