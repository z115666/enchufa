//! Lee qué módulos lleva dentro un instalador de Gigabyte, sin ejecutarlo.
//! Son paquetes NSIS: tras una firma fija viene una cabecera comprimida con los nombres de sus
//! ficheros, como `GBT_VGA_26.11.26.01.exe`. El número del paquete no es el del programa que trae.
use enchufa_motor::{modelo::Programa, programas::numeros};
use std::io::{Read, Seek};

const FIRMA: &[u8] = b"\xef\xbe\xad\xdeNullsoftInst";
/// La firma va al principio y la cabecera ocupa unos 60 KB: con esto sobra y no se lee medio giga.
const DONDE: u64 = 4 << 20;
const MAXIMO: u64 = 8 << 20;

fn cabecera(f: &mut (impl Read + Seek)) -> Option<Vec<u8>> {
    f.rewind().ok()?;
    let mut b = Vec::new();
    f.take(DONDE).read_to_end(&mut b).ok()?;
    let i = b.windows(FIRMA.len()).position(|v| v == FIRMA)?;
    // Firma, tamaño de la cabecera y del archivo; después, el tamaño del bloque comprimido.
    let p = i + FIRMA.len() + 8;
    let n = u32::from_le_bytes(b.get(p..p + 4)?.try_into().ok()?);
    if n >> 31 == 0 {
        return None;
    }
    let bloque = b.get(p + 4..)?.get(..(n & 0x7fff_ffff) as usize)?;
    let mut s = Vec::new();
    flate2::read::DeflateDecoder::new(bloque).take(MAXIMO).read_to_end(&mut s).ok()?;
    Some(s)
}

/// `GBT_VGA_26.11.26.01.exe` a nombre y versión.
fn modulo(t: &str) -> Option<Programa> {
    let (nombre, version) = t.strip_suffix(".exe")?.rsplit_once('_')?;
    let limpio = |n: &str| !n.is_empty() && n.len() < 80 && n.chars().all(|c| c.is_ascii_alphanumeric() || " _-.".contains(c));
    (limpio(nombre) && numeros(version).is_some_and(|n| n.len() == 4)).then(|| Programa {
        nombre: nombre.into(),
        version: version.into(),
    })
}

/// Vacío si no es un paquete de este tipo o no se entiende.
pub fn modulos(f: &mut (impl Read + Seek)) -> Vec<Programa> {
    let Some(c) = cabecera(f) else { return vec![] };
    let mut v: Vec<Programa> = Vec::new();
    // Los textos van en UTF-16 y pueden empezar en posición par o impar.
    for desde in [0, 1] {
        let letras: Vec<u16> = c.get(desde..).unwrap_or_default().chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect();
        for t in letras.split(|x| *x == 0) {
            if let Some(m) = String::from_utf16(t).ok().and_then(|t| modulo(t.rsplit('\\').next()?)) {
                if !v.iter().any(|x| x.nombre == m.nombre && x.version == m.version) {
                    v.push(m);
                }
            }
        }
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::io::{Cursor, Write};

    fn paquete(textos: &[&str], relleno: usize) -> Vec<u8> {
        let mut plano = vec![0u8; relleno];
        for t in textos {
            plano.extend(t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        }
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(&plano).expect("comprimir");
        let z = z.finish().expect("cerrar");
        let mut b = vec![b'M'; 5000];
        b.extend(FIRMA);
        b.extend([0; 8]);
        b.extend((z.len() as u32 | 1 << 31).to_le_bytes());
        b.extend(z);
        b.extend([7; 999]);
        b
    }
    #[test]
    fn saca_los_modulos_y_nada_mas() {
        for relleno in [4, 5] {
            let p = paquete(
                &[
                    "GIGABYTE Control Center_26.11.17.01.exe",
                    "uiall.exe",
                    "$TEMP\\GBT_VGA_26.11.26.01.exe",
                    "x_1.2.exe",
                    "GBT_VGA_26.11.26.01.exe",
                    "<b>_1.2.3.4.exe",
                ],
                relleno,
            );
            let v: Vec<_> = modulos(&mut Cursor::new(p)).into_iter().map(|m| (m.nombre, m.version)).collect();
            assert_eq!(v, [("GIGABYTE Control Center".into(), "26.11.17.01".into()), ("GBT_VGA".into(), "26.11.26.01".into())]);
        }
    }
    #[test]
    fn con_basura_no_falla() {
        let bueno = paquete(&["GBT_VGA_26.11.26.01.exe"], 4);
        for corte in (0..bueno.len()).step_by(7) {
            let _ = modulos(&mut Cursor::new(&bueno[..corte]));
        }
        let mut roto = bueno.clone();
        let i = 5000 + FIRMA.len() + 8;
        roto[i..i + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(modulos(&mut Cursor::new(roto)).is_empty());
        assert!(modulos(&mut Cursor::new(b"MZ")).is_empty());
    }
}
