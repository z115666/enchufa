//! Relaciona lo que ofrece Windows Update con lo que hay instalado.
use crate::modelo::{Dispositivo, Novedad};
use serde_json::{json, Value};

/// Clases que Enchufa no instala: si algo sale mal, el equipo puede no arrancar.
const EXCLUIDAS: &[&str] = &["Firmware", "SCSIAdapter", "HDC", "DiskDrive", "Volume"];

pub(crate) fn excluida(clase: &str) -> bool {
    EXCLUIDAS.iter().any(|c| c.eq_ignore_ascii_case(clase))
}

/// Una extensión retoca un driver, pero no cambia su versión: no habría forma de comprobar el cambio.
pub fn instalable(n: &Novedad) -> bool {
    !n.id.is_empty() && !excluida(&n.clase) && !n.clase.eq_ignore_ascii_case("Extension")
}

/// Los títulos acaban en la versión: `MediaTek, Inc. - Net - 5.7.0.5275`.
fn version(titulo: &str) -> &str {
    // O entre paréntesis: `SteelSeries ApS SoftwareComponent Driver Update (1.3.3.0)`.
    let v = titulo.rsplit([' ', '(']).next().unwrap_or_default().trim_end_matches(')');
    if v.contains('.') && v.chars().all(|c| c.is_ascii_digit() || c == '.') {
        v
    } else {
        ""
    }
}

fn numeros(v: &str) -> Vec<u64> {
    v.split('.').filter_map(|n| n.parse().ok()).collect()
}

/// Dispositivo al que corresponde lo que ofrece Windows Update.
pub fn buscar<'a>(n: &Novedad, ds: &'a [Dispositivo]) -> Option<&'a Dispositivo> {
    let hw = n.hardware.to_ascii_uppercase();
    let encaja = |d: &&Dispositivo| {
        // Tras el identificador del modelo solo puede venir otro campo o el número de serie.
        !hw.is_empty() && d.id.to_ascii_uppercase().strip_prefix(&hw).is_some_and(|r| r.is_empty() || r.starts_with(['&', '\\']))
    };
    ds.iter().find(encaja).or_else(|| ds.iter().find(|d| !n.modelo.is_empty() && d.nombre.eq_ignore_ascii_case(&n.modelo)))
}

pub fn a_vista(ns: &[Novedad], ds: &[Dispositivo]) -> Vec<Value> {
    ns.iter()
        .map(|n| {
            let (d, nueva) = (buscar(n, ds), version(&n.titulo));
            // Windows Update elige por afinidad con el modelo, y a veces ofrece algo más antiguo.
            // Los componentes no traen un identificador comparable: vale el mismo fabricante con la misma versión.
            let repetida = d.is_none() && !nueva.is_empty() && ds.iter().any(|d| d.version == nueva && d.proveedor.eq_ignore_ascii_case(&n.proveedor));
            let antigua = repetida || d.is_some_and(|d| !nueva.is_empty() && !d.version.is_empty() && d.proveedor.eq_ignore_ascii_case(&n.proveedor) && numeros(nueva) <= numeros(&d.version));
            json!({
                "id": n.id,
                "bytes": n.bytes,
                "instalable": instalable(n) && d.is_some() && !antigua,
                "titulo": n.titulo,
                "nombre": d.map_or(if n.modelo.is_empty() { &n.titulo } else { &n.modelo }, |d| &d.nombre),
                "dispositivo": d.map(|d| &d.id),
                "actual": d.map(|d| &d.version),
                "nueva": nueva,
                "proveedor": n.proveedor,
                "fecha": n.fecha,
                "excluida": excluida(&n.clase),
                "antigua": antigua,
            })
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn n(titulo: &str, hardware: &str, clase: &str) -> Novedad {
        Novedad {
            titulo: titulo.into(),
            hardware: hardware.into(),
            clase: clase.into(),
            proveedor: "Realtek".into(),
            ..Default::default()
        }
    }
    fn red() -> Vec<Dispositivo> {
        vec![Dispositivo {
            id: "PCI\\VEN_10EC&DEV_8125&SUBSYS_E0001458&REV_0C\\4&1".into(),
            nombre: "Red".into(),
            version: "1125.29.50.202".into(),
            proveedor: "Realtek".into(),
            ..Default::default()
        }]
    }
    #[test]
    fn encuentra_el_dispositivo_y_la_version() {
        let v = a_vista(&[n("Realtek - Net - 1125.30.1.1", "pci\\ven_10ec&dev_8125", "Net")], &red());
        assert_eq!(
            (v[0]["nombre"].as_str(), v[0]["nueva"].as_str(), v[0]["antigua"].as_bool()),
            (Some("Red"), Some("1125.30.1.1"), Some(false))
        );
    }
    #[test]
    fn no_confunde_modelos_parecidos() {
        assert!(a_vista(&[n("x", "pci\\ven_10ec&dev_812", "Net")], &red())[0]["dispositivo"].is_null());
        assert!(a_vista(&[n("x", "", "Net")], &red())[0]["dispositivo"].is_null());
    }
    #[test]
    fn avisa_de_lo_antiguo_y_de_lo_que_no_toca() {
        let v = a_vista(
            &[n("Realtek - Net - 1125.4.0.0", "pci\\ven_10ec&dev_8125", "Net"), n("Dell - Firmware - 1.2.3", "", "Firmware")],
            &red(),
        );
        assert_eq!((v[0]["antigua"].as_bool(), v[1]["excluida"].as_bool()), (Some(true), Some(true)));
    }
    #[test]
    fn no_ofrece_la_version_que_ya_tienes() {
        let caso = |v: &str| a_vista(&[n(&format!("Realtek SoftwareComponent Driver Update ({v})"), "swc\\x", "OtherHardware")], &red())[0]["antigua"].as_bool();
        assert_eq!((caso("1125.29.50.202"), caso("1125.30.0.0")), (Some(true), Some(false)));
    }
    #[test]
    fn solo_instala_lo_que_luego_puede_comprobar() {
        let caso = |id: &str, hw: &str, clase: &str| {
            let n = Novedad {
                id: id.into(),
                ..n("Realtek - Net - 1126.0.0.0", hw, clase)
            };
            a_vista(&[n], &red())[0]["instalable"] == true
        };
        let hw = "pci\\ven_10ec&dev_8125";
        assert!(caso("x", hw, "Net"));
        assert!(!caso("", hw, "Net") && !caso("x", "usb\\otro", "Net") && !caso("x", hw, "Extension") && !caso("x", hw, "Firmware"));
    }
}
