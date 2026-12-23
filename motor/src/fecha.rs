//! Fechas sin dependencias: ISO 8601 en UTC a segundos y vuelta.

fn dias_civiles(a: i64, m: i64, d: i64) -> i64 {
    let a = if m <= 2 { a - 1 } else { a };
    let era = a.div_euclid(400);
    let ae = a.rem_euclid(400);
    let da = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + ae * 365 + ae / 4 - ae / 100 + da - 719_468
}

/// `2026-06-01T09:44:14.123Z` a segundos. `None` si no tiene ese formato.
pub fn leer(s: &str) -> Option<i64> {
    let num = |r: std::ops::Range<usize>| s.get(r).and_then(|t| t.parse::<i64>().ok());
    let (a, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, se) = (num(11..13)?, num(14..16)?, num(17..19)?);
    let valido = (1..=12).contains(&m) && (1..=31).contains(&d) && (0..24).contains(&h) && (0..60).contains(&mi) && (0..=60).contains(&se);
    valido.then(|| dias_civiles(a, m, d) * 86_400 + h * 3600 + mi * 60 + se)
}

/// Segundos a `01/06/2026 09:44` (UTC). En inglés, `2026-06-01 09:44`: el orden del mes no se presta a dudas.
pub fn escribir(t: i64) -> String {
    let (dias, resto) = (t.div_euclid(86_400) + 719_468, t.rem_euclid(86_400));
    let era = dias.div_euclid(146_097);
    let de = dias.rem_euclid(146_097);
    let ae = (de - de / 1460 + de / 36_524 - de / 146_096) / 365;
    let da = de - (365 * ae + ae / 4 - ae / 100);
    let mp = (5 * da + 2) / 153;
    let d = da - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let a = ae + era * 400 + i64::from(m <= 2);
    let hora = format!("{:02}:{:02}", resto / 3600, resto % 3600 / 60);
    if crate::textos::codigo() == "en" {
        format!("{a}-{m:02}-{d:02} {hora}")
    } else {
        format!("{d:02}/{m:02}/{a} {hora}")
    }
}

/// Deja el instante dentro de un texto para que lo escriba quien lo muestra: la ventana usa
/// la hora del equipo y el informe, UTC.
pub fn marca(t: i64) -> String {
    format!("⟦{t}⟧")
}

/// Sustituye las marcas por la fecha en UTC, y lo dice.
pub fn resolver(texto: &str) -> String {
    let mut salida = String::new();
    let mut resto = texto;
    while let Some((antes, tras)) = resto.split_once('⟦') {
        salida += antes;
        let Some((n, fin)) = tras.split_once('⟧') else {
            return salida + tras;
        };
        salida += &n.parse().map_or_else(|_| n.to_string(), |t| format!("{} UTC", escribir(t)));
        resto = fin;
    }
    salida + resto
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn ida_y_vuelta() {
        assert_eq!(leer("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(leer("2024-02-29T12:30:00.1234567Z"), Some(1_709_209_800));
        assert_eq!(escribir(1_709_209_800), "29/02/2024 12:30");
        for t in (0..4_000_000_000_i64).step_by(86_400 * 37 + 61) {
            let e = escribir(t);
            let iso = format!("{}-{}-{}T{}:00Z", &e[6..10], &e[3..5], &e[0..2], &e[11..]);
            assert_eq!(leer(&iso), Some(t - t % 60));
        }
    }
    #[test]
    fn las_marcas_se_escriben_en_utc() {
        assert_eq!(resolver(&format!("El {}, bien", marca(1_709_209_800))), "El 29/02/2024 12:30 UTC, bien");
        assert_eq!(resolver("nada"), "nada");
        assert_eq!(resolver("⟦x⟧ ⟦1"), "x 1");
    }
    #[test]
    fn rechaza_basura() {
        for s in ["", "hola", "2026-13-01T00:00:00Z", "2026-01-01", "añoañoañoañoañoañoaño"] {
            assert_eq!(leer(s), None);
        }
    }
}
