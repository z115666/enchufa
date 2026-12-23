# Cómo se hace Enchufa, y cómo comprobarlo

Enchufa toca cosas delicadas de tu PC. Por eso el código está a la vista y aquí se explica cómo se trabaja, con un enlace o una orden para comprobar cada punto.

No es código abierto: la [licencia](../LICENSE) es privativa. Pero te permite leerlo, compilarlo, probarlo y publicar lo que encuentres.

## El ciclo

| Fase | Qué se hace | Dónde se ve |
|---|---|---|
| Planificar | Trabajo por sprints. Los riesgos se escriben antes de programar | [BACKLOG.md](../BACKLOG.md), [drivers-de-terceros.md](drivers-de-terceros.md) |
| Diseñar | Leer y ejecutar van en piezas separadas. Solo `acciones` puede lanzar un programa | [Cómo está hecho](../README.md#cómo-está-hecho) |
| Programar | Rust. El motor de reglas prohíbe el código `unsafe` | [motor/src/lib.rs](../motor/src/lib.rs) |
| Probar | Cada cambio de código pasa las pruebas y lee un Windows de verdad, en una máquina de usar y tirar | [Comprobaciones](https://github.com/z115666/enchufa/actions/workflows/comprobaciones.yml) |
| Vigilar dependencias | Se revisan vulnerabilidades, licencias y origen con cada cambio de código y cada lunes | [deny.toml](../deny.toml), [TERCEROS.md](../TERCEROS.md) |
| Publicar | Actualizaciones firmadas. Una versión sin firma válida no se instala | [publicar.yml](../.github/workflows/publicar.yml) |
| Responder | Canal privado para avisar de fallos | [SECURITY.md](../SECURITY.md) |

Cada bloque de trabajo sigue PDCA: planificar, hacer, verificar y actuar.

## Compruébalo tú

```powershell
git clone https://github.com/z115666/enchufa
cd enchufa
cargo test --locked                    # las pruebas
cargo deny --locked check              # las dependencias (cargo install cargo-deny)
cargo build --release --locked -p enchufa-cli
```

- **Solo lee lo que dice:** la CI abre el programa compilado y falla si importa funciones de dispositivos o de eventos que no estén en su lista. Está en el paso «Solo importa funciones de lectura».
- **No acepta instaladores alterados:** las pruebas de `acciones` cambian un byte de un archivo firmado, usan la firma de otra empresa y falsean el origen. Las tres se rechazan.

Compilarlo dos veces puede dar archivos distintos byte a byte. Todavía no es una compilación reproducible.

## Lo que falta

- No ha pasado ninguna auditoría externa.
- El instalador aún no lleva firma de Windows.
- La firma de las actualizaciones está ensayada en GitHub, pero aún no hay ninguna versión publicada.
- La instalación de drivers con copia y vuelta atrás está diseñada, no construida.
