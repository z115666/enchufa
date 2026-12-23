use enchufa_motor::modelo::{Dispositivo, Equipo, Fuente};
use windows_sys::Win32::{
    Devices::{DeviceAndDriverInstallation::*, Properties::*},
    Foundation::DEVPROPKEY,
};

const DN_HAS_PROBLEM: u32 = 0x400;

fn texto(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}

/// Propiedad de texto de un dispositivo. Vacía si no existe.
fn propiedad(nodo: u32, clave: &DEVPROPKEY) -> String {
    let (mut tipo, mut bytes) = (0u32, 0u32);
    // SAFETY: con búfer nulo y tamaño 0 la función solo devuelve el tamaño necesario.
    let r = unsafe { CM_Get_DevNode_PropertyW(nodo, clave, &mut tipo, std::ptr::null_mut(), &mut bytes, 0) };
    if r != CR_BUFFER_SMALL || tipo != DEVPROP_TYPE_STRING || bytes > 1 << 16 {
        return String::new();
    }
    let mut b = vec![0u16; (bytes as usize).div_ceil(2)];
    // SAFETY: `b` tiene al menos `bytes` bytes, que es el tamaño que se declara.
    let r = unsafe { CM_Get_DevNode_PropertyW(nodo, clave, &mut tipo, b.as_mut_ptr().cast(), &mut bytes, 0) };
    if r == CR_SUCCESS {
        texto(&b)
    } else {
        String::new()
    }
}

/// Identificadores de modelo de un dispositivo, del más concreto al más general.
pub fn modelos(id: &str) -> Vec<String> {
    let (id, mut nodo, mut tipo) = (crate::programas::ancho(id), 0u32, 0u32);
    let (mut b, clave) = (vec![0u16; 8192], &DEVPKEY_Device_HardwareIds);
    let mut bytes = (b.len() * 2) as u32;
    // SAFETY: `id` termina en cero y `b` mide los bytes que se declaran.
    let bien = unsafe {
        CM_Locate_DevNodeW(&mut nodo, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS && CM_Get_DevNode_PropertyW(nodo, clave, &mut tipo, b.as_mut_ptr().cast(), &mut bytes, 0) == CR_SUCCESS
    };
    if !bien || tipo != DEVPROP_TYPE_STRING_LIST {
        return vec![];
    }
    b[..bytes as usize / 2].split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

/// Fecha del driver en segundos desde 1970.
fn fecha(nodo: u32) -> Option<i64> {
    let (mut tipo, mut bytes, mut t) = (0u32, 8u32, 0u64);
    // SAFETY: una FILETIME ocupa los 8 bytes de `t`, que es el tamaño que se declara.
    let r = unsafe { CM_Get_DevNode_PropertyW(nodo, &DEVPKEY_Device_DriverDate, &mut tipo, (&raw mut t).cast(), &mut bytes, 0) };
    // FILETIME cuenta centenas de nanosegundos desde 1601.
    (r == CR_SUCCESS && tipo == DEVPROP_TYPE_FILETIME && t > 0).then(|| (t / 10_000_000) as i64 - 11_644_473_600)
}

fn lista() -> Result<Vec<Vec<u16>>, u32> {
    // La lista puede crecer entre las dos llamadas: se reintenta unas pocas veces.
    for _ in 0..5 {
        let mut n = 0u32;
        // SAFETY: filtro nulo admitido; `n` recibe el tamaño en caracteres.
        let r = unsafe { CM_Get_Device_ID_List_SizeW(&mut n, std::ptr::null(), CM_GETIDLIST_FILTER_PRESENT) };
        if r != CR_SUCCESS {
            return Err(r);
        }
        let mut b = vec![0u16; n as usize + 1];
        // SAFETY: `b` tiene `b.len()` caracteres.
        let r = unsafe { CM_Get_Device_ID_ListW(std::ptr::null(), b.as_mut_ptr(), b.len() as u32, CM_GETIDLIST_FILTER_PRESENT) };
        match r {
            CR_SUCCESS => return Ok(b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(|s| s.iter().copied().chain([0]).collect()).collect()),
            CR_BUFFER_SMALL => continue,
            r => return Err(r),
        }
    }
    Err(CR_BUFFER_SMALL)
}

/// Un dispositivo conectado. `None` si no está o se ha desconectado mientras se leía.
fn uno(id: &[u16]) -> Option<Dispositivo> {
    let mut nodo = 0u32;
    // SAFETY: `id` termina en cero: lo garantizan `lista` y `buscar`.
    if unsafe { CM_Locate_DevNodeW(&mut nodo, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) } != CR_SUCCESS {
        return None;
    }
    let (mut estado, mut problema) = (0u32, 0u32);
    // SAFETY: punteros a variables locales válidas.
    let r = unsafe { CM_Get_DevNode_Status(&mut estado, &mut problema, nodo, 0) };
    let p = |k: &DEVPROPKEY| propiedad(nodo, k);
    let nombre = Some(p(&DEVPKEY_Device_FriendlyName)).filter(|s| !s.is_empty()).unwrap_or_else(|| p(&DEVPKEY_Device_DeviceDesc));
    Some(Dispositivo {
        id: texto(id),
        nombre: if nombre.is_empty() { enchufa_motor::tr!("Dispositivo sin identificar") } else { nombre },
        clase: p(&DEVPKEY_Device_Class),
        fabricante: p(&DEVPKEY_Device_Manufacturer),
        padre: p(&DEVPKEY_Device_Parent),
        version: p(&DEVPKEY_Device_DriverVersion),
        inf: p(&DEVPKEY_Device_DriverInfPath),
        proveedor: p(&DEVPKEY_Device_DriverProvider),
        fecha_driver: fecha(nodo),
        problema: (r == CR_SUCCESS && estado & DN_HAS_PROBLEM != 0).then_some(problema),
    })
}

pub fn buscar(id: &str) -> Option<Dispositivo> {
    uno(&crate::programas::ancho(id))
}

pub fn leer(e: &mut Equipo) {
    let nombre = enchufa_motor::tr!("Dispositivos conectados");
    let ids = match lista() {
        Ok(l) => l,
        Err(c) => {
            return e.fuentes.push(Fuente {
                nombre,
                leidos: 0,
                aviso: Some(enchufa_motor::tr!("No se pudo leer (código {0})", c)),
            })
        }
    };
    e.dispositivos.extend(ids.iter().filter_map(|id| uno(id)));
    e.fuentes.push(Fuente {
        nombre,
        leidos: e.dispositivos.len(),
        aviso: e.dispositivos.is_empty().then(|| enchufa_motor::tr!("Windows no devolvió ningún dispositivo")),
    });
}
