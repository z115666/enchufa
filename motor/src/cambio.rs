//! Cambiar un driver sin quedarse a medias. Aquí está solo el orden de los pasos y las decisiones;
//! lo que toca Windows está detrás de [`Banco`], así que cada fallo se puede provocar en una prueba.
//!
//! La regla: antes de tocar nada queda escrito qué se va a hacer y cómo deshacerlo. Si después el
//! dispositivo no responde, se vuelve al driver anterior, sin internet y sin preguntar.
use crate::{modelo::Dispositivo, novedades::excluida, tr};
use serde::{Deserialize, Serialize};

/// Segundos que se le dan al dispositivo para arrancar con el driver nuevo.
const PACIENCIA: u32 = 30;
/// Código 14: el dispositivo funcionará después de reiniciar. No es un fallo.
const FALTA_REINICIAR: u32 = 14;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fase {
    #[default]
    Comprobando,
    Copiando,
    Instalando,
    Probando,
    Volviendo,
    /// Falta reiniciar para saber si el driver nuevo funciona.
    Reiniciar,
    Fin(Final),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Final {
    /// El driver nuevo está puesto y el dispositivo responde.
    Hecho,
    /// No se ha llegado a cambiar nada.
    SinCambios,
    /// El nuevo fallaba y vuelve a estar el de antes.
    Vuelto,
    /// Ni el nuevo ni el anterior responden. Hace falta una persona.
    Averiado,
}

/// Todo lo que hace falta para deshacer el cambio aunque se vaya la luz.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Cambio {
    pub dispositivo: String,
    pub nombre: String,
    pub inf: String,
    pub version: String,
    pub proveedor: String,
    /// Problema que ya tenía antes. No se le puede echar la culpa al driver nuevo.
    pub problema: Option<u32>,
    /// Carpeta con la copia. `None` si el driver es de los que trae Windows, que no se puede quitar.
    pub copia: Option<String>,
    /// Paquetes que ya estaban, para reconocer después el que se ha añadido.
    pub paquetes: Vec<String>,
    pub conectado: bool,
    pub nueva: String,
    pub fase: Fase,
    pub motivo: String,
    pub pasos: Vec<(i64, Fase)>,
}

/// Lo que se le pide a Windows.
pub trait Banco {
    fn ahora(&self) -> i64;
    /// Escribe el diario en el disco. Si no puede, no se sigue.
    fn guardar(&mut self, c: &Cambio) -> Result<(), String>;
    /// Corriente, espacio libre y ningún reinicio pendiente.
    fn preparado(&mut self) -> Result<(), String>;
    fn mirar(&mut self, id: &str) -> Option<Dispositivo>;
    /// Paquetes de drivers añadidos a Windows: `oem12.inf` y parecidos.
    fn paquetes(&mut self) -> Vec<String>;
    fn conectado(&mut self) -> bool;
    /// Guarda el paquete en una carpeta y comprueba que está entero.
    fn copiar(&mut self, inf: &str) -> Result<String, String>;
    fn instalar(&mut self) -> Result<(), String>;
    fn quitar(&mut self, inf: &str) -> Result<(), String>;
    fn reponer(&mut self, copia: &str) -> Result<(), String>;
    fn esperar_un_segundo(&mut self);
}

fn igual(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}
/// Los que trae Windows no llevan este nombre y siempre están disponibles.
fn anadido(inf: &str) -> bool {
    inf.get(..3).is_some_and(|p| igual(p, "oem"))
}

impl Cambio {
    fn pasar(&mut self, b: &mut impl Banco, f: Fase) -> Result<(), String> {
        self.fase = f;
        self.pasos.push((b.ahora(), f));
        b.guardar(self)
    }
    /// El resultado ya no cambia nada en el equipo, así que un disco lleno no puede esconderlo.
    fn acabar(mut self, b: &mut impl Banco, f: Final, motivo: String) -> Self {
        if !motivo.is_empty() {
            self.motivo = motivo;
        }
        let _ = self.pasar(b, Fase::Fin(f));
        self
    }
    pub fn a_medias(&self) -> bool {
        matches!(self.fase, Fase::Instalando | Fase::Probando | Fase::Volviendo | Fase::Reiniciar)
    }
    fn es_el_de_antes(&self, d: &Dispositivo) -> bool {
        d.version == self.version && igual(&d.proveedor, &self.proveedor)
    }
}

/// Cambia el driver de `id` con lo que instale `b.instalar()`, lo prueba y, si falla, vuelve atrás.
pub fn cambiar(b: &mut impl Banco, id: &str) -> Cambio {
    let mut c = Cambio {
        dispositivo: id.into(),
        ..Default::default()
    };
    let Some(d) = b.mirar(id) else {
        return c.acabar(b, Final::SinCambios, tr!("El dispositivo ya no está conectado"));
    };
    (c.nombre, c.inf, c.version, c.proveedor, c.problema) = (d.nombre, d.inf, d.version, d.proveedor, d.problema);
    if excluida(&d.clase) {
        return c.acabar(b, Final::SinCambios, tr!("Este tipo de driver no lo toco: si falla, el PC podría no arrancar"));
    }
    if let Err(e) = c.pasar(b, Fase::Comprobando).and_then(|()| b.preparado()) {
        return c.acabar(b, Final::SinCambios, e);
    }
    (c.paquetes, c.conectado) = (b.paquetes(), b.conectado());
    if anadido(&c.inf) {
        match c.pasar(b, Fase::Copiando).and_then(|()| b.copiar(&c.inf)) {
            Ok(k) => c.copia = Some(k),
            Err(e) => return c.acabar(b, Final::SinCambios, tr!("No he podido guardar la copia, así que no cambio nada: {0}", e)),
        }
    }
    if let Err(e) = c.pasar(b, Fase::Instalando) {
        return c.acabar(b, Final::SinCambios, e);
    }
    if let Err(e) = b.instalar() {
        c.motivo = e;
    }
    probar(b, c)
}

/// Termina lo que quedó a medias: por un apagón, por un cierre o a la espera de reiniciar.
pub fn recuperar(b: &mut impl Banco, c: Cambio) -> Cambio {
    match c.fase {
        Fase::Volviendo => volver(b, c),
        _ if c.a_medias() => probar(b, c),
        _ => c,
    }
}

fn probar(b: &mut impl Banco, mut c: Cambio) -> Cambio {
    let tras_reiniciar = c.fase == Fase::Reiniciar;
    if let Err(e) = c.pasar(b, Fase::Probando) {
        // Sin poder escribir el diario no se deja puesto algo que luego no se sabría deshacer.
        c.motivo = e;
        return volver(b, c);
    }
    let mut fallo = String::new();
    for i in 0..PACIENCIA {
        if i > 0 {
            b.esperar_un_segundo();
        }
        fallo = match b.mirar(&c.dispositivo) {
            None => tr!("El dispositivo ha dejado de aparecer"),
            Some(d) if d.problema == Some(FALTA_REINICIAR) && !tras_reiniciar => {
                c.nueva = d.version;
                return match c.pasar(b, Fase::Reiniciar) {
                    Ok(()) => c,
                    Err(_) => volver(b, c),
                };
            }
            Some(d) if d.problema.is_some() && d.problema != c.problema => tr!("El dispositivo respondió con el código {0}", d.problema.unwrap_or_default()),
            Some(d) if c.conectado && igual(&d.clase, "Net") && !b.conectado() => tr!("El PC se ha quedado sin conexión"),
            Some(d) if c.es_el_de_antes(&d) => {
                // Sigue el de siempre y funciona: no hay nada que deshacer.
                let m = if c.motivo.is_empty() {
                    tr!("Windows ha dejado el driver que ya tenías")
                } else {
                    c.motivo.clone()
                };
                return c.acabar(b, Final::SinCambios, m);
            }
            Some(d) => {
                c.nueva = d.version;
                return c.acabar(b, Final::Hecho, String::new());
            }
        };
    }
    c.motivo = fallo;
    volver(b, c)
}

fn volver(b: &mut impl Banco, mut c: Cambio) -> Cambio {
    // Si el diario no se puede escribir se sigue igual: dejarlo roto sería peor.
    let _ = c.pasar(b, Fase::Volviendo);
    // Si el dispositivo usa un paquete que antes no estaba, es ese. Si no aparece, solo se quita
    // cuando no hay duda: otro programa podría haber añadido el suyo a la vez.
    let nuevos: Vec<String> = b.paquetes().into_iter().filter(|p| !c.paquetes.iter().any(|v| igual(v, p))).collect();
    let actual = b.mirar(&c.dispositivo).map(|d| d.inf).unwrap_or_default();
    let sobra = nuevos.iter().find(|p| igual(p, &actual)).or(match &nuevos[..] {
        [uno] if actual.is_empty() => Some(uno),
        _ => None,
    });
    let mut problemas = vec![];
    if let Some(Err(e)) = sobra.map(|p| b.quitar(p)) {
        problemas.push(e);
    }
    let puesto = |b: &mut _, c: &Cambio, intentos| {
        for i in 0..intentos {
            if i > 0 {
                Banco::esperar_un_segundo(b);
            }
            if Banco::mirar(b, &c.dispositivo).is_some_and(|d| c.es_el_de_antes(&d) && (d.problema.is_none() || d.problema == c.problema)) {
                return true;
            }
        }
        false
    };
    // Al quitar el nuevo, Windows suele poner el anterior él solo.
    let mut bien = puesto(b, &c, 5);
    if !bien {
        if let Some(k) = c.copia.clone() {
            if let Err(e) = b.reponer(&k) {
                problemas.push(e);
            }
        }
        bien = puesto(b, &c, PACIENCIA);
    }
    if bien {
        return c.acabar(b, Final::Vuelto, String::new());
    }
    problemas.insert(0, c.motivo.clone());
    c.acabar(b, Final::Averiado, problemas.join(". "))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Windows de mentira: los paquetes que tiene, el que usa el dispositivo y qué debe fallar.
    #[derive(Clone)]
    struct Falso {
        tiene: Vec<(&'static str, &'static str)>,
        usa: Option<&'static str>,
        malo: Option<Option<u32>>,
        clase: &'static str,
        sin: Vec<&'static str>,
        diario: Vec<Cambio>,
        /// Se va la luz al guardar por enésima vez.
        corte: usize,
        red: bool,
        copiado: bool,
    }
    impl Falso {
        fn nuevo() -> Self {
            Self {
                tiene: vec![("oem1.inf", "1.0")],
                usa: Some("oem1.inf"),
                malo: None,
                clase: "Media",
                sin: vec![],
                diario: vec![],
                corte: usize::MAX,
                red: true,
                copiado: false,
            }
        }
        fn falla(&self, que: &str) -> Result<(), String> {
            if self.sin.contains(&que) {
                Err(format!("falla {que}"))
            } else {
                Ok(())
            }
        }
        fn version(&self) -> &'static str {
            self.tiene.iter().find(|t| Some(t.0) == self.usa).map_or("", |t| t.1)
        }
    }
    impl Banco for Falso {
        fn ahora(&self) -> i64 {
            self.diario.len() as i64
        }
        fn guardar(&mut self, c: &Cambio) -> Result<(), String> {
            self.falla("diario")?;
            self.diario.push(c.clone());
            if self.diario.len() == self.corte {
                std::panic::resume_unwind(Box::new("apagón"));
            }
            Ok(())
        }
        fn preparado(&mut self) -> Result<(), String> {
            self.falla("corriente")
        }
        fn mirar(&mut self, _: &str) -> Option<Dispositivo> {
            let v = self.version();
            let problema = if v == "2.0" { self.malo } else { None };
            if problema == Some(None) {
                return None;
            }
            Some(Dispositivo {
                inf: self.usa.unwrap_or_default().into(),
                version: v.into(),
                proveedor: "Prueba".into(),
                clase: self.clase.into(),
                problema: if self.usa.is_none() { Some(28) } else { problema.flatten() },
                ..Default::default()
            })
        }
        fn paquetes(&mut self) -> Vec<String> {
            self.tiene.iter().map(|t| t.0.to_uppercase()).collect()
        }
        fn conectado(&mut self) -> bool {
            self.version() != "2.0" || self.red
        }
        fn copiar(&mut self, _: &str) -> Result<String, String> {
            self.falla("copia")?;
            self.copiado = true;
            Ok("copia".into())
        }
        fn instalar(&mut self) -> Result<(), String> {
            self.falla("instalar")?;
            self.tiene.push(("oem2.inf", "2.0"));
            self.usa = Some("oem2.inf");
            if self.sin.contains(&"viejo") {
                self.tiene.retain(|t| t.0 != "oem1.inf");
            }
            Ok(())
        }
        fn quitar(&mut self, inf: &str) -> Result<(), String> {
            self.falla("quitar")?;
            assert!(igual(inf, "oem2.inf"), "nunca se quita un paquete que no ha puesto Enchufa: {inf}");
            self.tiene.retain(|t| t.0 != "oem2.inf");
            self.usa = self.tiene.first().map(|t| t.0);
            Ok(())
        }
        fn reponer(&mut self, _: &str) -> Result<(), String> {
            assert!(self.copiado);
            self.falla("reponer")?;
            self.tiene.push(("oem3.inf", "1.0"));
            self.usa = Some("oem3.inf");
            Ok(())
        }
        fn esperar_un_segundo(&mut self) {}
    }
    fn fin(b: &mut Falso) -> (Fase, &'static str) {
        let c = cambiar(b, "X");
        (c.fase, b.version())
    }

    #[test]
    fn si_todo_va_bien_queda_el_nuevo() {
        let mut b = Falso::nuevo();
        let c = cambiar(&mut b, "X");
        assert_eq!((c.fase, c.nueva.as_str(), c.copia.as_deref()), (Fase::Fin(Final::Hecho), "2.0", Some("copia")));
        let fases: Vec<_> = c.pasos.iter().map(|p| p.1).collect();
        assert_eq!(fases, [Fase::Comprobando, Fase::Copiando, Fase::Instalando, Fase::Probando, Fase::Fin(Final::Hecho)]);
    }
    #[test]
    fn si_el_nuevo_falla_vuelve_el_de_antes() {
        for malo in [Some(43), None] {
            for sin in [vec![], vec!["viejo"]] {
                let mut b = Falso::nuevo();
                (b.malo, b.sin) = (Some(malo), sin.clone());
                assert_eq!(fin(&mut b), (Fase::Fin(Final::Vuelto), "1.0"), "{malo:?} {sin:?}");
            }
        }
    }
    #[test]
    fn si_falla_algo_antes_de_tocar_no_cambia_nada() {
        for que in ["corriente", "copia", "diario", "instalar"] {
            let mut b = Falso::nuevo();
            b.sin = vec![que];
            assert_eq!(fin(&mut b), (Fase::Fin(Final::SinCambios), "1.0"), "{que}");
            assert_eq!(b.tiene.len(), 1, "{que}");
        }
        let mut b = Falso::nuevo();
        b.clase = "SCSIAdapter";
        assert_eq!(fin(&mut b), (Fase::Fin(Final::SinCambios), "1.0"));
    }
    #[test]
    fn un_driver_de_red_que_deja_sin_conexion_no_vale() {
        let mut b = Falso::nuevo();
        (b.clase, b.red) = ("Net", false);
        assert_eq!(fin(&mut b), (Fase::Fin(Final::Vuelto), "1.0"));
    }
    #[test]
    fn si_no_hay_forma_lo_dice() {
        let mut b = Falso::nuevo();
        (b.malo, b.sin) = (Some(Some(43)), vec!["quitar", "reponer"]);
        let c = cambiar(&mut b, "X");
        assert_eq!(c.fase, Fase::Fin(Final::Averiado));
        assert!(c.motivo.contains("43") && c.motivo.contains("falla quitar") && c.motivo.contains("falla reponer"), "{}", c.motivo);
    }
    #[test]
    fn si_pide_reiniciar_se_decide_despues() {
        let mut b = Falso::nuevo();
        b.malo = Some(Some(14));
        let c = cambiar(&mut b, "X");
        assert_eq!((c.fase, c.a_medias()), (Fase::Reiniciar, true));
        let mut bien = b.clone();
        bien.malo = None;
        assert_eq!(recuperar(&mut bien, c.clone()).fase, Fase::Fin(Final::Hecho));
        b.malo = Some(Some(43));
        assert_eq!((recuperar(&mut b, c).fase, b.version()), (Fase::Fin(Final::Vuelto), "1.0"));
    }
    /// Corta la luz en cada paso y arranca de nuevo con lo que quedó escrito.
    #[test]
    fn un_apagon_en_cualquier_paso_acaba_con_el_dispositivo_funcionando() {
        for malo in [None, Some(Some(43))] {
            for corte in 1..=6 {
                let mut b = Falso::nuevo();
                (b.malo, b.corte) = (malo, corte);
                let cortado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cambiar(&mut b, "X"))).is_err();
                let ultimo = b.diario.last().cloned().expect("diario");
                b.corte = usize::MAX;
                let texto = serde_json::to_string(&ultimo).expect("se escribe");
                let c = recuperar(&mut b, serde_json::from_str(&texto).expect("se lee"));
                let bueno = if malo.is_some() { "1.0" } else { b.version() };
                assert_eq!(b.version(), bueno, "malo {malo:?}, corte {corte}, {cortado}, {:?}", c.fase);
                assert!(!c.a_medias() && c.fase != Fase::Fin(Final::Averiado), "corte {corte}: {:?}", c.fase);
            }
        }
    }
    #[test]
    fn el_problema_que_ya_tenia_no_es_culpa_del_nuevo() {
        let mut b = Falso::nuevo();
        (b.usa, b.tiene) = (None, vec![]);
        let c = cambiar(&mut b, "X");
        assert_eq!((c.fase, c.copia), (Fase::Fin(Final::Hecho), None));
    }
}
