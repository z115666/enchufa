//! Cambiar un driver sin quedarse a medias. Aquí está solo el orden de los pasos y las decisiones;
//! lo que toca Windows está detrás de [`Banco`], así que cada fallo se puede provocar en una prueba.
//!
//! La regla: antes de tocar nada queda escrito qué se va a hacer y cómo deshacerlo. Si después el
//! dispositivo no responde, se vuelve al driver anterior, sin internet y sin preguntar.
use crate::{fecha, modelo::Dispositivo, novedades::excluida, tr};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Segundos que se le dan al dispositivo para arrancar con el driver nuevo.
const PACIENCIA: u32 = 30;
/// Código 14: el dispositivo funcionará después de reiniciar. No es un fallo.
const FALTA_REINICIAR: u32 = 14;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fase {
    #[default]
    Comprobando,
    Descargando,
    Copiando,
    /// Punto de restauración: la segunda red. Si no se puede crear, se dice y se sigue.
    Punto,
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

/// Punto de restauración de Windows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Punto {
    #[default]
    SinMirar,
    Nuevo,
    /// Windows no crea otro si ya hay uno de las últimas 24 horas.
    Reciente,
    No(String),
}

/// Todo lo que hace falta para deshacer el cambio aunque se vaya la luz.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cambio {
    /// Identificador de lo que ofrece Windows Update.
    pub oferta: String,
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
    pub punto: Punto,
    /// Quien instala ha pedido reiniciar.
    pub reinicio: bool,
    /// Volver atrás lo ha pedido la persona, no un fallo.
    pub pedido: bool,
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
    /// Trae el driver nuevo, sin tocar todavía nada.
    fn descargar(&mut self) -> Result<(), String>;
    /// Guarda el paquete en una carpeta y comprueba que está entero.
    fn copiar(&mut self, inf: &str) -> Result<String, String>;
    fn punto(&mut self) -> Punto;
    /// Devuelve si hay que reiniciar para terminar.
    fn instalar(&mut self) -> Result<bool, String>;
    fn quitar(&mut self, inf: &str) -> Result<(), String>;
    /// Pone la copia aunque Windows prefiera otro.
    fn reponer(&mut self, copia: &str, dispositivo: &str) -> Result<(), String>;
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
        if self.pasos.last().is_none_or(|p| p.1 != f) {
            self.pasos.push((b.ahora(), f));
        }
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
    /// Deja escrito que se ha empezado, antes de buscar nada.
    pub fn empezar(b: &mut impl Banco, oferta: &str) -> Result<Self, String> {
        let mut c = Self {
            oferta: oferta.into(),
            ..Default::default()
        };
        c.pasar(b, Fase::Comprobando).map(|()| c)
    }
    /// Se acaba antes de tocar nada.
    pub fn dejarlo(self, b: &mut impl Banco, motivo: String) -> Self {
        self.acabar(b, Final::SinCambios, motivo)
    }
    pub fn inicio(&self) -> i64 {
        self.pasos.first().map_or(0, |p| p.0)
    }
    /// Esa versión falló en este equipo: no se vuelve a ofrecer.
    pub fn fallo(&self) -> bool {
        !self.pedido && matches!(self.fase, Fase::Fin(Final::Vuelto | Final::Averiado))
    }
    pub fn a_medias(&self) -> bool {
        matches!(self.fase, Fase::Instalando | Fase::Probando | Fase::Volviendo | Fase::Reiniciar)
    }
    fn es_el_de_antes(&self, d: &Dispositivo) -> bool {
        d.version == self.version && igual(&d.proveedor, &self.proveedor)
    }
}

/// Cambia el driver de `c.dispositivo` por el que traiga `b`, lo prueba y, si falla, vuelve atrás.
pub fn cambiar(b: &mut impl Banco, mut c: Cambio) -> Cambio {
    let Some(d) = b.mirar(&c.dispositivo) else {
        return c.acabar(b, Final::SinCambios, tr!("El dispositivo ya no está conectado"));
    };
    (c.nombre, c.inf, c.version, c.proveedor, c.problema) = (d.nombre, d.inf, d.version, d.proveedor, d.problema);
    if excluida(&d.clase) {
        return c.acabar(b, Final::SinCambios, tr!("Este tipo de driver no lo toco: si falla, el PC podría no arrancar"));
    }
    if let Err(e) = c.pasar(b, Fase::Comprobando).and_then(|()| b.preparado()) {
        return c.acabar(b, Final::SinCambios, e);
    }
    if let Err(e) = c.pasar(b, Fase::Descargando).and_then(|()| b.descargar()) {
        return c.acabar(b, Final::SinCambios, e);
    }
    (c.paquetes, c.conectado) = (b.paquetes(), b.conectado());
    if anadido(&c.inf) {
        match c.pasar(b, Fase::Copiando).and_then(|()| b.copiar(&c.inf)) {
            Ok(k) => c.copia = Some(k),
            Err(e) => return c.acabar(b, Final::SinCambios, tr!("No he podido guardar la copia, así que no cambio nada: {0}", e)),
        }
    }
    if let Err(e) = c.pasar(b, Fase::Punto) {
        return c.acabar(b, Final::SinCambios, e);
    }
    c.punto = b.punto();
    if let Err(e) = c.pasar(b, Fase::Instalando) {
        return c.acabar(b, Final::SinCambios, e);
    }
    match b.instalar() {
        Ok(r) => c.reinicio = r,
        Err(e) => c.motivo = e,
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

/// Vuelve al driver anterior porque lo pide la persona.
pub fn deshacer(b: &mut impl Banco, mut c: Cambio) -> Cambio {
    if c.fase != Fase::Fin(Final::Hecho) {
        return c;
    }
    c.pedido = true;
    volver(b, c)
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
        let d = b.mirar(&c.dispositivo);
        if let Some(d) = d.as_ref().filter(|d| !d.version.is_empty() && !c.es_el_de_antes(d)) {
            c.nueva.clone_from(&d.version);
        }
        fallo = match d {
            None => tr!("El dispositivo ha dejado de aparecer"),
            Some(d) if !tras_reiniciar && (d.problema == Some(FALTA_REINICIAR) || (c.reinicio && c.motivo.is_empty() && c.es_el_de_antes(&d))) => {
                return match c.pasar(b, Fase::Reiniciar) {
                    Ok(()) => c,
                    Err(_) => volver(b, c),
                };
            }
            Some(d) if d.problema.is_some() && d.problema != c.problema => tr!("El dispositivo respondió con el código {0}", d.problema.unwrap_or_default()),
            Some(d) if c.conectado && igual(&d.clase, "Net") && !b.conectado() => tr!("El PC se ha quedado sin conexión"),
            // Windows puede tardar un momento en enseñar el cambio.
            Some(d) if c.es_el_de_antes(&d) && c.motivo.is_empty() && i < 5 => String::new(),
            Some(d) if c.es_el_de_antes(&d) => {
                // Sigue el de siempre y funciona: no hay nada que deshacer.
                let m = if c.motivo.is_empty() {
                    tr!("Windows ha dejado el driver que ya tenías")
                } else {
                    c.motivo.clone()
                };
                return c.acabar(b, Final::SinCambios, m);
            }
            Some(_) => return c.acabar(b, Final::Hecho, String::new()),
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
            if let Err(e) = b.reponer(&k, &c.dispositivo) {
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

const PASOS: [Fase; 6] = [Fase::Comprobando, Fase::Descargando, Fase::Copiando, Fase::Punto, Fase::Instalando, Fase::Probando];

impl Cambio {
    fn estado(&self, vivo: bool, arranque: i64) -> &'static str {
        match self.fase {
            Fase::Fin(Final::Hecho) => "hecho",
            Fase::Fin(Final::SinCambios) => "sincambios",
            Fase::Fin(Final::Vuelto) => "vuelto",
            Fase::Fin(Final::Averiado) => "averiado",
            _ if vivo => "enmarcha",
            Fase::Reiniciar if arranque > self.pasos.last().map_or(0, |p| p.0) => "comprobar",
            Fase::Reiniciar => "reiniciar",
            _ if self.a_medias() => "cortado",
            // Se cerró antes de tocar nada.
            _ => "sincambios",
        }
    }
    /// Titular y explicación.
    fn resumen(&self, estado: &str) -> (String, String) {
        let v = &self.version;
        match estado {
            "hecho" => (
                tr!("Driver nuevo instalado y probado"),
                tr!("Guardo la copia de la {0} por si acaso. Si después aparece algún fallo, lo verás en el Diario.", v),
            ),
            "vuelto" if self.pedido => (tr!("Has vuelto a la {0}", v), tr!("Tu PC funciona con el driver de siempre.")),
            "vuelto" => (
                tr!("El nuevo fallaba y he vuelto al de siempre"),
                tr!("Tu PC funciona con la {0}. No te volveré a ofrecer esa versión: esperaré a la siguiente.", v),
            ),
            "averiado" => (
                tr!("No he podido dejarlo como estaba"),
                match self.punto {
                    Punto::Nuevo | Punto::Reciente => tr!("El dispositivo no responde bien. Reinicia el PC y, si sigue igual, usa Restaurar sistema de Windows: hay un punto de hoy."),
                    _ => tr!("El dispositivo no responde bien. Reinicia el PC y, si sigue igual, descarga su driver de la web del fabricante."),
                },
            ),
            "reiniciar" => (
                tr!("Falta reiniciar el PC"),
                tr!("Guarda tu trabajo y usa Reiniciar, no Apagar. Al abrir Enchufa después, comprobaré que funciona y, si no, volveré al de antes."),
            ),
            "comprobar" => (tr!("Has reiniciado. ¿Compruebo el driver nuevo?"), tr!("Miro si el dispositivo responde. Si no, vuelvo al de antes.")),
            "cortado" => (
                tr!("El cambio de driver se cortó a medias"),
                tr!("Había dejado anotado por dónde iba. Compruebo cómo ha quedado y, si no funciona, pongo la copia. No hace falta internet."),
            ),
            "sincambios" => (tr!("No he cambiado nada"), tr!("Tu PC sigue como estaba.")),
            _ => match self.fase {
                Fase::Comprobando => (tr!("Comprobando antes de tocar nada"), tr!("Tu PC sigue igual que antes.")),
                Fase::Descargando => (tr!("Descargando el driver"), tr!("Tu PC sigue igual que antes.")),
                Fase::Copiando | Fase::Punto => (tr!("Guardando copia del que tienes"), tr!("Tu PC sigue igual que antes.")),
                Fase::Instalando => (tr!("Cambiando el driver"), tr!("No apagues el PC. La pantalla, el sonido o la red pueden cortarse unos segundos.")),
                Fase::Volviendo => (tr!("Volviendo al driver de antes"), tr!("No apagues el PC.")),
                _ => (tr!("Probando que funciona"), tr!("No apagues el PC.")),
            },
        }
    }
    fn prueba(&self, f: Fase) -> String {
        match f {
            Fase::Comprobando => tr!("Con corriente, con espacio y sin reinicios pendientes."),
            Fase::Descargando => tr!("De Windows Update, que comprueba la firma antes de entregarlo."),
            Fase::Copiando => tr!("Copia de la {0} guardada en este PC.", self.version),
            Fase::Punto => match &self.punto {
                Punto::Nuevo => tr!("Creado, y he comprobado que existe."),
                Punto::Reciente => tr!("Ya había uno de las últimas 24 horas. Lo he comprobado."),
                Punto::No(m) => tr!("Windows no lo ha creado: {0}. La copia del driver basta para volver.", m),
                Punto::SinMirar => String::new(),
            },
            Fase::Instalando if self.nueva.is_empty() => String::new(),
            Fase::Instalando => tr!("De la {0} a la {1}.", self.version, self.nueva),
            _ if self.reinicio => tr!("El dispositivo responde sin errores. Windows recomienda reiniciar cuando puedas."),
            _ => tr!("El dispositivo responde sin errores."),
        }
    }
}

/// Lo que enseña la ventana. `vivo`: el proceso que hace el cambio sigue trabajando.
pub fn a_vista(c: &Cambio, vivo: bool, arranque: i64) -> Value {
    let estado = c.estado(vivo, arranque);
    let (titulo, texto) = c.resumen(estado);
    let paso = |f: Fase| c.pasos.iter().any(|p| p.1 == f);
    let ultimo = PASOS.iter().rposition(|f| paso(*f)).unwrap_or(0);
    let mal = !c.pedido && matches!(estado, "sincambios" | "vuelto" | "averiado" | "cortado");
    let pasos: Vec<Value> = PASOS
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let como = match i {
                _ if i > ultimo => "",
                _ if !paso(*f) => "nada",
                _ if i < ultimo => "ok",
                _ if mal => "mal",
                _ if matches!(estado, "enmarcha" | "reiniciar" | "comprobar") => "ahora",
                _ => "ok",
            };
            let nombre = match f {
                Fase::Comprobando => tr!("Estado del PC"),
                Fase::Descargando => tr!("Descarga"),
                Fase::Copiando => tr!("Copia del que tienes"),
                Fase::Punto => tr!("Punto de restauración"),
                Fase::Instalando => tr!("Instalación"),
                _ => tr!("Prueba"),
            };
            let nota = match como {
                "ok" => c.prueba(*f),
                "nada" => tr!("Es de los que trae Windows, que siempre se puede recuperar."),
                "mal" if estado == "cortado" => tr!("Se cortó aquí."),
                "mal" if c.motivo.is_empty() => tr!("Se interrumpió antes de cambiar nada."),
                "mal" => format!("{}.", c.motivo.trim_end_matches('.')),
                _ => String::new(),
            };
            json!({ "nombre": nombre, "estado": como, "nota": nota })
        })
        .collect();
    json!({
        "id": c.inicio(), "oferta": c.oferta, "dispositivo": c.dispositivo, "nombre": c.nombre, "antes": c.version, "nueva": c.nueva,
        "estado": estado, "fase": c.fase, "titulo": titulo, "texto": texto, "pasos": pasos, "motivo": c.motivo,
        "copiado": c.copia.is_some(),
    })
}

/// La misma forma que tienen las demás instalaciones en el Diario.
pub fn a_diario(c: &Cambio, vivo: bool, arranque: i64) -> Value {
    let estado = c.estado(vivo, arranque);
    let (titulo, texto) = c.resumen(estado);
    let linea = |f: &Fase| match f {
        Fase::Comprobando => tr!("Diste permiso y comprobé el PC"),
        Fase::Descargando => tr!("Pedí el driver a Windows Update"),
        Fase::Copiando => tr!("Guardé copia de la {0}", c.version),
        Fase::Punto => tr!("Pedí a Windows un punto de restauración"),
        Fase::Instalando => tr!("Empecé a cambiar el driver"),
        Fase::Probando => tr!("Probé el dispositivo"),
        Fase::Volviendo if c.pedido => tr!("Me pediste volver al de antes"),
        Fase::Volviendo => tr!("Empecé a volver al de antes: {0}", c.motivo),
        Fase::Reiniciar => tr!("Windows necesita reiniciar para terminar"),
        Fase::Fin(Final::Hecho) => tr!("Funciona con la {0}", c.nueva),
        Fase::Fin(Final::SinCambios) => tr!("Lo dejé como estaba: {0}", c.motivo),
        Fase::Fin(Final::Vuelto) => tr!("Funciona otra vez con la {0}", c.version),
        Fase::Fin(Final::Averiado) => tr!("No conseguí dejarlo como estaba: {0}", c.motivo),
    };
    json!({
        "id": c.inicio(), "clave": "driver", "nombre": c.nombre, "antes": c.version, "esperada": c.nueva,
        "resultado": estado, "abierta": false, "titulo": titulo, "texto": texto, "sha256": "",
        "pasos": c.pasos.iter().map(|(t, f)| json!({ "cuando": t, "texto": linea(f) })).collect::<Vec<_>>(),
    })
}

/// Una línea para el informe.
pub fn a_texto(c: &Cambio) -> String {
    format!("{} UTC. {}: {}", fecha::escribir(c.inicio()), c.nombre, c.resumen(c.estado(false, 0)).0)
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
        fn descargar(&mut self) -> Result<(), String> {
            self.falla("descarga")
        }
        fn punto(&mut self) -> Punto {
            self.falla("punto").map_or_else(Punto::No, |()| Punto::Nuevo)
        }
        fn copiar(&mut self, _: &str) -> Result<String, String> {
            self.falla("copia")?;
            self.copiado = true;
            Ok("copia".into())
        }
        fn instalar(&mut self) -> Result<bool, String> {
            self.falla("instalar")?;
            if self.sin.contains(&"ahora") {
                return Ok(true);
            }
            self.tiene.push(("oem2.inf", "2.0"));
            self.usa = Some("oem2.inf");
            if self.sin.contains(&"viejo") {
                self.tiene.retain(|t| t.0 != "oem1.inf");
            }
            Ok(false)
        }
        fn quitar(&mut self, inf: &str) -> Result<(), String> {
            self.falla("quitar")?;
            assert!(igual(inf, "oem2.inf"), "nunca se quita un paquete que no ha puesto Enchufa: {inf}");
            self.tiene.retain(|t| t.0 != "oem2.inf");
            self.usa = self.tiene.first().map(|t| t.0);
            Ok(())
        }
        fn reponer(&mut self, _: &str, _: &str) -> Result<(), String> {
            assert!(self.copiado);
            self.falla("reponer")?;
            self.tiene.push(("oem3.inf", "1.0"));
            self.usa = Some("oem3.inf");
            Ok(())
        }
        fn esperar_un_segundo(&mut self) {}
    }
    fn x() -> Cambio {
        Cambio {
            dispositivo: "X".into(),
            ..Default::default()
        }
    }
    fn fin(b: &mut Falso) -> (Fase, &'static str) {
        let c = cambiar(b, x());
        (c.fase, b.version())
    }

    #[test]
    fn si_todo_va_bien_queda_el_nuevo() {
        let mut b = Falso::nuevo();
        let c = cambiar(&mut b, x());
        assert_eq!((c.fase, c.nueva.as_str(), c.copia.as_deref()), (Fase::Fin(Final::Hecho), "2.0", Some("copia")));
        let fases: Vec<_> = c.pasos.iter().map(|p| p.1).collect();
        assert_eq!(
            fases,
            [
                Fase::Comprobando,
                Fase::Descargando,
                Fase::Copiando,
                Fase::Punto,
                Fase::Instalando,
                Fase::Probando,
                Fase::Fin(Final::Hecho)
            ]
        );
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
        for que in ["corriente", "descarga", "copia", "diario", "instalar"] {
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
        let c = cambiar(&mut b, x());
        assert_eq!(c.fase, Fase::Fin(Final::Averiado));
        assert!(c.motivo.contains("43") && c.motivo.contains("falla quitar") && c.motivo.contains("falla reponer"), "{}", c.motivo);
    }
    #[test]
    fn si_pide_reiniciar_se_decide_despues() {
        let mut b = Falso::nuevo();
        b.malo = Some(Some(14));
        let c = cambiar(&mut b, x());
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
            for corte in 1..=9 {
                let mut b = Falso::nuevo();
                (b.malo, b.corte) = (malo, corte);
                let cortado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cambiar(&mut b, x()))).is_err();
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
        let c = cambiar(&mut b, x());
        assert_eq!((c.fase, c.copia), (Fase::Fin(Final::Hecho), None));
    }
    #[test]
    fn sin_punto_de_restauracion_sigue_y_lo_dice() {
        let mut b = Falso::nuevo();
        b.sin = vec!["punto"];
        let c = cambiar(&mut b, x());
        assert_eq!((c.fase, &c.punto), (Fase::Fin(Final::Hecho), &Punto::No("falla punto".into())));
        assert!(a_vista(&c, false, 0)["pasos"][3]["nota"].as_str().is_some_and(|n| n.contains("falla punto")));
    }
    #[test]
    fn si_el_cambio_llega_al_reiniciar_no_dice_que_no_ha_cambiado() {
        let mut b = Falso::nuevo();
        b.sin = vec!["ahora"];
        let c = cambiar(&mut b, x());
        assert_eq!((c.fase, b.version()), (Fase::Reiniciar, "1.0"));
        let cuando = c.pasos.last().map_or(0, |p| p.0);
        assert_eq!((c.estado(false, 0), c.estado(false, cuando + 1), c.estado(true, 0)), ("reiniciar", "comprobar", "enmarcha"));
        assert_eq!(recuperar(&mut b.clone(), c.clone()).fase, Fase::Fin(Final::SinCambios));
        b.tiene.push(("oem2.inf", "2.0"));
        b.usa = Some("oem2.inf");
        assert_eq!(recuperar(&mut b, c).fase, Fase::Fin(Final::Hecho));
    }
    #[test]
    fn se_puede_volver_aunque_funcione_y_entonces_se_sigue_ofreciendo() {
        let mut b = Falso::nuevo();
        let c = cambiar(&mut b, x());
        let c = deshacer(&mut b, c);
        assert_eq!((c.fase, b.version(), c.fallo()), (Fase::Fin(Final::Vuelto), "1.0", false));
        assert_eq!(deshacer(&mut b, c.clone()), c, "solo se deshace lo que está hecho");
        let mut b = Falso::nuevo();
        b.malo = Some(Some(43));
        assert!(cambiar(&mut b, x()).fallo());
    }
    #[test]
    fn la_vista_senala_el_paso_que_fallo() {
        let pasos = |c: &Cambio, vivo| -> Vec<String> {
            a_vista(c, vivo, 0)["pasos"]
                .as_array()
                .map(|v| v.iter().map(|p| p["estado"].as_str().unwrap_or("?").into()).collect())
                .unwrap_or_default()
        };
        let mut b = Falso::nuevo();
        assert_eq!(pasos(&cambiar(&mut b, x()), false), ["ok"; 6]);
        b = Falso::nuevo();
        b.sin = vec!["descarga"];
        assert_eq!(pasos(&cambiar(&mut b, x()), false), ["ok", "mal", "", "", "", ""]);
        b = Falso::nuevo();
        b.malo = Some(Some(43));
        assert_eq!(pasos(&cambiar(&mut b, x()), false), ["ok", "ok", "ok", "ok", "ok", "mal"]);
        // A mitad de la instalación: en marcha si el proceso vive y cortado si no.
        let c = b.diario.iter().find(|c| c.fase == Fase::Instalando).cloned().expect("diario");
        assert_eq!((c.estado(true, 0), c.estado(false, 0)), ("enmarcha", "cortado"));
        assert_eq!((pasos(&c, true)[4].as_str(), pasos(&c, false)[4].as_str()), ("ahora", "mal"));
        assert_eq!(b.diario[0].estado(false, 0), "sincambios");
        // Un driver de los que trae Windows no necesita copia.
        b = Falso::nuevo();
        (b.usa, b.tiene) = (None, vec![]);
        assert_eq!(pasos(&cambiar(&mut b, x()), false)[2], "nada");
    }
}
