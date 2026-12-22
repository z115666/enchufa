#![forbid(unsafe_code)]
use enchufa_motor::{informe, modelo::Quien, reglas};
use std::{path::PathBuf, process::ExitCode};

const AYUDA: &str = "Enchufa: revisa drivers, USB y registros de Windows. No cambia nada.

Uso: enchufa [--dias N] [--salida CARPETA] [--completo] [--drivers]

  --dias N          Días de registros que revisa, de 1 a 365 (30 si no se indica)
  --salida CARPETA  Dónde guardar el informe (la carpeta actual si no se indica)
  --completo        Incluye números de serie. No compartas ese informe
  --drivers         Pregunta también a Windows Update por drivers nuevos. No instala nada";

struct Opciones {
    dias: u32,
    salida: PathBuf,
    completo: bool,
    drivers: bool,
}

fn opciones() -> Result<Option<Opciones>, String> {
    let mut o = Opciones {
        dias: 30,
        salida: PathBuf::from("."),
        completo: false,
        drivers: false,
    };
    let mut a = std::env::args_os().skip(1);
    while let Some(x) = a.next() {
        match x.to_str() {
            Some("--dias") => {
                o.dias = a
                    .next()
                    .and_then(|v| v.to_str()?.parse().ok())
                    .filter(|d| (1..=365).contains(d))
                    .ok_or("--dias necesita un número de 1 a 365")?
            }
            Some("--salida") => o.salida = a.next().ok_or("--salida necesita una carpeta")?.into(),
            Some("--completo") => o.completo = true,
            Some("--drivers") => o.drivers = true,
            Some("--ayuda" | "--help" | "-h") => return Ok(None),
            _ => return Err(format!("No conozco la opción {}", x.to_string_lossy())),
        }
    }
    if !o.salida.is_dir() {
        return Err(format!("No existe la carpeta {}", o.salida.display()));
    }
    Ok(Some(o))
}

fn main() -> ExitCode {
    let o = match opciones() {
        Ok(Some(o)) => o,
        Ok(None) => {
            println!("{AYUDA}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("{e}\n\n{AYUDA}");
            return ExitCode::from(2);
        }
    };
    println!("Revisando el equipo. Solo leo, no cambio nada.");
    let mut e = enchufa_sistema::leer(o.dias);
    let h = reglas::diagnosticar(&e);
    for x in &h {
        let q = match x.quien {
            Quien::App => "Lo haría yo solo",
            Quien::Permiso => "Te pediría permiso",
            Quien::Persona => "Te toca a ti",
        };
        println!("\n{} ({} {})\n  {q}: {}", x.titulo, x.veces, if x.veces == 1 { "vez" } else { "veces" }, x.que_hacer);
    }
    if o.drivers {
        println!("\nPregunto a Windows Update. Puede tardar un minuto.");
        match enchufa_sistema::buscar_drivers() {
            Ok(n) => {
                println!("Ofrece {} drivers.", n.len());
                n.iter().for_each(|x| println!("  {}", x.titulo));
                e.novedades = Some(n);
            }
            Err(x) => println!("{x}."),
        }
    }
    println!("\n{} dispositivos, {} eventos, {} hallazgos.", e.dispositivos.len(), e.eventos.len(), h.len());
    for f in e.fuentes.iter().filter(|f| f.aviso.is_some()) {
        println!("Aviso. {}: {}", f.nombre, f.aviso.as_deref().unwrap_or_default());
    }
    if h.is_empty() && informe::incompleto(&e) {
        println!("No he visto fallos, pero la revisión está incompleta: no puedo asegurar que todo vaya bien.");
    }
    let json = serde_json::to_string_pretty(&informe::a_json(&e, &h, o.dias, o.completo)).unwrap_or_default();
    for (n, t) in [("enchufa-informe.json", json), ("enchufa-informe.html", informe::a_html(&e, &h, o.dias, o.completo))] {
        let r = o.salida.join(n);
        if let Err(x) = std::fs::write(&r, t) {
            eprintln!("No he podido guardar {}: {x}", r.display());
            return ExitCode::FAILURE;
        }
        println!("Guardado: {}", r.display());
    }
    ExitCode::SUCCESS
}
