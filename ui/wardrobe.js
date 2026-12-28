let selected = null, angle = -25, zoom = 1, capes = [];
const S = 8;
const note = e => { $('werr').textContent = e ? String(e) : ''; };

async function preview(skin) {
  selected = skin;
  const model = $('model'); model.replaceChildren();
  $('apply').disabled = !skin;
  if (!skin) return;
  $('variant').value = skin.variant;
  const img = new Image(); img.src = skin.data; await img.decode();
  const old = img.height === 32, aw = $('variant').value === 'slim' ? 3 : 4;
  // [ancho, alto, fondo, x, y, uv, uv de la capa exterior]
  const parts = [[8,8,8,0,-12,[0,0],[32,0]], [8,12,4,0,-2,[16,16],[16,32]],
    [aw,12,4,-4-aw/2,-2,[40,16],[40,32]], [aw,12,4,4+aw/2,-2,old?[40,16]:[32,48],[48,48]],
    [4,12,4,-2,10,[0,16],[0,32]], [4,12,4,2,10,old?[0,16]:[16,48],[0,48]]];
  const cape = capes.find(c => c.id === $('capes').value);
  if (cape?.data) {
    const cimg = new Image(); cimg.src = cape.data; await cimg.decode();
    const c = document.createElement('canvas'); c.width = 10; c.height = 16;
    c.getContext('2d').drawImage(cimg, 1, 1, 10, 16, 0, 0, 10, 16);
    c.style.cssText = `width:${10*S}px;height:${16*S}px;left:${-5*S}px;top:${-8*S}px;transform:rotateY(180deg) translateZ(${3*S}px)`;
    model.append(c);
  }
  parts.forEach(([w,h,d,x,y,base,over], i) => [base, over].forEach((uv, layer) => {
    if (layer && (!$('outer').checked || old && i)) return;
    const box = document.createElement('div');
    box.style.transform = `translate3d(${x*S}px,${y*S}px,0) scale3d(${layer?1.1:1},${layer?1.06:1},${layer?1.1:1})`;
    if (i > 1 && $('pose').value !== 'idle') {
      box.style.animationDuration = $('pose').value === 'run' ? '.45s' : '1.2s';
      box.className = 'swing';
      const vars = { x: `${x*S}px`, y: `${(y-h/2)*S}px`, h: `${h/2*S}px`, a: `${(i === 2 || i === 5 ? 1 : -1)*25}deg`, s: layer ? 1.1 : 1 };
      for (const [k, val] of Object.entries(vars)) box.style.setProperty('--' + k, val);
    }
    const [u,v] = uv;
    [[u+d,v+d,w,h,'',d], [u+2*d+w,v+d,w,h,'rotateY(180deg)',d], [u,v+d,d,h,'rotateY(-90deg)',w],
     [u+d+w,v+d,d,h,'rotateY(90deg)',w], [u+d,v,w,d,'rotateX(90deg)',h], [u+d+w,v,w,d,'rotateX(-90deg)',h]]
    .forEach(([sx,sy,fw,fh,rot,depth]) => {
      const c = document.createElement('canvas'); c.width = fw; c.height = fh;
      c.getContext('2d').drawImage(img, sx, sy, fw, fh, 0, 0, fw, fh);
      c.style.cssText = `width:${fw*S}px;height:${fh*S}px;left:${-fw*S/2}px;top:${-fh*S/2}px;transform:${rot} translateZ(${depth*S/2}px)`;
      box.append(c);
    });
    model.append(box);
  }));
  turn();
}
let pitch = -8;
const turn = () => { $('model').style.transform = `scale(${zoom}) rotateX(${pitch}deg) rotateY(${angle}deg)`; };
$('stage').onwheel = e => { e.preventDefault(); zoom = Math.min(1.5, Math.max(.6, zoom - e.deltaY / 1000)); turn(); };
(function spin() {
  if ($('wardrobe').open && $('spin').checked && !document.body.classList.contains('still')) { angle += .4; turn(); }
  requestAnimationFrame(spin);
})();
$('stage').onpointerdown = e => $('stage').setPointerCapture(e.pointerId);
$('stage').onpointermove = e => { if (e.buttons) { angle += e.movementX; pitch = Math.max(-40, Math.min(30, pitch - e.movementY / 2)); turn(); } };
$('variant').onchange = () => selected && preview({ ...selected, variant: $('variant').value });

const favorites = () => { try { return JSON.parse(localStorage.getItem('favs')) || []; } catch { return []; } };
async function load() {
  note(''); $('skins').textContent = 'Cargando…';
  try {
    const w = await invoke('wardrobe');
    const list = [...(w.current ? [w.current] : []), ...w.library];
    capes = w.capes;
    const favs = favorites();
    list.sort((a, b) => favs.includes(b.id) - favs.includes(a.id));
    $('skins').replaceChildren(...list.map(k => {
      const b = button(k.name, false, () => { [...$('skins').children].forEach(x => x.classList.toggle('on', x === b)); preview(k); }), face = document.createElement('canvas'), img = new Image();
      face.width = face.height = 8;
      img.onload = () => { const g = face.getContext('2d'); g.drawImage(img, 8, 8, 8, 8, 0, 0, 8, 8); g.drawImage(img, 40, 8, 8, 8, 0, 0, 8, 8); };
      img.src = k.data; b.prepend(face);
      b.ondblclick = () => { preview(k); $('apply').click(); };
      if (k.id) {
        const star = document.createElement('i');
        star.className = favs.includes(k.id) ? 'star on' : 'star'; star.textContent = '★'; star.title = 'Favorita';
        star.onclick = e => {
          e.stopPropagation();
          const f = favorites();
          try { localStorage.setItem('favs', JSON.stringify(f.includes(k.id) ? f.filter(x => x !== k.id) : [...f, k.id])); } catch {}
          load();
        };
        b.append(star);
      } b.classList.toggle('inuse', k === w.current);
      return b;
    }));
    if (!list.length) $('skins').textContent = 'Agregá tu primera skin.';
    $('capes').replaceChildren(new Option('Sin capa', ''), ...w.capes.map(c => new Option(c.name, c.id, c.active, c.active)));
    preview(selected ?? list[0] ?? null);
    note(w.error);
  } catch (e) { note(e); }
}
const act = async (command, args) => {
  note('');
  try { await invoke(command, args); await load(); return true; } catch (e) { note(e); return false; }
};
$('wear').onclick = () => { $('wardrobe').showModal(); load(); };
$('file').onchange = () => {
  const f = $('file').files[0]; if (!f) return;
  const r = new FileReader();
  r.onload = () => act('skin_add', { name: f.name.replace(/\.png$/i, ''), variant: $('variant').value, dataUrl: r.result });
  r.readAsDataURL(f); $('file').value = '';
};
$('copy').onclick = () => act('skin_from_player', { name: $('player').value.trim() });
$('apply').onclick = async () => {
  $('apply').textContent = 'Aplicando…';
  const ok = await act('skin_apply', { variant: $('variant').value, dataUrl: selected.data });
  $('apply').textContent = ok ? 'Skin aplicada' : 'Usar esta skin';
  if (ok) { setHead(selected.data); notify('Skin cambiada'); }
};
$('forget').onclick = async () => {
  if (selected?.id && await act('skin_delete', { id: selected.id })) { selected = null; load(); }
};
$('capes').onchange = async () => { await act('cape', { id: $('capes').value || null }); };
$('pose').onchange = $('outer').onchange = () => preview(selected);
$('scolor').oninput = () => $('stage').style.setProperty('--blue', $('scolor').value);
$('reset-skin').onclick = async () => { if (await act('skin_reset')) { selected = null; await load(); refreshHead(); } };
$('rename').onclick = async () => {
  const name = $('player').value.trim();
  if (!selected?.id || !name) return note('Elegí una skin guardada y escribí el nombre nuevo en el campo de texto');
  if (await act('skin_rename', { id: selected.id, name })) selected = { ...selected, name };
};
