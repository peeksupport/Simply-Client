// Capa 0.9: mueve elementos existentes (conservan sus eventos) y agrega controles encima. No reescribe funciones.
(() => {
  // Cuenta, notificaciones y cabeza pasan a la derecha de la barra
  const header = document.querySelector('header'), win = header.querySelector('.win');
  for (const id of ['bell', 'acc', 'wear']) header.insertBefore($(id), win);

  const page = $('wardrobe'), cols = page.querySelector('.cols'), [left, right] = cols.children;
  left.className = right.className = 'wbox';

  // Nombre de la skin, vistas rápidas
  const name = el('div'), title = el('b', '', 'Sin skin'), sub = el('small');
  name.id = 'skinname'; name.append(title, sub); left.prepend(name);
  const views = el('div', 'views');
  for (const [text, a] of [['Frente', -25], ['Lado', -90], ['Espalda', 180]])
    views.append(button(text, false, () => { angle = a; zoom = 1; $('spin').checked = false; turn(); }));
  $('stage').after(views);

  // Los <select> se muestran como botones; el <select> original sigue siendo el que manda
  const groups = [];
  function chips(id, text) {
    const select = $(id), box = el('div', 'opt'), list = el('div', 'chips');
    select.closest('label').hidden = true;
    box.append(el('span', '', text), list); left.append(box);
    const paint = () => list.replaceChildren(...[...select.options].map(o => {
      const b = button(o.text, o.value === select.value, () => {
        select.value = o.value; select.dispatchEvent(new Event('change')); paint();
      });
      const cape = id === 'capes' && capes.find(c => c.id === o.value);
      if (cape?.data) {
        const c = el('canvas'), img = new Image(); c.width = 10; c.height = 16;
        img.onload = () => c.getContext('2d').drawImage(img, 1, 1, 10, 16, 0, 0, 10, 16);
        img.src = cape.data; b.prepend(c);
      }
      return b;
    }));
    groups.push(paint); paint();
  }
  chips('variant', 'Modelo'); chips('pose', 'Pose'); chips('capes', 'Capa');
  const duo = el('div', 'duo'), opts = [...left.querySelectorAll('.opt')];
  opts[0].before(duo); duo.append(opts[0], opts[1]);
  left.append($('outer').closest('label'), $('spin').closest('label'), $('scolor').closest('label'));

  // Biblioteca: buscador y filtro
  const tools = el('div', 'tools'), query = el('input'), seg = el('div', 'seg');
  let model = '';
  query.placeholder = 'Buscar skin';
  const filter = () => {
    const q = query.value.toLowerCase();
    for (const b of $('skins').children) b.hidden = !b.textContent.toLowerCase().includes(q) || (!!model && b.dataset.variant !== model);
  };
  query.oninput = filter;
  for (const [text, v] of [['Todas', ''], ['Clásico', 'classic'], ['Delgado', 'slim']]) {
    const b = button(text, !v, () => { model = v; [...seg.children].forEach(x => x.classList.toggle('on', x === b)); filter(); });
    seg.append(b);
  }
  tools.append(query, seg); right.prepend(tools);

  // Subir: botón grande y arrastrar y soltar (usa el mismo input de siempre)
  const adds = el('div', 'adds'), drop = $('file').closest('label');
  drop.id = 'drop'; drop.firstChild.textContent = 'Arrastrá un PNG acá o hacé clic para elegirlo';
  $('player').placeholder = 'Nombre de jugador (copiar o renombrar)';
  adds.append($('player').closest('.line'), drop); right.append(adds);
  page.ondragover = e => { e.preventDefault(); page.classList.add('over'); };
  page.ondragleave = e => { if (!page.contains(e.relatedTarget)) page.classList.remove('over'); };
  page.ondrop = e => {
    e.preventDefault(); page.classList.remove('over');
    const f = e.dataTransfer.files[0];
    if (!f) return;
    if (f.type !== 'image/png') return note('Ese archivo no es un PNG');
    const dt = new DataTransfer(); dt.items.add(f);
    $('file').files = dt.files; $('file').onchange();
  };

  // Miniatura de cuerpo entero (frente, con capa exterior)
  function body(skin) {
    const c = el('canvas', 'body'), img = new Image(); c.width = 16; c.height = 32;
    img.onload = () => {
      const g = c.getContext('2d'), old = img.height === 32, a = skin.variant === 'slim' ? 3 : 4;
      const part = (u, v, w, h, x, y) => g.drawImage(img, u, v, w, h, x, y, w, h);
      part(8, 8, 8, 8, 4, 0); part(20, 20, 8, 12, 4, 8); part(44, 20, a, 12, 4 - a, 8);
      part(old ? 44 : 36, old ? 20 : 52, a, 12, 12, 8); part(4, 20, 4, 12, 4, 20); part(old ? 4 : 20, old ? 20 : 52, 4, 12, 8, 20);
      part(40, 8, 8, 8, 4, 0);
      if (!old) { part(20, 36, 8, 12, 4, 8); part(44, 36, a, 12, 4 - a, 8); part(52, 52, a, 12, 12, 8); part(4, 36, 4, 12, 4, 20); part(4, 52, 4, 12, 8, 20); }
    };
    img.src = skin.data;
    return c;
  }

  const same = (a, b) => a && b && a.data === b.data && a.id === b.id;
  const skinOf = new WeakMap();
  const mark = () => {
    for (const b of $('skins').children) b.classList.toggle('on', same(skinOf.get(b), selected));
  };
  // Cada tarjeta nueva: se le pregunta a su propio onclick qué skin tiene, sin pedir nada de nuevo a Mojang
  new MutationObserver(() => {
    const real = preview;
    for (const b of $('skins').children) {
      if (skinOf.has(b) || !b.onclick) continue;
      let skin;
      preview = k => { skin = k; };
      b.onclick();
      preview = real;
      if (!skin) continue;
      skinOf.set(b, skin); b.dataset.variant = skin.variant; b.append(body(skin));
      b.insertBefore(b.lastChild, b.firstChild);
    }
    mark(); filter();
  }).observe($('skins'), { childList: true });

  // Después de cada vista previa, actualiza nombre, botones y selección
  const original = preview;
  preview = async skin => {
    await original(skin);
    title.textContent = skin?.name ?? 'Sin skin';
    sub.textContent = !skin ? '' : $('variant').value === 'slim' ? 'Delgado' : 'Clásico';
    $('apply').textContent = 'Usar esta skin';
    groups.forEach(paint => paint()); mark();
  };
})();
