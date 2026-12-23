//! Programas instalados de los fabricantes que Enchufa conoce. Solo lee el registro de Windows.
use enchufa_motor::modelo::{Equipo, Programa};
use windows_sys::Win32::{
    Foundation::ERROR_SUCCESS,
    Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO},
    System::Registry::*,
};

const DESINSTALAR: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

pub(crate) fn ancho(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub(crate) struct Clave(pub(crate) HKEY);
impl Drop for Clave {
    fn drop(&mut self) {
        // SAFETY: la abrió `abrir` y se cierra una sola vez.
        unsafe { RegCloseKey(self.0) };
    }
}

pub(crate) fn abrir(raiz: HKEY, ruta: &str, vista: REG_SAM_FLAGS) -> Option<Clave> {
    let mut k: HKEY = std::ptr::null_mut();
    // SAFETY: cadena terminada en cero; `k` recibe el identificador. Solo se pide lectura.
    let r = unsafe { RegOpenKeyExW(raiz, ancho(ruta).as_ptr(), 0, KEY_READ | vista, &mut k) };
    (r == ERROR_SUCCESS).then_some(Clave(k))
}

fn valor(k: &Clave, sub: &str, nombre: &str) -> String {
    let (mut b, sub, nombre) = ([0u16; 512], ancho(sub), ancho(nombre));
    let mut n = size_of_val(&b) as u32;
    // SAFETY: `n` es el tamaño de `b` en bytes; las cadenas viven durante la llamada.
    let r = unsafe { RegGetValueW(k.0, sub.as_ptr(), nombre.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr().cast(), &mut n) };
    if r != ERROR_SUCCESS {
        return String::new();
    }
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]).trim().to_string()
}

pub fn leer(e: &mut Equipo) {
    for (raiz, vista) in [(HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY), (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY), (HKEY_CURRENT_USER, 0)] {
        let Some(k) = abrir(raiz, DESINSTALAR, vista) else { continue };
        for i in 0..5_000 {
            let (mut b, mut n) = ([0u16; 256], 256u32);
            // SAFETY: `n` es el tamaño de `b` en caracteres; los demás punteros pueden ser nulos.
            let r = unsafe { RegEnumKeyExW(k.0, i, b.as_mut_ptr(), &mut n, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
            if r != ERROR_SUCCESS {
                break;
            }
            let sub = String::from_utf16_lossy(&b[..n as usize]);
            let (nombre, editor) = (valor(&k, &sub, "DisplayName"), valor(&k, &sub, "Publisher"));
            // Solo interesan los de Gigabyte: la lista completa diría demasiado de quien usa el equipo.
            let mio = [&nombre, &editor].iter().any(|t| t.to_lowercase().replace('-', "").contains("gigabyte"));
            if mio && !nombre.is_empty() {
                e.programas.push(Programa {
                    nombre,
                    version: valor(&k, &sub, "DisplayVersion"),
                });
            }
        }
    }
    e.programas.sort_by(|a, b| (&a.nombre, &a.version).cmp(&(&b.nombre, &b.version)));
    e.programas.dedup_by(|a, b| a.nombre == b.nombre && a.version == b.version);
}

/// Versión y nombre de producto que lleva escritos un ejecutable.
pub fn version_fichero(ruta: &std::path::Path) -> Option<(String, String)> {
    use std::os::windows::ffi::OsStrExt;
    let r: Vec<u16> = ruta.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: ruta terminada en cero; el segundo argumento puede ser nulo.
    let n = unsafe { GetFileVersionInfoSizeW(r.as_ptr(), std::ptr::null_mut()) };
    if n == 0 || n > 1 << 20 {
        return None;
    }
    // u64 para que el bloque quede alineado.
    let mut b = vec![0u64; (n as usize).div_ceil(8)];
    // SAFETY: `b` tiene al menos `n` bytes.
    if unsafe { GetFileVersionInfoW(r.as_ptr(), 0, n, b.as_mut_ptr().cast()) } == 0 {
        return None;
    }
    let consulta = |q: &str| {
        let (mut p, mut l) = (std::ptr::null_mut(), 0u32);
        // SAFETY: `b` es un bloque de versión válido; `p` apunta dentro de él.
        let ok = unsafe { VerQueryValueW(b.as_ptr().cast(), ancho(q).as_ptr(), &mut p, &mut l) };
        (ok != 0 && !p.is_null() && l > 0).then_some((p, l as usize))
    };
    let (p, l) = consulta("\\")?;
    if l < size_of::<VS_FIXEDFILEINFO>() {
        return None;
    }
    // SAFETY: el bloque mide al menos lo que la estructura y sigue vivo.
    let f = unsafe { p.cast::<VS_FIXEDFILEINFO>().read_unaligned() };
    let v = format!("{}.{}.{}.{}", f.dwFileVersionMS >> 16, f.dwFileVersionMS & 0xffff, f.dwFileVersionLS >> 16, f.dwFileVersionLS & 0xffff);
    let mut producto = String::new();
    if let Some((p, l)) = consulta("\\VarFileInfo\\Translation").filter(|(_, l)| *l >= 4) {
        let _ = l;
        // SAFETY: hay al menos cuatro bytes: idioma y página de códigos.
        let t = unsafe { p.cast::<[u16; 2]>().read_unaligned() };
        if let Some((p, l)) = consulta(&format!("\\StringFileInfo\\{:04x}{:04x}\\ProductName", t[0], t[1])) {
            // SAFETY: para textos, la longitud devuelta son caracteres dentro del bloque.
            let s = unsafe { std::slice::from_raw_parts(p.cast::<u16>(), l) };
            producto = String::from_utf16_lossy(s).trim_end_matches('\0').trim().to_string();
        }
    }
    Some((v, producto))
}
