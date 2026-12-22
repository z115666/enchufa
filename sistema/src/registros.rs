use enchufa_motor::{
    evento,
    modelo::{Equipo, Fuente},
    reglas::CONSULTAS,
    setupapi,
};
use std::io::{Read, Seek, SeekFrom};
use windows_sys::Win32::{Foundation::*, System::EventLog::*};

/// Tope por canal, para no eternizarse en equipos con registros enormes.
const MAX_EVENTOS: usize = 5_000;
const MAX_DIARIO: u64 = 32 << 20;

fn ancho(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Cierra el identificador al salir, también si hay un error por medio.
struct Cierre(EVT_HANDLE);
impl Drop for Cierre {
    fn drop(&mut self) {
        // SAFETY: el identificador lo devolvió la API y se cierra una sola vez.
        unsafe { EvtClose(self.0) };
    }
}

fn motivo(c: u32) -> String {
    match c {
        ERROR_ACCESS_DENIED => "Windows no deja leerlo sin permisos de administrador".into(),
        ERROR_EVT_CHANNEL_NOT_FOUND => "Este Windows no tiene ese registro".into(),
        c => format!("No se pudo leer (código {c})"),
    }
}

fn xml(ev: &Cierre) -> Option<String> {
    let (mut usados, mut props) = (0u32, 0u32);
    // SAFETY: con búfer nulo la función solo informa del tamaño necesario.
    unsafe { EvtRender(0, ev.0, EvtRenderEventXml, 0, std::ptr::null_mut(), &mut usados, &mut props) };
    if usados == 0 || usados > 1 << 20 {
        return None;
    }
    let mut b = vec![0u16; (usados as usize).div_ceil(2)];
    // SAFETY: `b` tiene al menos `usados` bytes.
    let ok = unsafe { EvtRender(0, ev.0, EvtRenderEventXml, (b.len() * 2) as u32, b.as_mut_ptr().cast(), &mut usados, &mut props) };
    (ok != 0).then(|| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]))
}

fn canal(e: &mut Equipo, canal: &str, ids: &[u32], dias: u32) {
    let ids = ids.iter().map(|i| format!("EventID={i}")).collect::<Vec<_>>().join(" or ");
    let consulta = format!("*[System[({ids}) and TimeCreated[timediff(@SystemTime) <= {}]]]", u64::from(dias) * 86_400_000);
    let mut f = Fuente {
        nombre: canal.to_string(),
        leidos: 0,
        aviso: None,
    };
    // SAFETY: cadenas terminadas en cero que viven durante la llamada.
    let q = unsafe { EvtQuery(0, ancho(canal).as_ptr(), ancho(&consulta).as_ptr(), EvtQueryChannelPath | EvtQueryReverseDirection) };
    if q == 0 {
        // SAFETY: consulta el último error del hilo.
        f.aviso = Some(motivo(unsafe { GetLastError() }));
        return e.fuentes.push(f);
    }
    let q = Cierre(q);
    'todo: loop {
        let (mut lote, mut n) = ([0 as EVT_HANDLE; 64], 0u32);
        // SAFETY: `lote` tiene 64 huecos, los que se declaran.
        if unsafe { EvtNext(q.0, lote.len() as u32, lote.as_mut_ptr(), 5_000, 0, &mut n) } == 0 {
            // SAFETY: consulta el último error del hilo.
            let c = unsafe { GetLastError() };
            if c != ERROR_NO_MORE_ITEMS {
                f.aviso = Some(format!("Lectura incompleta (código {c}), {} registros", f.leidos));
            }
            break;
        }
        let lote: Vec<Cierre> = lote[..n as usize].iter().map(|h| Cierre(*h)).collect();
        for ev in &lote {
            if let Some(ev) = xml(ev).and_then(|x| evento::leer(canal, &x)) {
                e.eventos.push(ev);
                f.leidos += 1;
                if f.leidos >= MAX_EVENTOS {
                    f.aviso = Some(format!("Solo los {MAX_EVENTOS} registros más recientes"));
                    break 'todo;
                }
            }
        }
    }
    e.fuentes.push(f);
}

fn diario(e: &mut Equipo) {
    let mut f = Fuente {
        nombre: "Diario de instalación de drivers (setupapi.dev.log)".into(),
        leidos: 0,
        aviso: None,
    };
    let ruta = std::path::Path::new(&std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"INF\setupapi.dev.log");
    let leido = std::fs::File::open(ruta).and_then(|mut a| {
        let t = a.metadata()?.len();
        a.seek(SeekFrom::Start(t.saturating_sub(MAX_DIARIO)))?;
        let mut b = Vec::new();
        a.take(MAX_DIARIO).read_to_end(&mut b)?;
        Ok(b)
    });
    match leido {
        Ok(b) => {
            let t = String::from_utf8_lossy(&b);
            f.leidos = t.matches("[Exit status:").count();
            e.instalaciones_fallidas = setupapi::fallos(&t);
        }
        Err(x) => f.aviso = Some(format!("No se pudo leer: {x}")),
    }
    e.fuentes.push(f);
}

pub fn leer(e: &mut Equipo, dias: u32) {
    for (c, ids) in CONSULTAS {
        canal(e, c, ids, dias);
    }
    diario(e);
}
