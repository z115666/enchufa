//! Genera un informe de ejemplo: `cargo run --example demo > demo.html`
use enchufa_motor::{evento, informe, modelo::*, reglas};
fn main() {
    let ev = |canal: &str, p: &str, id: u32, dia: u32, datos: &str| {
        evento::leer(
            canal,
            &format!("<Event><System><Provider Name='{p}'/><EventID>{id}</EventID><TimeCreated SystemTime='2026-12-{dia:02}T10:00:00Z'/></System><EventData>{datos}</EventData></Event>"),
        )
    };
    let gpu = r"PCI\VEN_10DE&amp;DEV_2C02\4&amp;ABC";
    let mut eventos = vec![ev(
        "c",
        "Microsoft-Windows-Kernel-PnP",
        400,
        12,
        &format!("<Data Name='DeviceInstanceId'>{gpu}</Data><Data Name='DriverVersion'>32.0.15.9140</Data><Data Name='DeviceUpdated'>true</Data>"),
    )];
    for d in 13..17 {
        eventos.push(ev("System", "Display", 4101, d, "<Data>nvlddmkm</Data>"));
        eventos.push(ev("System", "disk", 157, d, "<Data>4</Data>"));
        eventos.push(ev(
            "c",
            "Microsoft-Windows-Kernel-PnP",
            411,
            d,
            r"<Data Name='DeviceInstanceId'>USB\VID_046D&amp;PID_085E\SERIE1</Data>",
        ));
    }
    let d = |id: &str, n: &str, c: &str, p| Dispositivo {
        id: id.into(),
        nombre: n.into(),
        clase: c.into(),
        problema: p,
        ..Default::default()
    };
    let e = Equipo {
        dispositivos: vec![
            d(r"PCI\VEN_10DE&DEV_2C02\4&ABC", "Gráfica", "Display", None),
            d(r"USB\VID_046D&PID_085E\SERIE1", "Cámara web", "Camera", None),
            d(r"USB\VID_0000&PID_0002\5", "Dispositivo USB desconocido", "USB", Some(43)),
        ],
        eventos: eventos.into_iter().flatten().collect(),
        fuentes: vec![Fuente {
            nombre: "System".into(),
            leidos: 8,
            aviso: None,
        }],
        ..Default::default()
    };
    println!("{}", informe::a_html(&e, &reglas::diagnosticar(&e), 30, false));
}
