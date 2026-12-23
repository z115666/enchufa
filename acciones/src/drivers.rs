//! Lo que `motor::cambio` necesita de Windows para cambiar un driver y volver atrás. Se ejecuta con
//! permisos de administrador. Usa `pnputil`, la herramienta de Windows, y nunca lee sus mensajes,
//! que cambian con el idioma: solo su código de salida y el estado real del dispositivo.
use crate::wu;
use enchufa_motor::{
    cambio::{self, Banco, Cambio, Punto},
    modelo::Dispositivo,
    tr,
};
use std::{
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows::Win32::{
    Networking::NetworkListManager::{INetworkListManager, NetworkListManager},
    System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED},
};
use windows_sys::Win32::{
    Devices::DeviceAndDriverInstallation::{UpdateDriverForPlugAndPlayDevicesW, INSTALLFLAG_FORCE, INSTALLFLAG_NONINTERACTIVE},
    Foundation::{GetLastError, LocalFree, ERROR_ALREADY_EXISTS},
    Security::{
        Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT},
        IsWellKnownSid, WinBuiltinAdministratorsSid, WinLocalSystemSid, OWNER_SECURITY_INFORMATION, SECURITY_ATTRIBUTES,
    },
    Storage::FileSystem::{CreateDirectoryW, GetDiskFreeSpaceExW},
    System::{
        Com::CoTaskMemFree,
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        SystemInformation::GetSystemWindowsDirectoryW,
    },
    UI::Shell::{FOLDERID_ProgramData, SHGetKnownFolderPath},
};

const DIARIO: &str = "cambio.json";
const HISTORIAL: &str = "historial.json";
const SIN_VENTANA: u32 = 0x0800_0000;
const LIBRE: u64 = 2 << 30;
/// Administradores y el sistema, todo; los demás, leer. El dueño es el grupo de administradores.
const PERMISOS: &str = "O:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";

fn ancho(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
/// La carpeta de Windows, preguntada a Windows. Una variable de entorno la puede cambiar cualquier
/// programa, y esto se ejecuta con permisos de administrador.
fn windows() -> PathBuf {
    let mut b = [0u16; 260];
    // SAFETY: `b` tiene los caracteres que se declaran.
    let n = unsafe { GetSystemWindowsDirectoryW(b.as_mut_ptr(), b.len() as u32) } as usize;
    PathBuf::from(if n == 0 || n >= b.len() { r"C:\Windows".into() } else { String::from_utf16_lossy(&b[..n]) })
}

/// Carpeta del diario y las copias, igual para todos los usuarios del equipo.
pub fn raiz() -> Option<PathBuf> {
    let mut p = std::ptr::null_mut();
    // SAFETY: Windows reserva el texto, que termina en cero y se libera después de copiarlo.
    unsafe {
        let r = SHGetKnownFolderPath(&FOLDERID_ProgramData, 0, std::ptr::null_mut(), &mut p);
        let t = (r == 0 && !p.is_null()).then(|| {
            let n = (0..).take_while(|i| *p.add(*i) != 0).count();
            PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(p, n))).join("Enchufa")
        });
        CoTaskMemFree(p.cast());
        t
    }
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

/// Devuelve si hay que reiniciar para terminar.
fn pnputil(orden: &[&std::ffi::OsStr]) -> Result<bool, String> {
    let s = Command::new(windows().join(r"System32\pnputil.exe"))
        .args(orden)
        .creation_flags(SIN_VENTANA)
        .output()
        .map_err(|e| tr!("Windows no ha podido abrirlo (código {0})", e))?;
    match s.status.code() {
        // 3010: bien, a falta de reiniciar. 259: el paquete ya estaba y no hay dispositivos que cambiar.
        Some(c @ (0 | 259 | 3010)) => Ok(c == 3010),
        c => Err(tr!("Windows no ha podido con el paquete de drivers (código {0})", c.unwrap_or(-1))),
    }
}

/// Añade un paquete a Windows y lo pone en los dispositivos para los que sea la mejor opción.
pub fn poner(inf: &Path) -> Result<bool, String> {
    pnputil(&["/add-driver".as_ref(), inf.as_os_str(), "/install".as_ref()])
}

fn infs(carpeta: &Path) -> Vec<PathBuf> {
    let es = |p: &PathBuf| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("inf"));
    std::fs::read_dir(carpeta).into_iter().flatten().flatten().map(|f| f.path()).filter(es).collect()
}

/// De dónde viene el driver nuevo. Es lo único que cambia de un caso a otro.
pub trait Origen {
    /// No toca ningún dispositivo.
    fn descargar(&mut self) -> Result<(), String>;
    /// Devuelve si hay que reiniciar para terminar.
    fn instalar(&mut self) -> Result<bool, String>;
}
/// Para recuperar o volver atrás, que no instalan nada nuevo.
pub struct Ninguno;
impl Origen for Ninguno {
    fn descargar(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn instalar(&mut self) -> Result<bool, String> {
        Ok(false)
    }
}

/// `raiz` guarda el diario y las copias.
pub struct Pc<O> {
    raiz: PathBuf,
    pub origen: O,
}

impl<O: Origen> Pc<O> {
    pub fn nuevo(raiz: &Path, origen: O) -> Result<Self, String> {
        carpeta_protegida(raiz)?;
        carpeta_protegida(&raiz.join("copias"))?;
        Ok(Self { raiz: raiz.into(), origen })
    }
    pub fn con<P: Origen>(self, origen: P) -> Pc<P> {
        Pc { raiz: self.raiz, origen }
    }
}

/// Escribe el fichero entero o no lo cambia, aunque se vaya la luz.
fn escribir(raiz: &Path, nombre: &str, que: &impl serde::Serialize) -> Result<(), String> {
    use std::io::Write;
    let tmp = raiz.join(format!("{nombre}.tmp"));
    let hacer = || {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&serde_json::to_vec_pretty(que)?)?;
        // Hasta que no está en el disco de verdad no se sigue: es lo que se leerá tras un apagón.
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, raiz.join(nombre))
    };
    hacer().map_err(|e| tr!("No puedo escribir el diario: {0}", e))
}

fn leer<T: serde::de::DeserializeOwned>(ruta: &Path) -> Result<Option<T>, String> {
    let mal = |e: String| tr!("No puedo leer el diario del último cambio: {0}", e);
    match std::fs::read_to_string(ruta) {
        Ok(t) => serde_json::from_str(&t).map(Some).map_err(|e| mal(e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(mal(e.to_string())),
    }
}

/// El último cambio, si lo hay. Un fichero dañado es un error, no «no había nada».
pub fn ultimo(raiz: &Path) -> Result<Option<Cambio>, String> {
    leer(&raiz.join(DIARIO))
}

/// Cambios terminados, del más antiguo al más reciente.
pub fn historial(raiz: &Path) -> Vec<Cambio> {
    leer(&raiz.join(HISTORIAL)).ok().flatten().unwrap_or_default()
}

/// Guarda un cambio terminado, o sustituye lo que se sabía de él.
fn apuntar(raiz: &Path, c: &Cambio) -> Result<(), String> {
    let mut v = historial(raiz);
    v.retain(|x| x.inicio() != c.inicio());
    v.push(c.clone());
    escribir(raiz, HISTORIAL, &v.split_off(v.len().saturating_sub(100)))
}

/// Borra las copias que ya no sirven para volver: las de cambios que no quedaron puestos y las que
/// tienen más de tres meses. La del último cambio no se toca nunca.
fn limpiar_copias(raiz: &Path, ahora: i64) {
    let actual = ultimo(raiz).ok().flatten().and_then(|c| c.copia);
    let sirven: Vec<PathBuf> = historial(raiz)
        .into_iter()
        .filter(|c| c.fase == cambio::Fase::Fin(cambio::Final::Hecho) && ahora - c.inicio() < 90 * 86_400)
        .filter_map(|c| c.copia)
        .chain(actual)
        .map(PathBuf::from)
        .collect();
    for f in std::fs::read_dir(raiz.join("copias")).into_iter().flatten().flatten() {
        if f.file_type().is_ok_and(|t| t.is_dir()) && !sirven.contains(&f.path()) {
            let _ = std::fs::remove_dir_all(f.path());
        }
    }
}

/// Mientras exista, no puede haber otro cambio a la vez. Windows lo suelta aunque el proceso muera.
struct Cerrojo(#[allow(dead_code)] std::fs::File);
impl Cerrojo {
    fn echar(raiz: &Path) -> Result<Self, String> {
        let f = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(raiz.join("cerrojo"));
        f.map(Self).map_err(|_| tr!("Ya hay otro cambio de driver en marcha"))
    }
}
/// Hay un cambio trabajando ahora mismo.
pub fn en_marcha(raiz: &Path) -> bool {
    // 32: otro proceso lo tiene abierto en exclusiva.
    std::fs::File::open(raiz.join("cerrojo")).is_err_and(|e| e.raw_os_error() == Some(32))
}

/// Punto de entrada con permisos de administrador. Lo único que recibe es una orden, el identificador
/// de la actualización y el idioma: el driver y el dispositivo los vuelve a buscar aquí, para no
/// fiarse de lo que diga un proceso sin permisos. Todo lo que pasa queda en el diario.
pub fn atender(orden: &str, oferta: &str) -> Result<(), String> {
    let raiz = raiz().ok_or_else(|| tr!("Error interno"))?;
    let mut b = Pc::nuevo(&raiz, Ninguno)?;
    let _cerrojo = Cerrojo::echar(&raiz)?;
    let _com = wu::Com::iniciar();
    let antes = ultimo(&raiz)?;
    let c = match (orden, antes) {
        ("--cambiar", Some(c)) if c.a_medias() => return Err(tr!("Antes hay que terminar el cambio que quedó a medias en {0}", c.nombre)),
        ("--cambiar", _) if es_guid(oferta) => {
            limpiar_copias(&raiz, b.ahora());
            let mut c = Cambio::empezar(&mut b, oferta)?;
            match wu::DeWindowsUpdate::buscar(oferta) {
                Err(e) => c.dejarlo(&mut b, e),
                Ok((origen, d)) => {
                    (c.dispositivo, c.nombre) = (d.id, d.nombre);
                    cambio::cambiar(&mut b.con(origen), c)
                }
            }
        }
        ("--recuperar", Some(c)) => cambio::recuperar(&mut b, c),
        ("--volver", Some(c)) => cambio::deshacer(&mut b, c),
        _ => return Err(tr!("Error interno")),
    };
    if c.a_medias() {
        return Ok(()); // Falta reiniciar: se apuntará cuando acabe.
    }
    apuntar(&raiz, &c)
}

fn es_guid(t: &str) -> bool {
    t.len() == 36 && t.char_indices().all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) { c == '-' } else { c.is_ascii_hexdigit() })
}

impl<O: Origen> Banco for Pc<O> {
    fn ahora(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
    }
    fn guardar(&mut self, c: &Cambio) -> Result<(), String> {
        escribir(&self.raiz, DIARIO, c)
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
    fn descargar(&mut self) -> Result<(), String> {
        self.origen.descargar()
    }
    fn punto(&mut self) -> Punto {
        crate::punto::crear()
    }
    fn instalar(&mut self) -> Result<bool, String> {
        self.origen.instalar()
    }
    fn quitar(&mut self, inf: &str) -> Result<(), String> {
        pnputil(&["/delete-driver".as_ref(), inf.as_ref(), "/uninstall".as_ref(), "/force".as_ref()])?;
        pnputil(&["/scan-devices".as_ref()]).map(|_| ())
    }
    fn reponer(&mut self, copia: &str, dispositivo: &str) -> Result<(), String> {
        let v = infs(Path::new(copia));
        let [inf] = &v[..] else {
            return Err(tr!("La copia no está completa"));
        };
        poner(inf)?;
        // Windows prefiere el más moderno. Si el que falla sigue ahí, hay que imponer la copia.
        let modelo = enchufa_sistema::modelos(dispositivo).into_iter().next().ok_or_else(|| tr!("El dispositivo ha dejado de aparecer"))?;
        let (m, r, mut reinicio) = (ancho(modelo), ancho(inf), 0);
        // SAFETY: cadenas terminadas en cero que viven durante la llamada; el error se lee justo después.
        let (bien, error) = unsafe {
            let x = UpdateDriverForPlugAndPlayDevicesW(std::ptr::null_mut(), m.as_ptr(), r.as_ptr(), INSTALLFLAG_FORCE | INSTALLFLAG_NONINTERACTIVE, &mut reinicio);
            (x != 0, GetLastError())
        };
        if bien {
            Ok(())
        } else {
            Err(tr!("Windows no ha podido con el paquete de drivers (código {0})", error))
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
    struct Inf(PathBuf);
    impl Origen for Inf {
        fn descargar(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn instalar(&mut self) -> Result<bool, String> {
            poner(&self.0)
        }
    }
    fn id() -> Cambio {
        Cambio {
            dispositivo: ID.into(),
            ..Default::default()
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
        let con = |n: &str| Pc::nuevo(&raiz, Inf(v(n))).expect("carpeta");
        crear_dispositivo();
        poner(&v("uno")).expect("el primero");
        assert_eq!(version(), ("1.0.0.0".into(), None));

        // El nuevo no arranca: tiene que volver el primero, y no quedar rastro del malo.
        let antes = con("malo").paquetes();
        let c = cambiar(&mut con("malo"), id());
        println!("{c:#?}");
        assert_eq!((c.fase, version()), (Fase::Fin(Final::Vuelto), ("1.0.0.0".into(), None)));
        assert_eq!(con("malo").paquetes().len(), antes.len());

        // El nuevo funciona.
        let c = cambiar(&mut con("dos"), id());
        println!("{c:#?}");
        assert_eq!((c.fase, version()), (Fase::Fin(Final::Hecho), ("2.0.0.0".into(), None)));
        assert_eq!(ultimo(&raiz).expect("diario"), Some(c.clone()));

        // Uno más antiguo: Windows no lo pone, y se dice.
        let c = cambiar(&mut con("uno"), id());
        println!("{c:#?}");
        assert_eq!((c.fase, version().0), (Fase::Fin(Final::SinCambios), "2.0.0.0".into()));

        // Apagón justo después de instalar el malo, y además el anterior ya no está en Windows.
        let mut b = con("malo");
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cambiar(&mut Apagon(&mut b), id())));
        assert!(r.is_err(), "{r:#?}");
        assert_ne!(version().1, None, "el malo está puesto");
        let corte = ultimo(&raiz).expect("diario").expect("hay uno");
        assert_eq!(corte.fase, Fase::Instalando);
        pnputil(&["/delete-driver".as_ref(), corte.inf.as_ref(), "/force".as_ref()]).expect("quitar el anterior");
        let c = recuperar(&mut con("malo"), corte);
        println!("{c:#?}");
        assert_eq!((c.fase, version()), (Fase::Fin(Final::Vuelto), ("2.0.0.0".into(), None)));

        // El malo ya estaba en Windows antes de empezar: no es nuestro, así que no se borra, pero hay que
        // conseguir que el dispositivo deje de usarlo.
        pnputil(&["/add-driver".as_ref(), v("malo").as_os_str()]).expect("dejarlo preparado");
        let antes = con("malo").paquetes().len();
        let c = cambiar(&mut con("malo"), id());
        println!("{c:#?}");
        assert_eq!((c.fase, version()), (Fase::Fin(Final::Vuelto), ("2.0.0.0".into(), None)));
        assert_eq!(con("malo").paquetes().len(), antes);

        // Lo mismo por la puerta por la que entra la app, con su carpeta de verdad.
        let real = super::raiz().expect("carpeta de datos");
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cambiar(&mut Apagon(&mut Pc::nuevo(&real, Inf(v("malo"))).expect("carpeta")), id())));
        assert!(r.is_err());
        let nadie = "00000000-0000-0000-0000-000000000000";
        assert!(atender("--cambiar", nadie).is_err_and(|e| e.contains("a medias")), "no empieza otro con uno a medias");
        atender("--recuperar", "-").expect("recuperar");
        assert_eq!((historial(&real).last().map(|c| c.fase), version()), (Some(Fase::Fin(Final::Vuelto)), ("2.0.0.0".into(), None)));
        // Volver a petición. Al quitar el nuevo, Windows elige el malo, que sigue guardado: hay que imponer la copia.
        let c = cambiar(&mut Pc::nuevo(&real, Inf(v("tres"))).expect("carpeta"), id());
        assert_eq!((c.fase, version()), (Fase::Fin(Final::Hecho), ("4.0.0.0".into(), None)));
        atender("--volver", "-").expect("volver");
        let c = historial(&real).pop().expect("apuntado");
        println!("{c:#?}");
        assert_eq!((c.fase, c.fallo(), version()), (Fase::Fin(Final::Vuelto), false, ("2.0.0.0".into(), None)));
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
        fn descargar(&mut self) -> Result<(), String> {
            self.0.descargar()
        }
        fn punto(&mut self) -> Punto {
            Punto::SinMirar
        }
        fn instalar(&mut self) -> Result<bool, String> {
            self.0.instalar()?;
            std::panic::resume_unwind(Box::new("apagón"))
        }
        fn quitar(&mut self, i: &str) -> Result<(), String> {
            self.0.quitar(i)
        }
        fn reponer(&mut self, k: &str, d: &str) -> Result<(), String> {
            self.0.reponer(k, d)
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
    #[test]
    fn solo_admite_identificadores() {
        assert!(es_guid("3442d4fe-224d-4cee-98cf-30e0c4d229e6"));
        assert!(!es_guid("") && !es_guid("3442d4fe-224d-4cee-98cf-30e0c4d229e6 --volver") && !es_guid("3442d4fe-224d-4cee-98cf-30e0c4d229e'"));
    }
    #[test]
    fn el_cerrojo_se_ve_desde_fuera_y_se_suelta() {
        let k = std::env::temp_dir().join(format!("enchufa-cerrojo-{}", std::process::id()));
        std::fs::create_dir_all(&k).expect("carpeta");
        assert!(!en_marcha(&k));
        let c = Cerrojo::echar(&k).expect("libre");
        assert!(en_marcha(&k) && Cerrojo::echar(&k).is_err());
        drop(c);
        assert!(!en_marcha(&k));
    }
    #[test]
    fn el_historial_sustituye_y_solo_quedan_las_copias_utiles() {
        let k = std::env::temp_dir().join(format!("enchufa-historial-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&k);
        for n in ["buena", "vieja", "deshecha", "actual"] {
            std::fs::create_dir_all(k.join("copias").join(n)).expect("carpeta");
        }
        let c = |t: i64, n: &str, f| Cambio {
            copia: Some(k.join("copias").join(n).to_string_lossy().into_owned()),
            fase: Fase::Fin(f),
            pasos: vec![(t, Fase::Comprobando)],
            ..Default::default()
        };
        let hoy = 200 * 86_400;
        for x in [
            c(1, "vieja", Final::Hecho),
            c(hoy - 9, "buena", Final::Hecho),
            c(hoy - 5, "deshecha", Final::Hecho),
            c(hoy - 5, "deshecha", Final::Vuelto),
        ] {
            apuntar(&k, &x).expect("apuntar");
        }
        escribir(&k, DIARIO, &c(hoy, "actual", Final::SinCambios)).expect("diario");
        assert_eq!(historial(&k).len(), 3);
        limpiar_copias(&k, hoy);
        let mut quedan: Vec<_> = std::fs::read_dir(k.join("copias")).expect("leer").flatten().map(|f| f.file_name()).collect();
        quedan.sort();
        assert_eq!(quedan, ["actual", "buena"]);
    }
}
