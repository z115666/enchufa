//! Lectura del equipo. Aquí solo hay funciones de consulta: ninguna instala, reinicia ni borra.
#[cfg(windows)]
mod discos;
#[cfg(windows)]
mod dispositivos;
#[cfg(windows)]
mod novedades;
#[cfg(windows)]
mod programas;
#[cfg(windows)]
mod registros;
#[cfg(windows)]
pub use programas::version_fichero;

use enchufa_motor::modelo::{Equipo, Novedad};

/// Drivers que ofrece Windows Update. Usa internet y puede tardar un minuto.
pub fn buscar_drivers() -> Result<Vec<Novedad>, String> {
    #[cfg(windows)]
    return novedades::buscar();
    #[cfg(not(windows))]
    Err("Esta versión solo lee equipos con Windows".into())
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
        aviso: Some("Esta versión solo lee equipos con Windows".into()),
    });
    e
}
