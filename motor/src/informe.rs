//! Salida: JSON para la app y HTML para leer.
use crate::{
    fecha::{escribir, resolver},
    modelo::{Equipo, Hallazgo, Quien},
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
        "novedades": e.novedades,
        "fuentes": e.fuentes,
    })
}

/// Verdadero si faltó algo por leer: en ese caso no se puede afirmar que todo va bien.
pub fn incompleto(e: &Equipo) -> bool {
    e.dispositivos.is_empty() || e.fuentes.iter().any(|f| f.aviso.is_some())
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
        (Quien::App, "Lo haría yo solo", "Reversible y con copia previa."),
        (Quien::Permiso, "Te pediría permiso", "Puedo hacerlo, pero conviene que lo sepas antes."),
        (Quien::Persona, "Te toca a ti", "Hace falta mover un cable, cambiar una pieza o ir a la web del fabricante."),
    ] {
        let g: Vec<_> = h.iter().filter(|x| x.quien == q).collect();
        if g.is_empty() {
            continue;
        }
        c += &format!("<section><h2>{titulo}</h2><p class=m>{nota}</p>");
        for x in g {
            let cuando = match (x.primera, x.ultima) {
                (Some(a), Some(b)) if a != b => format!(". Entre el {} y el {} UTC", escribir(a), escribir(b)),
                (Some(a), _) => format!(". El {} UTC", escribir(a)),
                _ => String::new(),
            };
            let veces = if x.veces == 1 { "1 vez".into() } else { format!("{} veces", x.veces) };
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
        c = "<section><h2>No puedo decirte que todo va bien</h2><p>No he encontrado fallos, pero tampoco he podido leer todo lo que necesito. Abajo tienes qué ha faltado.</p></section>".into();
    } else if h.is_empty() {
        c = "<section><h2>No he encontrado problemas</h2><p>Los dispositivos responden y los registros que he podido leer están limpios.</p></section>".into();
    }
    let fuentes: String = e
        .fuentes
        .iter()
        .map(|f| format!("<li>{}: {}</li>", esc(&f.nombre), f.aviso.as_deref().map_or_else(|| format!("{} registros", f.leidos), esc)))
        .collect();
    let titulo = match h.len() {
        0 if parcial => "Revisión incompleta".to_string(),
        0 => "Todo en su sitio".to_string(),
        1 => "Hay una cosa que mirar".to_string(),
        n => format!("Hay {n} cosas que mirar"),
    };
    format!(
        "<!doctype html><html lang=es><meta charset=utf-8><meta name=viewport content='width=device-width'><meta http-equiv=Content-Security-Policy content=\"default-src 'none'; style-src 'unsafe-inline'\"><title>Informe de Enchufa</title><style>:root{{color-scheme:light dark}}body{{margin:0 auto;padding:32px 20px 64px;max-width:760px;font:17px/1.55 system-ui,sans-serif;background:light-dark(#fff,#171918);color:light-dark(#1d1f1e,#f0f3f1)}}h1{{font-size:34px;line-height:1.15}}h2{{font-size:24px;margin:40px 0 0}}h3{{font-size:18px;margin:0}}p{{margin:4px 0}}.m,li{{color:light-dark(#59605c,#aab2ad);font-size:15px}}article{{border-top:1px solid light-dark(#d5dad7,#383e3a);padding:16px 0;margin-top:12px;overflow-wrap:anywhere}}</style><h1>{titulo}</h1><p>He revisado {} dispositivos y los registros de los últimos {dias} días. No he cambiado nada.</p>{c}<section><h2>Qué he leído</h2><ul>{fuentes}</ul></section></html>",
        e.dispositivos.len()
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
