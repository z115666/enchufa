//! Programas de fabricante que Enchufa conoce y sabe actualizar desde la web oficial.
use crate::{
    modelo::{Equipo, Programa},
    tr,
};
use serde_json::{json, Value};

pub struct Conocido {
    pub clave: &'static str,
    pub nombre: &'static str,
    /// Titular exacto del certificado con el que el fabricante firma.
    pub firmante: &'static str,
    pub dominio: &'static str,
    pub web: &'static str,
    /// Comienzos de nombre de los ficheros que ofrece esa web.
    pub ficheros: &'static [&'static str],
    /// Primera versión sin fallos graves conocidos.
    pub segura: &'static str,
    pub aviso: fn() -> String,
}

pub const CONOCIDOS: &[Conocido] = &[Conocido {
    clave: "gcc",
    nombre: "GIGABYTE Control Center",
    firmante: "GIGA-BYTE TECHNOLOGY CO., LTD.",
    dominio: "gigabyte.com",
    web: "https://www.gigabyte.com/Support/Utility",
    ficheros: &["gcc_", "gigabyte control center"],
    segura: "26.08.28.01",
    aviso: || tr!("Hasta la versión 26.03.31.01 incluye dos drivers con un fallo grave: un programa sin permisos puede tomar el control del equipo."),
}];

pub fn conocido(clave: &str) -> Option<&'static Conocido> {
    CONOCIDOS.iter().find(|c| c.clave == clave)
}

/// `26.08.28.01` a números comparables. `None` si no es una versión.
pub fn numeros(v: &str) -> Option<Vec<u64>> {
    let n: Option<Vec<u64>> = v.trim().split('.').map(|x| x.parse().ok()).collect();
    n.filter(|n| n.len() > 1)
}

pub fn anterior(a: &str, b: &str) -> Option<bool> {
    let (mut a, mut b) = (numeros(a)?, numeros(b)?);
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    Some(a < b)
}

/// El programa instalado, si está. El instalador completo se registra aparte, así que gana la versión más alta.
pub fn instalado<'a>(c: &Conocido, e: &'a Equipo) -> Option<&'a Programa> {
    e.programas
        .iter()
        .filter(|p| p.nombre.to_lowercase().contains(&c.nombre.to_lowercase()) || p.nombre.eq_ignore_ascii_case(c.clave))
        .max_by_key(|p| numeros(&p.version))
}

/// Verdadero si la dirección es del dominio oficial o de uno de sus subdominios, y va cifrada.
pub fn es_oficial(direccion: &str, dominio: &str) -> bool {
    let Some(resto) = direccion.strip_prefix("https://") else { return false };
    let equipo = resto.split(['/', '?', '#', '\\']).next().unwrap_or_default().to_ascii_lowercase();
    !equipo.contains(['@', ':']) && (equipo == dominio || equipo.strip_suffix(dominio).is_some_and(|s| s.ends_with('.')))
}

pub fn a_vista(e: &Equipo) -> Vec<Value> {
    CONOCIDOS
        .iter()
        .filter_map(|c| {
            let p = instalado(c, e)?;
            Some(json!({ "clave": c.clave, "nombre": c.nombre, "version": p.version, "segura": c.segura, "web": c.dominio, "aviso": (c.aviso)(), "vulnerable": anterior(&p.version, c.segura) }))
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn compara_versiones() {
        assert_eq!(anterior("26.03.31.01", "26.08.28.01"), Some(true));
        assert_eq!(anterior("26.12.14.1", "26.08.28.01"), Some(false));
        assert_eq!(anterior("26.8.28.1", "26.08.28.01"), Some(false));
        assert_eq!(anterior("B26", "26.08.28.01"), None);
    }
    #[test]
    fn solo_el_dominio_oficial() {
        for si in ["https://download.gigabyte.com/a.zip?v=1", "https://gigabyte.com"] {
            assert!(es_oficial(si, "gigabyte.com"), "{si}");
        }
        for no in [
            "http://gigabyte.com/a",
            "https://malogigabyte.com/a",
            "https://gigabyte.com.malo.es/a",
            "https://malo.es/gigabyte.com",
            "https://gigabyte.com@malo.es/",
            "https://malo.es\\.gigabyte.com",
            "",
        ] {
            assert!(!es_oficial(no, "gigabyte.com"), "{no}");
        }
    }
    #[test]
    fn encuentra_el_instalado() {
        let p = |n: &str, v: &str| Programa { nombre: n.into(), version: v.into() };
        let e = Equipo {
            programas: vec![p("GBT_VGA", "99.1"), p("GIGABYTE Control Center", "26.03.31.01"), p("GCC", "25.1.1.1")],
            ..Default::default()
        };
        assert_eq!(a_vista(&e)[0]["version"], "26.03.31.01");
        assert_eq!(a_vista(&e)[0]["vulnerable"], true);
        assert!(a_vista(&Equipo::default()).is_empty());
    }
}
