use crate::{buscar, origen, Ficha};
use enchufa_motor::{
    programas::{self, anterior, es_oficial, Conocido},
    tr,
};
use enchufa_sistema::version_fichero;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, Write},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, CERT_E_REVOCATION_FAILURE, CERT_E_REVOKED, CRYPT_E_REVOCATION_OFFLINE, ERROR_CANCELLED, HANDLE, TRUST_E_BAD_DIGEST, TRUST_E_NOSIGNATURE},
    Security::{
        Cryptography::{szOID_ORGANIZATION_NAME, CertGetNameStringW, CERT_NAME_ATTR_TYPE},
        WinTrust::*,
    },
    System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE},
    UI::{
        Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
};

const MAXIMO: u64 = 4 << 30;
const LEER: u32 = 1; // FILE_SHARE_READ: mientras está abierto, nadie puede cambiarlo ni borrarlo.

fn ancho(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

fn bloquear(ruta: &Path) -> Result<File, String> {
    std::fs::OpenOptions::new().read(true).share_mode(LEER).open(ruta).map_err(|e| tr!("No puedo abrir el archivo: {0}", e))
}

/// Titular del certificado si Windows da la firma por buena: contenido intacto, cadena de
/// confianza válida y ningún certificado revocado.
pub fn firma(ruta: &Path, f: &File) -> Result<String, String> {
    let r = ancho(ruta);
    let mut fichero = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: r.as_ptr(),
        hFile: f.as_raw_handle() as HANDLE,
        pgKnownSubject: std::ptr::null_mut(),
    };
    let mut d = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut fichero },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT,
        ..Default::default()
    };
    let mut accion = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // SAFETY: `d` y lo que apunta (`fichero`, `r`) viven hasta el cierre de más abajo.
    let c = unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut accion, (&raw mut d).cast()) };
    let titular = if c == 0 { organizacion(d.hWVTStateData) } else { None };
    d.dwStateAction = WTD_STATEACTION_CLOSE;
    // SAFETY: libera el estado de la llamada anterior con la misma estructura.
    unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut accion, (&raw mut d).cast()) };
    match c {
        0 => titular.ok_or_else(|| tr!("La firma es válida, pero no dice de quién es")),
        TRUST_E_NOSIGNATURE => Err(tr!("El archivo no está firmado")),
        TRUST_E_BAD_DIGEST => Err(tr!("El archivo ha cambiado después de firmarse")),
        CERT_E_REVOKED => Err(tr!("El fabricante retiró el certificado de este archivo")),
        CERT_E_REVOCATION_FAILURE | CRYPT_E_REVOCATION_OFFLINE => Err(tr!("No puedo comprobar si el certificado sigue en vigor. Hace falta internet")),
        c => Err(tr!("Windows no se fía de la firma ({0})", format!("0x{:08X}", c as u32))),
    }
}

fn organizacion(estado: HANDLE) -> Option<String> {
    // SAFETY: `estado` viene de una verificación correcta aún sin cerrar. Se comprueba cada puntero.
    unsafe {
        let p = WTHelperProvDataFromStateData(estado);
        if p.is_null() {
            return None;
        }
        let s = WTHelperGetProvSignerFromChain(p, 0, 0, 0);
        if s.is_null() || (*s).csCertChain == 0 || (*s).pasCertChain.is_null() {
            return None;
        }
        let cert = (*(*s).pasCertChain).pCert;
        if cert.is_null() {
            return None;
        }
        let mut b = [0u16; 256];
        let n = CertGetNameStringW(cert, CERT_NAME_ATTR_TYPE, 0, szOID_ORGANIZATION_NAME.cast(), b.as_mut_ptr(), b.len() as u32) as usize;
        (n > 1).then(|| String::from_utf16_lossy(&b[..n - 1]))
    }
}

fn huella(f: &File) -> Result<String, String> {
    let (mut f, mut h, mut b) = (f, Sha256::new(), vec![0u8; 1 << 20]);
    let mal = |e| tr!("No puedo abrir el archivo: {0}", e);
    f.rewind().map_err(mal)?;
    loop {
        match f.read(&mut b).map_err(mal)? {
            0 => break,
            n => h.update(&b[..n]),
        }
    }
    Ok(h.finalize().iter().map(|x| format!("{x:02x}")).collect())
}

/// Instalador ya comprobado. Mientras exista, su fichero está bloqueado contra cambios.
pub struct Paquete {
    pub ficha: Ficha,
    ruta: PathBuf,
    bloqueo: Option<File>,
    /// Carpeta temporal que se borra al terminar.
    carpeta: Option<PathBuf>,
}

impl Drop for Paquete {
    fn drop(&mut self) {
        self.bloqueo = None;
        if let Some(c) = &self.carpeta {
            let _ = std::fs::remove_dir_all(c);
        }
    }
}

/// Saca el único instalador del zip a una carpeta propia y nueva.
fn extraer(zip: File, taller: &Path) -> Result<(PathBuf, PathBuf), String> {
    let mal = |_| tr!("El zip está dañado o incompleto. Descárgalo otra vez");
    let mut z = zip::ZipArchive::new(zip).map_err(mal)?;
    let exes: Vec<usize> = (0..z.len())
        .filter(|i| z.name_for_index(*i).and_then(Result::ok).is_some_and(|n| n.to_lowercase().ends_with(".exe")))
        .collect();
    let [uno] = exes[..] else {
        return Err(tr!("Esperaba un solo instalador dentro del zip"));
    };
    let mut dentro = z.by_index(uno).map_err(|_| tr!("No puedo leer el zip"))?;
    if dentro.size() > MAXIMO {
        return Err(tr!("El instalador es demasiado grande"));
    }
    let sello = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let carpeta = taller.join(format!("paquete-{}-{sello}", std::process::id()));
    std::fs::create_dir_all(taller)
        .and_then(|()| std::fs::create_dir(&carpeta))
        .map_err(|e| tr!("No puedo preparar la carpeta: {0}", e))?;
    // El nombre lo pone Enchufa: el de dentro del zip no se usa como ruta.
    let ruta = carpeta.join("instalador.exe");
    let copia = File::create_new(&ruta).and_then(|mut f| std::io::copy(&mut (&mut dentro).take(MAXIMO), &mut f).and_then(|_| f.flush()));
    if let Err(e) = copia {
        let _ = std::fs::remove_dir_all(&carpeta);
        return Err(tr!("No puedo extraer el instalador: {0}", e));
    }
    Ok((ruta, carpeta))
}

/// Busca la descarga en `descargas`, y comprueba origen, firma, fabricante, producto y versión.
pub fn comprobar(c: &Conocido, descargas: &Path, taller: &Path) -> Result<Paquete, String> {
    let bajado = buscar(c, descargas).ok_or_else(|| tr!("No veo en Descargas ningún archivo de {0}", c.nombre))?;
    let nombre = bajado.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let origen = origen(&bajado);
    if let Some(o) = origen.as_deref().filter(|o| !es_oficial(o, c.dominio)) {
        return Err(tr!("{0} no viene de {1}, sino de {2}", nombre, c.dominio, o.split('/').nth(2).unwrap_or(&tr!("otro sitio"))));
    }
    let f = bloquear(&bajado)?;
    let (ruta, carpeta) = if nombre.to_lowercase().ends_with(".zip") {
        let (r, k) = extraer(f, taller)?;
        (r, Some(k))
    } else {
        (bajado, None)
    };
    // Desde aquí, cualquier salida con error borra la carpeta: lo hace `Paquete` al soltarse.
    let mut p = Paquete {
        ficha: Ficha {
            fichero: nombre,
            firmante: String::new(),
            version: String::new(),
            huella: String::new(),
            modulos: vec![],
            origen,
        },
        ruta,
        bloqueo: None,
        carpeta,
    };
    let f = bloquear(&p.ruta)?;
    p.ficha.firmante = firma(&p.ruta, &f)?;
    p.bloqueo = Some(f);
    if p.ficha.firmante != c.firmante {
        return Err(tr!("La firma es de «{0}», no de {1}", p.ficha.firmante, c.firmante));
    }
    let (version, producto) = version_fichero(&p.ruta).ok_or_else(|| tr!("El archivo no dice qué versión es"))?;
    if !producto.to_lowercase().starts_with(&c.nombre.to_lowercase()) {
        return Err(tr!("Está firmado por el fabricante, pero es otro programa: «{0}»", producto));
    }
    p.ficha.modulos = p.bloqueo.as_ref().map(|mut f| crate::nsis::modulos(&mut f)).unwrap_or_default();
    // Manda la versión del programa que trae dentro; la del paquete solo vale si no se puede leer.
    let version = programas::principal(c, &p.ficha.modulos).unwrap_or(version);
    if anterior(&version, c.segura) != Some(false) {
        return Err(tr!("Es la versión {0}, que tiene el fallo grave. Descarga una más nueva", version));
    }
    p.ficha.version = version;
    p.ficha.huella = p.bloqueo.as_ref().map(huella).transpose()?.unwrap_or_default();
    Ok(p)
}

fn lanzar(verbo: &str, que: &Path, datos: &str) -> Result<HANDLE, String> {
    let (v, q, d) = (ancho(verbo), ancho(que), ancho(datos));
    let mut i = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: v.as_ptr(),
        lpFile: q.as_ptr(),
        lpParameters: d.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: cadenas terminadas en cero que viven durante la llamada.
    if unsafe { ShellExecuteExW(&mut i) } == 0 {
        // SAFETY: consulta el último error del hilo.
        return Err(match unsafe { GetLastError() } {
            ERROR_CANCELLED => tr!("No has dado permiso a Windows, así que no he instalado nada"),
            c => tr!("Windows no ha podido abrirlo (código {0})", c),
        });
    }
    Ok(i.hProcess)
}

impl Paquete {
    /// Lanza el instalador, que pide permiso con el aviso de Windows, y espera a que se cierre.
    /// Devuelve su código de salida. El fichero sigue ahí y bloqueado: algunos instaladores
    /// continúan desde otro proceso, así que solo se borra al soltar el paquete.
    pub fn instalar(&self, abierto: impl FnOnce()) -> Result<Option<u32>, String> {
        let h = lanzar("runas", &self.ruta, "")?;
        abierto();
        Ok(esperar(h))
    }
}

/// Espera a que el proceso termine y devuelve su código.
fn esperar(h: HANDLE) -> Option<u32> {
    if h.is_null() {
        return None;
    }
    let mut c = 0;
    // SAFETY: `h` es el proceso recién creado; se cierra una sola vez.
    let bien = unsafe {
        WaitForSingleObject(h, INFINITE);
        let b = GetExitCodeProcess(h, &mut c);
        CloseHandle(h);
        b
    };
    (bien != 0).then_some(c)
}

/// Abre este mismo programa con permisos de administrador y espera a que acabe. El aviso de Windows
/// sale siempre. Los datos los escribe Enchufa: aquí no llega texto de la interfaz sin comprobar.
pub fn con_permiso(datos: &str) -> Result<Option<u32>, String> {
    let yo = std::env::current_exe().map_err(|e| tr!("Windows no ha podido abrirlo (código {0})", e))?;
    lanzar("runas", &yo, datos).map(esperar)
}

/// Abre en el navegador la página oficial, que está escrita en el código.
pub fn abrir_web(c: &Conocido) -> Result<(), String> {
    let h = lanzar("open", Path::new(c.web), "")?;
    if !h.is_null() {
        // SAFETY: identificador devuelto por Windows que no se usa más.
        unsafe { CloseHandle(h) };
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use enchufa_motor::programas::CONOCIDOS;

    fn edge() -> Option<PathBuf> {
        [
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        ]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
    }
    fn carpeta(n: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("enchufa-prueba-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        std::fs::create_dir_all(&c).expect("carpeta");
        c
    }
    fn leer_firma(p: &Path) -> Result<String, String> {
        firma(p, &bloquear(p)?)
    }

    #[test]
    fn acepta_una_firma_buena_y_rechaza_un_byte_cambiado() {
        let Some(e) = edge() else { return };
        assert_eq!(leer_firma(&e).as_deref(), Ok("Microsoft Corporation"));
        let copia = carpeta("byte").join("x.exe");
        let mut b = std::fs::read(&e).expect("leer");
        let medio = b.len() / 2;
        b[medio] ^= 1;
        std::fs::write(&copia, b).expect("escribir");
        assert!(leer_firma(&copia).is_err_and(|e| e.contains("ha cambiado")));
    }
    #[test]
    fn rechaza_lo_que_no_esta_firmado() {
        let yo = std::env::current_exe().expect("ruta");
        assert!(leer_firma(&yo).is_err_and(|e| e.contains("no está firmado")));
    }
    #[test]
    fn un_archivo_de_otro_fabricante_no_pasa_y_no_deja_restos() {
        let Some(e) = edge() else { return };
        let (d, t) = (carpeta("otro"), carpeta("taller"));
        let mut z = zip::ZipWriter::new(File::create(d.join("GCC_99.zip")).expect("zip"));
        z.start_file("..\\..\\malo.exe", zip::write::SimpleFileOptions::default()).expect("entrada");
        z.write_all(&std::fs::read(e).expect("leer")).expect("escribir");
        z.finish().expect("cerrar");
        let r = comprobar(&CONOCIDOS[0], &d, &t).map(|p| p.ficha.clone());
        assert!(r.as_ref().is_err_and(|e| e.contains("Microsoft Corporation")), "{r:?}");
        assert_eq!(std::fs::read_dir(&t).expect("taller").count(), 0);
        assert!(!d.join("malo.exe").exists());
    }
    #[test]
    fn mira_de_donde_viene() {
        let d = carpeta("origen");
        std::fs::write(d.join("GCC_1.exe"), b"x").expect("fichero");
        std::fs::write(d.join("GCC_1.exe:Zone.Identifier"), "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://malo.es/GCC_1.exe\r\n").expect("origen");
        let r = comprobar(&CONOCIDOS[0], &d, &d).map(|p| p.ficha.clone());
        assert!(r.is_err_and(|e| e.contains("malo.es")));
    }
    /// Solo en la CI: en un equipo normal saldría el aviso de permisos de Windows.
    #[test]
    fn lanza_avisa_y_devuelve_el_codigo() {
        if std::env::var_os("CI").is_none() {
            return;
        }
        for (programa, codigo) in [("whoami.exe", 0), ("where.exe", 2)] {
            let p = Paquete {
                ficha: Ficha {
                    fichero: String::new(),
                    firmante: String::new(),
                    version: String::new(),
                    huella: String::new(),
                    modulos: vec![],
                    origen: None,
                },
                ruta: Path::new(r"C:\Windows\System32").join(programa),
                bloqueo: None,
                carpeta: None,
            };
            let mut abierto = false;
            assert_eq!(p.instalar(|| abierto = true), Ok(Some(codigo)), "{programa}");
            assert!(abierto);
        }
    }
    #[test]
    fn calcula_la_huella() {
        let p = carpeta("huella").join("x.bin");
        std::fs::write(&p, b"abc").expect("escribir");
        assert_eq!(huella(&bloquear(&p).expect("abrir")).as_deref(), Ok("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    }
    #[test]
    fn mientras_se_comprueba_nadie_lo_cambia() {
        let p = carpeta("bloqueo").join("x.bin");
        std::fs::write(&p, b"a").expect("escribir");
        let f = bloquear(&p).expect("abrir");
        assert!(std::fs::write(&p, b"b").is_err() && std::fs::remove_file(&p).is_err());
        drop(f);
        assert!(std::fs::write(&p, b"b").is_ok());
    }
}
