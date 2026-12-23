//! Lo único de Enchufa que puede ejecutar algo. Comprueba el instalador que el usuario ha
//! descargado de la web oficial y, solo si todo cuadra, lo lanza. No hay forma de saltarse un paso.
use enchufa_motor::programas::Conocido;
use std::path::Path;

#[cfg_attr(not(windows), allow(dead_code))]
mod nsis;

#[cfg(windows)]
pub mod drivers;
#[cfg(windows)]
mod punto;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod wu;
#[cfg(windows)]
pub use windows::{abrir_web, comprobar, con_permiso, firma, Paquete};

/// Datos que se enseñan antes de pedir permiso.
#[derive(Debug, Clone)]
pub struct Ficha {
    pub fichero: String,
    pub firmante: String,
    pub version: String,
    /// Módulos que trae, con su versión. Vacío si no se ha podido leer.
    pub modulos: Vec<enchufa_motor::modelo::Programa>,
    /// SHA-256 del instalador, para poder identificar después qué se ejecutó.
    pub huella: String,
    /// De dónde se descargó, si Windows lo anotó.
    pub origen: Option<String>,
}

fn encaja(c: &Conocido, nombre: &str) -> bool {
    let n = nombre.to_lowercase();
    (n.ends_with(".zip") || n.ends_with(".exe")) && c.ficheros.iter().any(|p| n.starts_with(p))
}

/// La descarga más reciente que encaja con lo que ofrece la web.
pub fn buscar(c: &Conocido, carpeta: &Path) -> Option<std::path::PathBuf> {
    std::fs::read_dir(carpeta)
        .ok()?
        .flatten()
        .filter(|f| f.file_type().is_ok_and(|t| t.is_file()) && f.file_name().to_str().is_some_and(|n| encaja(c, n)))
        .max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok())
        .map(|f| f.path())
}

/// Dirección de descarga que Windows guarda junto al fichero.
#[cfg_attr(not(windows), allow(dead_code))]
fn origen(ruta: &Path) -> Option<String> {
    let mut r = ruta.as_os_str().to_owned();
    r.push(":Zone.Identifier");
    let t = std::fs::read(r).ok()?;
    String::from_utf8_lossy(&t)
        .lines()
        .find_map(|l| l.strip_prefix("HostUrl=").map(|u| u.trim().to_string()))
        .filter(|u| u.starts_with("http"))
}

/// Borra las copias de instaladores que quedaron de otros días.
pub fn limpiar(taller: &Path) {
    let vieja = |f: &std::fs::DirEntry| f.metadata().and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|d| d.as_secs() > 86_400));
    for f in std::fs::read_dir(taller).into_iter().flatten().flatten() {
        if f.file_type().is_ok_and(|t| t.is_dir()) && f.file_name().to_string_lossy().starts_with("paquete-") && vieja(&f) {
            let _ = std::fs::remove_dir_all(f.path());
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn solo_mira_lo_que_ofrece_la_web() {
        let c = &enchufa_motor::programas::CONOCIDOS[0];
        assert!(encaja(c, "GCC_26.12.14.01.zip") && encaja(c, "GIGABYTE Control Center_2026.exe"));
        assert!(!encaja(c, "factura.zip") && !encaja(c, "GCC_26.zip.lnk") && !encaja(c, "mi GCC_1.zip"));
    }
}
