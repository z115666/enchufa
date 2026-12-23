//! Pregunta a Windows Update qué drivers ofrece. Solo busca: no descarga ni instala.
use enchufa_motor::{modelo::Novedad, tr};
use windows::{
    core::{Interface, BSTR},
    Win32::System::{
        Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED},
        UpdateAgent::{IUpdate, IUpdateSession, IWindowsDriverUpdate, UpdateSession},
    },
};

/// Sin la segunda parte, Windows calla los drivers opcionales, que son casi todos.
pub const CRITERIO: &str = "(IsInstalled=0 and Type='Driver' and IsHidden=0) or (IsInstalled=0 and Type='Driver' and IsHidden=0 and DeploymentAction='OptionalInstallation')";

/// Las fechas de COM son días desde el 30 de diciembre de 1899.
fn segundos(dias: f64) -> Option<i64> {
    (dias > 25_569.0 && dias < 100_000.0).then_some(((dias - 25_569.0) * 86_400.0) as i64)
}

/// Datos de un driver. `None` si es otro tipo de actualización.
pub fn ficha(u: &IUpdate) -> Option<Novedad> {
    let d = u.cast::<IWindowsDriverUpdate>().ok()?;
    let t = |r: windows::core::Result<BSTR>| r.map(|b| b.to_string()).unwrap_or_default();
    // SAFETY: consultas de solo lectura sobre una interfaz viva.
    unsafe {
        Some(Novedad {
            id: u.Identity().and_then(|i| i.UpdateID()).map(|b| b.to_string()).unwrap_or_default(),
            // Un entero sin decimales: basta la parte baja.
            bytes: u.MaxDownloadSize().map(|n| n.Anonymous2.Lo64).unwrap_or_default(),
            titulo: t(u.Title()),
            modelo: t(d.DriverModel()),
            proveedor: t(d.DriverProvider()),
            clase: t(d.DriverClass()),
            hardware: t(d.DriverHardwareID()),
            fecha: d.DriverVerDate().ok().and_then(segundos),
        })
    }
}

fn consultar() -> windows::core::Result<Vec<Novedad>> {
    // SAFETY: COM está iniciado en este hilo (lo hace `buscar`) y cada interfaz se libera al salir de aquí.
    unsafe {
        let sesion: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER)?;
        let lista = sesion.CreateUpdateSearcher()?.Search(&BSTR::from(CRITERIO))?.Updates()?;
        let mut v = Vec::new();
        for i in 0..lista.Count()? {
            v.extend(ficha(&lista.get_Item(i)?));
        }
        v.sort_by(|a, b| a.titulo.cmp(&b.titulo));
        v.dedup_by(|a, b| a.titulo == b.titulo && a.hardware == b.hardware);
        Ok(v)
    }
}

/// Explica un error de Windows Update.
pub fn error(e: &windows::core::Error) -> String {
    let c = e.code().0 as u32;
    match c {
        0x8024_402C | 0x8024_4022 | 0x8024_001E | 0x8007_2EE7 | 0x8007_2EFD | 0x8007_2EE2 => tr!("No llego a Windows Update. Comprueba la conexión ({0})", format!("0x{c:08X}")),
        0x8007_0422 => tr!("Windows Update está desactivado en este equipo"),
        _ => tr!("Windows Update no ha respondido bien ({0})", format!("0x{c:08X}")),
    }
}

pub fn buscar() -> Result<Vec<Novedad>, String> {
    // SAFETY: cada inicio correcto se cierra más abajo en el mismo hilo.
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let r = consultar();
    if com.is_ok() {
        // SAFETY: empareja con el inicio de arriba; `consultar` ya ha soltado sus interfaces.
        unsafe { CoUninitialize() };
    }
    r.map_err(|e| error(&e))
}
