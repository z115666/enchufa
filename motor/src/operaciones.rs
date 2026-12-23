//! Registro de lo que Enchufa ha lanzado y de si de verdad se hizo. Un instalador que se cierra no
//! prueba nada: la operación solo está hecha cuando Windows enseña la versión esperada.
use crate::{
    fecha,
    modelo::{Equipo, Hecho, Operacion, Reinicio, Resultado},
    programas::{anterior, conocido, instalado},
    tr,
};
use serde_json::{json, Value};

/// Algunos instaladores siguen trabajando desde otro proceso después de cerrarse.
const MARGEN: i64 = 15 * 60;
const MAXIMO: usize = 200;

impl Operacion {
    pub fn anotar(&mut self, cuando: i64, que: Hecho) {
        if self.pasos.last().is_none_or(|p| p.1 != que) {
            self.pasos.push((cuando, que));
        }
    }
    pub fn abierta(&self) -> bool {
        matches!(self.resultado, Resultado::EnMarcha | Resultado::Esperando | Resultado::PideReinicio)
    }
}

/// Compara cada operación con lo que hay ahora en el equipo. Devuelve si algo ha cambiado.
pub fn comprobar(ops: &mut [Operacion], e: &Equipo, r: &Reinicio, ahora: i64) -> bool {
    let antes: Vec<Operacion> = ops.to_vec();
    // Si hay otra posterior del mismo programa, la vieja ya no se toca.
    for i in 0..ops.len() {
        if ops[i].resultado == Resultado::Hecha || ops[i + 1..].iter().any(|o| o.clave == ops[i].clave) {
            continue;
        }
        let o = &mut ops[i];
        let Some(c) = conocido(&o.clave) else { continue };
        let version = instalado(c, e).map(|p| p.version.clone());
        let reiniciado = r.arranque > o.inicio;
        if reiniciado && o.pasos.iter().all(|p| p.1 != Hecho::Reiniciado) {
            o.anotar(r.arranque, Hecho::Reiniciado);
        }
        let nuevo = match version.as_deref() {
            Some(v) if anterior(v, &o.esperada) == Some(false) => Resultado::Hecha,
            Some(v) if v != o.antes => Resultado::OtraVersion,
            None if !o.antes.is_empty() => Resultado::Falta,
            _ if reiniciado => Resultado::SinCambios,
            _ => match o.fin {
                None if ahora - o.inicio < 2 * MARGEN => Resultado::EnMarcha,
                None => Resultado::SinCambios,
                Some(_) if pide(o, r) => Resultado::PideReinicio,
                Some(f) if ahora - f < MARGEN => Resultado::Esperando,
                Some(_) => Resultado::SinCambios,
            },
        };
        if nuevo == o.resultado {
            continue;
        }
        o.resultado = nuevo;
        match nuevo {
            Resultado::PideReinicio => o.anotar(ahora, Hecho::PideReinicio),
            Resultado::Hecha | Resultado::OtraVersion | Resultado::SinCambios | Resultado::Falta => o.anotar(ahora, Hecho::Comprobado(version.unwrap_or_default())),
            Resultado::EnMarcha | Resultado::Esperando => {}
        }
    }
    antes != *ops
}

/// Pide reiniciar si lo dice el instalador o si Windows ha apuntado cambios que no tenía al empezar.
fn pide(o: &Operacion, r: &Reinicio) -> bool {
    matches!(o.salida, Some(3010 | 1641)) || (r.windows && !o.reinicio_antes.windows) || r.ficheros > o.reinicio_antes.ficheros
}

/// Lee el registro guardado. Un fichero dañado es un error, no un registro vacío.
pub fn leer(t: &str) -> Option<Vec<Operacion>> {
    serde_json::from_str(t).ok()
}

pub fn escribir(ops: &[Operacion]) -> String {
    serde_json::to_string_pretty(&ops[ops.len().saturating_sub(MAXIMO)..]).unwrap_or_default()
}

fn resumen(o: &Operacion) -> (String, String) {
    match o.resultado {
        Resultado::EnMarcha => (tr!("Instalando"), tr!("Sigue los pasos del instalador. No apagues el PC.")),
        Resultado::Esperando => (
            tr!("Compruebo si se ha instalado"),
            tr!("El instalador se ha cerrado, pero la versión todavía no ha cambiado. Algunos siguen trabajando un rato: lo miro cada pocos segundos."),
        ),
        Resultado::PideReinicio => (
            tr!("Falta reiniciar el PC"),
            tr!("Guarda tu trabajo y usa Reiniciar, no Apagar: con el inicio rápido, apagar no termina la instalación. Al abrir Enchufa después, comprobaré la versión."),
        ),
        Resultado::Hecha => (tr!("Hecho y comprobado"), tr!("Windows confirma que tienes la versión nueva.")),
        Resultado::OtraVersion => (
            tr!("Ha cambiado, pero no a la versión esperada"),
            tr!("Esperaba la {0}. Comprueba si el instalador te dejó elegir otra cosa.", o.esperada),
        ),
        Resultado::SinCambios => (
            tr!("No se ha instalado"),
            tr!("Sigues con la {0}. Puede que el instalador se cancelara o fallara. No se ha perdido nada: puedes repetirlo.", o.antes),
        ),
        Resultado::Falta => (tr!("El programa ya no está"), tr!("Tenías la {0} y ahora no aparece instalado. Vuelve a instalarlo.", o.antes)),
    }
}

fn paso(h: &Hecho, o: &Operacion) -> String {
    match h {
        Hecho::Comprobada => tr!("Archivo comprobado: {0}, firmado por {1}", o.fichero, o.firmante),
        Hecho::Permiso => tr!("Diste permiso y se abrió el instalador"),
        Hecho::Cerrado(None) => tr!("El instalador se cerró"),
        Hecho::Cerrado(Some(0)) => tr!("El instalador se cerró sin avisar de errores"),
        Hecho::Cerrado(Some(c @ (3010 | 1641))) => tr!("El instalador se cerró y pidió reiniciar (código {0})", c),
        Hecho::Cerrado(Some(c)) => tr!("El instalador se cerró con el código {0}", c),
        Hecho::SinAbrir(m) => tr!("No se abrió: {0}", m),
        Hecho::PideReinicio => tr!("Windows necesita reiniciar para terminar"),
        Hecho::Reiniciado => tr!("El PC se reinició"),
        Hecho::Comprobado(v) if v.is_empty() => tr!("Comprobé la versión: no aparece instalado"),
        Hecho::Comprobado(v) => tr!("Comprobé la versión: {0}", v),
    }
}

/// De la más reciente a la más antigua.
pub fn a_vista(ops: &[Operacion]) -> Vec<Value> {
    ops.iter()
        .rev()
        .map(|o| {
            let (titulo, texto) = resumen(o);
            json!({
                "id": o.inicio, "clave": o.clave, "nombre": o.nombre, "antes": o.antes, "esperada": o.esperada,
                "resultado": o.resultado, "abierta": o.abierta(), "titulo": titulo, "texto": texto, "sha256": o.sha256,
                "pasos": o.pasos.iter().map(|(t, h)| json!({ "cuando": t, "texto": paso(h, o) })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// Las mismas líneas para el informe, en UTC.
pub fn a_texto(o: &Operacion) -> (String, Vec<String>) {
    let t = tr!("{0}, de la {1} a la {2}: {3}", o.nombre, o.antes, o.esperada, resumen(o).0);
    (t, o.pasos.iter().map(|(c, h)| format!("{} UTC. {}", fecha::escribir(*c), paso(h, o))).collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo::Programa;

    const T: i64 = 1_800_000_000;
    fn op() -> Operacion {
        Operacion {
            clave: "gcc".into(),
            nombre: "GIGABYTE Control Center".into(),
            antes: "26.11.17.01".into(),
            esperada: "26.12.14.1".into(),
            inicio: T,
            fin: Some(T + 60),
            salida: Some(0),
            ..Default::default()
        }
    }
    fn pc(v: &str) -> Equipo {
        Equipo {
            programas: vec![Programa {
                nombre: "GIGABYTE Control Center".into(),
                version: v.into(),
            }],
            ..Default::default()
        }
    }
    fn r(arranque: i64) -> Reinicio {
        Reinicio { arranque, ..Default::default() }
    }
    fn tras(o: Operacion, e: &Equipo, r: &Reinicio, ahora: i64) -> Operacion {
        let mut v = vec![o];
        comprobar(&mut v, e, r, ahora);
        v.remove(0)
    }

    #[test]
    fn solo_esta_hecha_si_windows_ensena_la_version() {
        // El instalador escribe 26.12.14.1 y Windows, 26.12.14.01.
        let o = tras(op(), &pc("26.12.14.01"), &r(T - 999), T + 61);
        assert_eq!((o.resultado, o.pasos.last().map(|p| p.1.clone())), (Resultado::Hecha, Some(Hecho::Comprobado("26.12.14.01".into()))));
        assert_eq!(tras(op(), &pc("26.11.17.01"), &r(T - 999), T + 61).resultado, Resultado::Esperando);
        assert_eq!(tras(op(), &pc("26.11.17.01"), &r(T - 999), T + 61 + MARGEN).resultado, Resultado::SinCambios);
        assert_eq!(tras(op(), &pc("26.11.30.1"), &r(T - 999), T + 61).resultado, Resultado::OtraVersion);
        assert_eq!(tras(op(), &Equipo::default(), &r(T - 999), T + 61).resultado, Resultado::Falta);
    }
    #[test]
    fn sabe_cuando_falta_reiniciar() {
        let viejo = pc("26.11.17.01");
        let mut o = op();
        o.salida = Some(3010);
        assert_eq!(tras(o, &viejo, &r(T - 999), T + 61).resultado, Resultado::PideReinicio);
        let mut ya = r(T - 999);
        ya.windows = true;
        assert_eq!(tras(op(), &viejo, &ya, T + 61).resultado, Resultado::PideReinicio);
        // Si ya estaba pendiente antes de empezar, no lo ha pedido este instalador.
        let mut o = op();
        o.reinicio_antes = ya.clone();
        assert_eq!(tras(o, &viejo, &ya, T + 61).resultado, Resultado::Esperando);
        let mut f = r(T - 999);
        f.ficheros = 3;
        assert_eq!(tras(op(), &viejo, &f, T + 61).resultado, Resultado::PideReinicio);
    }
    #[test]
    fn tras_reiniciar_comprueba_y_deja_rastro() {
        let mut v = vec![op()];
        v[0].salida = Some(3010);
        assert!(comprobar(&mut v, &pc("26.11.17.01"), &r(T - 999), T + 61));
        assert!(!comprobar(&mut v, &pc("26.11.17.01"), &r(T - 999), T + 70), "sin novedad no se reescribe");
        let mut bien = v.clone();
        assert!(comprobar(&mut bien, &pc("26.12.14.01"), &r(T + 500), T + 600));
        let pasos: Vec<_> = bien[0].pasos.iter().map(|p| p.1.clone()).collect();
        assert_eq!(pasos, [Hecho::PideReinicio, Hecho::Reiniciado, Hecho::Comprobado("26.12.14.01".into())]);
        assert!(comprobar(&mut v, &pc("26.11.17.01"), &r(T + 500), T + 600));
        assert_eq!(v[0].resultado, Resultado::SinCambios);
    }
    #[test]
    fn si_enchufa_se_cierra_a_medias_no_se_queda_en_marcha() {
        let mut o = op();
        (o.fin, o.salida) = (None, None);
        assert_eq!(tras(o.clone(), &pc("26.11.17.01"), &r(T - 999), T + 60).resultado, Resultado::EnMarcha);
        assert_eq!(tras(o.clone(), &pc("26.11.17.01"), &r(T - 999), T + 9999).resultado, Resultado::SinCambios);
        assert_eq!(tras(o, &pc("26.12.14.01"), &r(T + 100), T + 200).resultado, Resultado::Hecha);
    }
    #[test]
    fn una_posterior_cierra_la_anterior_y_lo_hecho_no_se_toca() {
        let mut v = vec![op(), op()];
        v[0].resultado = Resultado::SinCambios;
        comprobar(&mut v, &pc("26.12.14.01"), &r(T - 999), T + 61);
        assert_eq!((v[0].resultado, v[1].resultado), (Resultado::SinCambios, Resultado::Hecha));
        assert!(!comprobar(&mut v, &pc("1.1"), &r(T - 999), T + 99));
    }
    #[test]
    fn se_guarda_y_se_lee_igual() {
        let mut o = op();
        for h in [
            Hecho::Comprobada,
            Hecho::Permiso,
            Hecho::Cerrado(Some(3010)),
            Hecho::SinAbrir("x".into()),
            Hecho::Comprobado("1.2".into()),
        ] {
            o.anotar(T, h);
        }
        assert_eq!(leer(&escribir(&[o.clone()])), Some(vec![o]));
        assert_eq!(leer("{"), None);
        assert_eq!(leer(&escribir(&vec![op(); 300])).map(|v| v.len()), Some(MAXIMO));
    }
}
