'use strict';
// Todo texto que viene de Windows se escribe con textContent: nunca se interpreta como HTML.
const orden = (n, a) => window.__TAURI__.core.invoke(n, a);
const $ = id => document.getElementById(id);
const NS = 'http://www.w3.org/2000/svg';
function h(tag, at = {}, ...hijos) {
  const svg = ['svg', 'path', 'rect', 'g'].includes(tag), e = svg ? document.createElementNS(NS, tag) : document.createElement(tag);
  for (const [k, v] of Object.entries(at)) {
    if (k === 'x$') { e.style.left = v; } else if (k === 'y$') { e.style.top = v; } else if (k === 'w$') { e.style.width = v; } else if (k === 'color$') { e.style.background = v; } else if (k === 'click') e.addEventListener('click', v); else if (v !== null && v !== false) e.setAttribute(k, v);
  }
  e.append(...hijos.filter(x => x !== null && x !== undefined && x !== ''));
  return e;
}
const guardar = (k, v) => { try { localStorage.setItem('enchufa-' + k, v); } catch { /* Sin almacenamiento se pierde al cerrar. */ } };
const leer = k => { try { return localStorage.getItem('enchufa-' + k); } catch { return null; } };
const dia = t => new Date(t * 1000).toLocaleDateString('es-ES', { day: 'numeric', month: 'short' });
const fecha = t => new Date(t * 1000).toLocaleString('es-ES', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
// El motor deja los instantes como ⟦segundos⟧ para escribirlos con la hora de este equipo.
const conFechas = t => t.replace(/⟦(\d+)⟧/g, (_, s) => fecha(Number(s)));
const cuantos = n => ['Cero', 'Una', 'Dos', 'Tres', 'Cuatro', 'Cinco', 'Seis', 'Siete', 'Ocho', 'Nueve'][n] || String(n);
const quieto = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
const QUIEN = { app: 'Podré hacerlo yo', permiso: 'Podré hacerlo con tu permiso', persona: 'Te toca a ti' };

const E = { datos: null, vista: 'usb', usb: null, drv: null, dia: null, ocupado: false, dias: Number(leer('dias')) || 30, onda: {}, nov: { fase: 'no', lista: [], error: '' }, paq: { fase: 'no', ficha: null, error: '' } };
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
  const hojas = a => Math.max(1, hijos(a).reduce((t, b) => t + hojas(b), 0)), paso = Math.max(112, (s.clientWidth - 150) / Math.max(1, raices.reduce((t, a) => t + hojas(a), 0) || 6));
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
    const b = h('button', { class: n.a.concentrador ? 'dev hub' : 'dev', 'aria-pressed': String(n.a.id === E.usb), x$: n.x + 'px', y$: n.y + 'px', click: () => { E.usb = n.a.id; pintarUsb(); mover(n.a.id, 7); } }, svg, h('span', {}, h('strong', {}, n.a.nombre), h('span', { class: { ok: 'mut', wa: 'or', er: 're' }[k] }, parado(n.a) ? 'Sin usar' : { ok: 'Bien', wa: 'Falla a ratos', er: 'No funciona' }[k])));
    b.addEventListener('mouseenter', () => mover(n.a.id, 3)); l.append(b);
  });
  const g = h('g', { transform: c.estrecho ? 'rotate(-90 50 50)' : 'rotate(0)' }, h('rect', { x: 34, y: 2, width: 32, height: 30, rx: 3, fill: '#dfe4e1', stroke: '#1d1f1e', 'stroke-width': 3 }), h('path', { d: 'M43 12v6M57 12v6', stroke: '#1d1f1e', 'stroke-width': 5 }), h('rect', { x: 19, y: 26, width: 62, height: 70, rx: 21, fill: '#0f5fe0', stroke: '#1d1f1e', 'stroke-width': 3 }));
  const cara = { busca: 'M42 56v.1M62 56v.1M49 69h6', mal: 'M40 56v.1M60 56v.1M44 71q6-5 12 0', bien: 'M36 57q4-5 8 0M56 57q4-5 8 0M43 66q7 8 14 0' }[animo];
  const pin = h('div', { class: 'pin', id: 'pin', role: 'img', 'aria-label': 'Pincho, la mascota', x$: c.pin.x + 'px', y$: c.pin.y + 'px' }, h('svg', { width: 104, height: 104, viewBox: '0 0 100 100' }, g, h('path', { d: cara, transform: c.estrecho ? 'translate(10 -10)' : 'translate(0 0)', fill: 'none', stroke: '#fff', 'stroke-width': 5, 'stroke-linecap': 'round' })));
  l.append(pin);
  if (!c.estrecho && E.datos && !E.ocupado) l.append(h('p', { class: 'bub', x$: Math.min(c.pin.x, c.w - 80) + 'px', y$: (c.pin.y + 112) + 'px' }, animo === 'mal' ? 'Mira los que tienen mala cara' : 'Todo responde'));
  E.puertos = puertos; const sx = $('stage').scrollLeft; $('stage').replaceChildren(l); $('stage').scrollLeft = sx;
  detalleUsb();
}
const datos = (...f) => h('dl', {}, ...f.filter(([, v]) => v).flatMap(([k, v]) => [h('dt', {}, k), h('dd', {}, v)]));
const explica = x => h('div', {}, h('h3', {}, x.titulo), h('p', {}, conFechas(x.explicacion)), h('p', { class: 'mut' }, QUIEN[x.quien] + '. ' + x.que_hacer));
function detalleUsb() {
  const c = $('detalle-usb'), a = E.datos && E.datos.usb.find(x => x.id === E.usb);
  if (!a) { c.replaceChildren(h('h2', {}, E.ocupado ? 'Un momento' : 'Sin aparatos USB'), h('p', {}, E.ocupado ? 'Leo tus dispositivos y los registros de Windows. No cambio nada.' : 'Windows no ve nada conectado por USB.')); return; }
  const x = delAparato(a), p = E.datos.usb.find(y => y.id === a.padre);
  c.replaceChildren(h('h2', {}, a.nombre), ...(x.length ? x.map(explica) : [h('p', {}, `Responde bien y no he visto fallos en los últimos ${E.datos.dias} días.`)]), datos(['Conectado a', p ? p.nombre : 'El propio PC'], ['Windows dice', a.problema ? 'Código ' + a.problema : 'Funciona']), h('p', { class: 'mut' }, 'La velocidad y la corriente llegan en la próxima versión.'));
}
function pintarDrivers() {
  const D = E.datos.drivers, mal = d => E.datos.hallazgos.filter(x => x.dispositivo && x.dispositivo.toUpperCase() === d.id.toUpperCase());
  const N = E.nov, nuevos = N.lista.filter(n => !n.antigua), de = d => nuevos.find(n => n.dispositivo && n.dispositivo.toUpperCase() === d.id.toUpperCase());
  const P = E.datos.programas || [], malos = P.filter(p => p.vulnerable);
  const viejos = [...D].sort((a, b) => (a.fecha || 0) - (b.fecha || 0));
  if (!D.some(d => d.id === E.drv) && !nuevos.some(n => 'n:' + n.titulo === E.drv) && !P.some(p => 'p:' + p.clave === E.drv)) E.drv = malos.length ? 'p:' + malos[0].clave : nuevos.length ? 'n:' + nuevos[0].titulo : ((viejos.find(d => mal(d).length) || viejos[0]) || {}).id;
  const fila = d => h('button', { class: 'fila', 'aria-pressed': String(d.id === E.drv), click: () => { E.drv = d.id; pintarDrivers(); } }, h('strong', {}, d.nombre), h('span', { class: mal(d).length ? 're' : '' }, d.version), h('span', { class: 'mut' }, d.fecha ? new Date(d.fecha * 1000).toLocaleDateString('es-ES', { month: 'short', year: 'numeric' }) : ''));
  const filaNueva = n => h('button', { class: 'fila', 'aria-pressed': String('n:' + n.titulo === E.drv), click: () => { E.drv = 'n:' + n.titulo; pintarDrivers(); } }, h('strong', {}, n.nombre), h('span', {}, n.nueva || 'Versión nueva'), h('span', { class: 'mut' }, n.fecha ? new Date(n.fecha * 1000).toLocaleDateString('es-ES', { month: 'short', year: 'numeric' }) : ''));
  const wu = h('section', { class: 'grp', id: 'novedades' }, h('h2', { role: 'status' }, { no: 'Versiones nuevas', busca: 'Busco versiones nuevas', mal: 'No he podido buscar versiones nuevas', ok: nuevos.length ? (nuevos.length === 1 ? 'Hay un driver nuevo' : 'Hay ' + nuevos.length + ' drivers nuevos') : 'Windows Update no ofrece nada más nuevo' }[N.fase]), h('p', { class: 'mut' }, { no: '', busca: 'Pregunto a Windows Update. Suele tardar un minuto y puedes seguir usando la app.', mal: N.error + '.', ok: nuevos.length ? 'Los ofrece Windows Update para tu equipo. Aún no los instalo yo.' : 'Algún fabricante puede tener uno más reciente en su web. Eso todavía no lo miro.' }[N.fase]), ...nuevos.map(filaNueva), N.fase === 'mal' ? h('button', { class: 'btn alt', click: buscarDrivers }, 'Buscar otra vez') : null);
  const filaPrograma = p => h('button', { class: 'fila', 'aria-pressed': String('p:' + p.clave === E.drv), click: () => { E.drv = 'p:' + p.clave; pintarDrivers(); } }, h('strong', {}, p.nombre), h('span', { class: p.vulnerable ? 're' : '' }, p.version), h('span', { class: p.vulnerable ? 're' : 'mut' }, p.vulnerable ? 'Con fallo' : ''));
  const fab = P.length ? h('section', { class: 'grp' }, h('h2', {}, 'Programas del fabricante'), h('p', { class: 'mut' }, 'Los actualizo con el instalador de su web oficial, después de comprobar la firma.'), ...P.map(filaPrograma)) : null;
  const grupo = (t, n, l) => l.length ? h('section', { class: 'grp' }, h('h2', {}, t), h('p', { class: 'mut' }, n), ...l.map(fila)) : null;
  const g = [grupo('Dan problemas', 'Windows ha anotado fallos en estos dispositivos.', viejos.filter(d => mal(d).length)), fab, wu, grupo('De otros fabricantes', 'De más antiguo a más nuevo. Antiguo no significa desactualizado.', viejos.filter(d => !mal(d).length && !de(d)))].filter(Boolean);
  $('drivers').replaceChildren(...(g.length ? g : [h('p', { class: 'vacio' }, 'Solo tienes drivers incluidos en Windows. Windows Update los mantiene al día.')]));
  const pro = P.find(p => 'p:' + p.clave === E.drv);
  if (pro) { $('detalle-drv').replaceChildren(...detallePrograma(pro)); return; }
  const sel = nuevos.find(n => 'n:' + n.titulo === E.drv);
  if (sel) { $('detalle-drv').replaceChildren(h('h2', {}, sel.nombre), h('p', {}, sel.excluida ? 'Es firmware o un driver de almacenamiento. No lo instalaré yo: si falla, el PC podría no arrancar.' : 'Lo instalaré cuando esté lista la vuelta atrás. Hasta entonces, lo tienes en Windows Update.'), datos(['Tienes', sel.actual], ['Ofrece', sel.nueva || sel.titulo], ['Fecha', sel.fecha ? new Date(sel.fecha * 1000).toLocaleDateString('es-ES') : ''], ['Proveedor', sel.proveedor]), sel.excluida ? '' : h('p', { class: 'mut' }, 'En Windows: Configuración, Windows Update, Opciones avanzadas, Actualizaciones opcionales.')); return; }
  const d = D.find(x => x.id === E.drv);
  $('detalle-drv').replaceChildren(...(d ? [h('h2', {}, d.nombre), ...(mal(d).length ? mal(d).map(explica) : [h('p', {}, 'Funciona y no he visto fallos.')]), datos(['Versión', d.version], ['Fecha', d.fecha ? new Date(d.fecha * 1000).toLocaleDateString('es-ES') : ''], ['Proveedor', d.proveedor], ['Paquete', d.inf])] : []));
}
const MARCA = { f: ['M18 1L4 17h8l-3 12L26 12h-9z', 'var(--c-wa)', 'var(--bg)'], c: ['M10 3v6M20 3v6M7 9h16v6a8 8 0 0 1-16 0zM15 23v5', 'var(--bg)', 'var(--ink)'] };
function pintarDiario() {
  const { hallazgos: H, ahora, dias } = E.datos, t0 = ahora - dias * 86400, pc = t => Math.max(0, Math.min(100, (t - t0) / (ahora - t0) * 100)) + '%', c = $('diario');
  const mios = H.filter(x => x.quien !== 'persona').length, tuyos = H.length - mios;
  $('titular-dia').textContent = !H.length ? (E.datos.incompleto ? 'No he visto fallos, pero no he podido leerlo todo' : 'Ni un fallo en ' + dias + ' días') : (mios ? (mios === 1 ? 'Una cosa podré arreglarla yo' : cuantos(mios) + ' cosas podré arreglarlas yo') : '') + (mios && tuyos ? ' y ' : '') + (tuyos ? (tuyos === 1 ? 'una te toca a ti' : cuantos(tuyos).toLowerCase() + ' te tocan a ti') : '');
  $('titular-dia').textContent = $('titular-dia').textContent.replace(/^./, x => x.toUpperCase());
  if (!H.length) { c.replaceChildren(h('p', { class: 'vacio' }, 'Cuando Windows anote un fallo de un driver, un disco o un USB, aparecerá aquí con su fecha.')); $('detalle-dia').replaceChildren(h('p', { class: 'mut' }, 'En Ajustes puedes ver qué registros he leído.')); return; }
  if (E.dia === null || E.dia >= H.length) E.dia = 0;
  const marca = (k, t) => h('svg', { viewBox: '0 0 30 30', 'aria-hidden': 'true', x$: pc(t) }, h('path', { d: MARCA[k][0], fill: MARCA[k][1], stroke: MARCA[k][2], 'stroke-width': 2.5, 'stroke-linejoin': 'round', 'stroke-linecap': 'round' }));
  c.replaceChildren(h('div', { class: 'eje' }, h('span', {}, 'Qué ha pasado'), h('div', {}, h('span', {}, dia(t0)), h('span', {}, 'hoy'))), ...H.map((x, i) => {
    const m = x.momentos, hilo = h('span', { class: 'hilo' }, h('b', { x$: '0', w$: '100%', color$: 'var(--c-ok)' }));
    if (m.length) { const b = h('b', { x$: pc(m[0]), color$: 'var(--c-wa)' }); b.style.width = `max(8px, calc(${pc(m[m.length - 1])} - ${pc(m[0])}))`; hilo.append(b); }
    if (x.regla === 'dispositivo-con-problema') { const i0 = m.length ? m[0] : ahora - dias * 86400 * .03, b = h('b', { x$: pc(i0), color$: 'var(--c-wa)' }); b.style.right = '0'; hilo.append(b); if (!m.length) hilo.append(marca('f', i0)); }
    let ultimo = -99; const sep = 2.2; if (x.cambio) hilo.append(marca('c', x.cambio)); m.forEach(t => { const p = parseFloat(pc(t)); if (p - ultimo >= sep) { hilo.append(marca('f', t)); ultimo = p; } });
    return h('button', { class: 'lane', 'aria-pressed': String(i === E.dia), click: () => { E.dia = i; pintarDiario(); } }, h('span', {}, h('strong', {}, x.titulo), h('br'), h('small', { class: x.quien === 'persona' ? 'or' : 'mut' }, QUIEN[x.quien])), hilo);
  }), h('p', { class: 'pie mut' }, h('span', {}, 'Rayo: Windows anotó un fallo'), h('span', {}, 'Enchufe: cambió el driver')));
  const x = H[E.dia], u = x.momentos.slice(-6).reverse();
  $('detalle-dia').replaceChildren(h('h2', {}, x.titulo), h('p', {}, conFechas(x.explicacion)), h('div', {}, h('h3', {}, QUIEN[x.quien]), h('p', {}, x.que_hacer)), u.length ? h('div', {}, h('h3', {}, x.veces === 1 ? 'Una vez' : x.veces + ' veces' + (x.veces > u.length ? ', las últimas:' : '')), h('ul', {}, ...u.map(t => h('li', { class: 'mut' }, fecha(t))))) : h('p', { class: 'mut' }, 'Ocurre ahora mismo; Windows no guarda desde cuándo.'), h('p', { class: 'mut' }, 'Esta versión explica, pero todavía no arregla nada.'));
}
function titular() {
  const D = E.datos, mal = D.usb.filter(a => estado(a) !== 'ok').length, resto = D.hallazgos.filter(x => !x.dispositivo || !D.usb.some(a => suyo(a, x))).length;
  const a = mal ? (mal === 1 ? 'Un aparato USB da problemas' : cuantos(mal) + ' aparatos USB dan problemas') : '', b = resto ? (resto === 1 ? 'hay otra cosa que mirar en el Diario' : 'hay ' + cuantos(resto).toLowerCase() + ' cosas que mirar en el Diario') : '';
  $('titular').textContent = a && b ? a + ' y ' + b : a || (b ? 'Los USB van bien, pero ' + b.replace('otra', 'una') : D.incompleto ? 'No he visto fallos, pero no he podido leerlo todo' : 'Todo enchufado y sin fallos');
}
function pintar() {
  document.querySelectorAll('[data-panel]').forEach(p => { p.hidden = p.dataset.panel !== E.vista; });
  document.querySelectorAll('[data-vista]').forEach(b => { if (b.dataset.vista === E.vista) b.setAttribute('aria-current', 'page'); else b.removeAttribute('aria-current'); });
  $('revisar').disabled = E.ocupado; $('informe').disabled = !E.datos;
  if (E.vista === 'usb') pintarUsb();
  if (!E.datos) return;
  if (E.vista === 'drv') pintarDrivers();
  if (E.vista === 'dia') pintarDiario();
  $('fuentes').replaceChildren(...E.datos.fuentes.map(f => h('li', {}, h('strong', {}, f.nombre), ': ', h('span', { class: f.aviso ? 'or' : 'mut' }, f.aviso || f.leidos + ' registros'))));
}
function detallePrograma(p) {
  const { fase, ficha, error } = E.paq, bt = (t, f, alt) => h('button', { class: alt ? 'btn alt' : 'btn', click: f }, t);
  const pon = (fase, extra = {}) => { E.paq = { fase, ficha: null, error: '', ...extra }; if (E.vista === 'drv' && E.datos) pintarDrivers(); };
  const comprobar = async () => { pon('mira'); try { pon('listo', { ficha: await orden('comprobar_paquete', { clave: p.clave }) }); } catch (e) { pon('mal', { error: String(e) }); } };
  const instalar = async () => {
    const antes = p.version; pon('instala', { ficha });
    try { await orden('instalar_paquete'); } catch (e) { pon('mal', { error: String(e) }); return; }
    await revisar(); const q = (E.datos.programas || []).find(x => x.clave === p.clave);
    pon(q && q.version !== antes ? 'hecho' : 'igual', { error: antes });
  };
  const olvidar = async () => { await orden('olvidar_paquete').catch(() => {}); pon('no'); };
  const cab = [h('h2', {}, p.nombre), datos(['Tienes', p.version])];
  if (fase === 'mira') return [...cab, h('h3', { role: 'status' }, 'Compruebo el archivo'), h('p', {}, 'Miro de dónde viene, que nadie lo haya cambiado y que la firma sea del fabricante. Si es grande, tarda un minuto.')];
  if (fase === 'listo') return [...cab, h('h3', { role: 'status' }, 'El archivo es bueno. ¿Lo instalo?'), datos(['Instalará', ficha.version], ['Archivo', ficha.fichero], ['Firmado por', ficha.firmante], ['Origen', ficha.origen ? 'La web oficial' : 'Windows no lo anotó']), h('p', {}, 'Se abrirá el instalador del fabricante y Windows te pedirá permiso. No aceptes actualizaciones de BIOS o firmware desde él.'), h('p', { class: 'mut' }, 'Es un programa, no un driver: no puedo guardar copia. Si no te convence, se quita desde Aplicaciones de Windows.'), h('div', { class: 'botones' }, bt('Instalar', instalar), bt('No instalarlo', olvidar, true))];
  if (fase === 'instala') return [...cab, h('h3', { role: 'status' }, 'Sigue los pasos del instalador'), h('p', {}, 'Cuando termine y lo cierres, vuelvo a revisar el equipo.')];
  if (fase === 'hecho') return [...cab, h('h3', { role: 'status' }, 'Actualizado'), h('p', {}, 'Has pasado de la ' + error + ' a la ' + p.version + (p.vulnerable ? '. Sigue teniendo el fallo.' : '. Ya no tiene el fallo.'))];
  const nota = fase === 'mal' ? [h('h3', { role: 'status', class: 're' }, 'No lo instalo'), h('p', {}, error + '.')] : fase === 'igual' ? [h('h3', { role: 'status' }, 'La versión no ha cambiado'), h('p', {}, 'Quizá cancelaste el instalador o te pide reiniciar el PC. Reinicia y pulsa «Revisar otra vez».')] : [h('p', {}, p.vulnerable ? p.aviso + ' Está corregido desde la ' + p.segura + '.' : p.vulnerable === false ? 'Tu versión no tiene fallos graves que yo conozca.' : 'No entiendo su número de versión, así que no sé si tiene el fallo.')];
  return [...cab, ...nota, h('ol', { class: 'pasos' }, h('li', {}, 'Abre ' + p.web + ' y descarga el programa completo.'), h('li', {}, 'Déjalo en Descargas, sin abrirlo.'), h('li', {}, 'Pulsa «Comprobar la descarga».')), h('div', { class: 'botones' }, bt('Comprobar la descarga', comprobar), bt('Abrir ' + p.web, () => orden('abrir_web', { clave: p.clave }).catch(e => pon('mal', { error: String(e) })), true))];
}
async function buscarDrivers() {
  if (E.nov.fase === 'busca') return;
  E.nov = { fase: 'busca', lista: [], error: '' }; if (E.vista === 'drv' && E.datos) pintarDrivers();
  try { E.nov = { fase: 'ok', lista: await orden('buscar_drivers'), error: '' }; } catch (e) { E.nov = { fase: 'mal', lista: [], error: String(e) }; }
  if (E.vista === 'drv' && E.datos) pintarDrivers();
}
async function revisar() {
  if (E.ocupado) return;
  E.ocupado = true; $('titular').textContent = 'Reviso tu equipo'; pintar();
  let i = 0; const paseo = setInterval(() => { const p = $('pin'), q = E.puertos; if (!p || !q || q.length < 2) return; const [x, y] = q[i++ % q.length], est = innerWidth <= 820; p.style.left = (est ? x + 74 : x) + 'px'; p.style.top = (est ? y - 52 : 56) + 'px'; }, 600);
  try {
    // Un segundo como mínimo: más rápido parecería que no ha hecho nada.
    const [d] = await Promise.all([orden('revisar', { dias: E.dias }), new Promise(r => setTimeout(r, quieto() ? 0 : 1200))]);
    E.datos = d; if (!d.usb.some(a => a.id === E.usb)) E.usb = ((d.usb.find(a => estado(a) !== 'ok') || d.usb[0]) || {}).id || null;
    titular();
  } catch (e) { $('titular').textContent = 'No he podido revisar el equipo. ' + String(e); }
  clearInterval(paseo); E.ocupado = false; pintar(); if (E.datos) buscarDrivers();
}
const V = { hay: null };
function version(t, d, boton, p = 0) { $('v-titulo').textContent = t; $('v-texto').textContent = d; $('v-boton').hidden = !boton; if (boton) $('v-boton').textContent = boton; $('v-barra').style.width = p + '%'; }
async function buscar(callado) {
  if (!callado) version('Buscando versiones', 'Pregunto a GitHub cuál es la última.', '');
  try {
    const v = await orden('buscar_version'); V.hay = v.nueva;
    if (v.nueva) { version('Hay una versión nueva, la ' + v.nueva, v.notas.slice(0, 400) || 'Incluye mejoras y correcciones.', 'Actualizar Enchufa'); $('aviso-version').textContent = 'Versión ' + v.nueva + ' disponible'; $('aviso-version').hidden = false; }
    else if (v.pruebas) version('Versión de pruebas ' + v.actual, 'Aún no se actualiza sola. Cada versión nueva se instala a mano.', '');
    else if (!callado) version('Estás al día con la ' + v.actual, 'No hay ninguna versión más nueva.', 'Buscar otra vez');
  } catch (e) { if (!callado) version('No he podido actualizar', String(e) + '.', 'Reintentar'); }
}
async function instalar() {
  version('Descargando la ' + V.hay, 'Si la firma no es la mía, no se instala.', '');
  try { await orden('instalar_version'); } catch (e) { V.hay = null; version('Sigues con la versión de antes', String(e) + '.', 'Reintentar'); }
}
function tema(t) { if (t) document.documentElement.dataset.tema = t; else delete document.documentElement.dataset.tema; }

document.querySelectorAll('[data-vista]').forEach(b => b.addEventListener('click', () => { E.vista = b.dataset.vista; pintar(); }));
$('revisar').addEventListener('click', revisar);
$('v-boton').addEventListener('click', () => V.hay ? instalar() : buscar(false));
$('aviso-version').addEventListener('click', () => { E.vista = 'cfg'; pintar(); });
$('informe').addEventListener('click', async () => { try { $('informe-dicho').textContent = 'Guardado en Descargas: ' + await orden('guardar_informe'); } catch (e) { $('informe-dicho').textContent = String(e); } });
$('dias').value = String(E.dias); if (!$('dias').value) { E.dias = 30; $('dias').value = '30'; }
$('dias').addEventListener('change', e => { E.dias = Number(e.target.value); guardar('dias', E.dias); revisar(); });
$('tema').value = leer('tema') || ''; tema($('tema').value);
$('tema').addEventListener('change', e => { guardar('tema', e.target.value); tema(e.target.value); });
window.__TAURI__.event.listen('descarga', e => { $('v-barra').style.width = Number(e.payload) + '%'; });
let espera = 0; addEventListener('resize', () => { clearTimeout(espera); espera = setTimeout(() => { if (E.vista === 'usb') pintarUsb(); }, 80); });
revisar(); buscar(true);
