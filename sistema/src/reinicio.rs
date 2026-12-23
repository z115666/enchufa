//! Si Windows tiene un reinicio pendiente y cuándo arrancó. Solo lee el registro y el reloj.
use crate::programas::{abrir, ancho};
use enchufa_motor::modelo::Reinicio;
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::{
    Foundation::ERROR_SUCCESS,
    System::{Registry::*, SystemInformation::GetTickCount64},
};

/// Basta con que exista cualquiera de estas claves.
const PIDEN: &[&str] = &[
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending",
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired",
];

fn ficheros() -> usize {
    let Some(k) = abrir(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager", KEY_WOW64_64KEY) else {
        return 0;
    };
    let (nombre, mut n) = (ancho("PendingFileRenameOperations"), 0u32);
    // SAFETY: sin destino, solo devuelve en `n` los bytes que hacen falta.
    let r = unsafe { RegGetValueW(k.0, std::ptr::null(), nombre.as_ptr(), RRF_RT_REG_MULTI_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut n) };
    if r != ERROR_SUCCESS || n == 0 || n > 8 << 20 {
        return 0;
    }
    let mut b = vec![0u16; (n as usize).div_ceil(2)];
    // SAFETY: `b` tiene al menos `n` bytes.
    let r = unsafe { RegGetValueW(k.0, std::ptr::null(), nombre.as_ptr(), RRF_RT_REG_MULTI_SZ, std::ptr::null_mut(), b.as_mut_ptr().cast(), &mut n) };
    if r != ERROR_SUCCESS {
        return 0;
    }
    b.split(|c| *c == 0).filter(|s| s.starts_with(&[b'\\' as u16, b'?' as u16])).count()
}

pub fn leer() -> Reinicio {
    let ahora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    // SAFETY: función sin parámetros que solo devuelve un número.
    let encendido = unsafe { GetTickCount64() } / 1000;
    Reinicio {
        windows: PIDEN.iter().any(|p| abrir(HKEY_LOCAL_MACHINE, p, KEY_WOW64_64KEY).is_some()),
        ficheros: ficheros(),
        arranque: ahora - encendido as i64,
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn el_arranque_es_anterior_a_ahora_y_no_se_mueve() {
        let (a, b) = (super::leer(), super::leer());
        assert!(a.arranque > 1_700_000_000 && (a.arranque - b.arranque).abs() <= 1);
        assert_eq!((a.windows, a.ficheros), (b.windows, b.ficheros));
    }
}
