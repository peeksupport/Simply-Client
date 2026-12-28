(() => {
  // Instancias: orden, acciones en cada tarjeta y borrado a la papelera
  const sort = el('select'); sort.id = 'sort';
  for (const [t, v] of [['Orden manual', ''], ['Jugadas recientemente', 'last'], ['Más jugadas', 'played'], ['Nombre', 'name']]) sort.add(new Option(t, v));
  $('search').before(sort);
  async function trash(it) {
    if (busy) return fail('Cerrá Minecraft antes de eliminar');
    try {
      await invoke('instance_trash', { id: it.id });
      sel = 0; await save(items.filter(x => x.id !== it.id));
      notify(`${it.name} se movió a la carpeta trash del launcher`);
    } catch (e) { fail(e); }
  }
  const confirmed = (b, run) => e => {
    e.stopPropagation();
    if (b.textContent === '¿Seguro?') return run();
    const old = b.textContent; b.textContent = '¿Seguro?';
    setTimeout(() => { b.textContent = old; }, 3000);
  };
  const base = cards;
  cards = () => {
    base();
    const q = $('search').value.toLowerCase(), list = items.filter(x => x.name.toLowerCase().includes(q));
    const pairs = [...$('cards').children].map((card, i) => ({ card, it: list[i] }));
    for (const { card, it } of pairs) {
      const row = card.querySelector('.row');
      const del = button('Eliminar', false);
      del.onclick = confirmed(del, () => trash(it));
      row.append(
        button('Carpeta', false, () => invoke('open_folder', { id: it.id }).catch(fail)),
        button('Duplicar', false, () => { sel = items.indexOf(it); $('dup').onclick(); }),
        del);
    }
    const key = sort.value;
    if (key) pairs.sort((a, b) => key === 'name' ? a.it.name.localeCompare(b.it.name) : (b.it[key] || 0) - (a.it[key] || 0))
      .forEach(p => $('cards').append(p.card));
  };
  $('search').oninput = sort.onchange = () => cards();
  $('del').onclick = confirmed($('del'), () => trash(items[sel]));

  // Mods: categorías
  const cat = el('select'); cat.id = 'cat';
  for (const [t, v] of [['Todas las categorías', ''], ['Optimización', 'optimization'], ['Utilidad', 'utility'], ['Aventura', 'adventure'], ['Decoración', 'decoration'], ['Equipamiento', 'equipment'], ['Bibliotecas', 'library']]) cat.add(new Option(t, v));
  $('mq').before(cat); cat.onchange = () => search();

  // Armario: exportar y guardar en la biblioteca
  const exp = button('Exportar PNG', false, async () => {
    if (!selected) return;
    try { notify(`Skin guardada en ${await invoke('skin_export', { dataUrl: selected.data })}`); exp.textContent = 'Exportada a Descargas'; } catch (e) { note(e); }
  });
  const keepIt = button('Guardar en biblioteca', false, () => selected && act('skin_add', { name: $('player').value.trim() || 'Mi skin', variant: $('variant').value, dataUrl: selected.data }));
  $('apply').before(exp, keepIt);

  // Configuración al estilo de filas con descripción, más secciones nuevas
  const nav = document.querySelector('.side nav'), body = nav.nextElementSibling;
  function section(id, text) {
    const tab = button(text, false), page = el('div'); tab.dataset.tab = page.dataset.page = id; page.hidden = true;
    nav.append(tab); body.append(page);
    return page;
  }
  const row = (page, title, info, control) => {
    const l = el('label', 'check'), t = el('span'); t.append(el('b', '', title), el('small', '', info)); l.append(t, control); page.append(l);
  };
  const store = section('storage', 'Almacenamiento');
  row(store, 'Carpeta del launcher', 'Instancias, mundos, Java y la papelera.', button('Abrir', false, () => invoke('open_data').catch(fail)));
  const wipe = button('Limpiar', false, () => invoke('clear_cache').then(() => { wipe.textContent = 'Listo'; }).catch(fail));
  row(store, 'Caché de fondos', 'Se vuelven a descargar cuando hagan falta.', wipe);
  const log = section('logs', 'Registros'), out = el('pre');
  out.id = 'log';
  row(log, 'Registro del juego', 'De la instancia seleccionada.', button('Cargar', false, async () => {
    try { out.textContent = await invoke('logs', { id: items[sel]?.id ?? '' }); out.scrollTop = out.scrollHeight; } catch (e) { out.textContent = String(e); }
  }));
  log.append(out);
  const safe = section('safe', 'Seguridad');
  for (const [t, i] of [['Sesión cifrada', 'Tu inicio de sesión se guarda protegido por Windows.'], ['Archivos verificados', 'El juego y Java se comprueban antes de cada inicio.'], ['Actualizaciones verificadas', 'El instalador se compara con su suma SHA-256.']]) row(safe, t, i, el('em', 'ok', 'Activo'));
  const max = el('input'); max.type = 'checkbox';
  try { max.checked = localStorage.getItem('max') === '1'; } catch {}
  max.onchange = () => { try { localStorage.setItem('max', max.checked ? '1' : '0'); } catch {} };
  row(document.querySelector('[data-page="look"]'), 'Iniciar maximizado', 'Se aplica al abrir el launcher.', max);
  if (max.checked) win.maximize().catch(console.warn);
  nav.querySelectorAll('[data-tab]').forEach(b => b.onclick = () => {
    nav.querySelectorAll('[data-tab]').forEach(x => x.classList.toggle('on', x === b));
    body.querySelectorAll('[data-page]').forEach(p => p.hidden = p.dataset.page !== b.dataset.tab);
  });
  cards();
})();
