const { invoke } = window.__TAURI__.core;
const $ = id => document.getElementById(id);
let items = [], sel = 0, busy = false, user = null;
const fail = e => { $('err').textContent = String(e); };

function draw() {
  $('list').replaceChildren(...items.map((it, i) => {
    const b = document.createElement('button');
    b.textContent = it.name.slice(0, 2);
    b.title = it.name;
    b.className = i === sel ? 'on' : '';
    b.onclick = () => { sel = i; draw(); };
    return b;
  }));
  const it = items[sel];
  $('name').textContent = it ? it.name : 'Creá tu primera instancia';
  $('meta').textContent = it ? `Minecraft ${it.version} con ${it.loader}` : 'Tocá el botón + para elegir versión y loader.';
  $('del').hidden = !it;
  $('play').disabled = !it || busy;
}
async function save(next) {
  try { await invoke('save_instances', { items: next }); items = next; $('err').textContent = ''; draw(); }
  catch (e) { fail(e); }
}
$('add').onclick = () => $('dlg').showModal();
$('cancel').onclick = () => $('dlg').close();
$('ok').onclick = () => {
  const version = $('v').value.trim();
  if (!version) return;
  const name = $('n').value.trim() || version;
  $('dlg').close();
  sel = items.length;
  save([...items, { id: Date.now().toString(36), name, version, loader: $('l').value }]);
};
$('del').onclick = () => {
  if ($('del').textContent !== '¿Seguro?') { $('del').textContent = '¿Seguro?'; setTimeout(() => $('del').textContent = 'Eliminar', 3000); return; }
  const next = items.filter((_, i) => i !== sel);
  sel = 0; $('del').textContent = 'Eliminar'; save(next);
};
invoke('load_instances').then(r => {
  items = r.map((it, i) => ({ ...it, id: it.id || Date.now().toString(36) + i }));
  if (r.some(it => !it.id)) save(items); else draw();
}).catch(fail);

const showUser = name => { user = name; $('acc').textContent = name ? `${name} (salir)` : 'Iniciar sesión'; };
invoke('account').then(showUser);
$('acc').onclick = async () => {
  $('acc').disabled = true; $('err').textContent = '';
  try {
    if (user) { await invoke('logout'); showUser(null); }
    else showUser(await invoke('login'));
  } catch (e) { fail(e); }
  $('acc').disabled = false;
};
window.__TAURI__.event.listen('progress', e => { $('play').textContent = e.payload; });
$('play').onclick = async () => {
  busy = true; $('err').textContent = ''; draw();
  try { await invoke('play', { instance: items[sel] }); } catch (e) { fail(e); }
  busy = false; $('play').textContent = 'Jugar'; draw();
};
invoke('update_available').then(v => {
  if (!v) return;
  $('upd').textContent = `Descargar la versión ${v}`;
  $('upd').hidden = false;
  $('upd').onclick = () => invoke('open_release').catch(fail);
});
