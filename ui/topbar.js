let notes = [];
const stored = k => { try { return localStorage.getItem(k); } catch { return null; } };
const keep = (k, v) => { try { v ? localStorage.setItem(k, v) : localStorage.removeItem(k); } catch {} };

async function drawHead(data) {
  const all = [$('head'), $('phead')].map(c => c.getContext('2d'));
  all.forEach(g => g.clearRect(0, 0, 8, 8));
  $('wear').classList.toggle('empty', !data);
  if (!data) return;
  const img = new Image(); img.src = data; await img.decode();
  all.forEach(g => { g.drawImage(img, 8, 8, 8, 8, 0, 0, 8, 8); g.drawImage(img, 40, 8, 8, 8, 0, 0, 8, 8); });
}
function setHead(data) { keep('head', data); drawHead(data).catch(console.warn); }
async function refreshHead() {
  if (!user) return setHead(null);
  try { setHead(await invoke('current_skin')); } catch (e) { console.warn(e); }
}

function notify(text) {
  if (notes.some(n => n.text === text)) return;
  notes = [{ text, at: new Date() }, ...notes].slice(0, 20);
  $('dot').hidden = false;
  renderNotes();
}
function renderNotes() {
  $('notes').replaceChildren(...notes.map(n => {
    const p = document.createElement('p'), t = document.createElement('small');
    p.textContent = n.text;
    t.textContent = n.at.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    p.append(t);
    return p;
  }));
  if (!notes.length) $('notes').textContent = 'No tenés notificaciones.';
}
function toggle(id) {
  for (const x of ['userpop', 'bellpop']) $(x).hidden = x !== id || !$(x).hidden;
}
$('acc').onclick = e => { e.stopPropagation(); toggle('userpop'); };
$('bell').onclick = e => { e.stopPropagation(); toggle('bellpop'); $('dot').hidden = true; };
for (const id of ['userpop', 'bellpop']) $(id).onclick = e => e.stopPropagation();
document.addEventListener('click', () => toggle(null));
$('clear').onclick = () => { notes = []; renderNotes(); };
renderNotes();
drawHead(stored('head')).catch(console.warn);
setInterval(refreshHead, 600000);
