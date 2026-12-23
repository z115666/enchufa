use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize)]
pub struct Dispositivo {
    pub id: String,
    pub nombre: String,
    pub clase: String,
    pub fabricante: String,
    pub padre: String,
    pub version: String,
    pub inf: String,
    pub proveedor: String,
    /// Fecha del driver, en segundos desde 1970.
    pub fecha_driver: Option<i64>,
    /// Código de problema del Administrador de dispositivos. `None` si funciona.
    pub problema: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Evento {
    pub canal: String,
    pub proveedor: String,
    pub id: u32,
    /// Segundos desde 1970, en UTC.
    pub momento: i64,
    pub datos: Vec<(String, String)>,
}

impl Evento {
    pub fn dato(&self, nombre: &str) -> Option<&str> {
        self.datos.iter().find(|(n, _)| n.eq_ignore_ascii_case(nombre)).map(|(_, v)| v.as_str())
    }
    /// Identificador de dispositivo al que se refiere el evento.
    pub fn dispositivo(&self) -> Option<&str> {
        self.dato("DeviceInstanceId").or_else(|| self.dato("DriverNameLength").and(self.dato("DriverName")))
    }
}

/// Instalación que Windows no pudo terminar, según `setupapi.dev.log`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct InstalacionFallida {
    pub asunto: String,
    /// Hora local tal como la escribe Windows.
    pub cuando: String,
    pub codigo: String,
}

/// Disco físico con el número que Windows le da ahora mismo.
#[derive(Debug, Clone, Serialize)]
pub struct Disco {
    pub numero: u32,
    pub nombre: String,
}

/// Programa instalado de un fabricante conocido.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Programa {
    pub nombre: String,
    pub version: String,
}

/// Driver que ofrece Windows Update y no está instalado.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Novedad {
    /// Identificador de la actualización en Windows Update.
    pub id: String,
    /// Tamaño máximo de la descarga. Cero si no se sabe.
    pub bytes: u64,
    pub titulo: String,
    pub modelo: String,
    pub proveedor: String,
    pub clase: String,
    pub hardware: String,
    /// Fecha del driver, en segundos desde 1970.
    pub fecha: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fuente {
    pub nombre: String,
    pub leidos: usize,
    /// Motivo por el que no se pudo leer, si lo hubo.
    pub aviso: Option<String>,
}

#[derive(Debug, Default)]
pub struct Equipo {
    pub dispositivos: Vec<Dispositivo>,
    pub eventos: Vec<Evento>,
    pub discos: Vec<Disco>,
    pub programas: Vec<Programa>,
    /// `None` si aún no se ha preguntado a Windows Update.
    pub novedades: Option<Vec<Novedad>>,
    pub instalaciones_fallidas: Vec<InstalacionFallida>,
    pub fuentes: Vec<Fuente>,
    /// Lo que Enchufa ha lanzado en este equipo, de más antiguo a más reciente.
    pub operaciones: Vec<Operacion>,
    /// Drivers que ha cambiado Enchufa.
    pub cambios: Vec<crate::cambio::Cambio>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Gravedad {
    Alta,
    Media,
    Baja,
}

/// Quién resolvería el problema. La versión 0.1 no ejecuta ninguna acción.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Quien {
    /// Reversible y de bajo riesgo: la app puede hacerlo sola.
    App,
    /// La app puede hacerlo, pero pregunta antes.
    Permiso,
    /// Requiere manos: cable, puerto, pieza o web del fabricante.
    Persona,
}

#[derive(Debug, Clone, Serialize)]
pub struct Hallazgo {
    pub regla: &'static str,
    pub gravedad: Gravedad,
    pub quien: Quien,
    pub titulo: String,
    pub explicacion: String,
    pub que_hacer: String,
    pub dispositivo: Option<String>,
    pub veces: usize,
    pub primera: Option<i64>,
    pub ultima: Option<i64>,
    /// Fecha de cada fallo, de más antiguo a más reciente.
    pub momentos: Vec<i64>,
    /// Cuándo cambió el driver al que se atribuye el fallo.
    pub cambio: Option<i64>,
}

/// Reinicios que Windows tiene pendientes y cuándo arrancó por última vez.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reinicio {
    /// Windows o Windows Update piden reiniciar.
    pub windows: bool,
    /// Ficheros que se cambiarán al arrancar.
    pub ficheros: usize,
    pub arranque: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Resultado {
    #[default]
    EnMarcha,
    /// El instalador se cerró y aún no se ve la versión nueva.
    Esperando,
    PideReinicio,
    Hecha,
    /// Han cambiado unos módulos y otros no.
    #[serde(alias = "otraversion")]
    Parcial,
    SinCambios,
    /// No se sabe qué versión traía el paquete.
    SinConfirmar,
    /// El programa ha desaparecido.
    Falta,
}

/// Cada paso de una operación.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hecho {
    Comprobada,
    Permiso,
    Cerrado(Option<u32>),
    SinAbrir(String),
    PideReinicio,
    Reiniciado,
    Comprobado(String),
    /// Módulos al día y total.
    Modulos(usize, usize),
}

/// Parte de un paquete: qué versión había y cuál trae.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Modulo {
    /// Como se llama dentro del paquete.
    pub nombre: String,
    pub antes: String,
    pub esperada: String,
}

/// Instalación lanzada por Enchufa, con todo su rastro.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Operacion {
    pub clave: String,
    pub nombre: String,
    pub antes: String,
    pub esperada: String,
    pub fichero: String,
    pub firmante: String,
    /// Huella del instalador que se ejecutó.
    pub sha256: String,
    pub origen: Option<String>,
    /// Módulos que ya estaban instalados y que trae el paquete. Vacío si no se pudo leer.
    #[serde(default)]
    pub modulos: Vec<Modulo>,
    pub inicio: i64,
    pub fin: Option<i64>,
    /// Código con el que terminó el instalador.
    pub salida: Option<u32>,
    pub reinicio_antes: Reinicio,
    pub resultado: Resultado,
    pub pasos: Vec<(i64, Hecho)>,
}
