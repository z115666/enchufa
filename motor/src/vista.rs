//! Datos para la ventana. No salen del equipo, así que van completos.
use crate::{
    informe,
    modelo::{Equipo, Hallazgo},
    operaciones, programas, seguridad, usb,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub fn a_vista(e: &Equipo, h: &[Hallazgo], dias: u32, ahora: i64) -> Value {
    // Un mismo paquete sirve a menudo a varios dispositivos: se cuenta una vez.
    let mut drivers: BTreeMap<(String, String), Value> = BTreeMap::new();
    for d in e.dispositivos.iter().filter(|d| !d.version.is_empty()) {
        let terceros = d.inf.to_ascii_lowercase().starts_with("oem");
        if terceros || d.problema.is_some() {
            drivers.entry((d.nombre.clone(), d.inf.clone())).or_insert_with(
                || json!({ "id": d.id, "nombre": d.nombre, "version": d.version, "proveedor": d.proveedor, "fecha": d.fecha_driver, "inf": d.inf, "clase": d.clase, "terceros": terceros }),
            );
        }
    }
    json!({
        "dias": dias,
        "ahora": ahora,
        "incompleto": informe::incompleto(e),
        "total": e.dispositivos.len(),
        "hallazgos": h,
        "drivers": drivers.into_values().collect::<Vec<_>>(),
        "usb": usb::arbol(&e.dispositivos),
        "programas": programas::a_vista(e),
        "seguridad": seguridad::a_vista(e),
        "operaciones": operaciones::a_vista(&e.operaciones),
        "fuentes": e.fuentes,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo::Dispositivo;
    #[test]
    fn agrupa_paquetes_y_deja_fuera_los_de_windows() {
        let d = |id: &str, inf: &str| Dispositivo {
            id: id.into(),
            nombre: "Audio".into(),
            version: "1".into(),
            inf: inf.into(),
            ..Default::default()
        };
        let e = Equipo {
            dispositivos: vec![d("A", "oem1.inf"), d("B", "oem1.inf"), d("C", "usbport.inf")],
            ..Default::default()
        };
        assert_eq!(a_vista(&e, &[], 30, 0)["drivers"].as_array().map(Vec::len), Some(1));
    }
}
