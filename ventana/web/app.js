'use strict';
// Todo texto que viene de Windows se escribe con textContent: nunca se interpreta como HTML.
const orden = (n, a) => window.__TAURI__.core.invoke(n, a);
const $ = id => document.getElementById(id);
const NS = 'http://www.w3.org/2000/svg';
function h(tag, at = {}, ...hijos) {
  const svg = ['svg', 'path', 'rect', 'circle', 'g'].includes(tag), e = svg ? document.createElementNS(NS, tag) : document.createElement(tag);
  for (const [k, v] of Object.entries(at)) {
    if (k === 'x$') { e.style.left = v; } else if (k === 'y$') { e.style.top = v; } else if (k === 'w$') { e.style.width = v; } else if (k === 'color$') { e.style.background = v; } else if (k === 'click') e.addEventListener('click', v); else if (v !== null && v !== false) e.setAttribute(k, v);
  }
  e.append(...hijos.filter(x => x !== null && x !== undefined && x !== ''));
  return e;
}
const guardar = (k, v) => { try { localStorage.setItem('enchufa-' + k, v); } catch { /* Sin almacenamiento se pierde al cerrar. */ } };
const leer = k => { try { return localStorage.getItem('enchufa-' + k); } catch { return null; } };
// El español está en el código y es la clave; el motor manda el catálogo de los demás idiomas.
let TEXTOS = {}, LOCAL = 'es-ES';
const t = (clave, ...datos) => (Object.hasOwn(TEXTOS, clave) ? TEXTOS[clave] : clave).replace(/\{(\d)\}/g, (x, i) => i in datos ? String(datos[i]) : x);
const corta = s => s ? new Date(s * 1000).toLocaleDateString(LOCAL) : '';
const mes = s => s ? new Date(s * 1000).toLocaleDateString(LOCAL, { month: 'short', year: 'numeric' }) : '';
const dia = s => new Date(s * 1000).toLocaleDateString(LOCAL, { day: 'numeric', month: 'short' });
const fecha = s => new Date(s * 1000).toLocaleString(LOCAL, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
// El motor deja los instantes como ⟦segundos⟧ para escribirlos con la hora de este equipo.
const conFechas = texto => texto.replace(/⟦(\d+)⟧/g, (_, s) => fecha(Number(s)));
const cuantos = n => t('cero una dos tres cuatro cinco seis siete ocho nueve').split(' ')[n] || String(n);
const mayuscula = s => s.replace(/^./u, x => x.toUpperCase());
const quieto = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
const quien = x => ({ app: t('Podré hacerlo yo'), permiso: t('Podré hacerlo con tu permiso'), persona: t('Te toca a ti') })[x.quien];

const E = { datos: null, vista: 'usb', usb: null, drv: null, dia: null, cam: null, ocupado: false, dias: Number(leer('dias')) || 30, onda: {}, nov: { fase: 'no', lista: [], error: '' }, paq: { fase: 'no', ficha: null, error: '' } };
const suyo = (a, x) => x.dispositivo && [a.id, ...(a.funciones || [])].some(i => i.toUpperCase() === x.dispositivo.toUpperCase());
const delAparato = a => E.datos.hallazgos.filter(x => suyo(a, x));
const parado = a => delAparato(a).some(x => x.regla === 'bluetooth-repetido');

const CUERPO = {
  hub: 'M12 12h76a10 10 0 0 1 10 10v20a10 10 0 0 1-10 10H12A10 10 0 0 1 2 42V22a10 10 0 0 1 10-10zM14 45h8M46 45h8M78 45h8',
  disco: 'M22 8h56a8 8 0 0 1 8 8v32a8 8 0 0 1-8 8H22a8 8 0 0 1-8-8V16a8 8 0 0 1 8-8zM22 48h8',
  camara: 'M50 4a26 26 0 0 1 26 26 26 26 0 0 1-52 0A26 26 0 0 1 50 4zM36 60h28',
  teclado: 'M10 10h80a8 8 0 0 1 8 8v30a8 8 0 0 1-8 8H10a8 8 0 0 1-8-8V18a8 8 0 0 1 8-8zM12 18h4M24 18h4M36 18h4M48 18h4M60 18h4M72 18h4M84 18h4M30 49h40',
  raton: 'M50 3a22 24 0 0 1 22 24v10a22 24 0 0 1-44 0V27A22 24 0 0 1 50 3zM50 4v10',
  caja: 'M32 8h36a8 8 0 0 1 8 8v32a8 8 0 0 1-8 8H32a8 8 0 0 1-8-8V16a8 8 0 0 1 8-8z',
};
const CARA = { ok: 'M39 28v.1M61 28v.1M44 35q6 6 12 0', wa: 'M39 28v.1M61 28v.1M44 38q6-5 12 0', er: 'M36 24l6 6m0-6l-6 6M58 24l6 6m0-6l-6 6M44 40h12' };
const forma = a => a.concentrador ? 'hub' : ({ diskdrive: 'disco', camera: 'camara', image: 'camara', keyboard: 'teclado', mouse: 'raton' })[a.clase.toLowerCase()] || (/disk|ssd|disco|storage|almacen/i.test(a.nombre) ? 'disco' : /cam|webcam|cámara/i.test(a.nombre) ? 'camara' : /keyboard|teclado/i.test(a.nombre) ? 'teclado' : /mouse|rat[oó]n/i.test(a.nombre) ? 'raton' : 'caja');
const estado = a => { const x = delAparato(a); return parado(a) ? 'ok' : x.some(y => y.regla === 'dispositivo-con-problema') ? 'er' : x.length ? 'wa' : 'ok'; };

function colocar() {
  const s = $('stage'), estrecho = innerWidth <= 820, todos = E.datos ? E.datos.usb : [];
  const raices = todos.filter(a => !a.padre), hijos = a => todos.filter(x => x.padre === a.id), P = [];
  if (estrecho) {
    let y = 52;
    const poner = (a, nivel, de) => { const n = { a, x: 96 + Math.min(nivel, 3) * 28, y: y - 32, de }; P.push(n); if (!nivel) n.puerto = y; y += 92; hijos(a).forEach(b => poner(b, nivel + 1, n)); };
    raices.forEach(a => poner(a, 0, null));
    return { P, w: s.clientWidth, alto: y + 80, estrecho, pin: { x: 122, y: y - 52, puerto: y } };
  }
  const hojas = a => Math.max(1, hijos(a).reduce((n, b) => n + hojas(b), 0)), paso = Math.max(112, (s.clientWidth - 150) / Math.max(1, raices.reduce((n, a) => n + hojas(a), 0) || 6));
  let x = 0, hondo = 0;
  const poner = (a, nivel, de, x0) => { const w = hojas(a) * paso, n = { a, x: x0 + w / 2, y: nivel ? 210 + nivel * 210 : 200 + (P.length % 3) * 34, de }; hondo = Math.max(hondo, n.y); P.push(n); let c = x0; hijos(a).forEach(b => { poner(b, nivel + 1, n, c); c += hojas(b) * paso; }); return w; };
  raices.forEach(a => { x += poner(a, 0, null, x); });
  const w = Math.max(s.clientWidth, x + 150);
  return { P, w, alto: Math.max(560, hondo + 170), estrecho, pin: { x: w - 82, y: 56, puerto: w - 82 } };
}
function trazo(n, est) {
  const o = (E.onda[n.a.id] || { a: 0 }).a;
  if (est) {
    if (!n.de) return `M62 ${n.puerto}C${84} ${n.puerto + 22 + o} ${n.x - 12} ${n.y + 14 - o} ${n.x + 14} ${n.y + 32}`;
    const ax = n.de.x + 20, ay = n.de.y + 52; return `M${ax} ${ay}C${ax + o} ${n.y + 32} ${ax} ${n.y + 32} ${n.x + 14} ${n.y + 32}`;
  }
  const ax = n.de ? n.de.x + Math.max(-36, Math.min(36, (n.x - n.de.x) * .3)) : n.x, ay = n.de ? n.de.y + 50 : 64, by = n.y + 9, k = (by - ay) * .45;
  return `M${ax} ${ay}C${ax + 14 + o * 2} ${ay + k} ${n.x - 14 + o * 2} ${by - k} ${n.x} ${by}`;
}
let nodos = [], cuadro = 0;
function mover(id, f) {
  if (quieto()) return;
  E.onda[id] = { a: 0, v: f }; cancelAnimationFrame(cuadro);
  const paso = () => {
    let vivo = false;
    for (const [k, w] of Object.entries(E.onda)) { w.v = (w.v - w.a * .12) * .93; w.a += w.v; if (Math.abs(w.a) + Math.abs(w.v) < .3) delete E.onda[k]; else vivo = true; }
    nodos.forEach(n => { const d = trazo(n, n.est); n.p1.setAttribute('d', d); n.p2.setAttribute('d', d); });
    if (vivo) cuadro = requestAnimationFrame(paso);
  };
  cuadro = requestAnimationFrame(paso);
}
function pintarUsb() {
  const c = colocar(), animo = E.ocupado ? 'busca' : E.datos && E.datos.hallazgos.length ? 'mal' : 'bien', l = h('div', { class: 'lienzo', w$: c.w + 'px' });
  l.style.height = c.alto + 'px';
  l.append(h('div', { class: 'plate' }));
  const puertos = c.P.filter(n => !n.de).map(n => c.estrecho ? [48, n.puerto] : [n.x, 50]); puertos.push(c.estrecho ? [48, c.pin.puerto] : [c.pin.puerto, 50]);
  puertos.forEach(([x, y]) => l.append(h('div', { class: 'port', x$: x + 'px', y$: y + 'px' }, h('i'))));
  const cab = h('svg', { class: 'cab', 'aria-hidden': 'true' }); l.append(cab);
  nodos = c.P;
  c.P.forEach(n => {
    n.est = c.estrecho; const k = estado(n.a), d = trazo(n, c.estrecho);
    n.p1 = h('path', { d }); n.p1.style.stroke = `var(--c-${k})`; n.p2 = h('path', { d, class: 'pulso' }); if (k === 'er') n.p2.style.display = 'none'; cab.append(n.p1, n.p2);
    const svg = h('svg', { width: 100, height: 64, viewBox: '0 0 100 64', fill: 'none', stroke: 'currentColor', 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'aria-hidden': 'true' }, h('path', { d: CUERPO[forma(n.a)], fill: 'var(--dev)', 'stroke-width': 3 }), h('path', { d: CARA[k], 'stroke-width': 5 }));
    const b = h('button', { class: n.a.concentrador ? 'dev hub' : 'dev', 'aria-pressed': String(n.a.id === E.usb), x$: n.x + 'px', y$: n.y + 'px', click: () => { E.usb = n.a.id; pintarUsb(); mover(n.a.id, 7); } }, svg, h('span', {}, h('strong', {}, n.a.nombre), h('span', { class: { ok: 'mut', wa: 'or', er: 're' }[k] }, parado(n.a) ? t('Sin usar') : { ok: t('Bien'), wa: t('Falla a ratos'), er: t('No funciona') }[k])));
    b.addEventListener('mouseenter', () => mover(n.a.id, 3)); l.append(b);
  });
  const g = h('g', { transform: c.estrecho ? 'rotate(-90 50 50)' : 'rotate(0)' }, h('rect', { x: 34, y: 2, width: 32, height: 30, rx: 3, fill: '#dfe4e1', stroke: '#1d1f1e', 'stroke-width': 3 }), h('path', { d: 'M43 12v6M57 12v6', stroke: '#1d1f1e', 'stroke-width': 5 }), h('rect', { x: 19, y: 26, width: 62, height: 70, rx: 21, fill: '#0f5fe0', stroke: '#1d1f1e', 'stroke-width': 3 }));
  const cara = { busca: 'M42 56v.1M62 56v.1M49 69h6', mal: 'M40 56v.1M60 56v.1M44 71q6-5 12 0', bien: 'M36 57q4-5 8 0M56 57q4-5 8 0M43 66q7 8 14 0' }[animo];
  const pin = h('div', { class: 'pin', id: 'pin', role: 'img', 'aria-label': t('Pincho, la mascota'), x$: c.pin.x + 'px', y$: c.pin.y + 'px' }, h('svg', { width: 104, height: 104, viewBox: '0 0 100 100' }, g, h('path', { d: cara, transform: c.estrecho ? 'translate(10 -10)' : 'translate(0 0)', fill: 'none', stroke: '#fff', 'stroke-width': 5, 'stroke-linecap': 'round' })));
  l.append(pin);
  if (!c.estrecho && E.datos && !E.ocupado) l.append(h('p', { class: 'bub', x$: Math.min(c.pin.x, c.w - 80) + 'px', y$: (c.pin.y + 112) + 'px' }, animo === 'mal' ? t('Mira los que tienen mala cara') : t('Todo responde')));
  E.puertos = puertos; const sx = $('stage').scrollLeft; $('stage').replaceChildren(l); $('stage').scrollLeft = sx;
  detalleUsb();
}
const datos = (...f) => h('dl', {}, ...f.filter(([, v]) => v).flatMap(([k, v]) => [h('dt', {}, k), h('dd', {}, v)]));
const explica = x => h('div', {}, h('h3', {}, x.titulo), h('p', {}, conFechas(x.explicacion)), h('p', { class: 'mut' }, quien(x) + '. ' + x.que_hacer));
function detalleUsb() {
  const c = $('detalle-usb'), a = E.datos && E.datos.usb.find(x => x.id === E.usb);
  if (!a) { c.replaceChildren(h('h2', {}, E.ocupado ? t('Un momento') : t('Sin aparatos USB')), h('p', {}, E.ocupado ? t('Leo tus dispositivos y los registros de Windows. No cambio nada.') : t('Windows no ve nada conectado por USB.'))); return; }
  const x = delAparato(a), p = E.datos.usb.find(y => y.id === a.padre);
  c.replaceChildren(h('h2', {}, a.nombre), ...(x.length ? x.map(explica) : [h('p', {}, t('Responde bien y no he visto fallos en los últimos {0} días.', E.datos.dias))]), datos([t('Conectado a'), p ? p.nombre : t('El propio PC')], [t('Windows dice'), a.problema ? t('Código {0}', a.problema) : t('Funciona')]), h('p', { class: 'mut' }, t('La velocidad y la corriente llegan en la próxima versión.')));
}
const decimal = n => n.toLocaleString(LOCAL, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const claveSeg = r => (E.datos.programas || []).some(p => p.clave === r.clave) ? 'p:' + r.clave : 's:' + r.clave + r.nombre;
const elegir = k => () => { E.drv = k; pintarDrivers(); };
function cuadroSeguridad(S) {
  const caja = h('section', { class: 'cuadro' });
  for (const [g, titulo] of [['primero', t('Primero')], ['despues', t('Después')], ['aldia', t('Al día')]]) {
    const l = S.lista.filter(r => r.grupo === g); if (!l.length) continue;
    caja.append(h('h2', {}, titulo), ...l.map(r => h('button', { class: 'sw', 'aria-pressed': String(claveSeg(r) === E.drv), click: elegir(claveSeg(r)) },
      h('svg', { width: 44, height: 56, viewBox: '0 0 44 56', 'aria-hidden': 'true' }, h('rect', { x: 2, y: 2, width: 40, height: 52, rx: 8, fill: 'var(--dev)', stroke: 'var(--hole)', 'stroke-width': 3 }), h('rect', { x: 13, y: 10, width: 18, height: 36, rx: 5, fill: 'var(--hole)' }), h('rect', { x: 10, y: g === 'aldia' ? 11 : 27, width: 24, height: 18, rx: 5, fill: { primero: 'var(--c-wa)', despues: '#f6c945', aldia: 'var(--c-ok)' }[g], stroke: 'var(--hole)', 'stroke-width': 3 })),
      h('span', {}, h('strong', {}, r.nombre), h('small', {}, r.ataques ? t('Ya se usa en ataques') : t('Tienes la {0}', r.version))),
      r.nota ? h('span', { class: 'nota' }, decimal(r.nota), h('small', {}, t('de 10'))) : null)));
  }
  if (S.sin.length) caja.append(h('button', { class: 'quieto', 'aria-pressed': String(E.drv === 's:sin'), click: elegir('s:sin') }, h('span', {}, t('Sin datos para comparar')), h('span', {}, String(S.sin.length))));
  return caja;
}
function titularDrivers(S) {
  const malos = S.lista.filter(r => r.grupo !== 'aldia'), dias = Math.floor((E.datos.ahora - S.fecha) / 86400);
  $('titular-drv').textContent = malos.length > 1 ? t('{0} programas o drivers con fallos de seguridad. Empieza por {1}', mayuscula(cuantos(malos.length)), malos[0].nombre) : malos.length ? t('{0} tiene fallos de seguridad conocidos', malos[0].nombre) : S.lista.length ? t('Ningún fallo de seguridad conocido en lo que puedo comparar') : t('No tengo datos de seguridad para comparar tus drivers');
  $('sub-drv').textContent = dias > 30 ? t('La lista de fallos es del {0}. Actualiza Enchufa para tener una más reciente.', corta(S.fecha)) : t('He comparado {0} con la lista de fallos del {1}. De otros {2} no tengo datos.', S.lista.length, corta(S.fecha), S.sin.length);
}
function detalleSeguridad(r) {
  if (r.grupo === 'aldia') return [h('p', {}, t('Tu versión ya corrige los fallos publicados que conozco.')), datos([t('Tienes'), r.version], [t('Último aviso'), r.aviso + ', ' + mes(r.avisoFecha)]), h('p', { class: 'mut' }, t('Al día no significa que no tenga fallos: significa que no conozco ninguno publicado para esa versión.'))];
  const mas = r.total - r.fallos.length, quedan = Math.round(r.nota || 0);
  return [h('p', {}, r.permite + ' ' + (r.ataques ? t('Va primero porque se ha usado en ataques reales, según CISA.') : t('No consta que se use en ataques.'))),
    r.nota ? h('div', { class: 'grave' }, h('div', {}, h('span', { class: 'mut' }, t('Gravedad (CVSS)')), h('strong', {}, t('{0} de 10', decimal(r.nota)))), h('div', { class: 'escala', 'aria-hidden': 'true' }, ...Array.from({ length: 10 }, (_, i) => h('i', { class: i < quedan ? 'on' : '' })))) : null,
    datos([t('Tienes'), r.version], [t('Corregido en'), r.corregida], [r.total === 1 ? t('Fallo') : t('Fallos'), r.fallos.join('\n') + (mas > 0 ? '\n' + t('y {0} más', mas) : '')], [t('Aviso'), r.avisos.join(', ')]),
    h('div', {}, h('h3', {}, t('Qué hacer')), h('p', {}, r.que_hacer)),
    h('p', { class: 'mut' }, t('La nota CVSS dice lo grave que es un fallo, no si te va a pasar. Por eso miro antes si alguien ya lo está usando.'))].filter(Boolean);
}
function pintarDrivers() {
  const D = E.datos.drivers, mal = d => E.datos.hallazgos.filter(x => x.dispositivo && x.dispositivo.toUpperCase() === d.id.toUpperCase());
  const N = E.nov, nuevos = N.lista.filter(n => !n.antigua && !n.fallida), de = d => nuevos.find(n => n.dispositivo && n.dispositivo.toUpperCase() === d.id.toUpperCase());
  const P = E.datos.programas || [], S = E.datos.seguridad; titularDrivers(S);
  const viejos = [...D].sort((a, b) => (a.fecha || 0) - (b.fecha || 0));
  if (!D.some(d => d.id === E.drv) && !nuevos.some(n => 'n:' + n.titulo === E.drv) && !S.lista.some(x => claveSeg(x) === E.drv) && !P.some(p => 'p:' + p.clave === E.drv) && !(E.drv === 's:sin' && S.sin.length)) E.drv = S.lista.length ? claveSeg(S.lista[0]) : nuevos.length ? 'n:' + nuevos[0].titulo : ((viejos.find(d => mal(d).length) || viejos[0]) || {}).id;
  const fila = d => h('button', { class: 'fila', 'aria-pressed': String(d.id === E.drv), click: () => { E.drv = d.id; pintarDrivers(); } }, h('strong', {}, d.nombre), h('span', { class: mal(d).length ? 're' : '' }, d.version), h('span', { class: 'mut' }, mes(d.fecha)));
  const filaNueva = n => h('button', { class: 'fila', 'aria-pressed': String('n:' + n.titulo === E.drv), click: () => { E.drv = 'n:' + n.titulo; pintarDrivers(); } }, h('strong', {}, n.nombre), h('span', {}, n.nueva || t('Versión nueva')), h('span', { class: 'mut' }, mes(n.fecha)));
  const wu = h('section', { class: 'grp', id: 'novedades' }, h('h2', { role: 'status' }, { no: t('Versiones nuevas'), busca: t('Busco versiones nuevas'), mal: t('No he podido buscar versiones nuevas'), ok: nuevos.length ? (nuevos.length === 1 ? t('Hay un driver nuevo') : t('Hay {0} drivers nuevos', nuevos.length)) : t('Windows Update no ofrece nada más nuevo') }[N.fase]), h('p', { class: 'mut' }, { no: '', busca: t('Pregunto a Windows Update. Suele tardar un minuto y puedes seguir usando la app.'), mal: N.error + '.', ok: nuevos.length ? t('Los ofrece Windows Update para tu equipo. Elige uno para ver qué cambia.') : t('Algún fabricante puede tener uno más reciente en su web. Eso todavía no lo miro.') }[N.fase]), ...nuevos.map(filaNueva), N.fase === 'mal' ? h('button', { class: 'btn alt', click: buscarDrivers }, t('Buscar otra vez')) : null);
  const grupo = (titulo, n, l) => l.length ? h('section', { class: 'grp' }, h('h2', {}, titulo), h('p', { class: 'mut' }, n), ...l.map(fila)) : null;
  const g = [S.lista.length || S.sin.length ? cuadroSeguridad(S) : null, grupo(t('Dan problemas'), t('Windows ha anotado fallos en estos dispositivos.'), viejos.filter(d => mal(d).length)), wu, grupo(t('De otros fabricantes'), t('De más antiguo a más nuevo. Antiguo no significa desactualizado.'), viejos.filter(d => !mal(d).length && !de(d)))].filter(Boolean);
  $('drivers').replaceChildren(...(g.length ? g : [h('p', { class: 'vacio' }, t('Solo tienes drivers incluidos en Windows. Windows Update los mantiene al día.'))]));
  if (E.drv === 's:sin') { $('detalle-drv').replaceChildren(h('h2', {}, t('Sin datos para comparar')), h('p', {}, t('Sus fabricantes no publican qué versiones están afectadas de una forma que yo pueda leer. No sé si están bien o mal, y prefiero decírtelo.')), h('ul', { class: 'sinlista mut' }, ...S.sin.map(n => h('li', {}, n)))); return; }
  const seg = S.lista.find(x => 's:' + x.clave + x.nombre === E.drv);
  if (seg) { $('detalle-drv').replaceChildren(h('h2', {}, seg.nombre), ...detalleSeguridad(seg)); return; }
  const pro = P.find(p => 'p:' + p.clave === E.drv);
  if (pro) { $('detalle-drv').replaceChildren(...detallePrograma(pro)); return; }
  const sel = nuevos.find(n => 'n:' + n.titulo === E.drv);
  if (sel) { $('detalle-drv').replaceChildren(h('h2', {}, sel.nombre), h('p', {}, sel.excluida ? t('Es firmware o un driver de almacenamiento. No lo instalaré yo: si falla, el PC podría no arrancar.') : sel.instalable ? t('Guardo copia del que tienes, pruebo el nuevo y, si falla, vuelvo solo al de antes.') : t('Después no podría comprobar si ha salido bien, así que no lo instalo yo. Lo tienes en Windows Update.')), datos([t('Tienes'), sel.actual], [t('Ofrece'), sel.nueva || sel.titulo], [t('Fecha'), corta(sel.fecha)], [t('Proveedor'), sel.proveedor]), sel.excluida ? '' : sel.instalable ? h('div', { class: 'botones' }, h('button', { class: 'btn', click: () => abrirCambio(sel, null) }, t('Ver cómo lo instalo'))) : h('p', { class: 'mut' }, t('En Windows: Configuración, Windows Update, Opciones avanzadas, Actualizaciones opcionales.'))); return; }
  const d = D.find(x => x.id === E.drv);
  $('detalle-drv').replaceChildren(...(d ? [h('h2', {}, d.nombre), ...(mal(d).length ? mal(d).map(explica) : [h('p', {}, t('Funciona y no he visto fallos.'))]), datos([t('Versión'), d.version], [t('Fecha'), corta(d.fecha)], [t('Proveedor'), d.proveedor], [t('Paquete'), d.inf])] : []));
}
const MARCA = { f: ['M18 1L4 17h8l-3 12L26 12h-9z', 'var(--c-wa)', 'var(--bg)'], c: ['M10 3v6M20 3v6M7 9h16v6a8 8 0 0 1-16 0zM15 23v5', 'var(--bg)', 'var(--ink)'] };
function pintarDiario() {
  const { hallazgos: H, ahora, dias } = E.datos, t0 = ahora - dias * 86400, pc = m => Math.max(0, Math.min(100, (m - t0) / (ahora - t0) * 100)) + '%', c = $('diario');
  const mios = H.filter(x => x.quien !== 'persona').length, tuyos = H.length - mios;
  const yo = mios === 1 ? t('una cosa podré arreglarla yo') : t('{0} cosas podré arreglarlas yo', cuantos(mios)), tu = tuyos === 1 ? t('una te toca a ti') : t('{0} te tocan a ti', cuantos(tuyos));
  $('titular-dia').textContent = mayuscula(!H.length ? (E.datos.incompleto ? t('No he visto fallos, pero no he podido leerlo todo') : t('Ni un fallo en {0} días', dias)) : mios && tuyos ? t('{0} y {1}', yo, tu) : mios ? yo : tu);
  const hechas = ops().length ? h('section', { class: 'hechas' }, h('h2', {}, t('Lo que he instalado')), ...ops().map(o => h('button', { class: 'fila', 'aria-pressed': String(E.dia === o.id), click: () => { E.dia = o.id; pintarDiario(); } }, h('strong', {}, o.nombre), h('span', { class: ['sincambios', 'parcial', 'sinconfirmar', 'falta', 'pidereinicio', 'vuelto', 'averiado', 'reiniciar', 'comprobar', 'cortado'].includes(o.resultado) ? 'or' : '' }, o.titulo), h('span', { class: 'mut' }, dia(o.id))))) : null;
  const op = ops().find(o => o.id === E.dia) || (!H.length && ops()[0]);
  const detalleOp = () => $('detalle-dia').replaceChildren(h('h2', {}, op.nombre), datos([t('Antes'), op.antes], [t('Esperada'), op.esperada]), ...rastro(op));
  if (!H.length && op) { c.replaceChildren(hechas); detalleOp(); return; }
  if (!H.length) { c.replaceChildren(h('p', { class: 'vacio' }, t('Cuando Windows anote un fallo de un driver, un disco o un USB, aparecerá aquí con su fecha.'))); $('detalle-dia').replaceChildren(h('p', { class: 'mut' }, t('En Ajustes puedes ver qué registros he leído.'))); return; }
  if (!op && (E.dia === null || E.dia >= H.length)) E.dia = 0;
  const marca = (k, m) => h('svg', { viewBox: '0 0 30 30', 'aria-hidden': 'true', x$: pc(m) }, h('path', { d: MARCA[k][0], fill: MARCA[k][1], stroke: MARCA[k][2], 'stroke-width': 2.5, 'stroke-linejoin': 'round', 'stroke-linecap': 'round' }));
  c.replaceChildren(h('div', { class: 'eje' }, h('span', {}, t('Qué ha pasado')), h('div', {}, h('span', {}, dia(t0)), h('span', {}, t('hoy')))), ...H.map((x, i) => {
    const m = x.momentos, hilo = h('span', { class: 'hilo' }, h('b', { x$: '0', w$: '100%', color$: 'var(--c-ok)' }));
    if (m.length) { const b = h('b', { x$: pc(m[0]), color$: 'var(--c-wa)' }); b.style.width = `max(8px, calc(${pc(m[m.length - 1])} - ${pc(m[0])}))`; hilo.append(b); }
    if (x.regla === 'dispositivo-con-problema') { const i0 = m.length ? m[0] : ahora - dias * 86400 * .03, b = h('b', { x$: pc(i0), color$: 'var(--c-wa)' }); b.style.right = '0'; hilo.append(b); if (!m.length) hilo.append(marca('f', i0)); }
    let ultimo = -99; const sep = 2.2; if (x.cambio) hilo.append(marca('c', x.cambio)); m.forEach(k => { const p = parseFloat(pc(k)); if (p - ultimo >= sep) { hilo.append(marca('f', k)); ultimo = p; } });
    return h('button', { class: 'lane', 'aria-pressed': String(i === E.dia), click: () => { E.dia = i; pintarDiario(); } }, h('span', {}, h('strong', {}, x.titulo), h('br'), h('small', { class: x.quien === 'persona' ? 'or' : 'mut' }, quien(x))), hilo);
  }), h('p', { class: 'pie mut' }, h('span', {}, t('Rayo: Windows anotó un fallo')), h('span', {}, t('Enchufe: cambió el driver'))), ...(hechas ? [hechas] : []));
  if (op) { detalleOp(); return; }
  const x = H[E.dia], u = x.momentos.slice(-6).reverse();
  $('detalle-dia').replaceChildren(h('h2', {}, x.titulo), h('p', {}, conFechas(x.explicacion)), h('div', {}, h('h3', {}, quien(x)), h('p', {}, x.que_hacer)), u.length ? h('div', {}, h('h3', {}, x.veces === 1 ? t('Una vez') : (x.veces > u.length ? t('{0} veces, las últimas:', x.veces) : t('{0} veces', x.veces))), h('ul', {}, ...u.map(m => h('li', { class: 'mut' }, fecha(m))))) : h('p', { class: 'mut' }, t('Ocurre ahora mismo; Windows no guarda desde cuándo.')), h('p', { class: 'mut' }, t('De momento explico cada fallo, pero no lo arreglo yo.')));
}
function titular() {
  const D = E.datos, mal = D.usb.filter(a => estado(a) !== 'ok').length, resto = D.hallazgos.filter(x => !x.dispositivo || !D.usb.some(a => suyo(a, x))).length;
  const a = mal === 1 ? t('un aparato USB da problemas') : t('{0} aparatos USB dan problemas', cuantos(mal)), b = t('hay {0} cosas que mirar en el Diario', cuantos(resto));
  $('titular').textContent = mayuscula(mal && resto ? t('{0} y {1}', a, resto === 1 ? t('hay otra cosa que mirar en el Diario') : b) : mal ? a : resto ? t('Los USB van bien, pero {0}', resto === 1 ? t('hay una cosa que mirar en el Diario') : b) : D.incompleto ? t('No he visto fallos, pero no he podido leerlo todo') : t('Todo enchufado y sin fallos'));
}
function pintar() {
  document.querySelectorAll('[data-panel]').forEach(p => { p.hidden = p.dataset.panel !== E.vista; });
  document.querySelectorAll('[data-vista]').forEach(b => { if (b.dataset.vista === (E.vista === 'cam' ? 'drv' : E.vista)) b.setAttribute('aria-current', 'page'); else b.removeAttribute('aria-current'); });
  $('revisar').disabled = E.ocupado; $('informe').disabled = !E.datos;
  if (E.vista === 'usb') pintarUsb();
  if (E.vista === 'cam') pintarCambio();
  avisoOp();
  if (!E.datos) return;
  if (E.vista === 'drv') pintarDrivers();
  if (E.vista === 'dia') pintarDiario();
  $('fuentes').replaceChildren(...E.datos.fuentes.map(f => h('li', {}, h('strong', {}, f.nombre), ': ', h('span', { class: f.aviso ? 'or' : 'mut' }, f.aviso || t('{0} registros', f.leidos)))));
}
// ---- Cambiar un driver ----
const cam = () => E.cam, SIN = 'M0 0', TIC = 'M-8 0l6 6 11-12', EQUIS = 'M-7-7L7 7M7-7L-7 7';
const cable = (k, y) => { const x = 690 + 98 * k, z = y + (110 - y) * k; return [`M98 ${y}H600C660 ${y} ${x - 70} ${z} ${x} ${z}`, `translate(${x} ${z})`]; };
// Dónde está cada enchufe según lo que ha pasado: [nuevo, el de siempre].
function enchufado(v) {
  if (!v || ['sincambios', 'vuelto'].includes(v.estado)) return [0, 1];
  if (['averiado', 'cortado'].includes(v.estado) || v.fase === 'volviendo' || v.pasos[4].estado === 'ahora') return [0, 0];
  return v.pasos[4].estado === 'ok' ? [1, 0] : [0, 1];
}
let vuelo = 0;
function moverCables(hacia) {
  const c = cam(); if (c.hacia && c.hacia.join() === hacia.join()) return;
  const de = c.k || hacia; c.hacia = hacia; cancelAnimationFrame(vuelo);
  if (quieto() || !c.k) { c.k = hacia; return; }
  let t0 = 0; const suave = x => x * x * (3 - 2 * x);
  const f = ahora => {
    if (!cam()) return; t0 = t0 || ahora; const p = Math.min(1, (ahora - t0) / 900), fuera = Math.min(1, p * 2), dentro = Math.max(0, p * 2 - 1);
    c.k = de.map((a, i) => a + (hacia[i] - a) * suave(hacia[i] < a ? fuera : dentro)); pintarCables(); if (p < 1) vuelo = requestAnimationFrame(f);
  };
  vuelo = requestAnimationFrame(f);
}
function pintarCables() {
  const c = cam(), v = c.v, n = c.n || {}, k = c.k || [0, 1], pasos = v ? v.pasos : [], est = v ? v.estado : '', antes = (v && v.antes) || n.actual || '', nueva = (v && v.nueva) || n.nueva || '';
  const [dn, tn] = cable(k[0], 55), [dv, tv] = cable(k[1], 165), ok = pasos.slice(0, 4).filter(p => ['ok', 'nada'].includes(p.estado)).length;
  const usa = k[0] > .95 ? t('Usa la {0}', nueva) : k[1] > .95 ? (antes ? t('Usa la {0}', antes) : t('Sin driver propio')) : ['averiado', 'cortado'].includes(est) ? t('Sin comprobar') : t('Cambiando');
  const L = { fill: 'none', 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }, hoyo = { ...L, stroke: 'var(--hole)', 'stroke-width': 16 };
  const cara = ['averiado', 'cortado'].includes(est) ? 'M890 96h16M930 96h16M900 136h36' : est === 'enmarcha' && k[0] < .95 && k[1] < .95 ? 'M898 92v.1M938 92v.1M906 132h24' : est === 'sincambios' ? 'M898 92v.1M938 92v.1M904 132h28' : 'M888 94q10-10 20 0M928 94q10-10 20 0M900 124q18 20 36 0';
  const clavija = tr => h('g', { transform: tr }, h('rect', { x: -6, y: -17, width: 40, height: 34, rx: 8, fill: 'var(--hole)' }), h('rect', { x: 34, y: -11, width: 18, height: 22, rx: 2, fill: '#eef1ef', stroke: 'var(--hole)', 'stroke-width': 3 }));
  const caja = y => h('rect', { x: 6, y, width: 92, height: 66, rx: 12, fill: 'var(--dev)', stroke: 'var(--ink)', 'stroke-width': 3 });
  $('cables').replaceChildren(
    h('div', { class: 'puntas' }, h('span', {}, h('strong', {}, t('Windows Update')), t('Driver nuevo, {0}', nueva)), h('span', {}, h('strong', {}, t('Tu PC')), usa)),
    h('svg', { viewBox: '0 0 1000 220', role: 'img', 'aria-label': usa }, caja(22), h('path', { ...L, d: 'M52 36v24M41 50l11 11 11-11M35 74h34', stroke: 'var(--ink)', 'stroke-width': 5 }), caja(132), h('rect', { x: 26, y: 148, width: 52, height: 34, rx: 6, fill: 'none', stroke: 'var(--ink)', 'stroke-width': 5 }), v && v.copiado ? h('path', { ...L, d: 'M38 164l10 10 18-20', stroke: 'var(--c-ok)', 'stroke-width': 6 }) : null,
      h('rect', { x: 838, y: 12, width: 156, height: 196, rx: 30, fill: '#0f5fe0', stroke: 'var(--hole)', 'stroke-width': 3 }), h('rect', { x: 826, y: 88, width: 26, height: 44, rx: 5, fill: 'var(--hole)' }), h('path', { ...L, d: cara, stroke: '#fff', 'stroke-width': 9 }),
      h('path', { ...hoyo, d: dv }), h('path', { ...L, d: dv, stroke: k[1] > .95 ? 'var(--c-ok)' : 'var(--c-er)', 'stroke-width': 9 }),
      h('path', { ...hoyo, d: dn }), h('path', { ...L, d: dn, stroke: 'var(--c-er)', 'stroke-width': 9 }), h('path', { d: dn, pathLength: 100, 'stroke-dasharray': `${k[0] > .95 ? 100 : [0, 25, 46, 66, 88][ok]} 200`, fill: 'none', stroke: ['vuelto', 'averiado'].includes(est) ? 'var(--c-wa)' : 'var(--c-ok)', 'stroke-width': 9 }),
      clavija(tv), clavija(tn),
      ...[0, 1, 2, 3].map(i => { const q = (pasos[i] || {}).estado; return h('g', { transform: `translate(${190 + i * 120} 55)` }, h('circle', { r: 19, fill: { ok: 'var(--c-ok)', nada: 'var(--c-ok)', mal: 'var(--c-wa)', ahora: 'var(--bg)' }[q] || 'var(--dev)', stroke: 'var(--hole)', 'stroke-width': 3 }), h('path', { ...L, d: { ok: TIC, nada: TIC, mal: EQUIS, ahora: 'M-7 0h.1M0 0h.1M7 0h.1' }[q] || SIN, stroke: q === 'ahora' ? 'var(--c-ok)' : '#fff', 'stroke-width': 5 })); })),
    h('div', { class: 'puntas' }, h('span', {}, h('strong', {}, v && v.copiado ? t('Copia guardada') : t('Instalado ahora')), t('Tu driver de siempre, {0}', antes || t('el de Windows')))));
}
function pintarCambio() {
  const c = cam(); if (!c) { E.vista = 'drv'; pintar(); return; }
  const { v, n, error } = c, bt = (x, f, alt) => h('button', { class: alt ? 'btn alt' : 'btn', click: f }, x), izq = $('cam-izq'), nombre = (v && v.nombre) || (n && n.nombre) || '';
  moverCables(enchufado(v)); pintarCables();
  const nombres = [t('Estado del PC'), t('Descarga'), t('Copia del que tienes'), t('Punto de restauración'), t('Instalación'), t('Prueba')], pasos = v ? v.pasos : nombres.map(x => ({ nombre: x, estado: '', nota: '' }));
  const abierto = c.abierto !== undefined ? c.abierto : pasos.findIndex(p => p.estado === 'mal');
  $('cam-pasos').replaceChildren(...pasos.map((p, i) => h('li', {}, h('button', { class: 'paso', 'aria-expanded': String(i === abierto && !!p.nota), disabled: !p.nota, click: () => { c.abierto = i === abierto ? -1 : i; pintarCambio(); } },
    h('svg', { width: 26, height: 26, viewBox: '0 0 40 40', 'aria-hidden': 'true' }, h('circle', { cx: 20, cy: 20, r: 17, fill: { ok: 'var(--c-ok)', nada: 'var(--c-ok)', mal: 'var(--c-wa)' }[p.estado] || 'transparent', stroke: { ok: 'var(--c-ok)', nada: 'var(--c-ok)', mal: 'var(--c-wa)', ahora: 'var(--c-ok)' }[p.estado] || 'var(--c-er)', 'stroke-width': 3 }), h('path', { d: { ok: TIC, nada: TIC, mal: EQUIS }[p.estado] || SIN, transform: 'translate(20 20)', fill: 'none', stroke: '#fff', 'stroke-width': 5, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' })),
    h('strong', {}, p.nombre), h('span', { class: 'mut' }, { ok: t('Bien'), nada: t('No hace falta'), mal: t('Mal'), ahora: t('En ello') }[p.estado] || '')), i === abierto && p.nota ? h('p', { class: 'nota-paso' }, p.nota) : null)));
  if (!v && c.espera) {
    $('titular-cam').textContent = t('Windows te pide permiso');
    izq.replaceChildren(h('p', {}, t('Acepta el aviso para que pueda cambiar el driver. Dirá «editor desconocido», porque Enchufa aún no tiene certificado.')), h('p', { class: 'mut' }, t('Si no lo ves, mira en la barra de tareas.'))); return;
  }
  if (!v) {
    $('titular-cam').textContent = t('¿Descargo e instalo el driver nuevo de {0}?', nombre);
    izq.replaceChildren(...(error ? [h('p', { class: 'or', role: 'alert' }, error + '.')] : []), h('h2', {}, t('Esto es lo que voy a hacer')), h('p', {}, t('Si algo no cuadra, me paro antes de tocar tu PC. Si el driver nuevo falla, vuelvo solo al que tienes.')),
      datos([t('Fabricante'), n.proveedor], [t('Cambio'), t('De la {0} a la {1}', n.actual || '?', n.nueva || t('versión nueva'))], [t('De dónde'), t('Windows Update')], n.bytes ? [t('Tamaño'), t('Hasta {0} MB', Math.max(1, Math.round(n.bytes / 1048576)).toLocaleString(LOCAL))] : [], [t('Reinicio'), t('Quizá al terminar. Te avisaré, no reinicio por mi cuenta.')]),
      h('div', { class: 'botones' }, bt(t('Descargar e instalar'), () => lanzar('cambiar_driver', { id: n.id })), bt(t('Ahora no'), cerrarCambio, true)), h('p', { class: 'mut' }, t('Tu permiso vale solo para este driver y esta versión.'))); return;
  }
  $('titular-cam').textContent = v.titulo;
  const espera = !!c.espera, volver = () => lanzar('volver_driver'), arreglar = () => lanzar('recuperar_driver');
  const b = espera || v.estado === 'enmarcha' ? [] : { hecho: [bt(t('Listo'), cerrarCambio), v.antes ? bt(t('Volver a la {0}', v.antes), volver, true) : null], cortado: [bt(t('Arreglarlo ahora'), arreglar)], comprobar: [bt(t('Comprobar ahora'), arreglar), bt(t('Más tarde'), cerrarCambio, true)] }[v.estado] || [bt(t('Entendido'), cerrarCambio)];
  izq.replaceChildren(...(error ? [h('p', { class: 'or', role: 'alert' }, error + '.')] : []), h('h2', {}, nombre), h('p', {}, espera && !c.nuevo && v.estado !== 'enmarcha' ? t('Acepta el aviso de Windows para seguir.') : v.texto), ...(['cortado', 'comprobar', 'hecho'].includes(v.estado) && !espera ? [h('p', { class: 'mut' }, v.estado === 'hecho' ? t('Para volver, Windows te pedirá permiso otra vez.') : t('Windows volverá a pedirte permiso.'))] : []), h('div', { class: 'botones' }, ...b.filter(Boolean)));
}
function abrirCambio(n, v) { E.cam = { n, v, espera: false, error: '' }; E.vista = 'cam'; pintar(); arriba(); }
const arriba = () => { document.querySelector('main').scrollTop = 0; };
function cerrarCambio() { const v = cam() && cam().v; if (v) guardar('op', v.id + v.estado); cancelAnimationFrame(vuelo); E.cam = null; E.vista = 'drv'; pintar(); }
async function lanzar(que, con) {
  const c = cam(), desde = Math.floor(Date.now() / 1000) - 1, nuevo = que === 'cambiar_driver'; if (c.espera) return;
  c.espera = true; c.nuevo = nuevo; c.error = ''; delete c.abierto; pintarCambio(); arriba();
  const mirar = async () => { try { const v = await orden('cambio_actual'); if (cam() !== c || !v || (nuevo && v.id < desde)) return; c.v = v; if (E.vista === 'cam') pintarCambio(); } catch { /* Se vuelve a mirar en un segundo. */ } };
  const reloj = setInterval(mirar, 1000);
  try { await orden(que, con); } catch (e) { c.error = String(e); }
  clearInterval(reloj); await mirar(); c.espera = false; if (E.vista === 'cam') arriba();
  if (cam() === c && E.vista === 'cam') pintarCambio();
  if (!c.error) await revisar();
}
const ops = () => (E.datos && E.datos.operaciones) || [];
const rastro = o => [h('h3', {}, o.titulo), h('p', {}, o.texto), h('ol', { class: 'rastro' }, ...o.pasos.map(p => h('li', {}, h('span', { class: 'mut' }, fecha(p.cuando)), conFechas(p.texto)))), ...(o.sha256 ? [h('p', { class: 'mut huella' }, t('Huella SHA-256 del instalador: {0}', o.sha256))] : [])];
const listaModulos = (l, f) => h('ul', { class: 'modulos' }, ...l.map(m => h('li', {}, h('strong', {}, m.nombre), h('span', { class: 'mut' }, f(m)))));
function detallePrograma(p) {
  const { fase, ficha, error } = E.paq, bt = (texto, f, alt) => h('button', { class: alt ? 'btn alt' : 'btn', click: f }, texto);
  const pon = (fase, extra = {}) => { E.paq = { fase, ficha: null, error: '', ...extra }; if (E.vista === 'drv' && E.datos) pintarDrivers(); };
  const comprobar = async () => { pon('mira'); try { pon('listo', { ficha: await orden('comprobar_paquete', { clave: p.clave }) }); } catch (e) { pon('mal', { error: String(e) }); } };
  const instalar = async () => {
    pon('instala', { ficha });
    try { await orden('instalar_paquete', { clave: p.clave }); } catch (e) { pon('mal', { error: String(e) }); await revisar(); return; }
    pon('no'); await revisar(); seguir();
  };
  const olvidar = async () => { await orden('olvidar_paquete').catch(() => {}); pon('no'); };
  const cab = [h('h2', {}, p.nombre)], ultima = ops().find(o => o.clave === p.clave), seg = E.datos.seguridad.lista.find(x => x.clave === p.clave);
  if (fase === 'mira') return [...cab, h('h3', { role: 'status' }, t('Compruebo el archivo')), h('p', {}, t('Miro de dónde viene, que nadie lo haya cambiado y que la firma sea del fabricante. Si es grande, tarda un minuto.'))];
  const viejos = ficha ? ficha.modulos.filter(m => m.vieja) : [];
  if (fase === 'listo' && ficha.modulos.length && !viejos.length) return [...cab, h('h3', { role: 'status' }, t('No hace falta instalarlo')), h('p', {}, t('El archivo es bueno, pero ya tienes todo lo que trae. El número del paquete no es el del programa: dentro lleva la {0}, que es la tuya.', ficha.version)), listaModulos(ficha.modulos, m => m.antes), h('div', { class: 'botones' }, bt(t('Entendido'), olvidar))];
  if (fase === 'listo') return [...cab, h('h3', { role: 'status' }, t('El archivo es bueno. ¿Lo instalo?')), datos([t('Tienes'), p.version], [t('Instalará'), ficha.version], [t('Archivo'), ficha.fichero], [t('Firmado por'), ficha.firmante], [t('Origen'), ficha.origen ? t('La web oficial') : t('Windows no lo anotó')]),
    viejos.length ? h('div', {}, h('h3', {}, t('Qué cambiará')), listaModulos(viejos, m => t('de la {0} a la {1}', m.antes, m.esperada))) : h('p', { class: 'mut' }, t('No he podido leer qué módulos trae, así que solo comprobaré la versión del programa.')),
    ficha.reinicio ? h('p', { class: 'or' }, t('Windows ya tiene un reinicio pendiente de antes. Es mejor que reinicies primero y después instales.')) : h('p', {}, h('strong', {}, t('Puede pedirte reiniciar.')), ' ', t('Guarda tu trabajo antes de seguir.')),
    h('p', {}, t('Se abrirá el instalador del fabricante y Windows te pedirá permiso. No aceptes actualizaciones de BIOS o firmware desde él.')), h('p', {}, t('Apuntaré cada paso y comprobaré la versión al terminar, también si hay que reiniciar.')), h('p', { class: 'mut' }, t('Es un programa, no un driver: no puedo guardar copia. Si no te convence, se quita desde Aplicaciones de Windows.')), h('div', { class: 'botones' }, bt(t('Instalar'), instalar), bt(t('No instalarlo'), olvidar, true))];
  if (fase === 'instala') return [...cab, h('h3', { role: 'status' }, t('Sigue los pasos del instalador')), h('p', {}, t('Cuando se cierre, compruebo si la versión ha cambiado.'))];
  if (ultima && ultima.abierta) return [...cab, datos([t('Tienes'), p.version], [t('Instalará'), ultima.esperada]), ...rastro(ultima)];
  const nota = fase === 'mal' ? [h('h3', { role: 'status', class: 're' }, t('No lo instalo')), h('p', {}, error + '.')] : seg ? detalleSeguridad(seg) : [datos([t('Tienes'), p.version]), h('p', {}, t('No entiendo su número de versión, así que no sé si tiene fallos.'))];
  return [...cab, ...nota, h('h3', {}, t('Para actualizarlo')), h('ol', { class: 'pasos' }, h('li', {}, t('Abre {0} y descarga el programa completo.', p.web)), h('li', {}, t('Déjalo en Descargas, sin abrirlo.')), h('li', {}, t('Pulsa «Comprobar la descarga».'))), h('div', { class: 'botones' }, bt(t('Comprobar la descarga'), comprobar), bt(t('Abrir {0}', p.web), () => orden('abrir_web', { clave: p.clave }).catch(e => pon('mal', { error: String(e) })), true)), ...(ultima ? [h('h3', {}, t('Última instalación')), ...rastro(ultima)] : [])];
}
// Un aviso por resultado: vuelve a salir si el resultado cambia, no cada vez que se abre la app.
const marcaOp = o => o.id + o.resultado;
function avisoOp() {
  const o = ops()[0], urge = o && ['cortado', 'comprobar'].includes(o.resultado), ver = o && E.vista !== 'cam' && !['enmarcha', 'esperando'].includes(o.resultado) && (urge || leer('op') !== marcaOp(o));
  $('aviso-op').hidden = !ver; if (!ver) return;
  $('op-visto').hidden = urge; $('op-titulo').textContent = o.nombre + ': ' + o.titulo + '.'; $('op-texto').textContent = o.texto;
}
let siguiendo = false;
async function seguir() {
  if (siguiendo) return; siguiendo = true;
  try {
    while (ops().some(o => ['enmarcha', 'esperando'].includes(o.resultado))) {
      await new Promise(r => setTimeout(r, 5000));
      const antes = JSON.stringify(ops()); E.datos.operaciones = await orden('seguir');
      if (JSON.stringify(ops()) !== antes) { if (ops().every(o => !['enmarcha', 'esperando'].includes(o.resultado))) await revisar(); else pintar(); }
    }
  } catch { /* La próxima revisión lo vuelve a mirar. */ }
  siguiendo = false;
}
async function buscarDrivers() {
  if (E.nov.fase === 'busca') return;
  E.nov = { fase: 'busca', lista: [], error: '' }; if (E.vista === 'drv' && E.datos) pintarDrivers();
  try { E.nov = { fase: 'ok', lista: await orden('buscar_drivers'), error: '' }; } catch (e) { E.nov = { fase: 'mal', lista: [], error: String(e) }; }
  if (E.vista === 'drv' && E.datos) pintarDrivers();
}
async function revisar() {
  if (E.ocupado) return;
  E.ocupado = true; $('titular').textContent = t('Reviso tu equipo'); pintar();
  let i = 0; const paseo = setInterval(() => { const p = $('pin'), q = E.puertos; if (!p || !q || q.length < 2) return; const [x, y] = q[i++ % q.length], est = innerWidth <= 820; p.style.left = (est ? x + 74 : x) + 'px'; p.style.top = (est ? y - 52 : 56) + 'px'; }, 600);
  try {
    // Un segundo como mínimo: más rápido parecería que no ha hecho nada.
    const [d] = await Promise.all([orden('revisar', { dias: E.dias }), new Promise(r => setTimeout(r, quieto() ? 0 : 1200))]);
    E.datos = d; if (!d.usb.some(a => a.id === E.usb)) E.usb = ((d.usb.find(a => estado(a) !== 'ok') || d.usb[0]) || {}).id || null;
    titular();
  } catch (e) { $('titular').textContent = t('No he podido revisar el equipo. {0}', String(e)); }
  clearInterval(paseo); E.ocupado = false; pintar(); if (E.datos) { buscarDrivers(); seguir(); }
}
const V = { hay: null };
function version(titulo, d, boton, p = 0) { $('v-titulo').textContent = titulo; $('v-texto').textContent = d; $('v-boton').hidden = !boton; if (boton) $('v-boton').textContent = boton; $('v-barra').style.width = p + '%'; }
async function buscar(callado) {
  if (!callado) version(t('Buscando versiones'), t('Pregunto a GitHub cuál es la última.'), '');
  try {
    const v = await orden('buscar_version'); V.hay = v.nueva;
    if (v.nueva) { version(t('Hay una versión nueva, la {0}', v.nueva), v.notas.slice(0, 400) || t('Incluye mejoras y correcciones.'), t('Actualizar Enchufa')); $('aviso-version').textContent = t('Versión {0} disponible', v.nueva); $('aviso-version').hidden = false; }
    else if (v.pruebas) version(t('Versión de pruebas {0}', v.actual), t('Aún no se actualiza sola. Cada versión nueva se instala a mano.'), '');
    else if (!callado) version(t('Estás al día con la {0}', v.actual), t('No hay ninguna versión más nueva.'), t('Buscar otra vez'));
  } catch (e) { if (!callado) version(t('No he podido actualizar'), String(e) + '.', t('Reintentar')); }
}
async function instalar() {
  version(t('Descargando la {0}', V.hay), t('Si la firma no es la mía, no se instala.'), '');
  try { await orden('instalar_version'); } catch (e) { V.hay = null; version(t('Sigues con la versión de antes'), String(e) + '.', t('Reintentar')); }
}
function tema(x) { if (x) document.documentElement.dataset.tema = x; else delete document.documentElement.dataset.tema; }

document.querySelectorAll('[data-vista]').forEach(b => b.addEventListener('click', () => { E.vista = b.dataset.vista; pintar(); }));
$('revisar').addEventListener('click', revisar);
$('v-boton').addEventListener('click', () => V.hay ? instalar() : buscar(false));
$('aviso-version').addEventListener('click', () => { E.vista = 'cfg'; pintar(); });
$('op-ver').addEventListener('click', async () => {
  const o = ops()[0]; if (!o) return;
  if (['cortado', 'comprobar', 'reiniciar'].includes(o.resultado)) { const v = await orden('cambio_actual').catch(() => null); if (v) { abrirCambio(null, v); return; } }
  E.vista = 'dia'; E.dia = o.id; pintar(); });
$('op-visto').addEventListener('click', () => { const o = ops()[0]; if (o) guardar('op', marcaOp(o)); avisoOp(); });
$('informe').addEventListener('click', async () => { try { $('informe-dicho').textContent = t('Guardado en Descargas: {0}', await orden('guardar_informe')); } catch (e) { $('informe-dicho').textContent = String(e); } });
const HTML = [...document.querySelectorAll('[data-t]')].map(e => [e, e.textContent]), ARIA = [...document.querySelectorAll('[data-t-aria]')].map(e => [e, e.getAttribute('aria-label')]);
async function idioma(preferido) {
  // Si esto falla, la app sigue en español.
  try { const i = await orden('idioma', { preferido }); TEXTOS = i.textos || {}; document.documentElement.lang = i.codigo; LOCAL = navigator.language.startsWith(i.codigo) ? navigator.language : { es: 'es-ES', en: 'en-US' }[i.codigo]; } catch { TEXTOS = {}; }
  HTML.forEach(([e, x]) => { e.textContent = t(x); }); ARIA.forEach(([e, x]) => e.setAttribute('aria-label', t(x)));
}
$('idioma').value = leer('idioma') || '';
$('idioma').addEventListener('change', async e => { guardar('idioma', e.target.value); await idioma(e.target.value); $('informe-dicho').textContent = ''; $('aviso-version').hidden = true; E.nov = { fase: 'no', lista: [], error: '' }; revisar(); buscar(false); });
$('dias').value = String(E.dias); if (!$('dias').value) { E.dias = 30; $('dias').value = '30'; }
$('dias').addEventListener('change', e => { E.dias = Number(e.target.value); guardar('dias', E.dias); revisar(); });
$('tema').value = leer('tema') || ''; tema($('tema').value);
$('tema').addEventListener('change', e => { guardar('tema', e.target.value); tema(e.target.value); });
window.__TAURI__.event.listen('descarga', e => { $('v-barra').style.width = Number(e.payload) + '%'; });
let espera = 0; addEventListener('resize', () => { clearTimeout(espera); espera = setTimeout(() => { if (E.vista === 'usb') pintarUsb(); }, 80); });
idioma($('idioma').value).then(() => { revisar(); buscar(true); });
