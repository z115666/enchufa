//! Lectura del XML que devuelve el Visor de eventos.
use crate::{fecha, modelo::Evento};
use quick_xml::{events::Event, Reader, XmlVersion};

/// Convierte el XML de un evento. `None` si está mal formado o le falta lo esencial.
pub fn leer(canal: &str, xml: &str) -> Option<Evento> {
    let mut lector = Reader::from_str(xml);
    let mut ev = Evento {
        canal: canal.into(),
        ..Default::default()
    };
    let (mut actual, mut nombre, mut texto) = (String::new(), String::new(), String::new());
    let (mut en_datos, mut con_id, mut con_fecha) = (false, false, false);
    let atributo = |e: &quick_xml::events::BytesStart, clave: &str| {
        e.attributes()
            .flatten()
            .find(|a| a.key.as_ref() == clave)
            .and_then(|a| a.normalized_value(XmlVersion::Implicit1_0).ok())
            .map(|v| v.into_owned())
    };
    loop {
        match lector.read_event().ok()? {
            Event::Start(e) => {
                actual = e.local_name().as_ref().to_string();
                texto.clear();
                match actual.as_str() {
                    "Provider" => ev.proveedor = atributo(&e, "Name").unwrap_or_default(),
                    "EventData" | "UserData" => en_datos = true,
                    "Data" => nombre = atributo(&e, "Name").unwrap_or_default(),
                    _ => nombre = actual.clone(),
                }
            }
            Event::Empty(e) => match e.local_name().as_ref() {
                "Provider" => ev.proveedor = atributo(&e, "Name").unwrap_or_default(),
                "TimeCreated" => {
                    ev.momento = fecha::leer(&atributo(&e, "SystemTime")?)?;
                    con_fecha = true;
                }
                _ => {}
            },
            Event::Text(t) => texto.push_str(&t),
            Event::GeneralRef(r) => {
                if let Some(c) = r.resolve_char_ref().ok()? {
                    texto.push(c);
                } else {
                    texto.push_str(quick_xml::escape::resolve_predefined_entity(&r)?);
                }
            }
            Event::End(e) => {
                let fin = e.local_name().as_ref().to_string();
                if fin == "EventID" {
                    ev.id = texto.trim().parse().ok()?;
                    con_id = true;
                } else if fin == "EventData" || fin == "UserData" {
                    en_datos = false;
                } else if en_datos && fin == actual {
                    ev.datos.push((std::mem::take(&mut nombre), texto.trim().to_string()));
                }
                actual.clear();
                texto.clear();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    (con_id && con_fecha).then_some(ev)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const XML: &str = r#"<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><Provider Name='Microsoft-Windows-Kernel-PnP' Guid='{9c205a39}'/><EventID>411</EventID><TimeCreated SystemTime='2026-06-01T09:44:14.1234567Z'/><Channel>x</Channel></System><EventData><Data Name='DeviceInstanceId'>PCI\VEN_10EC&amp;DEV_5287\4&amp;19653f30</Data><Data Name='DriverName'>oem61.inf</Data><Data Name='Problem'>0x15</Data><Data Name='Vacio'></Data></EventData></Event>"#;
    #[test]
    fn lee_un_evento_real() {
        let e = leer("c", XML).expect("válido");
        assert_eq!((e.id, e.proveedor.as_str()), (411, "Microsoft-Windows-Kernel-PnP"));
        assert_eq!(e.dispositivo(), Some(r"PCI\VEN_10EC&DEV_5287\4&19653f30"));
        assert_eq!(e.dato("problem"), Some("0x15"));
    }
    #[test]
    fn datos_sin_nombre() {
        let x = r#"<Event><System><Provider Name="disk"/><EventID Qualifiers="32772">157</EventID><TimeCreated SystemTime="2026-01-02T03:04:05Z"/></System><EventData><Data>\Device\Harddisk4\DR4</Data><Data>4</Data></EventData></Event>"#;
        let e = leer("System", x).expect("válido");
        assert_eq!(e.id, 157);
        assert_eq!(e.datos.len(), 2);
    }
    #[test]
    fn no_se_rompe_con_basura() {
        for i in 0..XML.len() {
            if XML.is_char_boundary(i) {
                let _ = leer("c", &XML[..i]);
            }
        }
        assert!(leer("c", "<a><b></a>").is_none());
        assert!(leer("c", "").is_none());
    }
}
