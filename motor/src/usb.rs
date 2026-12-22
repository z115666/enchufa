//! Árbol de aparatos USB tal como están enchufados.
use crate::modelo::Dispositivo;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct Aparato {
    pub id: String,
    pub nombre: String,
    pub clase: String,
    /// Concentrador del que cuelga. `None` si va directo al PC.
    pub padre: Option<String>,
    pub concentrador: bool,
    pub problema: Option<u32>,
    /// Partes de un aparato múltiple: un fallo en una de ellas es un fallo del aparato.
    pub funciones: Vec<String>,
}

/// Un aparato es lo que se enchufa: ni el concentrador interno ni cada función de un aparato múltiple.
fn es_aparato(id: &str) -> bool {
    id.starts_with("USB\\") && !id.starts_with("USB\\ROOT_HUB") && !id.contains("&MI_")
}

/// Clases cuyo nombre dice qué es el aparato, de más a menos informativa.
const CLASES: &[&str] = &[
    "CAMERA",
    "IMAGE",
    "PRINTER",
    "DISKDRIVE",
    "NET",
    "BLUETOOTH",
    "MEDIA",
    "AUDIOENDPOINT",
    "SMARTCARDREADER",
    "KEYBOARD",
    "MOUSE",
];

pub fn arbol(dispositivos: &[Dispositivo]) -> Vec<Aparato> {
    let clave = |s: &str| s.to_ascii_uppercase();
    let mut hijos: HashMap<String, Vec<&Dispositivo>> = HashMap::new();
    for d in dispositivos {
        hijos.entry(clave(&d.padre)).or_default().push(d);
    }
    let aparatos: HashMap<String, &Dispositivo> = dispositivos.iter().map(|d| (clave(&d.id), d)).filter(|(k, _)| es_aparato(k)).collect();
    let mut v: Vec<Aparato> = dispositivos
        .iter()
        .filter(|d| es_aparato(&clave(&d.id)))
        .map(|d| {
            let k = clave(&d.id);
            let minusculas = d.nombre.to_lowercase();
            let concentrador = hijos.get(&k).is_some_and(|h| h.iter().any(|x| es_aparato(&clave(&x.id))))
                || (d.clase.eq_ignore_ascii_case("USB") && (minusculas.contains("hub") || minusculas.contains("concentrador")));
            let funciones: Vec<_> = hijos.get(&k).into_iter().flatten().filter(|h| clave(&h.id).contains("&MI_")).collect();
            let cara = if concentrador { d } else { mas_reconocible(d, &hijos) };
            Aparato {
                nombre: cara.nombre.clone(),
                id: d.id.clone(),
                clase: cara.clase.clone(),
                padre: aparatos.get(&clave(&d.padre)).map(|p| p.id.clone()),
                concentrador,
                problema: funciones.iter().fold(d.problema, |p, f| p.or(f.problema)),
                funciones: funciones.iter().map(|f| f.id.clone()).collect(),
            }
        })
        .collect();
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v
}

/// «Dispositivo compuesto USB» no dice nada: se usa el nombre de la función más reconocible.
fn mas_reconocible<'a>(d: &'a Dispositivo, hijos: &HashMap<String, Vec<&'a Dispositivo>>) -> &'a Dispositivo {
    // Una radio Bluetooth ya se llama como es; sus hijos son servicios y aparatos emparejados.
    if d.clase.eq_ignore_ascii_case("BLUETOOTH") {
        return d;
    }
    let rango = |x: &Dispositivo| CLASES.iter().position(|c| x.clase.eq_ignore_ascii_case(c));
    let (mut mejor, mut cola, mut vistos) = (rango(d).map(|r| (r, d)), vec![d], 0);
    while let Some(x) = cola.pop() {
        vistos += 1;
        if vistos > 200 {
            break; // Un árbol real no llega; corta un ciclo si los datos vinieran mal.
        }
        for h in hijos.get(&x.id.to_ascii_uppercase()).into_iter().flatten() {
            if let Some(r) = rango(h) {
                if mejor.is_none_or(|(m, _)| r < m) {
                    mejor = Some((r, h));
                }
            }
            cola.push(h);
        }
    }
    mejor.map_or(d, |(_, x)| x)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn d(id: &str, padre: &str, clase: &str, nombre: &str) -> Dispositivo {
        Dispositivo {
            id: id.into(),
            padre: padre.into(),
            clase: clase.into(),
            nombre: nombre.into(),
            ..Default::default()
        }
    }
    #[test]
    fn cuelga_cada_cosa_de_su_sitio() {
        let v = arbol(&[
            d("USB\\ROOT_HUB30\\1", "PCI\\X", "USB", "Concentrador raíz"),
            d("USB\\VID_1\\H", "USB\\ROOT_HUB30\\1", "USB", "Generic USB Hub"),
            d("USB\\VID_2\\C", "usb\\vid_1\\h", "USB", "Dispositivo compuesto USB"),
            d("USB\\VID_2&MI_00\\6", "USB\\VID_2\\C", "Camera", "Cámara HD"),
            d("USB\\VID_2&MI_02\\6", "USB\\VID_2\\C", "MEDIA", "Micrófono"),
            d("USB\\VID_3\\R", "USB\\ROOT_HUB30\\1", "HIDClass", "Dispositivo de entrada USB"),
            d("HID\\VID_3\\1", "USB\\VID_3\\R", "Mouse", "Ratón"),
        ]);
        assert_eq!(v.iter().map(|a| a.nombre.as_str()).collect::<Vec<_>>(), ["Generic USB Hub", "Cámara HD", "Ratón"]);
        assert_eq!(v[1].clase, "Camera");
        assert!(v[0].concentrador && !v[1].concentrador);
        assert_eq!(v[1].padre.as_deref(), Some("USB\\VID_1\\H"));
        assert_eq!(v[0].padre, None);
    }
    #[test]
    fn un_ciclo_no_lo_cuelga() {
        assert_eq!(arbol(&[d("USB\\A", "USB\\B", "USB", "a"), d("USB\\B", "USB\\A", "USB", "b")]).len(), 2);
    }
    #[test]
    fn el_fallo_de_una_funcion_es_del_aparato() {
        let mut bt = d("USB\\VID_1&MI_00\\6", "USB\\VID_1\\C", "Bluetooth", "Radio");
        bt.problema = Some(31);
        let v = arbol(&[d("USB\\VID_1\\C", "PCI", "USB", "Dispositivo compuesto USB"), bt]);
        assert_eq!((v[0].problema, v[0].funciones.len()), (Some(31), 1));
    }
    #[test]
    fn una_radio_bluetooth_conserva_su_nombre() {
        let v = arbol(&[d("USB\\VID_1\\C", "PCI", "Bluetooth", "Radio"), d("BTH\\PAN", "USB\\VID_1\\C", "Net", "Red personal")]);
        assert_eq!(v[0].nombre, "Radio");
    }
}
