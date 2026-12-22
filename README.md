# <img src="diseno/logo.svg" width="44" alt=""> Enchufa

[![Comprobaciones](https://github.com/z115666/enchufa/actions/workflows/comprobaciones.yml/badge.svg)](https://github.com/z115666/enchufa/actions/workflows/comprobaciones.yml)

Revisa los drivers, los dispositivos USB y los registros de Windows, y explica qué falla, desde cuándo y quién puede arreglarlo.

**Versión 0.2: solo lee.** No instala drivers, no reinicia dispositivos y no borra nada.

## Usarlo

Aún no hay una versión publicada. La de pruebas sale de cada subida: entra en [Comprobaciones](https://github.com/z115666/enchufa/actions/workflows/comprobaciones.yml), abre la última en verde y descarga `enchufa-windows` al final de la página. GitHub pide iniciar sesión.

- `Enchufa_..._x64-setup.exe` instala la ventana, solo para tu usuario y sin permisos de administrador.
- `enchufa-cli.exe` hace lo mismo desde una terminal y guarda el informe en HTML y JSON. `--ayuda` enseña las opciones.

El programa aún no lleva firma de Windows, así que SmartScreen o el antivirus pueden avisar.

## Compilarlo

```powershell
cargo test
cargo run -p enchufa          # la ventana
cargo run -p enchufa-cli      # la terminal
```

## Cómo está hecho

- `motor`: las reglas. No toca el sistema, así que se prueba en cualquier equipo.
- `sistema`: lee Windows, y solo llama a funciones de consulta.
- `acciones`: comprueba el instalador de un fabricante y lo lanza con tu permiso. Es lo único que ejecuta algo.
- `ventana`: la app, con Tauri. La interfaz está en `ventana/web`, sin dependencias de JavaScript.
- `cli`: la línea de comandos.

Plan y sprints en [BACKLOG.md](BACKLOG.md). Seguridad en [SECURITY.md](SECURITY.md).

---

## English

Enchufa checks Windows drivers, USB devices and event logs, and explains what is failing, since when, and who can fix it. **Version 0.2 is read-only**: it installs no drivers and restarts nothing. Test builds are attached to each green run of the [checks workflow](https://github.com/z115666/enchufa/actions/workflows/comprobaciones.yml). Reports hide serial numbers.

## Licencia

Licencia privativa, todos los derechos reservados. Puedes leer el código, pero no es software libre. Las condiciones están en [LICENSE](LICENSE) y las licencias de los componentes ajenos, en [TERCEROS.md](TERCEROS.md).

Proprietary license, all rights reserved. The code is public to read, not open source. See [LICENSE](LICENSE).
