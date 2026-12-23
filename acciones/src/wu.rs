//! Descarga e instala un solo driver con Windows Update, que comprueba por su cuenta la firma y que
//! es para este equipo. Se ejecuta con permisos de administrador.
use crate::drivers::Origen;
use enchufa_motor::{
    modelo::{Dispositivo, Equipo},
    novedades, tr,
};
use enchufa_sistema::novedades::{error, ficha, CRITERIO};
use windows::{
    core::{Interface, BSTR},
    Win32::{
        Foundation::VARIANT_TRUE,
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoInitializeSecurity, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_PKT_PRIVACY,
                RPC_C_IMP_LEVEL_IMPERSONATE,
            },
            UpdateAgent::*,
        },
    },
};

/// COM abierto en este hilo hasta que se suelta.
pub struct Com(bool);
impl Com {
    pub fn iniciar() -> Self {
        // SAFETY: cada inicio correcto se cierra al soltar el valor. La seguridad se fija una vez para
        // todo el proceso: la piden los puntos de restauración y WMI. Si ya estaba fijada, no pasa nada.
        unsafe {
            let bien = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let _ = CoInitializeSecurity(None, -1, None, None, RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE, None);
            Self(bien)
        }
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: empareja con `iniciar`.
            unsafe { CoUninitialize() };
        }
    }
}

pub struct DeWindowsUpdate {
    sesion: IUpdateSession,
    /// Una lista con una única actualización: nunca se instala nada más.
    lista: IUpdateCollection,
}

impl DeWindowsUpdate {
    /// Busca otra vez la oferta y el dispositivo al que corresponde.
    pub fn buscar(id: &str) -> Result<(Self, Dispositivo), String> {
        let (o, u) = Self::elegir(CRITERIO, |u| ficha(u).is_some_and(|n| n.id.eq_ignore_ascii_case(id)))?.ok_or_else(|| tr!("Windows Update ya no ofrece ese driver"))?;
        let n = ficha(&u)
            .filter(novedades::instalable)
            .ok_or_else(|| tr!("Este tipo de driver no lo toco: si falla, el PC podría no arrancar"))?;
        let mut e = Equipo::default();
        enchufa_sistema::conectados(&mut e);
        let d = novedades::buscar(&n, &e.dispositivos).ok_or_else(|| tr!("El dispositivo ya no está conectado"))?;
        Ok((o, d.clone()))
    }

    fn elegir(criterio: &str, vale: impl Fn(&IUpdate) -> bool) -> Result<Option<(Self, IUpdate)>, String> {
        // SAFETY: COM está iniciado en este hilo por `atender`, que vive más que todas las interfaces.
        unsafe {
            let sesion: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER).map_err(|e| error(&e))?;
            let todas = sesion
                .CreateUpdateSearcher()
                .and_then(|b| b.Search(&BSTR::from(criterio)))
                .and_then(|r| r.Updates())
                .map_err(|e| error(&e))?;
            for i in 0..todas.Count().unwrap_or(0) {
                let Ok(u) = todas.get_Item(i) else { continue };
                if vale(&u) {
                    let lista: IUpdateCollection = CoCreateInstance(&UpdateCollection, None, CLSCTX_INPROC_SERVER).map_err(|e| error(&e))?;
                    lista.Add(&u).map_err(|e| error(&e))?;
                    return Ok(Some((Self { sesion, lista }, u)));
                }
            }
            Ok(None)
        }
    }
}

/// `2` es que ha ido bien. Con cualquier otro, incluido «bien, pero con errores», no se da por hecho.
fn bien(c: OperationResultCode, codigo: i32) -> Result<(), String> {
    if c == orcSucceeded {
        Ok(())
    } else {
        Err(tr!("Windows Update no ha podido ({0})", format!("0x{:08X}", codigo as u32)))
    }
}

impl Origen for DeWindowsUpdate {
    fn descargar(&mut self) -> Result<(), String> {
        // SAFETY: interfaces vivas en el hilo en el que se crearon.
        unsafe {
            let u = self.lista.get_Item(0).map_err(|e| error(&e))?;
            if u.EulaAccepted().is_ok_and(|a| a != VARIANT_TRUE) {
                return Err(tr!("El fabricante pide aceptar una licencia. Instálalo desde Windows Update, donde puedes leerla"));
            }
            let d = self.sesion.CreateUpdateDownloader().map_err(|e| error(&e))?;
            d.SetUpdates(&self.lista).map_err(|e| error(&e))?;
            let r = d.Download().map_err(|e| error(&e))?;
            bien(r.ResultCode().map_err(|e| error(&e))?, r.HResult().unwrap_or(-1))
        }
    }
    fn instalar(&mut self) -> Result<bool, String> {
        // SAFETY: igual que en `descargar`.
        unsafe {
            let i = self.sesion.CreateUpdateInstaller().map_err(|e| error(&e))?;
            if i.IsBusy().is_ok_and(|b| b == VARIANT_TRUE) {
                return Err(tr!("Windows Update está instalando otra cosa. Espera a que termine"));
            }
            // Sin ventanas: si el paquete necesita preguntar algo, falla y se dice.
            if let Ok(q) = i.cast::<IUpdateInstaller2>() {
                q.SetForceQuiet(VARIANT_TRUE).map_err(|e| error(&e))?;
            }
            i.SetUpdates(&self.lista).map_err(|e| error(&e))?;
            let r = i.Install().map_err(|e| error(&e))?;
            bien(r.ResultCode().map_err(|e| error(&e))?, r.HResult().unwrap_or(-1))?;
            Ok(r.RebootRequired().is_ok_and(|b| b == VARIANT_TRUE))
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    /// Solo en la CI. En sus máquinas no hay drivers pendientes, así que descarga e instala la
    /// actualización más pequeña de otro tipo: el camino es el mismo.
    #[test]
    fn descarga_e_instala_una_actualizacion_de_verdad() {
        if std::env::var_os("ENCHUFA_DRIVERS").is_none() {
            return;
        }
        let _com = Com::iniciar();
        let r = DeWindowsUpdate::buscar("00000000-0000-0000-0000-000000000000").map(|_| ());
        println!("oferta que no existe: {r:?}");
        assert!(r.is_err());
        // SAFETY: consulta de solo lectura.
        let tam = |u: &IUpdate| unsafe { u.MaxDownloadSize().map(|n| n.Anonymous2.Lo64).unwrap_or(u64::MAX) };
        let peque = |u: &IUpdate| {
            // SAFETY: consulta de solo lectura.
            println!("{} bytes: {:?}", tam(u), unsafe { u.Title() });
            tam(u) < 300 << 20
        };
        match DeWindowsUpdate::elegir("IsInstalled=0 and Type='Software' and IsHidden=0", peque) {
            Ok(Some((mut o, _))) => {
                o.descargar().expect("descarga");
                println!("instalada, reiniciar: {:?}", o.instalar());
            }
            Ok(None) => println!("AVISO: no hay ninguna actualización pequeña; no se ha probado la descarga"),
            Err(e) => println!("AVISO: Windows Update no responde aquí: {e}"),
        };
        // El punto y coma importa: suelta las interfaces antes de cerrar COM.
    }
}
