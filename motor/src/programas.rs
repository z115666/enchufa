//! Programas de fabricante que Enchufa conoce y sabe actualizar desde la web oficial.
use crate::modelo::{Equipo, Modulo, Programa};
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
    /// Primera versión sin fallos graves conocidos: por debajo no se instala.
    pub segura: &'static str,
    /// Módulos que Windows enseña con otro nombre que el del paquete.
    pub alias: &'static [(&'static str, &'static str)],
}

pub const CONOCIDOS: &[Conocido] = &[Conocido {
    clave: "gcc",
    nombre: "GIGABYTE Control Center",
    firmante: "GIGA-BYTE TECHNOLOGY CO., LTD.",
    dominio: "gigabyte.com",
    web: "https://www.gigabyte.com/Support/Utility",
    ficheros: &["gcc_", "gigabyte control center"],
    segura: "26.08.28.01",
    alias: &[
        ("MBStorage", "GIGABYTE Storage Library"),
        ("MBEasyTune", "GIGABYTE Performance Library"),
        ("GBT_WiFiCompass", "GIGABYTE Wi-Fi Compass"),
    ],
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

/// La versión del programa principal dentro del paquete.
pub fn principal(c: &Conocido, trae: &[Programa]) -> Option<String> {
    trae.iter().find(|m| m.nombre.eq_ignore_ascii_case(c.nombre)).map(|m| m.version.clone())
}

/// El módulo instalado. Windows lo enseña como `GBT_VGA` o como `GBT_VGA 26.11.26.01`.
pub fn modulo_instalado<'a>(c: &Conocido, nombre: &str, e: &'a Equipo) -> Option<&'a Programa> {
    let visible = c.alias.iter().find(|a| a.0 == nombre).map_or(nombre, |a| a.1);
    let es = |n: &str| n.strip_prefix(visible).is_some_and(|r| r.is_empty() || r.strip_prefix(' ').is_some_and(|v| numeros(v).is_some()));
    e.programas.iter().filter(|p| es(&p.nombre)).max_by_key(|p| numeros(&p.version))
}

/// Compara lo que trae un paquete con lo que ya hay. Los módulos que no están no cuentan: dependen del equipo.
pub fn comparar(c: &Conocido, trae: &[Programa], e: &Equipo) -> Vec<Modulo> {
    let v = trae.iter().filter_map(|m| {
        let p = modulo_instalado(c, &m.nombre, e)?;
        Some(Modulo {
            nombre: m.nombre.clone(),
            antes: p.version.clone(),
            esperada: m.version.clone(),
        })
    });
    v.collect()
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
            Some(json!({ "clave": c.clave, "nombre": c.nombre, "version": p.version, "web": c.dominio }))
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
    fn compara_modulo_a_modulo() {
        let p = |n: &str, v: &str| Programa { nombre: n.into(), version: v.into() };
        let c = &CONOCIDOS[0];
        // Datos reales de una X870: el paquete 26.12.14.01 trae el programa 26.11.17.01.
        let trae = [
            p("GIGABYTE Control Center", "26.11.17.01"),
            p("MBStorage", "26.12.02.01"),
            p("GBT_VGA", "26.11.26.01"),
            p("GBT_Notebook", "26.08.28.01"),
        ];
        let e = Equipo {
            programas: vec![
                p("GIGABYTE Control Center 26.11.17.01", "26.11.17.01"),
                p("GIGABYTE Storage Library", "26.02.10.01"),
                p("GBT_VGA 26.11.26.01", "26.11.26.01"),
                p("GBT_VGA_Extra", "1.1"),
            ],
            ..Default::default()
        };
        assert_eq!(principal(c, &trae).as_deref(), Some("26.11.17.01"));
        let v: Vec<_> = comparar(c, &trae, &e).into_iter().map(|m| (m.nombre, anterior(&m.antes, &m.esperada))).collect();
        assert_eq!(v, [("GIGABYTE Control Center".into(), Some(false)), ("MBStorage".into(), Some(true)), ("GBT_VGA".into(), Some(false))]);
    }
    #[test]
    fn encuentra_el_instalado() {
        let p = |n: &str, v: &str| Programa { nombre: n.into(), version: v.into() };
        let e = Equipo {
            programas: vec![p("GBT_VGA", "99.1"), p("GIGABYTE Control Center", "26.03.31.01"), p("GCC", "25.1.1.1")],
            ..Default::default()
        };
        assert_eq!(a_vista(&e)[0]["version"], "26.03.31.01");
        assert!(a_vista(&Equipo::default()).is_empty());
    }
}
