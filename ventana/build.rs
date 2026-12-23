fn main() {
    let ordenes = tauri_build::AppManifest::new().commands(&[
        "idioma",
        "revisar",
        "buscar_drivers",
        "abrir_web",
        "comprobar_paquete",
        "instalar_paquete",
        "olvidar_paquete",
        "seguir",
        "cambiar_driver",
        "recuperar_driver",
        "volver_driver",
        "cambio_actual",
        "guardar_informe",
        "buscar_version",
        "instalar_version",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(ordenes)).expect("no se pudo preparar la ventana");
}
