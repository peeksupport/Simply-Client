const { invoke } = window.__TAURI__.core;
const win = window.__TAURI__.window.getCurrentWindow();
const $ = id => document.getElementById(id);
let items = [], sel = 0, busy = false, status = '', user = null, editing = null, dragged = null;
const fail = e => { $('err').textContent = String(e); };
const newId = () => Date.now().toString(36) + Math.floor(Math.random() * 1e4).toString(36);
const defaults = { ram: '3072', width: '1280', height: '720', jvm: '', minimize: true, anim: true, rpc: true, accent: '#0026ff', dim: '50' };
let cfg = { ...defaults };
try { cfg = { ...defaults, ...JSON.parse(localStorage.getItem('cfg') || '{}') }; } catch {}

function button(text, on, click) {
  const b = document.createElement('button');
  b.textContent = text; b.className = on ? 'on' : ''; b.onclick = click;
  return b;
}
function pick(i) {
  sel = i; $('err').textContent = ''; draw();
  $('info').classList.remove('enter'); void $('info').offsetWidth; $('info').classList.add('enter');
}
let shown = '';
async function background(version) {
  if (version === shown) return;
  shown = version;
  $('bg').classList.remove('show');
  try {
    const url = await invoke('art', { version });
    if (shown !== version) return;
    $('bg').src = url; await $('bg').decode(); $('bg').classList.add('show');
  } catch (e) { shown = ''; console.warn(e); }
}
const time = sec => sec < 3600 ? `${Math.round(sec / 60)} min` : `${(sec / 3600).toFixed(1)} h`;

const arts = {};
function cards() {
  const q = $('search').value.toLowerCase();
  $('cards').replaceChildren(...items.map((it, i) => ({ it, i })).filter(x => x.it.name.toLowerCase().includes(q)).map(({ it, i }) => {
    const c = document.createElement('div'), img = document.createElement('img'), n = document.createElement('b'), m = document.createElement('small'), row = document.createElement('div');
    c.className = i === sel ? 'card on' : 'card'; c.dataset.loader = it.loader; row.className = 'row';
    (arts[it.version] ||= invoke('art', { version: it.version })).then(u => { img.src = u; }).catch(() => { delete arts[it.version]; });
    n.textContent = it.name; m.textContent = `${it.version} · ${it.loader} · ${(it.ram || cfg.ram) / 1024} GB · ${time(it.played || 0)} jugados`;
    const choose = button(i === sel ? 'Seleccionada' : 'Seleccionar', false, () => { pick(i); go('home'); });
    choose.className = 'primary';
    row.append(choose, button('Mods', false, () => { pick(i); go('store'); }), button('Editar', false, () => { pick(i); edit(it); }));
    c.append(img, n, m, row);
    return c;
  }));
}
function indicator() {
  const b = $('tabs').children[sel];
  $('ind').style.width = b ? `${b.offsetWidth}px` : '0';
  if (b) $('ind').style.transform = `translateX(${b.offsetLeft - $('tabs').offsetLeft - $('tabs').scrollLeft}px)`;
}
$('tabs').onscroll = indicator; window.onresize = indicator;
$('err').onclick = () => { $('err').textContent = ''; };
function draw() {
  $('tabs').replaceChildren(...items.map((it, i) => {
    const b = button('', i === sel, () => pick(i));
    const n = document.createElement('b'), m = document.createElement('small');
    n.textContent = it.name; m.textContent = `${it.loader} ${it.version}`; b.append(n, m);
    b.title = `${it.name} (clic derecho para editar)`; b.dataset.loader = it.loader; b.draggable = true;
    b.oncontextmenu = e => { e.preventDefault(); pick(i); edit(it); };
    b.ondragstart = () => { dragged = i; };
    b.ondragover = e => e.preventDefault();
    b.ondrop = () => {
      const current = items[sel], next = [...items];
      next.splice(i, 0, ...next.splice(dragged, 1));
      sel = next.indexOf(current); save(next);
    };
    return b;
  }));
  $('tabs').children[sel]?.scrollIntoView({ inline: 'nearest', block: 'nearest' });
  indicator();
  cards();
  const it = items[sel];
  $('name').textContent = it ? it.name : 'Creá tu primera instancia';
  $('meta').textContent = !it ? 'Tocá + para empezar.' : `Minecraft ${it.version} con ${it.loader}` + (it.played ? `, ${time(it.played)} jugados` : '') + (it.last ? `, última vez ${new Date(it.last).toLocaleDateString()}` : '');
  $('play').textContent = busy ? status : 'Jugar';
  $('play').disabled = !it || busy;
  $('play').classList.toggle('ready', !!it && !busy);
  $('play').classList.toggle('loading', busy && status !== 'En ejecución');
  $('stop').hidden = status !== 'En ejecución';
  $('more').hidden = !it;
  $('del').disabled = busy;
  background(it ? it.version : '1.21.1');
}
async function save(next) {
  try { await invoke('save_instances', { items: next }); items = next; draw(); }
  catch (e) { fail(e); }
}

function edit(it) {
  editing = it;
  $('dtitle').textContent = it ? 'Editar instancia' : 'Nueva instancia';
  $('n').value = it?.name ?? ''; $('v').value = it?.version ?? '1.21.1';
  $('l').value = it?.loader ?? 'Fabric'; $('iram').value = String(it?.ram ?? 0);
  $('ok').textContent = it ? 'Guardar' : 'Crear';
  $('dlg').showModal();
}
$('ok').onclick = () => {
  const version = $('v').value.trim();
  if (!version) return;
  const data = { name: $('n').value.trim() || version, version, loader: $('l').value, ram: Number($('iram').value) };
  $('dlg').close();
  if (editing) return save(items.map(x => x.id === editing.id ? { ...x, ...data } : x));
  sel = items.length;
  save([...items, { id: newId(), ...data }]);
};
async function showMods() {
  const id = items[sel].id;
  try {
    const list = await invoke('mods', { id });
    $('modlist').replaceChildren(...list.map(name => {
      const off = name.endsWith('.disabled');
      return button(`${off ? '○' : '●'} ${name.replace('.disabled', '')}`, !off, () => invoke('mod_toggle', { id, name }).then(showMods).catch(fail));
    }));
    if (!list.length) $('modlist').textContent = 'Esta instancia no tiene mods todavía.';
    if (!$('mods').open) $('mods').showModal();
  } catch (e) { fail(e); }
}

document.querySelectorAll('[data-win]').forEach(b => b.onclick = () => win[b.dataset.win]().catch(fail));
document.querySelectorAll('[data-close]').forEach(b => b.onclick = () => b.closest('dialog,.page').close());
$('add').onclick = $('add2').onclick = () => edit(null);
$('search').oninput = cards;
$('gear').onclick = () => $('opts').showModal();
$('more').onclick = e => { e.stopPropagation(); $('menu').hidden = !$('menu').hidden; $('del').textContent = 'Eliminar'; };
document.onclick = () => { $('menu').hidden = true; };
document.onkeydown = e => {
  if (e.ctrlKey && e.key === 'Tab' && items.length) { e.preventDefault(); pick((sel + (e.shiftKey ? items.length - 1 : 1)) % items.length); }
};
$('editbtn').onclick = () => edit(items[sel]);
$('modsbtn').onclick = showMods;
$('dup').onclick = async () => {
  const it = items[sel], id = newId();
  try {
    await invoke('duplicate', { from: it.id, to: id });
    sel = items.length;
    await save([...items, { ...it, id, name: `${it.name} (copia)`, played: 0, last: 0 }]);
  } catch (e) { fail(e); }
};
$('folder').onclick = () => invoke('open_folder', { id: items[sel].id }).catch(fail);
$('del').onclick = e => {
  if ($('del').textContent !== '¿Seguro?') { e.stopPropagation(); $('del').textContent = '¿Seguro?'; return; }
  const next = items.filter((_, i) => i !== sel);
  sel = 0; save(next);
};

function apply() {
  $('ramv').textContent = `${cfg.ram / 1024} GB`;
  document.body.classList.toggle('still', !cfg.anim);
  document.documentElement.style.setProperty('--blue', cfg.accent);
  document.documentElement.style.setProperty('--dim-bg', cfg.dim / 100);
  invoke('rpc', { enabled: cfg.rpc }).then(s => { $('rpcstate').textContent = s; });
}
document.querySelectorAll('[data-cfg]').forEach(el => {
  const key = el.dataset.cfg, prop = el.type === 'checkbox' ? 'checked' : 'value';
  el[prop] = cfg[key];
  el.oninput = () => { cfg[key] = el[prop]; try { localStorage.setItem('cfg', JSON.stringify(cfg)); } catch {} apply(); };
});
document.querySelectorAll('[data-tab]').forEach(b => b.onclick = () => {
  document.querySelectorAll('[data-tab]').forEach(x => x.classList.toggle('on', x === b));
  document.querySelectorAll('[data-page]').forEach(p => p.hidden = p.dataset.page !== b.dataset.tab);
});
const set = (key, value) => { const el = document.querySelector(`[data-cfg="${key}"]`); el[el.type === 'checkbox' ? 'checked' : 'value'] = value; el.oninput(); };
document.querySelectorAll('[data-color]').forEach(b => b.onclick = () => set('accent', b.dataset.color));
$('reset').onclick = () => Object.entries(defaults).forEach(([k, v]) => set(k, v));
apply(); setInterval(() => $('opts').open && apply(), 3000);

const showUser = name => {
  user = name;
  $('who').textContent = $('popname').textContent = name || 'No iniciaste sesión';
  $('acct').textContent = name ? 'Cerrar sesión' : 'Iniciar sesión';
  $('out').hidden = !name;
};
const signOut = () => invoke('logout').then(() => { showUser(null); setHead(null); }).catch(fail);
window.addEventListener('load', () => invoke('account').then(name => { showUser(name); refreshHead(); }));
$('acct').onclick = async () => {
  if (user) return signOut();
  $('acct').disabled = true; $('err').textContent = '';
  try { showUser(await invoke('login')); refreshHead(); notify(`Sesión iniciada como ${user}`); } catch (e) { fail(e); }
  $('acct').disabled = false;
};
$('out').onclick = signOut;

window.__TAURI__.event.listen('progress', e => {
  status = e.payload;
  if (status.startsWith('Descargando')) $('play').textContent = status; else draw();
});
$('play').onclick = async () => {
  const it = items[sel];
  busy = true; status = 'Preparando…'; $('err').textContent = ''; draw();
  const options = { ram: it.ram || Number(cfg.ram), width: Number(cfg.width) || 1280, height: Number(cfg.height) || 720, jvm: cfg.jvm, minimize: cfg.minimize };
  try {
    const seconds = await invoke('play', { instance: it, options });
    await save(items.map(x => x.id === it.id ? { ...x, played: (x.played || 0) + seconds, last: Date.now() } : x));
  } catch (e) { fail(e); notify(String(e)); }
  busy = false; status = ''; draw();
};
$('stop').onclick = () => invoke('stop');

async function check(manual) {
  try {
    const v = await invoke('update_available');
    $('upd').hidden = !v;
    if (v) { $('upd').textContent = `Actualizar a ${v}`; notify(`Hay una versión nueva de Simply Client: ${v}`); }
    if (manual) $('check').textContent = v ? `Hay una versión nueva: ${v}` : 'Tenés la última versión';
  } catch { if (manual) $('check').textContent = 'No se pudo consultar GitHub'; }
}
$('upd').onclick = async () => {
  if (busy) return fail('Cerrá Minecraft antes de actualizar');
  $('upd').disabled = true; $('upd').textContent = 'Descargando…';
  try { await invoke('install_update'); }
  catch (e) { fail(e); $('upd').disabled = false; $('upd').textContent = 'Reintentar actualización'; }
};
$('check').onclick = () => check(true);
window.__TAURI__.app.getVersion().then(v => { $('ver').textContent = `Versión ${v}`; });
check(); setInterval(check, 3600000);
invoke('versions').then(list => $('vlist').replaceChildren(...list.map(v => new Option(v)))).catch(console.warn);
invoke('load_instances').then(r => {
  items = r.map(it => ({ ...it, id: it.id || newId() }));
  if (r.some(it => !it.id)) save(items); else draw();
}).catch(fail);
