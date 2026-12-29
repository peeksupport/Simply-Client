const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
function go(view) {
  document.body.dataset.view = view;
  document.querySelectorAll('.page').forEach(p => p.hidden = p.id !== view);
  document.querySelectorAll('[data-go]').forEach(b => b.classList.toggle('on', b.dataset.go === view));
  if (view === 'all') cards();
  if (view === 'news') loadNews();
  if (view === 'shots') loadShots();
  if (view === 'store') search();
}
document.querySelectorAll('.page').forEach(p => {
  p.showModal = () => go(p.id); p.close = () => go('home');
  Object.defineProperty(p, 'open', { get: () => !p.hidden });
});
document.querySelectorAll('[data-go]').forEach(b => b.onclick = () => b.dataset.go === 'wardrobe' ? $('wear').click() : go(b.dataset.go));

let news, feed = 'minecraft';
async function loadNews(force) {
  if (!news || force) {
    $('newslist').textContent = 'Cargando noticias…';
    try { news = await invoke('news'); } catch (e) { $('newslist').textContent = String(e); return; }
  }
  $('newslist').replaceChildren(...news[feed].map((n, i) => {
    const c = el('button', i ? 'card' : 'card hero');
    if (n.image) { const img = el('img'); img.src = n.image; img.loading = 'lazy'; c.append(img); }
    const t = el('span');
    t.append(el('small', '', `${n.tag || ''} · ${new Date(n.date).toLocaleDateString()}`), el('b', '', n.title), el('em', '', (n.text || '').slice(0, 180)));
    c.append(t); c.onclick = () => invoke('open_url', { url: n.link }).catch(fail);
    return c;
  }));
}
document.querySelectorAll('[data-feed]').forEach(b => b.onclick = () => {
  feed = b.dataset.feed; document.querySelectorAll('[data-feed]').forEach(x => x.classList.toggle('on', x === b)); loadNews();
});
$('refresh').onclick = () => loadNews(true);

let kind = 'mod', turnId = 0, timer;
async function search() {
  const pack = kind === 'modpack', it = items[sel] ?? (pack ? { name: '', version: '', loader: 'Fabric' } : null), mine = ++turnId;
  $('target').textContent = pack ? 'Cada modpack crea una instancia nueva' : it ? `Se instala en ${it.name} (${it.version})` : 'Primero creá una instancia';
  if (!it) return $('results').replaceChildren();
  $('results').textContent = 'Buscando…';
  try {
    const hits = await invoke('mod_search', { query: $('mq').value, kind, version: it.version, loader: it.loader, category: $('cat').value });
    if (mine !== turnId) return;
    $('results').replaceChildren(...hits.map(h => {
      const row = el('div', 'card mod'), img = el('img'), t = el('span'), b = el('button', 'primary', 'Instalar');
      img.src = h.icon_url || 'logo.png';
      t.append(el('b', '', `${h.title} · ${h.author}`), el('em', '', h.description), el('small', '', `${Intl.NumberFormat('es', { notation: 'compact' }).format(h.downloads)} descargas`));
      b.onclick = async () => {
        b.disabled = true; b.textContent = 'Instalando…';
        try {
          if (pack) { await addPack(await invoke('pack_install', { project: h.project_id })); b.textContent = 'Instalado'; return; }
          await invoke('mod_install', { id: it.id, project: h.project_id, kind, version: it.version, loader: it.loader });
          b.textContent = 'Instalado'; notify(`${h.title} instalado en ${it.name}`);
        } catch (e) { b.disabled = false; b.textContent = 'Reintentar'; fail(e); }
      };
      row.append(img, t, b);
      return row;
    }));
    if (!hits.length) $('results').textContent = 'No hay resultados para esta versión.';
  } catch (e) { if (mine === turnId) $('results').textContent = String(e); }
}
$('mq').oninput = () => { clearTimeout(timer); timer = setTimeout(search, 350); };
document.querySelectorAll('[data-kind]').forEach(b => b.onclick = () => {
  kind = b.dataset.kind; document.querySelectorAll('[data-kind]').forEach(x => x.classList.toggle('on', x === b)); search();
});

let shot;
async function loadShots() {
  try {
    const list = await invoke('screenshots');
    $('shotlist').replaceChildren(...list.map(([id, name]) => {
      const c = el('button', 'card'), img = el('img');
      c.append(img, el('small', '', name.replace('.png', '')));
      new IntersectionObserver((entries, o) => {
        if (!entries[0].isIntersecting) return;
        o.disconnect();
        invoke('screenshot', { id, name }).then(u => { img.src = u; }).catch(console.warn);
      }).observe(c);
      c.onclick = () => { if (!img.src) return; shot = { id, name }; $('big').src = img.src; $('viewer').showModal(); };
      return c;
    }));
    if (!list.length) $('shotlist').textContent = 'Todavía no hay capturas. Sacalas con F2 dentro del juego.';
  } catch (e) { fail(e); }
}
$('shotdel').onclick = () => invoke('screenshot_delete', shot).then(() => { $('viewer').close(); loadShots(); }).catch(fail);

const quick = () => {
  for (const [id, key] of [['qrpc', 'rpc'], ['qanim', 'anim']]) $(id).classList.toggle('primary', !!cfg[key]);
  const total = items.reduce((a, x) => a + (x.played || 0), 0);
  $('stats').textContent = `${items.length} instancias, ${time(total)} jugados`;
};
$('acc').addEventListener('click', quick);
$('qrpc').onclick = () => { set('rpc', !cfg.rpc); quick(); };
$('qanim').onclick = () => { set('anim', !cfg.anim); quick(); };
$('home-folder').onclick = () => invoke('open_data').catch(fail);
$('sq').oninput = () => {
  const q = $('sq').value.toLowerCase(), active = document.querySelector('[data-tab].on').dataset.tab;
  document.querySelectorAll('[data-page]').forEach(p => {
    p.hidden = !q && p.dataset.page !== active;
    p.querySelectorAll('label').forEach(l => l.hidden = !!q && !l.textContent.toLowerCase().includes(q));
  });
};
go('home');
$('gear').addEventListener('click', () => toggle(null));
