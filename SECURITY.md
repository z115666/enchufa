# Seguridad / Security

## Qué puede hacer la versión 0.1

- Consulta dispositivos con `cfgmgr32` y eventos con `wevtapi`. Solo importa funciones de lectura.
- Escribe dos ficheros de informe en la carpeta que elijas. Si ya existen, los sustituye.
- No se conecta a la red, no pide permisos de administrador y no lanza otros programas.

Para comprobarlo en el ejecutable: `dumpbin /imports enchufa.exe`.

## Datos

El informe oculta los números de serie salvo con `--completo`. El contenido de los eventos se trata como no fiable: se escapa en el HTML, y la página bloquea los scripts.

## Avisar de un fallo

Usa «Report a vulnerability» en la pestaña Security del repositorio. No abras una incidencia pública.

## English

Version 0.1 is read-only, offline and unprivileged. Please report vulnerabilities privately through the repository's Security tab.
