(() => {
  document.querySelector('header').prepend($('logo'));

  // Importar modpacks
  window.addPack = async p => {
    sel = items.length;
    await save([...items, p]);
    notify(`${p.name} listo para jugar`);
  };
  $('import').onclick = () => $('mrpack').click();
  $('mrpack').onchange = () => {
    const f = $('mrpack').files[0];
    if (!f) return;
    const r = new FileReader();
    r.onload = async () => {
      $('import').disabled = true; $('import').textContent = 'Importando…';
      try { await addPack(await invoke('pack_import', { dataUrl: r.result })); } catch (e) { fail(e); }
      $('import').disabled = false; $('import').textContent = 'Importar';
    };
    r.readAsDataURL(f); $('mrpack').value = '';
  };

  // Copias de seguridad por instancia
  let current;
  async function list() {
    const names = await invoke('backups', { id: current.id });
    $('blist').replaceChildren(...names.map(name => {
      const b = button(new Date(parseInt(name)).toLocaleString(), false, async () => {
        if (busy) return fail('Cerrá Minecraft antes de restaurar');
        if (!b.dataset.sure) { b.dataset.sure = 1; b.textContent = 'Tocá otra vez para restaurar'; return; }
        try { await invoke('restore', { id: current.id, name }); notify('Copia restaurada'); $('backupbox').close(); } catch (e) { fail(e); }
      });
      return b;
    }));
    if (!names.length) $('blist').textContent = 'Todavía no hay copias.';
  }
  $('bnew').onclick = async () => {
    $('bnew').disabled = true;
    try { await invoke('backup', { id: current.id }); await list(); } catch (e) { $('blist').textContent = String(e); }
    $('bnew').disabled = false;
  };
  const base = cards;
  cards = () => {
    base();
    const q = $('search').value.toLowerCase();
    for (const card of $('cards').children) {
      const title = card.querySelector('b').textContent;
      const it = items.find(x => x.name === title && x.name.toLowerCase().includes(q));
      if (it) card.querySelector('.row').append(button('Copias', false, () => { current = it; $('backupbox').showModal(); list().catch(fail); }));
    }
  };

  // Varias cuentas en el menú de perfil
  const box = el('div'); box.id = 'accounts';
  $('acct').before(box);
  const changed = name => { showUser(name); setHead(null); refreshHead(); };
  async function paint() {
    const all = await invoke('accounts');
    box.replaceChildren(...all.filter(a => !a[2]).map(([id, name]) => button(`Cambiar a ${name}`, false, () => invoke('account_use', { id }).then(changed).then(paint).catch(fail))));
    if (user) box.append(button('Agregar cuenta', false, async () => {
      try { changed(await invoke('login')); await paint(); } catch (e) { fail(e); }
    }));
  }
  $('acc').addEventListener('click', () => paint().catch(console.warn));
  cards();
})();
