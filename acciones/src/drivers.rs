//! Lo que `motor::cambio` necesita de Windows para cambiar un driver y volver atrás. Se ejecuta con
//! permisos de administrador. Usa `pnputil`, la herramienta de Windows, y nunca lee sus mensajes,
//! que cambian con el idioma: solo su código de salida y el estado real del dispositivo.
use enchufa_motor::{
    cambio::{Banco, Cambio},
    modelo::Dispositivo,
    tr,
};
use std::{
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows::Win32::{
    Networking::NetworkListManager::{INetworkListManager, NetworkListManager},
    System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, LocalFree, ERROR_ALREADY_EXISTS},
    Security::{
        Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT},
        IsWellKnownSid, WinBuiltinAdministratorsSid, WinLocalSystemSid, OWNER_SECURITY_INFORMATION, SECURITY_ATTRIBUTES,
    },
    Storage::FileSystem::{CreateDirectoryW, GetDiskFreeSpaceExW},
    System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
};

const SIN_VENTANA: u32 = 0x0800_0000;
const LIBRE: u64 = 2 << 30;
/// Administradores y el sistema, todo; los demás, leer. El dueño es el grupo de administradores.
const PERMISOS: &str = "O:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";

fn ancho(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
fn windows() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
}

/// Crea una carpeta en la que solo pueden escribir los administradores. Si ya existe, comprueba
/// que la hizo uno de ellos: otro programa podría haberla preparado antes para meter su driver.
pub fn carpeta_protegida(ruta: &Path) -> Result<(), String> {
    let (r, sddl, mut sd) = (ancho(ruta), ancho(PERMISOS), std::ptr::null_mut());
    // SAFETY: cadenas terminadas en cero; `sd` recibe un bloque que se libera más abajo.
    if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut sd, std::ptr::null_mut()) } == 0 {
        return Err(tr!("Error interno"));
    }
    let sa = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };
    // SAFETY: `sa` y `r` viven durante la llamada, y el error se lee justo después.
    let (hecha, error) = unsafe { (CreateDirectoryW(r.as_ptr(), &sa) != 0, GetLastError()) };
    // SAFETY: lo reservó la conversión de arriba.
    unsafe { LocalFree(sd) };
    match hecha {
        true => Ok(()),
        false if error == ERROR_ALREADY_EXISTS && de_confianza(ruta) => Ok(()),
        false if error == ERROR_ALREADY_EXISTS => Err(tr!("La carpeta de copias no es de fiar: la ha creado otro usuario")),
        false => Err(tr!("No puedo preparar la carpeta: {0}", std::io::Error::from_raw_os_error(error as i32))),
    }
}

/// Es una carpeta de verdad, no un enlace, y su dueño es el sistema o el grupo de administradores.
fn de_confianza(ruta: &Path) -> bool {
    if !std::fs::symlink_metadata(ruta).is_ok_and(|m| m.is_dir()) {
        return false;
    }
    let (r, mut dueno, mut sd) = (ancho(ruta), std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: `dueno` apunta dentro de `sd`, que se libera después de usarlo.
    unsafe {
        let e = GetNamedSecurityInfoW(
            r.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut dueno,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut sd,
        );
        let bien = e == 0 && !dueno.is_null() && (IsWellKnownSid(dueno, WinBuiltinAdministratorsSid) != 0 || IsWellKnownSid(dueno, WinLocalSystemSid) != 0);
        LocalFree(sd);
        bien
    }
}

fn pnputil(orden: &[&std::ffi::OsStr]) -> Result<(), String> {
    let s = Command::new(windows().join(r"System32\pnputil.exe"))
        .args(orden)
        .creation_flags(SIN_VENTANA)
        .output()
        .map_err(|e| tr!("Windows no ha podido abrirlo (código {0})", e))?;
    match s.status.code() {
        // 3010: bien, a falta de reiniciar. 259: el paquete ya estaba y no hay dispositivos que cambiar.
        Some(0 | 259 | 3010) => Ok(()),
        c => Err(tr!("Windows no ha podido con el paquete de drivers (código {0})", c.unwrap_or(-1))),
    }
}

/// Añade un paquete a Windows y lo pone en los dispositivos para los que sea la mejor opción.
pub fn poner(inf: &Path) -> Result<(), String> {
    pnputil(&["/add-driver".as_ref(), inf.as_os_str(), "/install".as_ref()])
}

fn infs(carpeta: &Path) -> Vec<PathBuf> {
    let es = |p: &PathBuf| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("inf"));
    std::fs::read_dir(carpeta).into_iter().flatten().flatten().map(|f| f.path()).filter(es).collect()
}

/// `raiz` guarda el diario y las copias. `instalar` es lo único que cambia según de dónde venga el driver.
pub struct Pc<F> {
    raiz: PathBuf,
    instalar: Option<F>,
}

impl<F: FnOnce() -> Result<(), String>> Pc<F> {
    pub fn nuevo(raiz: &Path, instalar: F) -> Result<Self, String> {
        carpeta_protegida(raiz)?;
        carpeta_protegida(&raiz.join("copias"))?;
        Ok(Self {
            raiz: raiz.into(),
            instalar: Some(instalar),
        })
    }
}

pub fn diario(raiz: &Path) -> PathBuf {
    raiz.join("cambio.json")
}

/// El último cambio, si lo hay. Un fichero dañado es un error, no «no había nada».
pub fn ultimo(raiz: &Path) -> Result<Option<Cambio>, String> {
    let mal = |e: String| tr!("No puedo leer el diario del último cambio: {0}", e);
    match std::fs::read_to_string(diario(raiz)) {
        Ok(t) => serde_json::from_str(&t).map(Some).map_err(|e| mal(e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(mal(e.to_string())),
    }
}

impl<F: FnOnce() -> Result<(), String>> Banco for Pc<F> {
    fn ahora(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
    }
    fn guardar(&mut self, c: &Cambio) -> Result<(), String> {
        use std::io::Write;
        let (fin, tmp) = (diario(&self.raiz), self.raiz.join("cambio.tmp"));
        let escribir = || {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&serde_json::to_vec_pretty(c)?)?;
            // Hasta que no está en el disco de verdad no se sigue: es lo que se leerá tras un apagón.
            f.sync_all()?;
            drop(f);
            std::fs::rename(&tmp, &fin)
        };
        escribir().map_err(|e| tr!("No puedo escribir el diario: {0}", e))
    }
    fn preparado(&mut self) -> Result<(), String> {
        let mut s = SYSTEM_POWER_STATUS::default();
        // SAFETY: rellena la estructura local.
        if unsafe { GetSystemPowerStatus(&mut s) } != 0 && s.ACLineStatus == 0 {
            return Err(tr!("Enchufa el PC a la corriente antes de cambiar un driver"));
        }
        if enchufa_sistema::reinicio().windows {
            return Err(tr!("Hay un reinicio pendiente. Reinicia antes de cambiar un driver"));
        }
        let (r, mut libre) = (ancho(windows()), 0u64);
        // SAFETY: ruta terminada en cero; los punteros que no interesan pueden ser nulos.
        if unsafe { GetDiskFreeSpaceExW(r.as_ptr(), &mut libre, std::ptr::null_mut(), std::ptr::null_mut()) } != 0 && libre < LIBRE {
            return Err(tr!("Hacen falta al menos 2 GB libres en el disco de Windows"));
        }
        Ok(())
    }
    fn mirar(&mut self, id: &str) -> Option<Dispositivo> {
        enchufa_sistema::dispositivo(id)
    }
    fn paquetes(&mut self) -> Vec<String> {
        infs(&windows().join("INF"))
            .iter()
            .filter_map(|p| p.file_name()?.to_str().map(str::to_lowercase))
            .filter(|n| n.starts_with("oem"))
            .collect()
    }
    fn conectado(&mut self) -> bool {
        // SAFETY: cada inicio correcto se cierra aquí mismo, después de soltar la interfaz.
        unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED);
            let r = CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL).and_then(|n| n.IsConnected());
            if com.is_ok() {
                CoUninitialize();
            }
            r.is_ok_and(|b| b.as_bool())
        }
    }
    fn copiar(&mut self, inf: &str) -> Result<String, String> {
        let k = self
            .raiz
            .join("copias")
            .join(format!("{}-{}", SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos()), inf.trim_end_matches(".inf")));
        std::fs::create_dir(&k).map_err(|e| tr!("No puedo preparar la carpeta: {0}", e))?;
        pnputil(&["/export-driver".as_ref(), inf.as_ref(), k.as_os_str()])?;
        // Sin su `.inf` y su catálogo firmado, Windows no aceptaría la copia el día que haga falta.
        let catalogo = std::fs::read_dir(&k)
            .into_iter()
            .flatten()
            .flatten()
            .any(|f| f.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("cat")));
        if infs(&k).len() != 1 || !catalogo {
            return Err(tr!("La copia no está completa"));
        }
        Ok(k.to_string_lossy().into_owned())
    }
    fn instalar(&mut self) -> Result<(), String> {
        self.instalar.take().map_or(Ok(()), |f| f())
    }
    fn quitar(&mut self, inf: &str) -> Result<(), String> {
        pnputil(&["/delete-driver".as_ref(), inf.as_ref(), "/uninstall".as_ref(), "/force".as_ref()])?;
        pnputil(&["/scan-devices".as_ref()])
    }
    fn reponer(&mut self, copia: &str) -> Result<(), String> {
        match &infs(Path::new(copia))[..] {
            [uno] => poner(uno),
            _ => Err(tr!("La copia no está completa")),
        }
    }
    fn esperar_un_segundo(&mut self) {
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Con drivers de verdad en un Windows de verdad. Solo en la CI, que se tira después: la prepara
/// `herramientas/drivers-de-prueba.ps1`, y sin ella no hacen nada.
#[cfg(test)]
mod pruebas {
    use super::*;
    use enchufa_motor::cambio::{cambiar, recuperar, Fase, Final};
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;

    const SISTEMA: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x4d36e97d_e325_11ce_bfc1_08002be10318);
    const ID: &str = r"ROOT\ENCHUFAPRUEBA\0000";

    /// Añade a Windows un dispositivo que no existe, para no tocar los de la máquina.
    fn crear_dispositivo() {
        let (nombre, hw) = (ancho("ENCHUFAPRUEBA"), [ancho(r"Root\EnchufaPrueba"), vec![0]].concat());
        // SAFETY: secuencia documentada para registrar un dispositivo; cada paso se comprueba.
        unsafe {
            let l = SetupDiCreateDeviceInfoList(&SISTEMA, std::ptr::null_mut());
            let mut d = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            assert_ne!(
                SetupDiCreateDeviceInfoW(l, nombre.as_ptr(), &SISTEMA, std::ptr::null(), std::ptr::null_mut(), DICD_GENERATE_ID, &mut d),
                0,
                "crear {}",
                GetLastError()
            );
            assert_ne!(
                SetupDiSetDeviceRegistryPropertyW(l, &mut d, SPDRP_HARDWAREID, hw.as_ptr().cast(), (hw.len() * 2) as u32),
                0,
                "identificador {}",
                GetLastError()
            );
            assert_ne!(SetupDiCallClassInstaller(DIF_REGISTERDEVICE, l, &d), 0, "registrar {}", GetLastError());
            SetupDiDestroyDeviceInfoList(l);
        }
    }
    fn version() -> (String, Option<u32>) {
        enchufa_sistema::dispositivo(ID).map(|d| (d.version, d.problema)).unwrap_or_default()
    }

    #[test]
    fn cambia_un_driver_de_verdad_y_vuelve_atras() {
        let Some(k) = std::env::var_os("ENCHUFA_DRIVERS").map(PathBuf::from) else { return };
        let raiz = std::env::temp_dir().join(format!("enchufa-cambio-{}", std::process::id()));
        let v = |n: &str| k.join(n).join("prueba.inf");
        let con = |n: &str| {
            let p = v(n);
            Pc::nuevo(&raiz, move || poner(&p)).expect("carpeta")
        };
        crear_dispositivo();
        poner(&v("uno")).expect("el primero");
        assert_eq!(version(), ("1.0.0.0".into(), None));

        // El nuevo no arranca: tiene que volver el primero, y no quedar rastro del malo.
        let antes = con("malo").paquetes();
        let c = cambiar(&mut con("malo"), ID);
        println!("{c:#?}");
        assert_eq!((c.fase, version()), (Fase::Fin(Final::Vuelto), ("1.0.0.0".into(), None)));
        assert_eq!(con("malo").paquetes().len(), antes.len());

        // El nuevo funciona.
        let c = cambiar(&mut con("dos"), ID);
        println!("{c:#?}");
        assert_eq!((c.fase, version()), (Fase::Fin(Final::Hecho), ("2.0.0.0".into(), None)));
        assert_eq!(ultimo(&raiz).expect("diario"), Some(c.clone()));

        // Uno más antiguo: Windows no lo pone, y se dice.
        let c = cambiar(&mut con("uno"), ID);
        println!("{c:#?}");
        assert_eq!((c.fase, version().0), (Fase::Fin(Final::SinCambios), "2.0.0.0".into()));

        // Apagón justo después de instalar el malo, y además el anterior ya no está en Windows.
        let mut b = con("malo");
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cambiar(&mut Apagon(&mut b), ID)));
        assert!(r.is_err(), "{r:#?}");
        assert_ne!(version().1, None, "el malo está puesto");
        let corte = ultimo(&raiz).expect("diario").expect("hay uno");
        assert_eq!(corte.fase, Fase::Instalando);
        pnputil(&["/delete-driver".as_ref(), corte.inf.as_ref(), "/force".as_ref()]).expect("quitar el anterior");
        let c = recuperar(&mut con("malo"), corte);
        println!("{c:#?}");
        assert_eq!((c.fase, version()), (Fase::Fin(Final::Vuelto), ("2.0.0.0".into(), None)));
    }

    /// Se apaga nada más instalar, antes de probar.
    struct Apagon<'a, B>(&'a mut B);
    impl<B: Banco> Banco for Apagon<'_, B> {
        fn ahora(&self) -> i64 {
            self.0.ahora()
        }
        fn guardar(&mut self, c: &Cambio) -> Result<(), String> {
            self.0.guardar(c)
        }
        fn preparado(&mut self) -> Result<(), String> {
            self.0.preparado()
        }
        fn mirar(&mut self, id: &str) -> Option<Dispositivo> {
            self.0.mirar(id)
        }
        fn paquetes(&mut self) -> Vec<String> {
            self.0.paquetes()
        }
        fn conectado(&mut self) -> bool {
            self.0.conectado()
        }
        fn copiar(&mut self, i: &str) -> Result<String, String> {
            self.0.copiar(i)
        }
        fn instalar(&mut self) -> Result<(), String> {
            self.0.instalar()?;
            std::panic::resume_unwind(Box::new("apagón"))
        }
        fn quitar(&mut self, i: &str) -> Result<(), String> {
            self.0.quitar(i)
        }
        fn reponer(&mut self, k: &str) -> Result<(), String> {
            self.0.reponer(k)
        }
        fn esperar_un_segundo(&mut self) {}
    }

    #[test]
    fn no_usa_una_carpeta_que_ha_preparado_otro() {
        if std::env::var_os("CI").is_none() {
            return;
        }
        let k = std::env::temp_dir().join(format!("enchufa-protegida-{}", std::process::id()));
        carpeta_protegida(&k).expect("la crea");
        carpeta_protegida(&k).expect("la reconoce");
        assert!(!de_confianza(&std::env::temp_dir().join("no-existe")));
        let ajena = std::env::temp_dir().join(format!("enchufa-ajena-{}", std::process::id()));
        std::fs::create_dir(&ajena).expect("ajena");
        let dueno = Command::new("icacls").arg(&ajena).args(["/setowner", "Guest"]).output().expect("icacls");
        assert!(dueno.status.success());
        assert!(carpeta_protegida(&ajena).is_err());
    }
}
