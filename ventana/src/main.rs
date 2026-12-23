#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use enchufa_motor::{
    informe,
    modelo::{Equipo, Hallazgo, Hecho, Operacion, Resultado},
    novedades, operaciones, programas, reglas, textos, tr, vista,
};
use serde::Serialize;
use serde_json::{json, Value};
mod registro;
use registro::Registro;
use std::{
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Clave con la que se comprueba la firma de cada versión nueva. Vacía, no se actualiza nada.
const CLAVE: &str = include_str!("../clave-publica.txt");
const VERSIONES: &str = "https://github.com/z115666/enchufa/releases/latest/download/latest.json";

#[derive(Default)]
struct Ultima(Mutex<Option<(Equipo, Vec<Hallazgo>, u32)>>);
#[derive(Default)]
struct Pendiente(Mutex<Option<Update>>);

/// Instalador comprobado que espera permiso. La interfaz nunca maneja su ruta.
#[derive(Default)]
struct Comprobado(Mutex<Option<enchufa_acciones::Paquete>>);

/// Instalador que ya se ha lanzado. Se guarda hasta saber cómo ha acabado: puede seguir trabajando.
#[derive(Default)]
struct Lanzado(Mutex<Option<enchufa_acciones::Paquete>>);

fn ahora() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[derive(Serialize)]
struct Version {
    actual: String,
    nueva: Option<String>,
    notas: String,
    /// Compilación sin clave de firma: no puede actualizarse sola.
    pruebas: bool,
}

/// Fija el idioma y devuelve sus textos. Sin preferencia, el de Windows.
#[tauri::command]
fn idioma(preferido: String) -> Value {
    textos::fijar(if matches!(preferido.as_str(), "es" | "en") { &preferido } else { enchufa_sistema::idioma() });
    json!({ "codigo": textos::codigo(), "textos": textos::catalogo() })
}

#[tauri::command]
async fn revisar(app: AppHandle, dias: u32, ultima: State<'_, Ultima>) -> Result<Value, String> {
    if !(1..=365).contains(&dias) {
        return Err(tr!("Los días van de 1 a 365"));
    }
    let (e, h) = tauri::async_runtime::spawn_blocking(move || {
        let mut e = enchufa_sistema::leer(dias);
        let r = app.state::<Registro>();
        r.comprobar(&e, &enchufa_sistema::estado().1, ahora());
        e.operaciones = r.lista();
        e.fuentes.extend(r.aviso());
        let h = reglas::diagnosticar(&e);
        (e, h)
    })
    .await
    .map_err(|_| tr!("La revisión se ha interrumpido"))?;
    let v = vista::a_vista(&e, &h, dias, ahora());
    *ultima.0.lock().map_err(|_| tr!("Error interno"))? = Some((e, h, dias));
    Ok(v)
}

/// Pregunta a Windows Update por drivers nuevos. No descarga ni instala ninguno.
#[tauri::command]
async fn buscar_drivers(ultima: State<'_, Ultima>) -> Result<Vec<Value>, String> {
    let n = tauri::async_runtime::spawn_blocking(enchufa_sistema::buscar_drivers)
        .await
        .map_err(|_| tr!("La búsqueda se ha interrumpido"))??;
    let mut u = ultima.0.lock().map_err(|_| tr!("Error interno"))?;
    let (e, ..) = u.as_mut().ok_or_else(|| tr!("Primero hay que revisar el equipo"))?;
    let v = novedades::a_vista(&n, &e.dispositivos);
    e.novedades = Some(n);
    Ok(v)
}

#[tauri::command]
fn abrir_web(clave: String) -> Result<(), String> {
    enchufa_acciones::abrir_web(programas::conocido(&clave).ok_or_else(|| tr!("No conozco ese programa"))?)
}

/// Comprueba lo que el usuario ha descargado. No ejecuta nada.
#[tauri::command]
async fn comprobar_paquete(app: AppHandle, clave: String, listo: State<'_, Comprobado>) -> Result<Value, String> {
    let c = programas::conocido(&clave).ok_or_else(|| tr!("No conozco ese programa"))?;
    let descargas = app.path().download_dir().map_err(|_| tr!("No encuentro la carpeta Descargas"))?;
    let taller = app.path().app_local_data_dir().map_err(|_| tr!("No encuentro mi carpeta"))?.join("paquetes");
    *listo.0.lock().map_err(|_| tr!("Error interno"))? = None;
    let p = tauri::async_runtime::spawn_blocking(move || enchufa_acciones::comprobar(c, &descargas, &taller))
        .await
        .map_err(|_| tr!("La comprobación se ha interrumpido"))??;
    let actual = enchufa_sistema::estado();
    let modulos = programas::comparar(c, &p.ficha.modulos, &actual.0);
    let vista: Vec<Value> = modulos
        .iter()
        .map(|m| json!({ "nombre": m.nombre, "antes": m.antes, "esperada": m.esperada, "vieja": programas::anterior(&m.antes, &m.esperada) != Some(false) }))
        .collect();
    let v = json!({ "modulos": vista, "fichero": p.ficha.fichero, "firmante": p.ficha.firmante, "version": p.ficha.version, "origen": p.ficha.origen, "reinicio": actual.1.windows });
    *listo.0.lock().map_err(|_| tr!("Error interno"))? = Some(p);
    Ok(v)
}

/// Lanza el instalador ya comprobado. Cada paso se apunta antes de dar el siguiente: si no se
/// puede apuntar el primero, no se instala.
#[tauri::command]
async fn instalar_paquete(app: AppHandle, clave: String, listo: State<'_, Comprobado>) -> Result<(), String> {
    let c = programas::conocido(&clave).ok_or_else(|| tr!("No conozco ese programa"))?;
    let p = listo.0.lock().map_err(|_| tr!("Error interno"))?.take().ok_or_else(|| tr!("Primero hay que comprobar el archivo"))?;
    tauri::async_runtime::spawn_blocking(move || {
        let (e, reinicio_antes) = enchufa_sistema::estado();
        let (inicio, f) = (ahora(), p.ficha.clone());
        let mut o = Operacion {
            clave,
            nombre: c.nombre.into(),
            antes: programas::instalado(c, &e).map(|p| p.version.clone()).unwrap_or_default(),
            esperada: f.version,
            fichero: f.fichero,
            firmante: f.firmante,
            sha256: f.huella,
            origen: f.origen,
            modulos: programas::comparar(c, &f.modulos, &e),
            inicio,
            reinicio_antes,
            ..Default::default()
        };
        o.anotar(inicio, Hecho::Comprobada);
        let r = app.state::<Registro>();
        r.abrir(o)?;
        let fin = p.instalar(|| r.cambiar(inicio, |o| o.anotar(ahora(), Hecho::Permiso)));
        let ya = ahora();
        r.cambiar(inicio, |o| {
            o.fin = Some(ya);
            match &fin {
                Ok(c) => {
                    o.salida = *c;
                    o.resultado = Resultado::Esperando;
                    o.anotar(ya, Hecho::Cerrado(*c));
                }
                Err(m) => {
                    o.resultado = Resultado::SinCambios;
                    o.anotar(ya, Hecho::SinAbrir(m.clone()));
                }
            }
        });
        fin?;
        *app.state::<Lanzado>().0.lock().map_err(|_| tr!("Error interno"))? = Some(p);
        Ok(())
    })
    .await
    .map_err(|_| tr!("La instalación se ha interrumpido"))?
}

/// Vuelve a mirar cómo van las instalaciones, sin revisar todo el equipo.
#[tauri::command]
async fn seguir(app: AppHandle) -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (e, reinicio) = enchufa_sistema::estado();
        let r = app.state::<Registro>();
        r.comprobar(&e, &reinicio, ahora());
        let ops = r.lista();
        if ops.iter().all(|o| matches!(o.resultado, Resultado::PideReinicio) || !o.abierta()) {
            *app.state::<Lanzado>().0.lock().map_err(|_| tr!("Error interno"))? = None;
        }
        Ok(operaciones::a_vista(&ops))
    })
    .await
    .map_err(|_| tr!("La comprobación se ha interrumpido"))?
}

#[tauri::command]
fn olvidar_paquete(listo: State<'_, Comprobado>) -> Result<(), String> {
    *listo.0.lock().map_err(|_| tr!("Error interno"))? = None;
    Ok(())
}

/// Guarda en Descargas el informe para compartir, sin números de serie.
#[tauri::command]
fn guardar_informe(app: AppHandle, ultima: State<'_, Ultima>) -> Result<String, String> {
    let u = ultima.0.lock().map_err(|_| tr!("Error interno"))?;
    let (e, h, dias) = u.as_ref().ok_or_else(|| tr!("Primero hay que revisar el equipo"))?;
    let carpeta = app.path().download_dir().map_err(|_| tr!("No encuentro la carpeta Descargas"))?;
    let json = serde_json::to_string_pretty(&informe::a_json(e, h, *dias, false)).map_err(|_| tr!("Error interno"))?;
    let (j, w) = (format!("{}.json", informe::fichero()), format!("{}.html", informe::fichero()));
    for (n, t) in [(&j, json), (&w, informe::a_html(e, h, *dias, false))] {
        std::fs::write(carpeta.join(n), t).map_err(|x| tr!("No he podido guardar {0}: {1}", n, x))?;
    }
    Ok(tr!("{0} y {1}", w, j))
}

#[tauri::command]
async fn buscar_version(app: AppHandle, pendiente: State<'_, Pendiente>) -> Result<Version, String> {
    let actual = app.package_info().version.to_string();
    if CLAVE.trim().is_empty() {
        return Ok(Version {
            actual,
            nueva: None,
            notas: String::new(),
            pruebas: true,
        });
    }
    let url = VERSIONES.parse().map_err(|_| tr!("Error interno"))?;
    let buscador = app
        .updater_builder()
        .pubkey(CLAVE.trim())
        .endpoints(vec![url])
        .and_then(|b| b.build())
        .map_err(|_| tr!("Error interno"))?;
    // El propio actualizador descarta las versiones que no son más nuevas.
    let u = buscador.check().await.map_err(|e| match e {
        tauri_plugin_updater::Error::ReleaseNotFound => tr!("Aún no hay ninguna versión publicada"),
        _ => tr!("No he podido consultar GitHub. Comprueba la conexión"),
    })?;
    let v = Version {
        actual,
        nueva: u.as_ref().map(|u| u.version.clone()),
        notas: u.as_ref().and_then(|u| u.body.clone()).unwrap_or_default(),
        pruebas: false,
    };
    *pendiente.0.lock().map_err(|_| tr!("Error interno"))? = u;
    Ok(v)
}

#[tauri::command]
async fn instalar_version(app: AppHandle, pendiente: State<'_, Pendiente>) -> Result<(), String> {
    let u = pendiente
        .0
        .lock()
        .map_err(|_| tr!("Error interno"))?
        .take()
        .ok_or_else(|| tr!("Primero hay que buscar la versión nueva"))?;
    let (mut hecho, a) = (0u64, app.clone());
    let paquete = u
        .download(
            move |trozo, total| {
                hecho += trozo as u64;
                if let Some(t) = total.filter(|t| *t > 0) {
                    let _ = a.emit("descarga", (hecho * 100 / t).min(100));
                }
            },
            || {},
        )
        .await
        .map_err(|_| tr!("La descarga ha fallado o la firma no es válida. No he instalado nada"))?;
    u.install(paquete).map_err(|_| tr!("No se ha podido instalar. Sigues con la versión de antes"))?;
    app.restart()
}

fn main() {
    textos::fijar(enchufa_sistema::idioma());
    let r = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Ultima::default())
        .manage(Pendiente::default())
        .manage(Comprobado::default())
        .manage(Lanzado::default())
        .setup(|app| {
            let carpeta = app.path().app_local_data_dir().ok();
            if let Some(c) = &carpeta {
                enchufa_acciones::limpiar(&c.join("paquetes"));
            }
            app.manage(Registro::cargar(carpeta.map(|c| c.join("operaciones.json")), ahora()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            idioma,
            revisar,
            buscar_drivers,
            abrir_web,
            comprobar_paquete,
            instalar_paquete,
            olvidar_paquete,
            seguir,
            guardar_informe,
            buscar_version,
            instalar_version
        ])
        .run(tauri::generate_context!());
    if let Err(e) = r {
        eprintln!("{}", tr!("No se ha podido abrir la ventana: {0}", e));
        std::process::exit(1);
    }
}
