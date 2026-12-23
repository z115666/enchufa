//! El registro de operaciones en disco. Se escribe entero en otro fichero y se cambia de golpe:
//! un corte de luz deja el de antes o el nuevo, nunca uno a medias.
use enchufa_motor::{
    modelo::{Equipo, Fuente, Operacion, Reinicio},
    operaciones, tr,
};
use std::{
    fs::File,
    io::Write,
    path::PathBuf,
    sync::{Mutex, MutexGuard},
};

struct Dentro {
    ruta: Option<PathBuf>,
    ops: Vec<Operacion>,
    aviso: Option<String>,
}
pub struct Registro(Mutex<Dentro>);

impl Dentro {
    fn guardar(&mut self) -> Result<(), String> {
        let r = self.ruta.as_ref().ok_or_else(|| tr!("No encuentro mi carpeta")).and_then(|ruta| {
            let nuevo = ruta.with_extension("nuevo");
            let escribir = || -> std::io::Result<()> {
                std::fs::create_dir_all(ruta.parent().unwrap_or(ruta))?;
                let mut f = File::create(&nuevo)?;
                f.write_all(operaciones::escribir(&self.ops).as_bytes())?;
                f.sync_all()?;
                std::fs::rename(&nuevo, ruta)
            };
            escribir().map_err(|e| tr!("No puedo guardar el registro de operaciones: {0}", e))
        });
        self.aviso = r.as_ref().err().cloned();
        r
    }
}

impl Registro {
    pub fn cargar(ruta: Option<PathBuf>, ahora: i64) -> Self {
        let mut d = Dentro { ruta, ops: vec![], aviso: None };
        if let Some(r) = &d.ruta {
            match std::fs::read_to_string(r) {
                Ok(t) => match operaciones::leer(&t) {
                    Some(o) => d.ops = o,
                    // No se borra: se aparta, por si hace falta mirarlo.
                    None => {
                        let _ = std::fs::rename(r, r.with_extension(format!("{ahora}.danado.json")));
                        d.aviso = Some(tr!("Estaba dañado. Lo he apartado y empiezo uno nuevo"));
                    }
                },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => d.aviso = Some(tr!("No se pudo leer: {0}", e)),
            }
        }
        Self(Mutex::new(d))
    }
    fn dentro(&self) -> MutexGuard<'_, Dentro> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn lista(&self) -> Vec<Operacion> {
        self.dentro().ops.clone()
    }
    /// Apunta una operación antes de empezarla. Si no se puede guardar, no se apunta ni se empieza.
    pub fn abrir(&self, o: Operacion) -> Result<(), String> {
        let mut d = self.dentro();
        d.ops.push(o);
        d.guardar().inspect_err(|_| {
            d.ops.pop();
        })
    }
    pub fn cambiar(&self, inicio: i64, f: impl FnOnce(&mut Operacion)) {
        let mut d = self.dentro();
        if let Some(o) = d.ops.iter_mut().rev().find(|o| o.inicio == inicio) {
            f(o);
            // Ya está en marcha: si falla, se ve en Ajustes, dentro de «Qué he leído».
            let _ = d.guardar();
        }
    }
    pub fn comprobar(&self, e: &Equipo, r: &Reinicio, ahora: i64) {
        let mut d = self.dentro();
        if operaciones::comprobar(&mut d.ops, e, r, ahora) {
            let _ = d.guardar();
        }
    }
    pub fn aviso(&self) -> Option<Fuente> {
        let d = self.dentro();
        d.aviso.clone().map(|a| Fuente {
            nombre: tr!("Registro de operaciones"),
            leidos: d.ops.len(),
            aviso: Some(a),
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn ruta(n: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("enchufa-registro-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        c.join("operaciones.json")
    }
    fn op(inicio: i64) -> Operacion {
        Operacion { inicio, ..Default::default() }
    }
    #[test]
    fn sobrevive_a_cerrar_la_app() {
        let r = ruta("cerrar");
        let a = Registro::cargar(Some(r.clone()), 1);
        assert!(a.abrir(op(7)).is_ok() && a.aviso().is_none());
        a.cambiar(7, |o| o.salida = Some(3010));
        assert_eq!(Registro::cargar(Some(r), 2).lista(), a.lista());
        assert_eq!(a.lista()[0].salida, Some(3010));
    }
    #[test]
    fn si_no_puede_apuntar_no_deja_empezar() {
        let r = ruta("sin-permiso");
        std::fs::write(r.parent().expect("carpeta"), b"soy un fichero").expect("escribir");
        let a = Registro::cargar(Some(r), 1);
        assert!(a.abrir(op(7)).is_err() && a.lista().is_empty() && a.aviso().is_some());
        assert!(Registro::cargar(None, 1).abrir(op(7)).is_err());
    }
    #[test]
    fn aparta_un_registro_danado_y_lo_dice() {
        let r = ruta("danado");
        std::fs::create_dir_all(r.parent().expect("carpeta")).expect("crear");
        std::fs::write(&r, b"{\"a\":").expect("escribir");
        let a = Registro::cargar(Some(r.clone()), 5);
        assert!(a.aviso().is_some() && a.lista().is_empty() && !r.exists());
        assert!(r.with_extension("5.danado.json").exists());
    }
}
