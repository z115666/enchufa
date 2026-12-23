//! Reglas: convierten dispositivos y eventos en conclusiones que se pueden explicar.
//! Cada regla es una función pequeña, sin estado, con sus pruebas al final.
use crate::modelo::{Dispositivo, Equipo, Evento, Gravedad, Hallazgo, Quien};
use crate::tr;
use std::collections::BTreeMap;

const PNP: &str = "Microsoft-Windows-Kernel-PnP";
const DIA: i64 = 86_400;
/// Un fallo se relaciona con un cambio de driver si aparece en este plazo.
const VENTANA_CAMBIO: i64 = 7 * DIA;

/// Eventos que consulta la app: canal e identificadores.
pub const CONSULTAS: &[(&str, &[u32])] = &[
    ("System", &[7, 11, 13, 14, 20, 41, 51, 129, 153, 157, 219, 1001, 4101]),
    ("Microsoft-Windows-Kernel-PnP/Configuration", &[400, 411]),
    ("Microsoft-Windows-CodeIntegrity/Operational", &[3023, 3033, 3077]),
];

pub fn diagnosticar(e: &Equipo) -> Vec<Hallazgo> {
    let mut h = Vec::new();
    h.extend(con_problema(e));
    h.extend(fallan_a_ratos(e));
    h.extend(no_carga(e));
    h.extend(discos(e));
    h.extend(pantalla(e));
    h.extend(errores_nvidia(e));
    h.extend(reinicios(e));
    h.extend(bloqueados(e));
    h.extend(actualizaciones(e));
    h.extend(instalaciones(e));
    h.extend(programas_vulnerables(e));
    h.iter_mut().for_each(|x| si_ya_no_pasa(e, x));
    h.sort_by(|a, b| (a.gravedad, std::cmp::Reverse(a.veces), a.regla).cmp(&(b.gravedad, std::cmp::Reverse(b.veces), b.regla)));
    h
}

/// Lo que lleva una semana sin repetirse se cuenta, pero no compite con lo que pasa hoy.
fn si_ya_no_pasa(e: &Equipo, h: &mut Hallazgo) {
    let Some((ultima, ahora)) = h.ultima.zip(e.eventos.iter().map(|x| x.momento).max()) else { return };
    let sigue = h.dispositivo.as_deref().and_then(|i| buscar(e, i)).is_some_and(|d| d.problema.is_some());
    if ahora - ultima > 7 * DIA && !sigue {
        h.explicacion += " ";
        h.explicacion += &tr!("No se repite desde el {0}.", crate::fecha::marca(ultima));
        if h.gravedad == Gravedad::Media {
            h.gravedad = Gravedad::Baja;
        }
    }
}

fn igual(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn buscar<'a>(e: &'a Equipo, id: &str) -> Option<&'a Dispositivo> {
    e.dispositivos.iter().find(|d| igual(&d.id, id))
}

fn nombre(e: &Equipo, id: &str) -> String {
    match buscar(e, id) {
        Some(d) if !d.nombre.is_empty() => d.nombre.clone(),
        _ => tr!("Un dispositivo que ya no está conectado"),
    }
}

fn extremos(v: &[&Evento]) -> (Option<i64>, Option<i64>) {
    (v.iter().map(|x| x.momento).min(), v.iter().map(|x| x.momento).max())
}

/// Fechas de cada fallo para dibujar la cronología. Con 200 sobra.
fn momentos(v: &[&Evento]) -> Vec<i64> {
    let mut m: Vec<i64> = v.iter().map(|x| x.momento).collect();
    m.sort_unstable();
    m.split_off(m.len().saturating_sub(200))
}

fn de<'a>(e: &'a Equipo, proveedor: &'a str, ids: &'a [u32]) -> impl Iterator<Item = &'a Evento> {
    e.eventos.iter().filter(move |x| igual(&x.proveedor, proveedor) && ids.contains(&x.id))
}

/// Dispositivos que crea el propio software, como adaptadores de red virtuales. Se
/// reinician en su uso normal, así que un arranque fallido suelto no significa nada.
fn virtual_(id: &str) -> bool {
    let id = id.to_ascii_uppercase();
    id.starts_with("ROOT\\") || id.starts_with("SWD\\")
}

/// Cambio de driver ocurrido poco antes del primer fallo, si antes de él no había fallos.
fn cambio_previo(e: &Equipo, es: impl Fn(&str) -> bool, primera: i64) -> Option<&Evento> {
    // Solo cuenta si el registro empieza antes del cambio: si no, no se puede saber qué había.
    de(e, PNP, &[400])
        .filter(|x| x.dispositivo().is_some_and(&es))
        .filter(|x| x.dato("DeviceUpdated").is_some_and(|v| igual(v, "true") || v == "1"))
        .filter(|x| {
            // Reconfigurar con la misma versión no es un cambio de driver.
            let anterior = de(e, PNP, &[400])
                .filter(|y| y.momento < x.momento && y.dispositivo().zip(x.dispositivo()).is_some_and(|(a, b)| igual(a, b)))
                .max_by_key(|y| y.momento);
            anterior.is_none_or(|y| y.dato("DriverVersion") != x.dato("DriverVersion"))
        })
        .filter(|x| x.momento <= primera && primera - x.momento <= VENTANA_CAMBIO)
        .max_by_key(|x| x.momento)
}

fn texto_cambio(c: &Evento) -> String {
    let cuando = crate::fecha::marca(c.momento);
    let t = match c.dato("DriverVersion").filter(|v| !v.is_empty()) {
        Some(v) => tr!("Empezó después de que el driver cambiara a la versión {0} el {1}.", v, cuando),
        None => tr!("Empezó después de que el driver cambiara el {0}.", cuando),
    };
    format!(" {t}")
}

/// Significado de los códigos del Administrador de dispositivos que merecen aviso.
fn codigo(c: u32) -> Option<(Gravedad, Quien, String, String)> {
    use {Gravedad::*, Quien::*};
    Some(match c {
        // Deshabilitado a propósito, desconectado o pendiente: no son averías.
        22 | 24 | 45 | 46 | 47 | 54 => return None,
        10 => (Alta, App, tr!("No consigue arrancar."), tr!("Reiniciar el dispositivo y, si sigue igual, reinstalar su driver.")),
        14 => (Media, Permiso, tr!("Necesita que reinicies el PC."), tr!("Reiniciar el PC cuando te venga bien.")),
        28 => (Alta, App, tr!("No tiene driver instalado."), tr!("Buscar su driver en Windows Update e instalarlo.")),
        43 => (
            Alta,
            App,
            tr!("Windows lo detuvo porque informó de un fallo."),
            tr!("Reiniciar el dispositivo. Si se repite, probar otro cable y otro puerto."),
        ),
        39 | 41 | 31 | 37 => (Alta, App, tr!("Su driver está dañado o no carga."), tr!("Reinstalar el driver, con copia del actual.")),
        48 | 52 => (
            Alta,
            Permiso,
            tr!("Windows ha bloqueado su driver por seguridad."),
            tr!("Buscar una versión firmada. No conviene saltarse el bloqueo."),
        ),
        12 | 16 => (
            Media,
            Persona,
            tr!("Le faltan recursos del sistema."),
            tr!("Revisar la BIOS o desconectar algún dispositivo que no uses."),
        ),
        _ => (Media, Permiso, tr!("Windows informa de un problema."), tr!("Reinstalar el driver, con copia del actual.")),
    })
}

/// Otro adaptador Bluetooth físico que sí funciona, si `d` es uno que no arranca.
fn otra_radio<'a>(e: &'a Equipo, d: &Dispositivo) -> Option<&'a Dispositivo> {
    // Los servicios y aparatos emparejados tienen la misma clase, pero cuelgan de BTH, no de USB o PCI.
    let radio = |x: &Dispositivo| {
        let id = x.id.to_ascii_uppercase();
        igual(&x.clase, "Bluetooth") && (id.starts_with("USB\\") || id.starts_with("PCI\\"))
    };
    if !radio(d) || !matches!(d.problema, Some(10 | 31)) {
        return None;
    }
    e.dispositivos.iter().find(|x| radio(x) && x.problema.is_none())
}

fn con_problema(e: &Equipo) -> Vec<Hallazgo> {
    let mut v = Vec::new();
    for d in &e.dispositivos {
        let Some((c, (gravedad, quien, que, hacer))) = d.problema.and_then(|c| codigo(c).map(|x| (c, x))) else {
            continue;
        };
        let ev: Vec<_> = de(e, PNP, &[411]).filter(|x| x.dispositivo().is_some_and(|i| igual(i, &d.id))).collect();
        let (primera, ultima) = extremos(&ev);
        let cambio = primera.and_then(|p| cambio_previo(e, |i| igual(i, &d.id), p));
        if let Some(otra) = otra_radio(e, d) {
            v.push(Hallazgo {
                regla: "bluetooth-repetido",
                gravedad: Gravedad::Baja,
                quien: Quien::Persona,
                titulo: tr!("Tienes dos adaptadores Bluetooth y uno está parado"),
                explicacion: tr!("Windows solo usa uno a la vez. Funciona {0} y {1} no arranca (código {2}).", otra.nombre, d.nombre, c),
                que_hacer: tr!("Si tu Bluetooth va bien, no hagas nada. Para usar {0}, desconecta el otro y reinicia.", d.nombre),
                dispositivo: Some(d.id.clone()),
                veces: ev.len().max(1),
                primera,
                ultima,
                momentos: momentos(&ev),
                cambio: None,
            });
            continue;
        }
        v.push(Hallazgo {
            regla: "dispositivo-con-problema",
            gravedad,
            quien,
            titulo: tr!("{0} no funciona", d.nombre),
            explicacion: format!("{que} {}{}", tr!("Es el código {0} de Windows.", c), cambio.map(texto_cambio).unwrap_or_default()),
            que_hacer: if cambio.is_some() { tr!("Volver al driver anterior y comprobar si responde.") } else { hacer },
            dispositivo: Some(d.id.clone()),
            veces: ev.len().max(1),
            primera,
            ultima,
            momentos: momentos(&ev),
            cambio: cambio.map(|c| c.momento),
        });
    }
    v
}

fn fallan_a_ratos(e: &Equipo) -> Vec<Hallazgo> {
    let mut por: BTreeMap<String, Vec<&Evento>> = BTreeMap::new();
    for x in de(e, PNP, &[411]) {
        if let Some(i) = x.dispositivo() {
            por.entry(i.to_ascii_uppercase()).or_default().push(x);
        }
    }
    por.into_iter()
        .filter(|(id, v)| v.len() >= 2 && !virtual_(id) && buscar(e, id).is_none_or(|d| d.problema.and_then(codigo).is_none()))
        .map(|(id, v)| {
            let (primera, ultima) = extremos(&v);
            let usb = id.starts_with("USB");
            let cambio = primera.and_then(|p| cambio_previo(e, |i| igual(i, &id), p));
            Hallazgo {
                regla: "falla-a-ratos",
                gravedad: if v.len() >= 5 { Gravedad::Alta } else { Gravedad::Media },
                quien: if cambio.is_some() {
                    Quien::Permiso
                } else if usb {
                    Quien::Persona
                } else {
                    Quien::App
                },
                titulo: tr!("{0} falla a ratos", nombre(e, &id)),
                explicacion: tr!("Ahora no da error, pero Windows anotó {0} arranques fallidos.", v.len()) + &cambio.map(texto_cambio).unwrap_or_default(),
                que_hacer: if cambio.is_some() {
                    tr!("Volver al driver anterior y comprobar si deja de fallar.")
                } else if usb {
                    tr!("Probar otro cable y un puerto del propio PC, sin concentrador.")
                } else {
                    tr!("Buscar un driver más nuevo en Windows Update.")
                },
                dispositivo: Some(id),
                veces: v.len(),
                primera,
                ultima,
                momentos: momentos(&v),
                cambio: cambio.map(|c| c.momento),
            }
        })
        .collect()
}

fn no_carga(e: &Equipo) -> Vec<Hallazgo> {
    let mut por: BTreeMap<String, Vec<&Evento>> = BTreeMap::new();
    for x in de(e, PNP, &[219]) {
        let (Some(id), driver) = (x.dispositivo(), x.dato("FailureName").unwrap_or_default()) else {
            continue;
        };
        // WudfRd avisa al arrancar porque su servicio aún no está listo; después carga bien.
        if driver.to_ascii_lowercase().ends_with("wudfrd") {
            continue;
        }
        por.entry(id.to_ascii_uppercase()).or_default().push(x);
    }
    por.into_iter()
        .filter(|(id, _)| buscar(e, id).is_none_or(|d| d.problema.and_then(codigo).is_none()))
        .map(|(id, v)| {
            let (primera, ultima) = extremos(&v);
            Hallazgo {
                regla: "driver-no-carga",
                gravedad: Gravedad::Media,
                quien: Quien::App,
                titulo: tr!("El driver de {0} no siempre carga", nombre(e, &id)),
                explicacion: tr!("Windows intentó cargar el driver y no pudo."),
                que_hacer: tr!("Reinstalar el driver, con copia del actual."),
                dispositivo: Some(id),
                veces: v.len(),
                primera,
                ultima,
                momentos: momentos(&v),
                cambio: None,
            }
        })
        .collect()
}

fn discos(e: &Equipo) -> Vec<Hallazgo> {
    let grupo = |ids: &[u32], prov: &dyn Fn(&str) -> bool| -> Vec<&Evento> { e.eventos.iter().filter(|x| ids.contains(&x.id) && prov(&x.proveedor)).collect() };
    let disco = |p: &str| igual(p, "disk") || igual(p, "Microsoft-Windows-Disk");
    let controladora = |p: &str| ["storahci", "stornvme", "UASPStor", "iaStorAC", "iaStorAVC", "iaStorVD"].iter().any(|x| igual(p, x));
    let mut v = Vec::new();
    let mut anotar = |regla, minimo: usize, gravedad, titulo: fn(&str) -> String, explicacion: String, hacer: String, ev: Vec<&Evento>| {
        // Cada disco por separado: sin saber cuál es, el aviso no sirve de nada.
        let mut por: BTreeMap<Option<u32>, Vec<&Evento>> = BTreeMap::new();
        for x in ev {
            por.entry(numero_disco(x)).or_default().push(x);
        }
        for (n, ev) in por.into_iter().filter(|(_, ev)| ev.len() >= minimo) {
            let (primera, ultima) = extremos(&ev);
            let apagon = apagones(e).into_iter().find(|a| ev.iter().any(|x| precede(x, a)));
            let modelo = n.and_then(|n| e.discos.iter().find(|d| d.numero == n)).map(|d| d.nombre.as_str());
            // Si va por USB, el culpable puede ser el cable o la caja, no el disco.
            let caja = modelo.and_then(|m| {
                e.dispositivos
                    .iter()
                    .find(|d| igual(&d.clase, "DiskDrive") && d.nombre.starts_with(m) && d.padre.to_ascii_uppercase().starts_with("USB\\"))
            });
            let cual = match (n, modelo) {
                (Some(n), Some(m)) => format!(" {}", tr!("Es el disco {0} de Windows. Ahora ese número lo tiene {1}, aunque puede cambiar al reiniciar.", n, m)),
                (Some(n), None) => format!(" {}", tr!("Es el disco {0} de Windows, que ahora no está conectado.", n)),
                _ => String::new(),
            };
            let detras = apagon.map(|a| {
                format!(
                    " {}",
                    tr!("El {0} el PC arrancó tras un apagado brusco, minutos después de estos errores.", crate::fecha::marca(a.momento))
                )
            });
            v.push(Hallazgo {
                regla,
                gravedad: if ev.len() >= 100 || detras.is_some() { Gravedad::Alta } else { gravedad },
                quien: Quien::Persona,
                titulo: titulo(modelo.unwrap_or(&tr!("Un disco"))),
                explicacion: format!("{explicacion}{cual}{}", detras.unwrap_or_default()),
                que_hacer: if caja.is_some() {
                    tr!("Haz copia de lo que tengas en él. Después prueba otro cable y un puerto del propio PC. Si sigue, es la caja o el disco.")
                } else {
                    hacer.clone()
                },
                dispositivo: caja.map(|d| d.padre.clone()),
                veces: ev.len(),
                primera,
                ultima,
                momentos: momentos(&ev),
                cambio: None,
            });
        }
    };
    anotar(
        "disco-sectores",
        1,
        Gravedad::Alta,
        |d| tr!("{0} tiene sectores defectuosos", d),
        tr!("Windows no pudo leer parte del disco. Suele ser el aviso previo a una avería."),
        tr!("Haz copia de tus datos hoy. Después revisa la salud del disco."),
        grupo(&[7], &disco),
    );
    anotar(
        "disco-desaparece",
        2,
        Gravedad::Media,
        |d| tr!("{0} se desconecta sin avisar", d),
        tr!("Windows perdió el disco de golpe. Si no lo sacaste tú, suele ser el cable, el puerto o la alimentación."),
        tr!("Cambia el cable y conéctalo directamente al PC. Usa «Quitar hardware con seguridad» al sacarlo."),
        grupo(&[157], &disco),
    );
    let mut lentos = grupo(&[11, 51, 153], &disco);
    lentos.extend(grupo(&[129], &controladora));
    anotar(
        "disco-no-responde",
        3,
        Gravedad::Media,
        |d| tr!("{0} tarda en responder", d),
        tr!("Windows tuvo que repetir operaciones o reiniciar la conexión con el disco. Se nota como parones."),
        tr!("Haz copia de lo que tengas en él. Después revisa su salud y la conexión: el cable si es externo, el firmware si es SSD."),
        lentos,
    );
    v
}

/// Número de disco al que se refiere un evento: viene como `\\Device\\Harddisk3\\DR3`.
fn numero_disco(x: &Evento) -> Option<u32> {
    x.datos.iter().find_map(|(_, v)| {
        let v = v.to_ascii_lowercase();
        let resto = &v[v.find("harddisk")? + "harddisk".len()..];
        resto.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
    })
}

/// Arranques tras un apagado brusco y sin pantallazo azul.
fn apagones(e: &Equipo) -> Vec<&Evento> {
    de(e, "Microsoft-Windows-Kernel-Power", &[41]).filter(|x| x.dato("BugcheckCode").is_none_or(|c| c == "0")).collect()
}

/// `x` ocurrió en la media hora anterior a ese arranque.
fn precede(x: &Evento, arranque: &Evento) -> bool {
    (0..=1800).contains(&(arranque.momento - x.momento))
}

fn pantalla(e: &Equipo) -> Vec<Hallazgo> {
    // NVIDIA anota sus reinicios (TDR) por su cuenta, varias líneas por cuelgue, y a menudo sin el 4101.
    let tdr = |x: &&Evento| x.datos.iter().any(|(_, v)| v.contains("TDR"));
    let mut todos: Vec<_> = de(e, "Display", &[4101]).chain(de(e, "nvlddmkm", &[13, 14, 153]).filter(tdr)).collect();
    todos.sort_by_key(|x| x.momento);
    let mut ev: Vec<&Evento> = Vec::new();
    let mut anterior = i64::MIN;
    for x in todos {
        if x.momento.saturating_sub(anterior) > 60 {
            ev.push(x);
        }
        anterior = x.momento;
    }
    let (primera, ultima) = extremos(&ev);
    let Some(p) = primera else { return vec![] };
    let grafica = |i: &str| buscar(e, i).is_some_and(|d| igual(&d.clase, "Display"));
    let cambio = cambio_previo(e, grafica, p);
    vec![Hallazgo {
        regla: "grafica-se-cuelga",
        gravedad: if ev.len() >= 3 { Gravedad::Alta } else { Gravedad::Media },
        quien: if cambio.is_some() { Quien::Permiso } else { Quien::Persona },
        titulo: tr!("La gráfica dejó de responder"),
        explicacion: tr!("Windows tuvo que reiniciar el driver de pantalla.") + &cambio.map(texto_cambio).unwrap_or_default(),
        que_hacer: if cambio.is_some() {
            tr!("Volver al driver de gráfica anterior.")
        } else {
            tr!("Instala el driver de la web oficial. Si sigue, revisa temperatura y quita el overclock.")
        },
        dispositivo: None,
        veces: ev.len(),
        primera,
        ultima,
        momentos: momentos(&ev),
        cambio: cambio.map(|c| c.momento),
    }]
}

/// Errores que anota el driver de NVIDIA sin llegar a reiniciar la gráfica.
fn errores_nvidia(e: &Equipo) -> Option<Hallazgo> {
    let ev: Vec<_> = de(e, "nvlddmkm", &[13, 14, 153]).filter(|x| !x.datos.iter().any(|(_, v)| v.contains("TDR"))).collect();
    if ev.len() < 3 {
        return None;
    }
    let (primera, ultima) = extremos(&ev);
    // El mensaje es el último texto: detrás suele venir un volcado hexadecimal ilegible.
    let texto: String = ev
        .last()
        .and_then(|x| x.datos.iter().rev().find(|(_, v)| v.contains(' ') || !v.chars().all(|c| c.is_ascii_hexdigit())))
        .map(|(_, v)| v.chars().take(120).collect())
        .unwrap_or_default();
    Some(Hallazgo {
        regla: "grafica-errores",
        gravedad: Gravedad::Media,
        quien: Quien::Persona,
        titulo: tr!("El driver de NVIDIA anota errores"),
        explicacion: tr!("No consta que la pantalla se reiniciara. Lo último que escribió: «{0}».", texto),
        que_hacer: tr!("Si algún juego o programa se cierra solo, prueba otra versión del driver y quita el overclock."),
        dispositivo: None,
        veces: ev.len(),
        primera,
        ultima,
        momentos: momentos(&ev),
        cambio: None,
    })
}

fn reinicios(e: &Equipo) -> Vec<Hallazgo> {
    let mut v = Vec::new();
    let azul: Vec<_> = e
        .eventos
        .iter()
        .filter(|x| x.id == 1001 && ["Microsoft-Windows-WER-SystemErrorReporting", "BugCheck"].iter().any(|p| igual(p, &x.proveedor)))
        .collect();
    if !azul.is_empty() {
        let (primera, ultima) = extremos(&azul);
        let mut codigos: Vec<String> = azul
            .iter()
            .filter_map(|x| x.datos.first())
            .map(|(_, t)| t.chars().take_while(|c| c.is_ascii_hexdigit() || *c == 'x').collect::<String>())
            .filter(|c| c.starts_with("0x"))
            .collect();
        codigos.sort();
        codigos.dedup();
        let detalle = if codigos.is_empty() {
            String::new()
        } else {
            format!(" {}", tr!("Códigos: {0}.", codigos.join(", ")))
        };
        v.push(Hallazgo {
            regla: "pantallazo-azul",
            gravedad: Gravedad::Alta,
            quien: Quien::Permiso,
            titulo: tr!("El PC se ha reiniciado por un pantallazo azul"),
            explicacion: tr!("Muchas veces lo causa un driver.") + &detalle,
            que_hacer: tr!("Analizar el volcado para saber qué driver fue y volver a su versión anterior."),
            dispositivo: None,
            veces: azul.len(),
            primera,
            ultima,
            momentos: momentos(&azul),
            cambio: None,
        });
    }
    let cortes = apagones(e);
    if cortes.len() >= 2 {
        let (primera, ultima) = extremos(&cortes);
        let boton = cortes.iter().filter(|x| x.dato("PowerButtonTimestamp").is_some_and(|t| t != "0")).count();
        let disco = cortes.iter().filter(|c| e.eventos.iter().any(|x| igual(&x.proveedor, "disk") && precede(x, c))).count();
        let grafica = cortes
            .iter()
            .filter(|c| de(e, "nvlddmkm", &[13, 14, 153]).chain(de(e, "Display", &[4101])).any(|x| precede(x, c)))
            .count();
        let mut pistas = String::new();
        let todos = cortes.len();
        for (n, t) in [
            (boton, tr!("En {0} de {1} consta que se pulsó el botón de encendido.", boton, todos)),
            (disco, tr!("En {0} de {1} hubo errores de disco justo antes.", disco, todos)),
            (grafica, tr!("En {0} de {1} hubo errores de la gráfica justo antes.", grafica, todos)),
        ] {
            if n > 0 {
                pistas = pistas + " " + &t;
            }
        }
        if pistas.is_empty() {
            pistas = format!(" {}", tr!("No hay errores de disco ni de gráfica justo antes: puede ser la luz, el botón o la fuente."));
        }
        v.push(Hallazgo {
            regla: "apagones",
            gravedad: Gravedad::Media,
            quien: Quien::Persona,
            titulo: tr!("El PC se apaga de golpe"),
            explicacion: tr!("Se apagó sin cerrar Windows y sin pantallazo azul.") + &pistas,
            que_hacer: if disco + grafica > 0 {
                tr!("Empieza por esos errores. Si sigue pasando, revisa la fuente y la temperatura.")
            } else {
                tr!("Si no fuiste tú ni la luz, revisa la fuente y la temperatura.")
            },
            dispositivo: None,
            veces: cortes.len(),
            primera,
            ultima,
            momentos: momentos(&cortes),
            cambio: None,
        });
    }
    v
}

/// Lo que el cuadro de seguridad da por afectado. Sale de la misma comparación para no contradecirse.
fn programas_vulnerables(e: &Equipo) -> Vec<Hallazgo> {
    let cuadro = crate::seguridad::a_vista(e);
    let tx = |v: &serde_json::Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
    let malos = cuadro["lista"].as_array().into_iter().flatten().filter(|v| v["total"].is_u64());
    malos
        .map(|v| {
            let mut explicacion = format!("{} {}", tx(v, "permite"), tr!("Tienes la {0}. Está corregido desde la {1}.", tx(v, "version"), tx(v, "corregida")));
            if v["ataques"] == true {
                explicacion += &format!(" {}", tr!("Se ha usado en ataques reales, según CISA."));
            }
            Hallazgo {
                regla: "programa-vulnerable",
                gravedad: Gravedad::Alta,
                quien: if v["clave"] == "gcc" { Quien::Permiso } else { Quien::Persona },
                titulo: tr!("{0} tiene fallos de seguridad conocidos", tx(v, "nombre")),
                explicacion,
                que_hacer: tx(v, "que_hacer"),
                dispositivo: None,
                veces: 1,
                primera: None,
                ultima: None,
                momentos: vec![],
                cambio: None,
            }
        })
        .collect()
}

fn bloqueados(e: &Equipo) -> Vec<Hallazgo> {
    let mut por: BTreeMap<String, Vec<&Evento>> = BTreeMap::new();
    for x in de(e, "Microsoft-Windows-CodeIntegrity", &[3023, 3033, 3077]) {
        // Estos eventos también cubren programas y bibliotecas: aquí solo interesan los drivers.
        let fichero = x.datos.iter().map(|(_, v)| v).find(|v| v.to_ascii_lowercase().ends_with(".sys"));
        if let Some(f) = fichero.and_then(|f| f.rsplit('\\').next()) {
            por.entry(f.to_ascii_lowercase()).or_default().push(x);
        }
    }
    por.into_iter()
        .map(|(f, v)| {
            let (primera, ultima) = extremos(&v);
            Hallazgo {
                regla: "driver-bloqueado",
                gravedad: Gravedad::Alta,
                quien: Quien::Permiso,
                titulo: tr!("Windows ha bloqueado el driver {0}", f),
                explicacion: tr!("No supera las comprobaciones de seguridad: firma no válida, revocada o driver vulnerable conocido."),
                que_hacer: tr!("Actualizar o quitar el programa que lo instala. No desactives la protección para que cargue."),
                dispositivo: None,
                veces: v.len(),
                primera,
                ultima,
                momentos: momentos(&v),
                cambio: None,
            }
        })
        .collect()
}

/// Aplicaciones de Microsoft Store, como `9NBLGGH5R558-Microsoft.Todos`. Fallan si están
/// abiertas y se reintentan solas: no son drivers.
fn de_la_tienda(titulo: &str) -> bool {
    titulo
        .split_once('-')
        .is_some_and(|(id, _)| id.len() == 12 && id.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()))
}

/// Finales que `setupapi.dev.log` marca como fallo sin que nada haya quedado a medias.
fn sin_importancia(i: &crate::modelo::InstalacionFallida) -> bool {
    let c = i.codigo.trim_start_matches("0x").trim_start_matches('0');
    // 0x103: ningún aparato necesitaba ese driver. 2 y 3: se copiaba o quitaba un .inf que ya no estaba.
    c == "103" || (matches!(c, "2" | "3") && (i.asunto.starts_with("SetupCopyOEMInf") || i.asunto.starts_with("SetupUninstallOEMInf")))
}

fn actualizaciones(e: &Equipo) -> Vec<Hallazgo> {
    let mut por: BTreeMap<String, Vec<&Evento>> = BTreeMap::new();
    for x in de(e, "Microsoft-Windows-WindowsUpdateClient", &[20]) {
        let titulo = x.dato("updateTitle").map_or_else(|| tr!("Actualización sin nombre"), str::to_string);
        if !de_la_tienda(&titulo) {
            por.entry(titulo).or_default().push(x);
        }
    }
    por.into_iter()
        .filter(|(_, v)| v.len() >= 2)
        .map(|(t, v)| {
            let (primera, ultima) = extremos(&v);
            let c = v.last().and_then(|x| x.dato("errorCode")).map_or_else(|| tr!("sin código"), str::to_string);
            Hallazgo {
                regla: "actualizacion-atascada",
                gravedad: Gravedad::Media,
                quien: Quien::App,
                titulo: tr!("Una actualización se instala mal una y otra vez"),
                explicacion: format!("{t}. {}", tr!("Último error: {0}.", c)),
                que_hacer: tr!("Ocultarla si es un driver que ya funciona, o reparar Windows Update."),
                dispositivo: None,
                veces: v.len(),
                primera,
                ultima,
                momentos: momentos(&v),
                cambio: None,
            }
        })
        .collect()
}

fn instalaciones(e: &Equipo) -> Vec<Hallazgo> {
    let mut por: BTreeMap<&str, Vec<&crate::modelo::InstalacionFallida>> = BTreeMap::new();
    for i in e.instalaciones_fallidas.iter().filter(|i| !sin_importancia(i)) {
        por.entry(&i.asunto).or_default().push(i);
    }
    por.into_iter()
        .filter_map(|(asunto, v)| {
            let u = v.last()?;
            Some(Hallazgo {
                regla: "instalacion-fallida",
                gravedad: Gravedad::Baja,
                quien: Quien::App,
                titulo: tr!("Windows no terminó de instalar un driver"),
                explicacion: format!("{asunto}. {}", tr!("Último intento: {0}, error {1}.", u.cuando, u.codigo)),
                que_hacer: tr!("Buscar una versión compatible y repetir la instalación."),
                dispositivo: None,
                veces: v.len(),
                primera: None,
                ultima: None,
                momentos: vec![],
                cambio: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const T: i64 = 1_790_000_000;
    fn ev(prov: &str, id: u32, momento: i64, datos: &[(&str, &str)]) -> Evento {
        Evento {
            canal: "x".into(),
            proveedor: prov.into(),
            id,
            momento,
            datos: datos.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        }
    }
    fn dis(id: &str, clase: &str, problema: Option<u32>) -> Dispositivo {
        Dispositivo {
            id: id.into(),
            nombre: format!("Aparato {id}"),
            clase: clase.into(),
            problema,
            ..Default::default()
        }
    }
    fn reglas(e: &Equipo) -> Vec<&'static str> {
        diagnosticar(e).iter().map(|h| h.regla).collect()
    }

    #[test]
    fn equipo_sano_no_inventa() {
        let e = Equipo {
            dispositivos: vec![dis("USB\\1", "Mouse", None)],
            ..Default::default()
        };
        assert!(diagnosticar(&e).is_empty());
    }
    #[test]
    fn lo_deshabilitado_o_desconectado_no_es_averia() {
        let e = Equipo {
            dispositivos: vec![dis("A", "Net", Some(22)), dis("B", "Net", Some(45))],
            ..Default::default()
        };
        assert!(diagnosticar(&e).is_empty());
    }
    #[test]
    fn codigo_43_lo_intenta_la_app() {
        let h = diagnosticar(&Equipo {
            dispositivos: vec![dis("USB\\1", "USB", Some(43))],
            ..Default::default()
        });
        assert_eq!((h.len(), h[0].quien, h[0].gravedad), (1, Quien::App, Gravedad::Alta));
    }
    #[test]
    fn un_fallo_suelto_no_avisa_y_dos_si() {
        let f = |n| Equipo {
            dispositivos: vec![dis("USB\\1", "USB", None)],
            eventos: (0..n).map(|i| ev(PNP, 411, T + i, &[("DeviceInstanceId", "usb\\1")])).collect(),
            ..Default::default()
        };
        assert!(diagnosticar(&f(1)).is_empty());
        assert_eq!(reglas(&f(2)), ["falla-a-ratos"]);
    }
    #[test]
    fn un_adaptador_virtual_que_se_reinicia_no_es_un_fallo() {
        let e = |id: &str| Equipo {
            eventos: (0..9).map(|i| ev(PNP, 411, T + i, &[("DeviceInstanceId", id)])).collect(),
            ..Default::default()
        };
        assert!(diagnosticar(&e("ROOT\\VMS_VSMP\\0000")).is_empty());
        assert!(diagnosticar(&e("SWD\\X\\1")).is_empty());
        assert_eq!(reglas(&e("PCI\\X\\1")), ["falla-a-ratos"]);
    }
    #[test]
    fn reconfigurar_con_la_misma_version_no_es_un_cambio() {
        let caso = |antes: &str| {
            let c = |t, v| ev(PNP, 400, t, &[("DeviceInstanceId", "PCI\\GPU"), ("DriverVersion", v), ("DeviceUpdated", "true")]);
            let e = Equipo {
                dispositivos: vec![dis("PCI\\GPU", "Display", None)],
                eventos: vec![c(T - 3 * DIA, antes), c(T - DIA, "9.9"), ev("Display", 4101, T, &[])],
                ..Default::default()
            };
            diagnosticar(&e).remove(0).explicacion
        };
        assert!(caso("9.8").contains(&crate::fecha::marca(T - DIA)));
        assert!(!caso("9.9").contains(&crate::fecha::marca(T - DIA)));
    }
    #[test]
    fn no_repite_el_mismo_dispositivo_en_dos_reglas() {
        let e = Equipo {
            dispositivos: vec![dis("USB\\1", "USB", Some(10))],
            eventos: (0..4).map(|i| ev(PNP, 411, T + i, &[("DeviceInstanceId", "USB\\1")])).collect(),
            ..Default::default()
        };
        assert_eq!(reglas(&e), ["dispositivo-con-problema"]);
        assert_eq!(diagnosticar(&e)[0].veces, 4);
    }
    #[test]
    fn wudfrd_es_ruido_de_arranque() {
        let e = |d| Equipo {
            eventos: vec![ev(PNP, 219, T, &[("DriverNameLength", "5"), ("DriverName", "USB\\1"), ("FailureName", d)])],
            ..Default::default()
        };
        assert!(diagnosticar(&e("\\Driver\\WudfRd")).is_empty());
        assert_eq!(reglas(&e("\\Driver\\otro")), ["driver-no-carga"]);
    }
    #[test]
    fn culpa_al_cambio_de_driver_solo_si_fue_antes_y_cerca() {
        let caso = |cuando: i64, actualizado: &str| {
            let e = Equipo {
                dispositivos: vec![dis("PCI\\GPU", "Display", None)],
                eventos: vec![
                    ev(PNP, 400, cuando, &[("DeviceInstanceId", "PCI\\GPU"), ("DriverVersion", "9.9"), ("DeviceUpdated", actualizado)]),
                    ev("Display", 4101, T, &[]),
                ],
                ..Default::default()
            };
            diagnosticar(&e).remove(0)
        };
        let si = caso(T - DIA, "true");
        assert_eq!(si.quien, Quien::Permiso);
        assert!(si.explicacion.contains("9.9") && si.que_hacer.contains("anterior"));
        for no in [caso(T + 60, "true"), caso(T - 30 * DIA, "true"), caso(T - DIA, "false")] {
            assert_eq!(no.quien, Quien::Persona);
        }
    }
    #[test]
    fn el_129_de_otro_proveedor_no_es_un_disco() {
        let e = |p| Equipo {
            eventos: (0..5).map(|i| ev(p, 129, T + i, &[])).collect(),
            ..Default::default()
        };
        assert!(diagnosticar(&e("Microsoft-Windows-Time-Service")).is_empty());
        assert_eq!(reglas(&e("UASPStor")), ["disco-no-responde"]);
    }
    #[test]
    fn apagon_y_pantallazo_se_distinguen() {
        let azul = Equipo {
            eventos: vec![
                ev("Microsoft-Windows-WER-SystemErrorReporting", 1001, T, &[("param1", "0x00000116 (0x1, 0x2)")]),
                ev("Microsoft-Windows-Kernel-Power", 41, T, &[("BugcheckCode", "278")]),
            ],
            ..Default::default()
        };
        let h = diagnosticar(&azul);
        assert_eq!(h.len(), 1);
        assert!(h[0].explicacion.contains("0x00000116"));
        let luz = Equipo {
            eventos: (0..2).map(|i| ev("Microsoft-Windows-Kernel-Power", 41, T + i, &[("BugcheckCode", "0")])).collect(),
            ..Default::default()
        };
        assert_eq!(reglas(&luz), ["apagones"]);
    }
    #[test]
    fn bloqueos_solo_de_drivers() {
        let e = |f| Equipo {
            eventos: vec![ev("Microsoft-Windows-CodeIntegrity", 3077, T, &[("File Name", f)])],
            ..Default::default()
        };
        assert!(diagnosticar(&e("\\Device\\X\\a.dll")).is_empty());
        assert!(diagnosticar(&e("\\Device\\X\\WinRing0x64.sys"))[0].titulo.contains("winring0x64.sys"));
    }
    #[test]
    fn lo_grave_va_primero() {
        let e = Equipo {
            dispositivos: vec![dis("A", "Net", Some(14)), dis("B", "Net", Some(28))],
            ..Default::default()
        };
        let h = diagnosticar(&e);
        assert!(h[0].gravedad < h[1].gravedad);
    }
    #[test]
    fn cada_disco_por_separado_y_con_su_nombre() {
        let d = |n: u32, t| ev("disk", 153, t, &[("", &format!("\\Device\\Harddisk{n}\\DR{n}")), ("", "0x40028"), ("", &n.to_string())]);
        let mut e = Equipo {
            eventos: (0..4).map(|i| d(3, T + i)).chain((0..2).map(|i| d(1, T + i))).collect(),
            discos: vec![crate::modelo::Disco {
                numero: 3,
                nombre: "SSD de prueba".into(),
            }],
            ..Default::default()
        };
        let h = diagnosticar(&e);
        assert_eq!((h.len(), h[0].veces, h[0].gravedad), (1, 4, Gravedad::Media));
        assert!(h[0].titulo.contains("SSD de prueba"));
        e.eventos.push(ev("Microsoft-Windows-Kernel-Power", 41, T + 300, &[("BugcheckCode", "0")]));
        let h = diagnosticar(&e);
        assert_eq!(h[0].gravedad, Gravedad::Alta);
        assert!(h[0].explicacion.contains("apagado brusco"));
    }
    #[test]
    fn el_apagon_señala_lo_que_paso_antes() {
        let e = Equipo {
            eventos: vec![
                ev("disk", 153, T - 200, &[]),
                ev("Microsoft-Windows-Kernel-Power", 41, T, &[("BugcheckCode", "0"), ("PowerButtonTimestamp", "0")]),
                ev("Microsoft-Windows-Kernel-Power", 41, T + 9 * DIA, &[("BugcheckCode", "0"), ("PowerButtonTimestamp", "1337")]),
            ],
            ..Default::default()
        };
        let h = diagnosticar(&e).remove(0);
        assert!(h.explicacion.contains("En 1 de 2 consta que se pulsó") && h.explicacion.contains("En 1 de 2 hubo errores de disco"));
        assert!(!h.explicacion.contains("gráfica"));
    }
    #[test]
    fn los_reinicios_de_nvidia_cuentan_una_vez_por_cuelgue() {
        let n = |t, m| ev("nvlddmkm", 153, t, &[("", "\\Device\\Video3"), ("", m)]);
        let e = Equipo {
            eventos: vec![
                n(T, "Resetting TDR occurred on GPUID:100"),
                n(T + 2, "Restarting TDR occurred on GPUID:100"),
                n(T + 900, "Reset TDR occurred on GPUID:100"),
            ],
            ..Default::default()
        };
        let h = diagnosticar(&e);
        assert_eq!((h.len(), h[0].regla, h[0].veces), (1, "grafica-se-cuelga", 2));
        let e = Equipo {
            eventos: (0..3).map(|i| n(T + i, "Error occurred on GPUID: 100")).collect(),
            ..Default::default()
        };
        assert_eq!(reglas(&e), ["grafica-errores"]);
    }
    #[test]
    fn dos_adaptadores_bluetooth_no_son_una_averia() {
        let e = |id: &str| Equipo {
            dispositivos: vec![dis("USB\\MTK", "Bluetooth", Some(31)), dis(id, "Bluetooth", None)],
            ..Default::default()
        };
        assert_eq!(reglas(&e("USB\\CSR")), ["bluetooth-repetido"]);
        assert_eq!(reglas(&e("BTH\\MS_RFCOMM")), ["dispositivo-con-problema"]);
    }
    #[test]
    fn la_tienda_y_los_finales_sin_importancia_no_avisan() {
        let t = |t| Equipo {
            eventos: (0..3).map(|i| ev("Microsoft-Windows-WindowsUpdateClient", 20, T + i, &[("updateTitle", t)])).collect(),
            ..Default::default()
        };
        assert!(diagnosticar(&t("9NBLGGH5R558-Microsoft.Todos")).is_empty());
        assert_eq!(reglas(&t("MediaTek - Net - 5.7")), ["actualizacion-atascada"]);
        let i = |a: &str, c: &str| Equipo {
            instalaciones_fallidas: vec![crate::modelo::InstalacionFallida {
                asunto: a.into(),
                cuando: String::new(),
                codigo: c.into(),
            }],
            ..Default::default()
        };
        assert!(diagnosticar(&i("Driver Install", "0x00000103")).is_empty());
        assert!(diagnosticar(&i("SetupCopyOEMInf - x", "0x00000002")).is_empty());
        assert_eq!(reglas(&i("Device Install", "0x00000002")), ["instalacion-fallida"]);
        assert_eq!(reglas(&i("Device Install", "0xe0000203")), ["instalacion-fallida"]);
    }
    #[test]
    fn un_disco_por_usb_señala_al_aparato() {
        let e = Equipo {
            dispositivos: vec![Dispositivo {
                nombre: "TOSHIBA X USB Device".into(),
                padre: "USB\\VID_0BDA\\1".into(),
                ..dis("USBSTOR\\D", "DiskDrive", None)
            }],
            eventos: (0..4).map(|i| ev("disk", 153, T + i, &[("", "\\Device\\Harddisk3\\DR3")])).collect(),
            discos: vec![crate::modelo::Disco {
                numero: 3,
                nombre: "TOSHIBA X".into(),
            }],
            ..Default::default()
        };
        let h = diagnosticar(&e).remove(0);
        assert_eq!(h.dispositivo.as_deref(), Some("USB\\VID_0BDA\\1"));
        assert!(h.que_hacer.contains("cable"));
    }
    #[test]
    fn el_mensaje_de_nvidia_no_es_el_volcado() {
        let e = Equipo {
            eventos: (0..3)
                .map(|i| ev("nvlddmkm", 13, T + i, &[("", "\\Device\\Video3"), ("", "Graphics Exception: ESR 0x1"), ("", "0000000002003000")]))
                .collect(),
            ..Default::default()
        };
        assert!(diagnosticar(&e)[0].explicacion.contains("Graphics Exception"));
    }
    #[test]
    fn lo_que_ya_no_pasa_baja_de_gravedad() {
        let caso = |dias: i64| {
            let mut v: Vec<_> = (0..3).map(|i| ev("disk", 153, T + i, &[])).collect();
            v.push(ev("otro", 1, T + dias * DIA, &[]));
            diagnosticar(&Equipo { eventos: v, ..Default::default() }).remove(0)
        };
        assert_eq!(caso(2).gravedad, Gravedad::Media);
        assert!(caso(9).gravedad == Gravedad::Baja && caso(9).explicacion.contains("No se repite"));
    }
    #[test]
    fn avisa_del_programa_vulnerable() {
        let e = |v: &str| Equipo {
            programas: vec![crate::modelo::Programa {
                nombre: "GIGABYTE Control Center".into(),
                version: v.into(),
            }],
            ..Default::default()
        };
        assert_eq!(reglas(&e("26.03.31.01")), ["programa-vulnerable"]);
        assert!(diagnosticar(&e("26.12.14.01")).is_empty());
    }
}
