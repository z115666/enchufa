//! Textos en varios idiomas. El español está en el código y hace de clave; los demás, en
//! `textos/`. Una prueba falla si a un texto le falta la traducción o le sobra un hueco.
use std::{
    collections::HashMap,
    fmt::Display,
    sync::{
        atomic::{AtomicBool, Ordering},
        LazyLock,
    },
};

static EN_INGLES: AtomicBool = AtomicBool::new(false);
static INGLES: LazyLock<HashMap<String, String>> = LazyLock::new(|| serde_json::from_str(include_str!("../textos/en.json")).unwrap_or_default());

/// Fija el idioma de los textos que se escriban a partir de ahora: español con `es`, inglés con lo demás.
pub fn fijar(codigo: &str) {
    EN_INGLES.store(!codigo.eq_ignore_ascii_case("es"), Ordering::Relaxed);
}

pub fn codigo() -> &'static str {
    if EN_INGLES.load(Ordering::Relaxed) {
        "en"
    } else {
        "es"
    }
}

/// Catálogo del idioma actual, para la ventana. Vacío en español.
pub fn catalogo() -> Option<&'static HashMap<String, String>> {
    (codigo() == "en").then(|| &*INGLES)
}

/// Traduce `clave` y rellena `{0}`, `{1}`… de una pasada: lo que se inserta no se vuelve a mirar.
pub fn traducir(clave: &str, datos: &[&dyn Display]) -> String {
    let mut resto = catalogo().and_then(|c| c.get(clave)).map_or(clave, String::as_str);
    let mut salida = String::with_capacity(resto.len());
    while let Some(i) = resto.find('{') {
        let b = &resto[i..];
        let dato = b
            .as_bytes()
            .get(1)
            .filter(|c| c.is_ascii_digit() && b.as_bytes().get(2) == Some(&b'}'))
            .and_then(|c| datos.get((c - b'0') as usize));
        salida += &resto[..i];
        if let Some(d) = dato {
            salida += &d.to_string();
            resto = &b[3..];
        } else {
            salida.push('{');
            resto = &b[1..];
        }
    }
    salida + resto
}

/// Texto traducido: `tr!("Hay {0} cosas", n)`. La clave tiene que ser un literal.
#[macro_export]
macro_rules! tr {
    ($clave:literal $(, $dato:expr)* $(,)?) => { $crate::textos::traducir($clave, &[$(&$dato),*]) };
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::{collections::BTreeSet, path::Path};

    /// Lee un literal que empieza en la comilla `c`.
    fn literal(t: &str, c: char) -> Option<String> {
        let mut r = String::new();
        let mut i = t.strip_prefix(c)?.chars();
        while let Some(x) = i.next() {
            match x {
                '\\' => match i.next()? {
                    'n' => r.push('\n'),
                    y => r.push(y),
                },
                x if x == c => return Some(r),
                x => r.push(x),
            }
        }
        None
    }

    fn claves() -> BTreeSet<String> {
        let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("raíz");
        let leer = |p: std::path::PathBuf| std::fs::read_to_string(&p).expect("fuente").replace("\r\n", "\n");
        let mut v = BTreeSet::new();
        for m in ["motor", "sistema", "acciones", "cli", "ventana"] {
            for f in std::fs::read_dir(raiz.join(m).join("src")).expect("src").flatten() {
                if f.file_name() == "textos.rs" {
                    continue;
                }
                let t = leer(f.path());
                for (i, x) in t.match_indices("tr!(") {
                    // `include_str!(` acaba igual, pero no es un texto.
                    if !t[..i].ends_with(|c: char| c.is_alphanumeric()) {
                        v.insert(literal(t[i + x.len()..].trim_start(), '"').unwrap_or_else(|| panic!("tr! sin literal en {:?}", f.path())));
                    }
                }
            }
        }
        let js = leer(raiz.join("ventana/web/app.js"));
        for (i, _) in js.match_indices("t('") {
            if js[..i].chars().next_back().is_some_and(|c| !c.is_alphanumeric() && !"_$.".contains(c)) {
                v.insert(literal(&js[i + 2..], '\'').expect("literal"));
            }
        }
        // Una frase entrecomillada sin `t(` delante se quedaría en español.
        for (i, _) in js.match_indices('\'') {
            let suelto = literal(&js[i..], '\'').filter(|l| {
                let mut c = l.chars();
                !js[..i].ends_with("t('".trim_end_matches('\'')) && c.next().is_some_and(char::is_uppercase) && c.next().is_some_and(char::is_lowercase) && !l.contains([';', '=', '\n'])
            });
            assert!(
                suelto.is_none_or(|l| js[..i].matches('\'').count() % 2 == 1 || l.starts_with("Enchufa")),
                "texto sin traducir en app.js: {}",
                js[i..].chars().take(60).collect::<String>()
            );
        }
        let html = leer(raiz.join("ventana/web/index.html"));
        for x in html.split(" data-t>").skip(1) {
            v.insert(x.split('<').next().unwrap_or_default().to_string());
        }
        for x in html.split(" data-t-aria aria-label=\"").skip(1) {
            v.insert(x.split('"').next().unwrap_or_default().to_string());
        }
        v
    }

    fn huecos(t: &str) -> Vec<char> {
        let c: Vec<char> = t.chars().collect();
        let mut v: Vec<char> = c.windows(3).filter(|w| w[0] == '{' && w[2] == '}' && w[1].is_ascii_digit()).map(|w| w[1]).collect();
        v.sort_unstable();
        v
    }

    #[test]
    fn todo_esta_traducido() {
        let k = claves();
        assert!(k.len() > 200, "solo ha encontrado {} textos", k.len());
        let faltan: Vec<_> = k.iter().filter(|c| !INGLES.contains_key(*c)).collect();
        let sobran: Vec<_> = INGLES.keys().filter(|c| !k.contains(*c)).collect();
        assert!(faltan.is_empty() && sobran.is_empty(), "FALTAN: {faltan:#?}\nSOBRAN: {sobran:#?}");
        for (es, en) in INGLES.iter() {
            assert_eq!(huecos(es), huecos(en), "huecos distintos en «{es}»");
            assert!(!en.contains(['á', 'é', 'í', 'ó', 'ú', 'ñ', '¿', '¡', '«', '»']), "parece español: {en}");
        }
    }

    #[test]
    fn rellena_los_huecos_una_sola_vez() {
        assert_eq!(traducir("{1} y {0} {x} {9}", &[&"{1}", &2]), "2 y {1} {x} {9}");
    }
}
