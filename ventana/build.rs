fn main() {
    let ordenes = tauri_build::AppManifest::new().commands(&["revisar", "guardar_informe", "buscar_version", "instalar_version"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(ordenes)).expect("no se pudo preparar la ventana");
}
