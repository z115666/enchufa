#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use enchufa_motor::{
    informe,
    modelo::{Equipo, Hallazgo},
    novedades, programas, reglas, vista,
};
use serde::Serialize;
use serde_json::{json, Value};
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

#[derive(Serialize)]
struct Version {
    actual: String,
    nueva: Option<String>,
    notas: String,
    /// Compilación sin clave de firma: no puede actualizarse sola.
    pruebas: bool,
}

#[tauri::command]
async fn revisar(dias: u32, ultima: State<'_, Ultima>) -> Result<Value, String> {
    if !(1..=365).contains(&dias) {
        return Err("Los días van de 1 a 365".into());
    }
    let (e, h) = tauri::async_runtime::spawn_blocking(move || {
        let e = enchufa_sistema::leer(dias);
        let h = reglas::diagnosticar(&e);
        (e, h)
    })
    .await
    .map_err(|_| "La revisión se ha interrumpido")?;
    let ahora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let v = vista::a_vista(&e, &h, dias, ahora);
    *ultima.0.lock().map_err(|_| "Error interno")? = Some((e, h, dias));
    Ok(v)
}

/// Pregunta a Windows Update por drivers nuevos. No descarga ni instala ninguno.
#[tauri::command]
async fn buscar_drivers(ultima: State<'_, Ultima>) -> Result<Vec<Value>, String> {
    let n = tauri::async_runtime::spawn_blocking(enchufa_sistema::buscar_drivers)
        .await
        .map_err(|_| "La búsqueda se ha interrumpido")??;
    let mut u = ultima.0.lock().map_err(|_| "Error interno")?;
    let (e, ..) = u.as_mut().ok_or("Primero hay que revisar el equipo")?;
    let v = novedades::a_vista(&n, &e.dispositivos);
    e.novedades = Some(n);
    Ok(v)
}

#[tauri::command]
fn abrir_web(clave: String) -> Result<(), String> {
    enchufa_acciones::abrir_web(programas::conocido(&clave).ok_or("No conozco ese programa")?)
}

/// Comprueba lo que el usuario ha descargado. No ejecuta nada.
#[tauri::command]
async fn comprobar_paquete(app: AppHandle, clave: String, listo: State<'_, Comprobado>) -> Result<Value, String> {
    let c = programas::conocido(&clave).ok_or("No conozco ese programa")?;
    let descargas = app.path().download_dir().map_err(|_| "No encuentro la carpeta Descargas")?;
    let taller = app.path().app_local_data_dir().map_err(|_| "No encuentro mi carpeta")?.join("paquetes");
    *listo.0.lock().map_err(|_| "Error interno")? = None;
    let p = tauri::async_runtime::spawn_blocking(move || enchufa_acciones::comprobar(c, &descargas, &taller))
        .await
        .map_err(|_| "La comprobación se ha interrumpido")??;
    let v = json!({ "fichero": p.ficha.fichero, "firmante": p.ficha.firmante, "version": p.ficha.version, "origen": p.ficha.origen });
    *listo.0.lock().map_err(|_| "Error interno")? = Some(p);
    Ok(v)
}

/// Lanza el instalador ya comprobado. Windows pide permiso y Enchufa espera a que termine.
#[tauri::command]
async fn instalar_paquete(listo: State<'_, Comprobado>) -> Result<(), String> {
    let p = listo.0.lock().map_err(|_| "Error interno")?.take().ok_or("Primero hay que comprobar el archivo")?;
    tauri::async_runtime::spawn_blocking(move || p.instalar()).await.map_err(|_| "La instalación se ha interrumpido")?
}

#[tauri::command]
fn olvidar_paquete(listo: State<'_, Comprobado>) -> Result<(), String> {
    *listo.0.lock().map_err(|_| "Error interno")? = None;
    Ok(())
}

/// Guarda en Descargas el informe para compartir, sin números de serie.
#[tauri::command]
fn guardar_informe(app: AppHandle, ultima: State<'_, Ultima>) -> Result<String, String> {
    let u = ultima.0.lock().map_err(|_| "Error interno")?;
    let (e, h, dias) = u.as_ref().ok_or("Primero hay que revisar el equipo")?;
    let carpeta = app.path().download_dir().map_err(|_| "No encuentro la carpeta Descargas")?;
    let json = serde_json::to_string_pretty(&informe::a_json(e, h, *dias, false)).map_err(|_| "Error interno")?;
    for (n, t) in [("enchufa-informe.json", json), ("enchufa-informe.html", informe::a_html(e, h, *dias, false))] {
        std::fs::write(carpeta.join(n), t).map_err(|x| format!("No he podido guardar {n}: {x}"))?;
    }
    Ok("enchufa-informe.html y enchufa-informe.json".into())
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
    let url = VERSIONES.parse().map_err(|_| "Error interno")?;
    let buscador = app.updater_builder().pubkey(CLAVE.trim()).endpoints(vec![url]).and_then(|b| b.build()).map_err(|_| "Error interno")?;
    // El propio actualizador descarta las versiones que no son más nuevas.
    let u = buscador.check().await.map_err(|_| "No he podido consultar GitHub. Comprueba la conexión")?;
    let v = Version {
        actual,
        nueva: u.as_ref().map(|u| u.version.clone()),
        notas: u.as_ref().and_then(|u| u.body.clone()).unwrap_or_default(),
        pruebas: false,
    };
    *pendiente.0.lock().map_err(|_| "Error interno")? = u;
    Ok(v)
}

#[tauri::command]
async fn instalar_version(app: AppHandle, pendiente: State<'_, Pendiente>) -> Result<(), String> {
    let u = pendiente.0.lock().map_err(|_| "Error interno")?.take().ok_or("Primero hay que buscar la versión nueva")?;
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
        .map_err(|_| "La descarga ha fallado o la firma no es válida. No he instalado nada")?;
    u.install(paquete).map_err(|_| "No se ha podido instalar. Sigues con la versión de antes")?;
    app.restart()
}

fn main() {
    let r = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Ultima::default())
        .manage(Pendiente::default())
        .manage(Comprobado::default())
        .invoke_handler(tauri::generate_handler![
            revisar,
            buscar_drivers,
            abrir_web,
            comprobar_paquete,
            instalar_paquete,
            olvidar_paquete,
            guardar_informe,
            buscar_version,
            instalar_version
        ])
        .run(tauri::generate_context!());
    if let Err(e) = r {
        eprintln!("No se ha podido abrir la ventana: {e}");
        std::process::exit(1);
    }
}
