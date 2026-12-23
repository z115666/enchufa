#![forbid(unsafe_code)]
use enchufa_motor::{informe, modelo::Quien, reglas, textos, tr};
use std::{path::PathBuf, process::ExitCode};

fn ayuda() -> String {
    tr!("Enchufa: revisa drivers, USB y registros de Windows. No cambia nada.

Uso: enchufa [--dias N] [--salida CARPETA] [--completo] [--drivers] [--idioma es|en]

  --dias N          Días de registros que revisa, de 1 a 365 (30 si no se indica)
  --salida CARPETA  Dónde guardar el informe (la carpeta actual si no se indica)
  --completo        Incluye números de serie. No compartas ese informe
  --drivers         Pregunta también a Windows Update por drivers nuevos. No instala nada
  --idioma es|en    Idioma de los textos (el de Windows si no se indica)")
}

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
            Some("--dias" | "--days") => {
                o.dias = a
                    .next()
                    .and_then(|v| v.to_str()?.parse().ok())
                    .filter(|d| (1..=365).contains(d))
                    .ok_or_else(|| tr!("--dias necesita un número de 1 a 365"))?
            }
            Some("--salida" | "--out") => o.salida = a.next().ok_or_else(|| tr!("--salida necesita una carpeta"))?.into(),
            Some("--completo" | "--full") => o.completo = true,
            Some("--drivers") => o.drivers = true,
            Some("--idioma" | "--lang") => textos::fijar(
                a.next()
                    .as_deref()
                    .and_then(|v| v.to_str())
                    .filter(|v| ["es", "en"].contains(v))
                    .ok_or_else(|| tr!("--idioma necesita es o en"))?,
            ),
            Some("--ayuda" | "--help" | "-h") => return Ok(None),
            _ => return Err(tr!("No conozco la opción {0}", x.to_string_lossy())),
        }
    }
    if !o.salida.is_dir() {
        return Err(tr!("No existe la carpeta {0}", o.salida.display()));
    }
    Ok(Some(o))
}

fn main() -> ExitCode {
    textos::fijar(enchufa_sistema::idioma());
    let o = match opciones() {
        Ok(Some(o)) => o,
        Ok(None) => {
            println!("{}", ayuda());
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("{e}\n\n{}", ayuda());
            return ExitCode::from(2);
        }
    };
    println!("{}", tr!("Revisando el equipo. Solo leo, no cambio nada."));
    let mut e = enchufa_sistema::leer(o.dias);
    let h = reglas::diagnosticar(&e);
    for x in &h {
        let q = match x.quien {
            Quien::App => tr!("Lo haría yo solo"),
            Quien::Permiso => tr!("Te pediría permiso"),
            Quien::Persona => tr!("Te toca a ti"),
        };
        let veces = if x.veces == 1 { tr!("1 vez") } else { tr!("{0} veces", x.veces) };
        println!("\n{} ({veces})\n  {q}: {}", x.titulo, x.que_hacer);
    }
    if o.drivers {
        println!("\n{}", tr!("Pregunto a Windows Update. Puede tardar un minuto."));
        match enchufa_sistema::buscar_drivers() {
            Ok(n) => {
                println!("{}", tr!("Ofrece {0} drivers.", n.len()));
                n.iter().for_each(|x| println!("  {}", x.titulo));
                e.novedades = Some(n);
            }
            Err(x) => println!("{x}."),
        }
    }
    println!("\n{}", tr!("{0} dispositivos, {1} eventos, {2} hallazgos.", e.dispositivos.len(), e.eventos.len(), h.len()));
    for f in e.fuentes.iter().filter(|f| f.aviso.is_some()) {
        println!("{}", tr!("Aviso. {0}: {1}", f.nombre, f.aviso.as_deref().unwrap_or_default()));
    }
    if h.is_empty() && informe::incompleto(&e) {
        println!("{}", tr!("No he visto fallos, pero la revisión está incompleta: no puedo asegurar que todo vaya bien."));
    }
    let json = serde_json::to_string_pretty(&informe::a_json(&e, &h, o.dias, o.completo)).unwrap_or_default();
    for (n, t) in [("json", json), ("html", informe::a_html(&e, &h, o.dias, o.completo))] {
        let r = o.salida.join(format!("{}.{n}", informe::fichero()));
        if let Err(x) = std::fs::write(&r, t) {
            eprintln!("{}", tr!("No he podido guardar {0}: {1}", r.display(), x));
            return ExitCode::FAILURE;
        }
        println!("{}", tr!("Guardado: {0}", r.display()));
    }
    ExitCode::SUCCESS
}
