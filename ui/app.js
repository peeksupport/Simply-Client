const { invoke } = window.__TAURI__.core;
const win = window.__TAURI__.window.getCurrentWindow();
const $ = id => document.getElementById(id);
let items = [], sel = 0, busy = false, status = '', user = null;
const fail = e => { $('err').textContent = String(e); };
const read = (k, d) => { try { return localStorage.getItem(k) ?? d; } catch { return d; } };
const write = (k, v) => { try { localStorage.setItem(k, v); } catch {} };

function button(text, on, click) {
  const b = document.createElement('button');
  b.textContent = text; b.className = on ? 'on' : ''; b.onclick = click;
  return b;
}
function pick(i) { sel = i; $('err').textContent = ''; draw(); }

let shown = '';
async function background(version) {
  if (version === shown) return;
  shown = version;
  $('bg').classList.remove('show');
  try {
    const url = await invoke('art', { version });
    if (shown !== version) return;
    $('bg').src = url;
    await $('bg').decode();
    $('bg').classList.add('show');
  } catch (e) { shown = ''; console.warn(e); }
}

function draw() {
  $('tabs').replaceChildren(...items.map((it, i) => {
    const b = button(it.name.slice(0, 2), i === sel, () => pick(i));
    b.classList.add('ico'); b.title = it.name;
    return b;
  }));
  $('cards').replaceChildren(...items.map((it, i) => button(`${it.name} (${it.loader})`, false, () => { $('all').close(); pick(i); })));
  const it = items[sel];
  $('title').textContent = it ? it.name : 'Simply Client';
  $('name').textContent = it ? it.name : 'Creá tu primera instancia';
  $('meta').textContent = it ? `Minecraft ${it.version} con ${it.loader}` : 'Tocá + para empezar.';
  $('play').textContent = busy ? status : 'Jugar';
  $('play').disabled = !it || busy;
  $('play').classList.toggle('ready', !!it && !busy);
  $('stop').hidden = status !== 'En ejecución';
  $('more').hidden = !it;
  $('del').disabled = busy;
  background(it ? it.version : '1.21.1');
}
async function save(next) {
  try { await invoke('save_instances', { items: next }); items = next; draw(); }
  catch (e) { fail(e); }
}

document.querySelectorAll('[data-win]').forEach(b => b.onclick = () => win[b.dataset.win]().catch(fail));
document.querySelectorAll('[data-close]').forEach(b => b.onclick = () => b.closest('dialog').close());
$('add').onclick = () => $('dlg').showModal();
$('grid').onclick = () => $('all').showModal();
$('gear').onclick = () => $('opts').showModal();
$('ok').onclick = () => {
  const version = $('v').value.trim();
  if (!version) return;
  const name = $('n').value.trim() || version;
  $('dlg').close();
  sel = items.length;
  save([...items, { id: Date.now().toString(36), name, version, loader: $('l').value }]);
};

$('more').onclick = e => { e.stopPropagation(); $('menu').hidden = !$('menu').hidden; $('del').textContent = 'Eliminar'; };
document.onclick = () => { $('menu').hidden = true; };
$('folder').onclick = () => invoke('open_folder', { id: items[sel].id }).catch(fail);
$('del').onclick = e => {
  if ($('del').textContent !== '¿Seguro?') { e.stopPropagation(); $('del').textContent = '¿Seguro?'; return; }
  const next = items.filter((_, i) => i !== sel);
  sel = 0; save(next);
};

$('ram').value = read('ram', '3072');
$('ram').onchange = () => write('ram', $('ram').value);
$('anim').checked = read('anim', '1') === '1';
const motion = () => document.body.classList.toggle('still', !$('anim').checked);
$('anim').onchange = () => { write('anim', $('anim').checked ? '1' : '0'); motion(); };
motion();

const showUser = name => { user = name; $('acc').textContent = name || 'Iniciar sesión'; $('out').hidden = !name; };
invoke('account').then(showUser);
$('acc').onclick = async () => {
  if (user) return $('opts').showModal();
  $('acc').disabled = true; $('err').textContent = '';
  try { showUser(await invoke('login')); } catch (e) { fail(e); }
  $('acc').disabled = false;
};
$('out').onclick = () => invoke('logout').then(() => showUser(null)).catch(fail);

window.__TAURI__.event.listen('progress', e => { status = e.payload; draw(); });
$('play').onclick = async () => {
  busy = true; status = 'Preparando…'; $('err').textContent = ''; draw();
  try { await invoke('play', { instance: items[sel], ram: Number($('ram').value) }); } catch (e) { fail(e); }
  busy = false; status = ''; draw();
};
$('stop').onclick = () => invoke('stop');
async function check(manual) {
  try {
    const v = await invoke('update_available');
    $('upd').hidden = !v;
    if (v) $('upd').textContent = `Actualizar a ${v}`;
    if (manual) $('check').textContent = v ? `Hay una versión nueva: ${v}` : 'Tenés la última versión';
  } catch (e) { if (manual) $('check').textContent = 'No se pudo consultar GitHub'; }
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
invoke('load_instances').then(r => {
  items = r.map((it, i) => ({ ...it, id: it.id || Date.now().toString(36) + i }));
  if (r.some(it => !it.id)) save(items); else draw();
}).catch(fail);
