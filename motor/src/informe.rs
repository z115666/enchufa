//! Salida: JSON para la app y HTML para leer.
use crate::{
    cambio,
    fecha::{escribir, resolver},
    modelo::{Equipo, Hallazgo, Quien},
    operaciones, seguridad, textos, tr,
};
use serde_json::{json, Value};

/// Oculta el número de serie, que es el último tramo del identificador.
pub fn sin_serie(id: &str) -> String {
    match id.rfind('\\') {
        Some(p) if id[..p].contains('\\') => format!("{}\\…", &id[..p]),
        _ => id.to_string(),
    }
}

/// Oculta identificadores completos que aparezcan dentro de un texto.
fn limpiar(t: &str) -> String {
    t.split(' ')
        .map(|p| if p.matches('\\').count() >= 2 { sin_serie(p) } else { p.to_string() })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn a_json(e: &Equipo, h: &[Hallazgo], dias: u32, completo: bool) -> Value {
    let id = |s: &str| if completo { s.to_string() } else { sin_serie(s) };
    let tx = |s: &str| {
        let s = resolver(s);
        if completo {
            s
        } else {
            limpiar(&s)
        }
    };
    let mut recuento = std::collections::BTreeMap::new();
    for x in &e.eventos {
        *recuento.entry(format!("{} {}", x.proveedor, x.id)).or_insert(0u32) += 1;
    }
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "idioma": textos::codigo(),
        "dias": dias,
        "hallazgos": h.iter().map(|x| {
            let mut v = json!(x);
            v["dispositivo"] = json!(x.dispositivo.as_deref().map(id));
            v["explicacion"] = json!(tx(&x.explicacion));
            v
        }).collect::<Vec<_>>(),
        "dispositivos": e.dispositivos.iter().map(|d| {
            let mut v = json!(d);
            v["id"] = json!(id(&d.id));
            v["padre"] = json!(id(&d.padre));
            v
        }).collect::<Vec<_>>(),
        "eventos": recuento,
        "discos": e.discos,
        "programas": e.programas,
        "seguridad": seguridad::a_vista(e),
        "operaciones": e.operaciones,
        "cambios": e.cambios.iter().map(|c| { let mut v = json!(c); v["dispositivo"] = json!(id(&c.dispositivo)); v }).collect::<Vec<_>>(),
        "novedades": e.novedades,
        "fuentes": e.fuentes,
    })
}

/// Verdadero si faltó algo por leer: en ese caso no se puede afirmar que todo va bien.
pub fn incompleto(e: &Equipo) -> bool {
    e.dispositivos.is_empty() || e.fuentes.iter().any(|f| f.aviso.is_some())
}

/// Nombre de los dos ficheros del informe, sin extensión.
pub fn fichero() -> &'static str {
    if textos::codigo() == "en" {
        "enchufa-report"
    } else {
        "enchufa-informe"
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

pub fn a_html(e: &Equipo, h: &[Hallazgo], dias: u32, completo: bool) -> String {
    let tx = |s: &str| {
        let s = resolver(s);
        esc(&if completo { s } else { limpiar(&s) })
    };
    let mut c = String::new();
    for (q, titulo, nota) in [
        (Quien::App, tr!("Lo haría yo solo"), tr!("Reversible y con copia previa.")),
        (Quien::Permiso, tr!("Te pediría permiso"), tr!("Puedo hacerlo, pero conviene que lo sepas antes.")),
        (Quien::Persona, tr!("Te toca a ti"), tr!("Hace falta mover un cable, cambiar una pieza o ir a la web del fabricante.")),
    ] {
        let g: Vec<_> = h.iter().filter(|x| x.quien == q).collect();
        if g.is_empty() {
            continue;
        }
        c += &format!("<section><h2>{titulo}</h2><p class=m>{nota}</p>");
        for x in g {
            let cuando = match (x.primera, x.ultima) {
                (Some(a), Some(b)) if a != b => format!(". {}", tr!("Entre el {0} y el {1} UTC", escribir(a), escribir(b))),
                (Some(a), _) => format!(". {}", tr!("El {0} UTC", escribir(a))),
                _ => String::new(),
            };
            let veces = if x.veces == 1 { tr!("1 vez") } else { tr!("{0} veces", x.veces) };
            c += &format!(
                "<article><h3>{}</h3><p>{}</p><p><strong>{}</strong></p><p class=m>{veces}{cuando}</p></article>",
                tx(&x.titulo),
                tx(&x.explicacion),
                tx(&x.que_hacer)
            );
        }
        c += "</section>";
    }
    let parcial = incompleto(e);
    if h.is_empty() && parcial {
        c = format!(
            "<section><h2>{}</h2><p>{}</p></section>",
            tr!("No puedo decirte que todo va bien"),
            tr!("No he encontrado fallos, pero tampoco he podido leer todo lo que necesito. Abajo tienes qué ha faltado.")
        );
    } else if h.is_empty() {
        c = format!(
            "<section><h2>{}</h2><p>{}</p></section>",
            tr!("No he encontrado problemas"),
            tr!("Los dispositivos responden y los registros que he podido leer están limpios.")
        );
    }
    if !(e.operaciones.is_empty() && e.cambios.is_empty()) {
        c += &format!("<section><h2>{}</h2>", tr!("Lo que he instalado"));
        for (titulo, pasos) in e.operaciones.iter().rev().map(operaciones::a_texto) {
            c += &format!(
                "<article><h3>{}</h3><ul>{}</ul></article>",
                esc(&titulo),
                pasos.iter().map(|p| format!("<li>{}</li>", esc(p))).collect::<String>()
            );
        }
        for x in e.cambios.iter().rev() {
            c += &format!("<article><p>{}</p></article>", esc(&cambio::a_texto(x)));
        }
        c += "</section>";
    }
    let fuentes: String = e
        .fuentes
        .iter()
        .map(|f| format!("<li>{}: {}</li>", esc(&f.nombre), f.aviso.as_deref().map_or_else(|| tr!("{0} registros", f.leidos), esc)))
        .collect();
    let titulo = match h.len() {
        0 if parcial => tr!("Revisión incompleta"),
        0 => tr!("Todo en su sitio"),
        1 => tr!("Hay una cosa que mirar"),
        n => tr!("Hay {0} cosas que mirar", n),
    };
    format!(
        "<!doctype html><html lang={}><meta charset=utf-8><meta name=viewport content='width=device-width'><meta http-equiv=Content-Security-Policy content=\"default-src 'none'; style-src 'unsafe-inline'\"><title>{}</title><style>:root{{color-scheme:light dark}}body{{margin:0 auto;padding:32px 20px 64px;max-width:760px;font:17px/1.55 system-ui,sans-serif;background:light-dark(#fff,#171918);color:light-dark(#1d1f1e,#f0f3f1)}}h1{{font-size:34px;line-height:1.15}}h2{{font-size:24px;margin:40px 0 0}}h3{{font-size:18px;margin:0}}p{{margin:4px 0}}.m,li{{color:light-dark(#59605c,#aab2ad);font-size:15px}}article{{border-top:1px solid light-dark(#d5dad7,#383e3a);padding:16px 0;margin-top:12px;overflow-wrap:anywhere}}</style><h1>{titulo}</h1><p>{}</p>{c}<section><h2>{}</h2><ul>{fuentes}</ul></section></html>",
        textos::codigo(),
        tr!("Informe de Enchufa"),
        tr!("He revisado {0} dispositivos y los registros de los últimos {1} días. Revisar no cambia nada.", e.dispositivos.len(), dias),
        tr!("Qué he leído")
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo::{Dispositivo, Fuente};
    #[test]
    fn si_no_pudo_leer_no_dice_que_todo_va_bien() {
        let mut e = Equipo::default();
        assert!(a_html(&e, &[], 30, false).contains("Revisión incompleta"));
        e.dispositivos.push(Dispositivo::default());
        assert!(a_html(&e, &[], 30, false).contains("Todo en su sitio"));
        e.fuentes.push(Fuente {
            nombre: "System".into(),
            leidos: 0,
            aviso: Some("denegado".into()),
        });
        assert!(a_html(&e, &[], 30, false).contains("Revisión incompleta"));
    }
    #[test]
    fn no_filtra_numeros_de_serie() {
        assert_eq!(sin_serie(r"USB\VID_1&PID_2\ABC123"), r"USB\VID_1&PID_2\…");
        assert_eq!(sin_serie(r"HTREE\ROOT"), r"HTREE\ROOT");
        let e = Equipo {
            dispositivos: vec![Dispositivo {
                id: r"USB\VID_1&PID_2\SERIE9".into(),
                nombre: "<script>alert(1)</script>".into(),
                problema: Some(43),
                ..Default::default()
            }],
            instalaciones_fallidas: vec![crate::modelo::InstalacionFallida {
                asunto: r"Device Install - USB\VID_1\SERIE9".into(),
                cuando: "".into(),
                codigo: "0x1".into(),
            }],
            ..Default::default()
        };
        let h = crate::reglas::diagnosticar(&e);
        let (j, w) = (a_json(&e, &h, 30, false).to_string(), a_html(&e, &h, 30, false));
        assert!(!j.contains("SERIE9") && !w.contains("SERIE9"));
        assert!(!w.contains("<script>"));
        assert!(a_json(&e, &h, 30, true).to_string().contains("SERIE9"));
    }
}
