//! Compara lo instalado con los fallos de seguridad publicados. Todo ocurre en el equipo.
//! Ante la duda dice que no lo sabe: un falso «al día» es el peor error posible.
use crate::{
    fecha,
    modelo::{Dispositivo, Equipo},
    programas::{self, anterior},
    tr,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::BTreeSet, sync::LazyLock};

#[derive(Deserialize)]
struct Lista {
    fecha: String,
    productos: Vec<Producto>,
}
#[derive(Deserialize)]
struct Producto {
    clave: String,
    avisos: Vec<Aviso>,
}
#[derive(Deserialize)]
struct Aviso {
    nombre: String,
    fecha: String,
    ramas: Vec<Rama>,
}
#[derive(Deserialize)]
struct Rama {
    rama: Option<u64>,
    corregida: String,
    fallos: Vec<Fallo>,
}
#[derive(Deserialize)]
struct Fallo {
    id: String,
    nota: Option<f64>,
    /// Última versión afectada, si no son todas las anteriores a la corregida.
    hasta: Option<String>,
    ataques: bool,
}

static LISTA: LazyLock<Lista> = LazyLock::new(|| serde_json::from_str(include_str!("../avisos/avisos.json")).expect("la lista de avisos se comprueba en las pruebas"));

/// `32.0.16.2147` es como Windows llama al 621.47 de NVIDIA.
pub fn version_nvidia(v: &str) -> Option<String> {
    let n = programas::numeros(v)?;
    let [_, _, c, d] = n[..] else { return None };
    (d < 10_000).then(|| format!("{}{:02}.{:02}", c % 10, d / 100, d % 100)).filter(|v| v.len() == 6)
}

/// Lo que hay instalado de un producto de la lista.
struct Instalado<'a> {
    clave: &'static str,
    nombre: &'a str,
    /// `None` si no se entiende.
    version: Option<String>,
    cruda: &'a str,
    /// Fecha del driver. Los programas no la tienen.
    fecha: Option<i64>,
}

fn es_geforce(d: &Dispositivo) -> bool {
    d.clase.eq_ignore_ascii_case("Display") && d.proveedor.to_ascii_uppercase().starts_with("NVIDIA") && d.nombre.contains("GeForce")
}

fn instalados(e: &Equipo) -> Vec<Instalado<'_>> {
    let mut v: Vec<Instalado> = Vec::new();
    for d in e.dispositivos.iter().filter(|d| es_geforce(d) && !d.version.is_empty()) {
        if !v.iter().any(|x| x.nombre == d.nombre && x.cruda == d.version) {
            v.push(Instalado {
                clave: "geforce",
                nombre: &d.nombre,
                version: version_nvidia(&d.version),
                cruda: &d.version,
                fecha: d.fecha_driver,
            });
        }
    }
    let legible = |v: &str| programas::numeros(v).map(|_| v.to_string());
    if let Some((c, p)) = programas::CONOCIDOS.iter().find_map(|c| Some((c, programas::instalado(c, e)?))) {
        v.push(Instalado {
            clave: c.clave,
            nombre: c.nombre,
            version: legible(&p.version),
            cruda: &p.version,
            fecha: None,
        });
    }
    if let Some(p) = programas::modulo_instalado(&programas::CONOCIDOS[0], "MBStorage", e) {
        v.push(Instalado {
            clave: "gccalmacen",
            nombre: "GIGABYTE Storage Library",
            version: legible(&p.version),
            cruda: &p.version,
            fecha: None,
        });
    }
    // APP Center es el antecesor de Control Center. Escribe su versión como B19.0227.1.
    if let Some(p) = e.programas.iter().find(|p| p.nombre.eq_ignore_ascii_case("APP Center")) {
        v.push(Instalado {
            clave: "appcenter",
            nombre: "GIGABYTE APP Center",
            version: legible(p.version.trim_start_matches(['B', 'b'])),
            cruda: &p.version,
            fecha: None,
        });
    }
    v
}

enum Efecto<'a> {
    Corregido,
    Afecta(&'a Rama),
    NoSe,
}

/// Las versiones de NVIDIA van por ramas de cinco en cinco: la 621.47 es de la 620.
fn mirar<'a>(a: &'a Aviso, i: &Instalado, version: &str) -> Vec<Efecto<'a>> {
    let Some(mayor) = programas::numeros(version).map(|n| n[0]) else { return vec![Efecto::NoSe] };
    let rama = mayor - mayor % 5;
    let mias: Vec<&Rama> = a.ramas.iter().filter(|r| r.rama.is_none_or(|n| n == rama)).collect();
    if !mias.is_empty() {
        return mias
            .into_iter()
            .map(|r| match anterior(version, &r.corregida) {
                Some(true) => Efecto::Afecta(r),
                Some(false) => Efecto::Corregido,
                None => Efecto::NoSe,
            })
            .collect();
    }
    // El aviso no habla de esta rama. Un driver posterior al aviso ya lo tuvo en cuenta. Uno anterior de
    // una rama más vieja está afectado: el fabricante pide pasar a la última.
    let ultima = a.ramas.iter().max_by_key(|r| (r.rama, programas::numeros(&r.corregida)));
    match (i.fecha, fecha::leer(&format!("{}T00:00:00Z", a.fecha)), ultima) {
        (Some(d), Some(f), _) if d >= f => vec![Efecto::Corregido],
        (Some(_), Some(_), Some(u)) if u.rama.is_some_and(|n| rama < n) => a.ramas.iter().filter(|r| r.rama == u.rama).map(Efecto::Afecta).collect(),
        _ => vec![Efecto::NoSe],
    }
}

fn que_permite(clave: &str) -> String {
    match clave {
        "geforce" => tr!("Un programa ya instalado puede ganar permisos, leer datos ajenos o colgar el equipo."),
        "appcenter" => tr!("Es un programa antiguo de Gigabyte. Un programa cualquiera puede usar su driver para tomar el control del equipo."),
        _ => tr!("Un programa sin permisos puede tomar el control del equipo."),
    }
}

fn que_hacer(clave: &str, corregida: &str) -> String {
    match clave {
        "geforce" => tr!("Instala la {0} o una posterior desde nvidia.com o desde NVIDIA App.", corregida),
        "appcenter" => tr!("Quítalo desde Aplicaciones de Windows. Lo sustituye GIGABYTE Control Center."),
        "gccalmacen" => tr!("Se actualiza con el paquete completo de GIGABYTE Control Center, a la {0} o a una posterior.", corregida),
        _ => tr!("Actualízalo a la {0} o a una posterior.", corregida),
    }
}

fn evaluar(p: &Producto, i: &Instalado) -> Value {
    let base = |grupo: &str| json!({ "clave": i.clave, "nombre": i.nombre, "version": i.version.as_deref().unwrap_or(i.cruda), "grupo": grupo });
    let Some(version) = i.version.as_deref() else { return base("sindatos") };
    let (mut fallos, mut corregida, mut avisos, mut duda): (Vec<&Fallo>, Option<&str>, Vec<&str>, bool) = (vec![], None, vec![], false);
    for a in &p.avisos {
        for x in mirar(a, i, version) {
            match x {
                Efecto::Corregido => {}
                Efecto::NoSe => duda = true,
                Efecto::Afecta(r) => {
                    let mios: Vec<&Fallo> = r.fallos.iter().filter(|f| f.hasta.as_deref().is_none_or(|h| anterior(h, version) == Some(false))).collect();
                    if mios.is_empty() {
                        continue;
                    }
                    fallos.extend(mios);
                    if corregida.is_none_or(|c| anterior(c, &r.corregida) == Some(true)) {
                        corregida = Some(&r.corregida);
                    }
                    if !avisos.contains(&a.nombre.as_str()) {
                        avisos.push(&a.nombre);
                    }
                }
            }
        }
    }
    if fallos.is_empty() {
        if duda {
            return base("sindatos");
        }
        let mut v = base("aldia");
        let ultimo = p.avisos.iter().max_by_key(|a| &a.fecha);
        v["aviso"] = json!(ultimo.map(|a| &a.nombre));
        v["avisoFecha"] = json!(ultimo.and_then(|a| fecha::leer(&format!("{}T12:00:00Z", a.fecha))));
        return v;
    }
    let ataques = fallos.iter().any(|f| f.ataques);
    // Primero los que se usan en ataques, después por nota.
    fallos.sort_by(|a, b| b.ataques.cmp(&a.ataques).then(b.nota.unwrap_or(0.0).total_cmp(&a.nota.unwrap_or(0.0))).then(b.id.cmp(&a.id)));
    let unicos: BTreeSet<&str> = fallos.iter().map(|f| f.id.as_str()).collect();
    let mut v = base(if ataques { "primero" } else { "despues" });
    v["nota"] = json!(fallos.iter().filter(|f| f.ataques == ataques).filter_map(|f| f.nota).reduce(f64::max));
    v["ataques"] = json!(ataques);
    v["fallos"] = json!(fallos.iter().take(3).map(|f| &f.id).collect::<Vec<_>>());
    v["total"] = json!(unicos.len());
    v["avisos"] = json!(avisos);
    v["corregida"] = json!(corregida);
    v["permite"] = json!(que_permite(i.clave));
    v["que_hacer"] = json!(que_hacer(i.clave, corregida.unwrap_or_default()));
    v
}

/// Cuadro de seguridad: lo que se ha podido comparar, por orden de prioridad, y los nombres de lo que no.
pub fn a_vista(e: &Equipo) -> Value {
    let mut lista: Vec<Value> = instalados(e)
        .iter()
        .filter_map(|i| LISTA.productos.iter().find(|p| p.clave == i.clave).map(|p| evaluar(p, i)))
        .collect();
    let orden = |v: &Value| match v["grupo"].as_str() {
        Some("primero") => 0,
        Some("despues") => 1,
        Some("aldia") => 2,
        _ => 3,
    };
    lista.sort_by(|a, b| orden(a).cmp(&orden(b)).then(b["nota"].as_f64().unwrap_or(0.0).total_cmp(&a["nota"].as_f64().unwrap_or(0.0))));
    let mut sin: BTreeSet<String> = lista.iter().filter(|v| orden(v) == 3).filter_map(|v| v["nombre"].as_str().map(Into::into)).collect();
    lista.retain(|v| orden(v) < 3);
    sin.extend(
        e.dispositivos
            .iter()
            .filter(|d| d.inf.to_ascii_lowercase().starts_with("oem") && !d.version.is_empty() && !es_geforce(d))
            .map(|d| d.nombre.clone()),
    );
    json!({ "fecha": fecha::leer(&format!("{}T12:00:00Z", LISTA.fecha)), "lista": lista, "sin": sin })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo::Programa;

    fn gf(version: &str, fecha: Option<&str>) -> Equipo {
        Equipo {
            dispositivos: vec![Dispositivo {
                nombre: "NVIDIA GeForce RTX 5080".into(),
                clase: "Display".into(),
                proveedor: "NVIDIA".into(),
                inf: "oem1.inf".into(),
                version: version.into(),
                fecha_driver: fecha.map(|f| fecha::leer(&format!("{f}T00:00:00Z")).expect("fecha")),
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    fn prog(n: &str, v: &str) -> Equipo {
        Equipo {
            programas: vec![Programa { nombre: n.into(), version: v.into() }],
            ..Default::default()
        }
    }
    fn uno(e: &Equipo) -> Value {
        a_vista(e)["lista"][0].clone()
    }

    #[test]
    fn la_lista_es_valida_y_no_miente() {
        assert!(fecha::leer(&format!("{}T00:00:00Z", LISTA.fecha)).is_some());
        for a in LISTA.productos.iter().flat_map(|p| &p.avisos) {
            assert!(fecha::leer(&format!("{}T00:00:00Z", a.fecha)).is_some() && !a.ramas.is_empty(), "{}", a.nombre);
            for r in &a.ramas {
                assert!(programas::numeros(&r.corregida).is_some() && !r.fallos.is_empty(), "{}", a.nombre);
                assert!(r.fallos.iter().all(|f| f.nota.is_none_or(|n| (0.0..=10.0).contains(&n))));
            }
        }
        // El suelo que exige el instalador y lo que dice la lista tienen que coincidir.
        for c in programas::CONOCIDOS {
            let p = LISTA.productos.iter().find(|p| p.clave == c.clave).expect("producto");
            for r in p.avisos.iter().flat_map(|a| &a.ramas) {
                assert_eq!(anterior(c.segura, &r.corregida), Some(false), "{}", c.clave);
            }
        }
    }
    #[test]
    fn traduce_la_version_de_nvidia() {
        assert_eq!(version_nvidia("32.0.16.2147").as_deref(), Some("621.47"));
        assert_eq!(version_nvidia("32.0.15.9159").as_deref(), Some("591.59"));
        assert_eq!(version_nvidia("31.0.15.0507").as_deref(), Some("505.07"));
        for mal in ["", "1.2", "32.0.16.x", "32.0.16.21470"] {
            assert_eq!(version_nvidia(mal), None, "{mal}");
        }
    }
    #[test]
    fn nvidia_por_ramas() {
        // Rama corregida.
        assert_eq!(uno(&gf("32.0.16.1688", Some("2026-10-10")))["grupo"], "aldia");
        // Rama posterior al aviso, con driver posterior.
        assert_eq!(uno(&gf("32.0.16.2147", Some("2026-11-28")))["grupo"], "aldia");
        // Rama con dos filas: a la 610.70 solo le faltan tres fallos.
        let v = uno(&gf("32.0.16.1070", Some("2026-09-20")));
        assert_eq!((v["grupo"].as_str(), v["total"].as_u64(), v["corregida"].as_str()), (Some("despues"), Some(3), Some("610.88")));
        let v = uno(&gf("32.0.16.1047", Some("2026-08-20")));
        assert_eq!((v["total"].as_u64(), v["nota"].as_f64()), (Some(68), Some(7.8)));
        // Rama vieja que el aviso ya no nombra: hay que pasar a la última.
        let v = uno(&gf("32.0.15.9159", Some("2025-12-10")));
        assert_eq!((v["grupo"].as_str(), v["corregida"].as_str()), (Some("despues"), Some("616.56")));
        // Rama antigua mantenida: la 582.78 lo corrige todo, también avisos que no la nombran.
        assert_eq!(uno(&gf("32.0.15.8278", Some("2026-09-30")))["grupo"], "aldia");
    }
    #[test]
    fn si_no_esta_claro_lo_dice() {
        for e in [
            gf("32.0.16.2147", None),
            gf("32.0.16.2147", Some("2026-09-01")),
            gf("raro", Some("2026-12-01")),
            prog("GIGABYTE Control Center", "nueva"),
        ] {
            let v = a_vista(&e);
            assert_eq!((v["lista"].as_array().map(Vec::len), v["sin"].as_array().map(Vec::len)), (Some(0), Some(1)), "{v}");
        }
    }
    #[test]
    fn lo_que_se_usa_en_ataques_va_primero() {
        let mut e = prog("GIGABYTE Control Center", "26.03.31.01");
        e.programas.push(Programa {
            nombre: "APP Center".into(),
            version: "1.05.21".into(),
        });
        let v = a_vista(&e);
        let l = v["lista"].as_array().expect("lista");
        assert_eq!((l[0]["clave"].as_str(), l[0]["grupo"].as_str(), l[0]["nota"].as_f64()), (Some("appcenter"), Some("primero"), Some(7.8)));
        assert_eq!((l[1]["clave"].as_str(), l[1]["grupo"].as_str(), l[1]["nota"].as_f64()), (Some("gcc"), Some("despues"), Some(8.8)));
        // El fallo de los ataques acaba en la 1.05.21: más tarde solo queda el otro, que no tiene nota.
        let v = uno(&prog("APP Center", "B18.1101.1"));
        assert_eq!((v["grupo"].as_str(), v["nota"].as_f64(), v["total"].as_u64()), (Some("despues"), None, Some(1)));
    }
    #[test]
    fn mira_el_modulo_de_almacenamiento() {
        let v = uno(&prog("GIGABYTE Storage Library", "26.02.10.01"));
        assert_eq!((v["fallos"][0].as_str(), v["corregida"].as_str()), (Some("CVE-2026-9492"), Some("26.06.03.01")));
        assert_eq!(uno(&prog("GIGABYTE Storage Library", "26.12.02.01"))["grupo"], "aldia");
    }
    #[test]
    fn un_equipo_al_dia() {
        let mut e = gf("32.0.16.2147", Some("2026-11-28"));
        e.programas.push(Programa {
            nombre: "GIGABYTE Control Center".into(),
            version: "26.11.17.01".into(),
        });
        assert!(a_vista(&e)["lista"].as_array().is_some_and(|l| l.len() == 2 && l.iter().all(|x| x["grupo"] == "aldia")));
    }
}
