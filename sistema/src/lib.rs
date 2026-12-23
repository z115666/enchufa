//! Lectura del equipo. Aquí solo hay funciones de consulta: ninguna instala, reinicia ni borra.
#[cfg(windows)]
mod discos;
#[cfg(windows)]
mod dispositivos;
#[cfg(windows)]
pub mod novedades;
#[cfg(windows)]
mod programas;
#[cfg(windows)]
mod registros;
#[cfg(windows)]
mod reinicio;
#[cfg(windows)]
pub use dispositivos::{buscar as dispositivo, leer as conectados, modelos};
#[cfg(windows)]
pub use programas::version_fichero;
#[cfg(windows)]
pub use reinicio::leer as reinicio;

use enchufa_motor::modelo::{Equipo, Novedad, Reinicio};

/// `es` si Windows está en español o en otra lengua de España; `en` en los demás casos.
pub fn idioma() -> &'static str {
    #[cfg(windows)]
    {
        // SAFETY: función sin parámetros que solo devuelve un número.
        let lengua = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff;
        // Español, catalán y valenciano, euskera y gallego.
        if matches!(lengua, 0x0a | 0x03 | 0x2d | 0x56) {
            return "es";
        }
    }
    "en"
}

/// Drivers que ofrece Windows Update. Usa internet y puede tardar un minuto.
pub fn buscar_drivers() -> Result<Vec<Novedad>, String> {
    #[cfg(windows)]
    return novedades::buscar();
    #[cfg(not(windows))]
    Err(enchufa_motor::tr!("Esta versión solo lee equipos con Windows"))
}

/// Lectura rápida para saber si una instalación ha terminado: programas y reinicios pendientes.
pub fn estado() -> (Equipo, Reinicio) {
    #[cfg(windows)]
    {
        let mut e = Equipo::default();
        programas::leer(&mut e);
        (e, reinicio::leer())
    }
    #[cfg(not(windows))]
    Default::default()
}

#[cfg(windows)]
pub fn leer(dias: u32) -> Equipo {
    let mut e = Equipo::default();
    dispositivos::leer(&mut e);
    discos::leer(&mut e);
    programas::leer(&mut e);
    registros::leer(&mut e, dias);
    e
}

#[cfg(not(windows))]
pub fn leer(_dias: u32) -> Equipo {
    let mut e = Equipo::default();
    e.fuentes.push(enchufa_motor::modelo::Fuente {
        nombre: "Sistema".into(),
        leidos: 0,
        aviso: Some(enchufa_motor::tr!("Esta versión solo lee equipos con Windows")),
    });
    e
}
