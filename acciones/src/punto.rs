//! Punto de restauración de Windows. Windows dice que lo ha creado aunque no lo haga (si ya hay uno
//! de las últimas 24 horas), así que se mira la lista antes y después.
use enchufa_motor::{cambio::Punto, fecha, tr};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::{
    core::{w, BSTR},
    Win32::System::{
        Com::{CoCreateInstance, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE},
        Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
        Variant::VARIANT,
        Wmi::{IWbemLocator, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY},
    },
};
use windows_sys::Win32::System::{
    LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
    Restore::{BEGIN_SYSTEM_CHANGE, DEVICE_DRIVER_INSTALL, END_SYSTEM_CHANGE, RESTOREPOINTINFOW, STATEMGRSTATUS},
};

const DESACTIVADA: u32 = 1058;

/// Número y fecha del punto más reciente. Con la protección apagada no hay ninguno.
fn ultimo() -> windows::core::Result<Option<(i32, i64)>> {
    // SAFETY: COM está iniciado en este hilo; cada interfaz se libera al salir.
    unsafe {
        let l: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let v = BSTR::new();
        let s = l.ConnectServer(&BSTR::from(r"ROOT\DEFAULT"), &v, &v, &v, 0, &v, None)?;
        CoSetProxyBlanket(&s, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
        let q = s.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from("SELECT SequenceNumber, CreationTime FROM SystemRestore"),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )?;
        let mut mejor = None;
        loop {
            let (mut o, mut n) = ([None], 0);
            q.Next(30_000, &mut o, &mut n).ok()?;
            let [Some(x)] = o else { return Ok(mejor) };
            let (mut numero, mut cuando) = (VARIANT::default(), VARIANT::default());
            x.Get(w!("SequenceNumber"), 0, &mut numero, None, None)?;
            x.Get(w!("CreationTime"), 0, &mut cuando, None, None)?;
            let t = BSTR::try_from(&cuando).map(|b| segundos(&b.to_string())).unwrap_or_default();
            mejor = mejor.max(Some((i32::try_from(&numero)?, t)));
        }
    }
}

/// WMI escribe las fechas como `20261224093015.000000-000`, en UTC.
fn segundos(t: &str) -> i64 {
    let p = |r| t.get(r).unwrap_or("x");
    fecha::leer(&format!("{}-{}-{}T{}:{}:{}Z", p(0..4), p(4..6), p(6..8), p(8..10), p(10..12), p(12..14))).unwrap_or_default()
}

fn pedir() -> Result<(), u32> {
    type Pedir = unsafe extern "system" fn(*const RESTOREPOINTINFOW, *mut STATEMGRSTATUS) -> i32;
    let dll: Vec<u16> = "srclient.dll\0".encode_utf16().collect();
    // SAFETY: se carga solo de la carpeta del sistema. En Windows Server no existe, y por eso no se
    // enlaza: la app no arrancaría. La firma de la función es la documentada.
    unsafe {
        let m = LoadLibraryExW(dll.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if m.is_null() {
            return Err(126);
        }
        let Some(f) = GetProcAddress(m, c"SRSetRestorePointW".as_ptr().cast()) else {
            return Err(127);
        };
        let f = std::mem::transmute::<unsafe extern "system" fn() -> isize, Pedir>(f);
        let mut info = RESTOREPOINTINFOW {
            dwEventType: BEGIN_SYSTEM_CHANGE,
            dwRestorePtType: DEVICE_DRIVER_INSTALL,
            llSequenceNumber: 0,
            szDescription: [0; 256],
        };
        let mut texto = [0u16; 256];
        for (a, b) in texto.iter_mut().take(255).zip(tr!("Enchufa: antes de cambiar un driver").encode_utf16()) {
            *a = b;
        }
        info.szDescription = texto;
        let mut e = STATEMGRSTATUS::default();
        if f(&info, &mut e) == 0 {
            return Err(e.nStatus);
        }
        info.dwEventType = END_SYSTEM_CHANGE;
        info.llSequenceNumber = e.llSequenceNumber;
        f(&info, &mut e);
        Ok(())
    }
}

pub fn crear() -> Punto {
    let antes = ultimo().ok().flatten();
    let pedido = pedir();
    let ahora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    match (ultimo(), pedido) {
        (Ok(Some(d)), _) if antes.is_none_or(|a| d.0 > a.0) => Punto::Nuevo,
        (Ok(Some(d)), _) if ahora - d.1 < 86_400 => Punto::Reciente,
        (_, Err(DESACTIVADA)) => Punto::No(tr!("la protección del sistema está desactivada")),
        (_, Err(c)) => Punto::No(tr!("código {0}", c)),
        (Err(e), _) => Punto::No(tr!("código {0}", format!("0x{:08X}", e.code().0 as u32))),
        _ => Punto::No(tr!("no aparece en la lista")),
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn entiende_las_fechas_de_wmi() {
        assert_eq!(super::segundos("20260601094414.000000-000"), 1_780_307_054);
        assert_eq!(super::segundos(""), 0);
    }
    /// En la CI (Windows Server) no hay puntos de restauración: no debe romperse ni decir que sí.
    #[test]
    fn no_dice_que_lo_ha_creado_si_no_existe() {
        if std::env::var_os("CI").is_none() {
            return;
        }
        let _com = crate::wu::Com::iniciar();
        let p = super::crear();
        println!("{p:?}");
        assert!(matches!(p, enchufa_motor::cambio::Punto::No(_)));
    }
}
