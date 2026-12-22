//! Qué modelo de disco hay detrás de cada número. Se abre sin permiso de lectura ni de
//! escritura y solo se pregunta cómo se llama: no se accede a su contenido.
use enchufa_motor::modelo::{Disco, Equipo};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
    System::{
        Ioctl::{PropertyStandardQuery, StorageDeviceProperty, IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY},
        IO::DeviceIoControl,
    },
};

/// Número máximo de disco por el que se pregunta.
const MAXIMO: u32 = 32;

fn descriptor(numero: u32) -> Option<Vec<u8>> {
    let ruta: Vec<u16> = format!(r"\\.\PhysicalDrive{numero}").encode_utf16().chain([0]).collect();
    // SAFETY: `ruta` termina en cero. Con acceso 0 solo se pueden consultar atributos.
    let h = unsafe { CreateFileW(ruta.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut()) };
    if h == INVALID_HANDLE_VALUE {
        return None;
    }
    let pregunta = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let (mut b, mut n) = (vec![0u8; 1024], 0u32);
    // SAFETY: los tamaños declarados son los de `pregunta` y `b`, vivos durante la llamada síncrona.
    let ok = unsafe {
        DeviceIoControl(
            h,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&raw const pregunta).cast(),
            size_of_val(&pregunta) as u32,
            b.as_mut_ptr().cast(),
            b.len() as u32,
            &mut n,
            std::ptr::null_mut(),
        )
    };
    // SAFETY: `h` es un manejador válido que no se vuelve a usar.
    unsafe { CloseHandle(h) };
    b.truncate(n as usize);
    (ok != 0).then_some(b)
}

fn nombre(b: &[u8]) -> Option<String> {
    let campo = |donde: usize| {
        let i = u32::from_le_bytes(b.get(donde..donde + 4)?.try_into().ok()?) as usize;
        let t = b.get(i..).filter(|_| i > 0)?;
        Some(String::from_utf8_lossy(&t[..t.iter().position(|c| *c == 0)?]).trim().to_string())
    };
    let fabricante = campo(std::mem::offset_of!(STORAGE_DEVICE_DESCRIPTOR, VendorIdOffset)).unwrap_or_default();
    let modelo = campo(std::mem::offset_of!(STORAGE_DEVICE_DESCRIPTOR, ProductIdOffset)).unwrap_or_default();
    let t = if fabricante.eq_ignore_ascii_case("nvme") { modelo } else { format!("{fabricante} {modelo}") };
    Some(t.trim().to_string()).filter(|t| !t.is_empty())
}

pub fn leer(e: &mut Equipo) {
    e.discos = (0..MAXIMO)
        .filter_map(|numero| {
            Some(Disco {
                numero,
                nombre: nombre(&descriptor(numero)?)?,
            })
        })
        .collect();
}
