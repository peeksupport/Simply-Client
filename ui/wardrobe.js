let selected = null, angle = -25;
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
  parts.forEach(([w,h,d,x,y,base,over], i) => [base, over].forEach((uv, layer) => {
    if (layer && old && i) return;
    const box = document.createElement('div');
    box.style.transform = `translate3d(${x*S}px,${y*S}px,0) scale3d(${layer?1.1:1},${layer?1.06:1},${layer?1.1:1})`;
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
const turn = () => { $('model').style.transform = `rotateX(-8deg) rotateY(${angle}deg)`; };
$('stage').onpointerdown = e => $('stage').setPointerCapture(e.pointerId);
$('stage').onpointermove = e => { if (e.buttons) { angle += e.movementX; turn(); } };
$('variant').onchange = () => selected && preview({ ...selected, variant: $('variant').value });

async function load() {
  note(''); $('skins').textContent = 'Cargando…';
  try {
    const w = await invoke('wardrobe');
    const list = [...(w.current ? [w.current] : []), ...w.library];
    $('skins').replaceChildren(...list.map(k => button(k.name, false, () => preview(k))));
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
};
$('forget').onclick = async () => {
  if (selected?.id && await act('skin_delete', { id: selected.id })) { selected = null; load(); }
};
$('capes').onchange = () => act('cape', { id: $('capes').value || null });
