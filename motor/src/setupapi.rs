//! Lectura de `setupapi.dev.log`, el diario de instalación de drivers de Windows.
use crate::modelo::InstalacionFallida;

pub fn fallos(texto: &str) -> Vec<InstalacionFallida> {
    let (mut salida, mut asunto, mut cuando) = (Vec::new(), String::new(), String::new());
    for linea in texto.lines() {
        if let Some(r) = linea.strip_prefix(">>>") {
            let r = r.trim();
            if let Some(f) = r.strip_prefix("Section start ") {
                cuando = f.chars().take(16).collect();
            } else if r.starts_with('[') {
                asunto = r.trim_matches(['[', ']']).to_string();
            }
        } else if let Some(r) = linea.strip_prefix("<<<") {
            if let Some(c) = r.trim().strip_prefix("[Exit status: FAILURE(") {
                salida.push(InstalacionFallida {
                    asunto: asunto.clone(),
                    cuando: cuando.clone(),
                    codigo: c.trim_end_matches([']', ')']).to_string(),
                });
            }
        }
    }
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn solo_los_fallidos() {
        let t = "[Device Install Log]\r\n>>>  [Device Install (Hardware initiated) - USB\\VID_1&PID_2\\5]\r\n>>>  Section start 2026/12/20 10:11:12.123\r\n     dvi: x\r\n<<<  Section end 2026/12/20 10:11:13.000\r\n<<<  [Exit status: FAILURE(0xe0000203)]\r\n>>>  [Otro]\r\n>>>  Section start 2026/12/21 10:11:12.123\r\n<<<  [Exit status: SUCCESS]\r\n";
        let f = fallos(t);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].codigo, "0xe0000203");
        assert_eq!(f[0].cuando, "2026/12/20 10:11");
        assert!(f[0].asunto.contains("USB\\VID_1"));
    }
}
