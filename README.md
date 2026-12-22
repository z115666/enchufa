# <img src="diseno/logo.svg" width="44" alt=""> Enchufa

[![Comprobaciones](https://github.com/z115666/enchufa/actions/workflows/comprobaciones.yml/badge.svg)](https://github.com/z115666/enchufa/actions/workflows/comprobaciones.yml)

Revisa los drivers, los dispositivos USB y los registros de Windows, y explica qué falla, desde cuándo y quién puede arreglarlo.

**Versión 0.1: solo lee.** No instala, no reinicia dispositivos, no borra nada y no usa la red.

## Usarlo

```powershell
.\enchufa.exe
```

Guarda `enchufa-informe.html` y `enchufa-informe.json` en la carpeta actual. No necesita permisos de administrador.

| Opción | Efecto |
|---|---|
| `--dias N` | Días de registros que revisa, de 1 a 365. Por defecto, 30 |
| `--salida CARPETA` | Dónde guardar el informe |
| `--completo` | Incluye números de serie. No compartas ese informe |

El informe normal oculta los números de serie, pero sí contiene los nombres de tus dispositivos.

## Compilarlo

```powershell
cargo test
cargo build --release
```

## Cómo está hecho

- `motor`: las reglas. No toca el sistema, así que se prueba en cualquier equipo.
- `sistema`: lee Windows. Es la única parte con código `unsafe`, y solo llama a funciones de consulta.
- `cli`: la línea de comandos. La ventana llegará con Tauri.

Plan y sprints en [BACKLOG.md](BACKLOG.md). Seguridad en [SECURITY.md](SECURITY.md).

---

## English

Enchufa checks Windows drivers, USB devices and event logs, and explains what is failing, since when, and who can fix it. **Version 0.1 is read-only**: it installs nothing, restarts nothing and makes no network connections. Run `enchufa.exe`; it writes an HTML and a JSON report to the current folder. Serial numbers are hidden unless you pass `--completo`.

## Licencia

Licencia privativa, todos los derechos reservados. Puedes leer el código, pero no es software libre. Las condiciones están en [LICENSE](LICENSE) y las licencias de los componentes ajenos, en [TERCEROS.md](TERCEROS.md).

Proprietary license, all rights reserved. The code is public to read, not open source. See [LICENSE](LICENSE).
