# <img src="diseno/logo.svg" width="44" alt=""> Enchufa

[![Comprobaciones](https://github.com/z115666/enchufa/actions/workflows/comprobaciones.yml/badge.svg)](https://github.com/z115666/enchufa/actions/workflows/comprobaciones.yml)

Revisa los drivers, los dispositivos USB y los registros de Windows, y explica qué falla, desde cuándo y quién puede arreglarlo.

**Versión 0.5.** Todavía no instala drivers, no reinicia dispositivos y no borra nada. Lo único que ejecuta, y con tu permiso, es el instalador oficial de GIGABYTE Control Center después de comprobar su firma.

Compara tus drivers con los fallos de seguridad publicados y dice cuál conviene arreglar antes. Los detalles están en [docs/seguridad-cve.md](docs/seguridad-cve.md).

Habla español e inglés: usa el idioma de Windows y se puede cambiar en Ajustes.

## Usarlo

**[Descarga la última versión](https://github.com/z115666/enchufa/releases/latest)**: es el archivo `Enchufa-…-instalador.exe`. Se instala solo para tu usuario, sin permisos de administrador, y desde la 0.5.2 se actualiza con el botón de Ajustes. Cada actualización va firmada y, si la firma no coincide, no se instala.

Para comprobar que el instalador ha salido de este código: `gh attestation verify Enchufa-…-instalador.exe --repo z115666/enchufa`.

Las versiones de prueba salen de cada subida: entra en [Comprobaciones](https://github.com/z115666/enchufa/actions/workflows/comprobaciones.yml), abre la última en verde y descarga `enchufa-windows` al final de la página. GitHub pide iniciar sesión. Ahí también está la versión de terminal:

- `enchufa-cli.exe` hace lo mismo desde una terminal y guarda el informe en HTML y JSON. `--ayuda` enseña las opciones.

El programa aún no lleva firma de Windows, así que SmartScreen o el antivirus pueden avisar.

## Compilarlo

```powershell
cargo test
cargo run -p enchufa          # la ventana
cargo run -p enchufa-cli      # la terminal
```

## Cómo está hecho

- `motor`: las reglas y los textos. El español está en el código y `motor/textos/en.json` lo traduce; una prueba falla si falta algo. No toca el sistema, así que se prueba en cualquier equipo.
- `sistema`: lee Windows, y solo llama a funciones de consulta.
- `acciones`: comprueba el instalador de un fabricante y lo lanza con tu permiso. Es lo único que ejecuta algo.
- `ventana`: la app, con Tauri. La interfaz está en `ventana/web`, sin dependencias de JavaScript.
- `cli`: la línea de comandos.

## Audítalo

El código está a la vista para que compruebes qué hace. La licencia permite compilarlo, probarlo y publicar lo que encuentres. El ciclo de desarrollo seguro, con las órdenes para verificarlo, está en [docs/ciclo-seguro.md](docs/ciclo-seguro.md).

Plan y sprints en [BACKLOG.md](BACKLOG.md). Seguridad en [SECURITY.md](SECURITY.md).

---

## English

Enchufa checks Windows drivers, USB devices and event logs, and explains what is failing, since when, and who can fix it. **Version 0.5 doesn't install drivers yet**. The only thing it runs, with your permission, is the official GIGABYTE Control Center installer, after checking its signature. The app speaks English and Spanish and follows the Windows language. [Download the latest version](https://github.com/z115666/enchufa/releases/latest). Updates are signed and checked before installing. Windows may warn about an unknown publisher, because the installer has no Windows code signature yet. Reports hide serial numbers.

## Licencia

Licencia privativa, todos los derechos reservados. Puedes leer el código y auditarlo, pero no es software libre. Las condiciones están en [LICENSE](LICENSE) y las licencias de los componentes ajenos, en [TERCEROS.md](TERCEROS.md).

Proprietary license, all rights reserved. The code is public to read and audit, not open source. See [LICENSE](LICENSE).
