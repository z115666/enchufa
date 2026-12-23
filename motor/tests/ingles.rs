//! En proceso aparte: el idioma es global y aquí se cambia.
use enchufa_motor::{
    informe,
    modelo::{Dispositivo, Equipo, Evento, Programa},
    reglas, textos,
};

fn espanol(t: &str) -> bool {
    t.contains(['á', 'é', 'í', 'ó', 'ú', 'ñ', '¿', '«']) || [" el ", " los ", " que ", " del ", " una "].iter().any(|p| t.contains(p))
}

#[test]
fn todo_sale_en_ingles() {
    textos::fijar("fr");
    assert_eq!(textos::codigo(), "en");
    let d = |id: &str, clase: &str, problema| Dispositivo {
        id: id.into(),
        nombre: "Device X".into(),
        clase: clase.into(),
        problema,
        ..Default::default()
    };
    let ev = |proveedor: &str, id, momento, datos: &[(&str, &str)]| Evento {
        proveedor: proveedor.into(),
        id,
        momento,
        datos: datos.iter().map(|(a, b)| ((*a).into(), (*b).into())).collect(),
        ..Default::default()
    };
    let mut e = Equipo {
        programas: vec![Programa {
            nombre: "GIGABYTE Control Center".into(),
            version: "25.1.1.1".into(),
        }],
        ..Default::default()
    };
    for (i, c) in [10, 14, 28, 43, 39, 52, 12, 99].into_iter().enumerate() {
        e.dispositivos.push(d(&format!("USB\\{i}"), "USB", Some(c)));
    }
    for i in 0..4 {
        e.eventos.push(ev("disk", 153, 1_800_000_000 + i, &[("", "\\Device\\Harddisk3\\DR3")]));
        e.eventos.push(ev("Microsoft-Windows-Kernel-Power", 41, 1_800_000_100 + i, &[("BugcheckCode", "0")]));
        e.eventos.push(ev("Microsoft-Windows-Kernel-PnP", 411, 1_800_000_000 + i, &[("DeviceInstanceId", "USB\\GONE")]));
        e.eventos.push(ev("Display", 4101, 1_799_000_000 + i * 100, &[]));
        e.eventos.push(ev("Microsoft-Windows-WindowsUpdateClient", 20, 1_800_000_000 + i, &[]));
    }
    let h = reglas::diagnosticar(&e);
    assert!(h.len() >= 13, "{}", h.len());
    for x in &h {
        for t in [&x.titulo, &x.explicacion, &x.que_hacer] {
            assert!(!espanol(t), "{t}");
        }
    }
    let web = informe::a_html(&e, &h, 30, false);
    assert!(web.contains("<html lang=en>") && web.contains("2027-01-15") && !espanol(&web), "{web}");
}
