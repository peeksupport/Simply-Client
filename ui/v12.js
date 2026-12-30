// Barra superior como la referencia: cuadrícula, pestañas, título, cuenta, ajustes y controles
(() => {
  const header = document.querySelector('header');
  const icon = d => `<svg viewBox="0 0 16 16"><path d="${d}"/></svg>`;
  function make(id, title, d) {
    const b = el('button', 'ico'); b.id = id; b.title = title; b.innerHTML = icon(d);
    return b;
  }
  const launch = make('launch', 'Menú', 'M2.5 2.5h4v4h-4zM9.5 2.5h4v4h-4zM2.5 9.5h4v4h-4zM9.5 9.5h4v4h-4z');
  header.prepend(launch);
  launch.onclick = e => { e.stopPropagation(); document.body.classList.toggle('menu'); };
  document.addEventListener('click', () => document.body.classList.remove('menu'));

  const where = el('b'); where.id = 'where'; header.append(where);
  const base = go;
  go = view => {
    base(view);
    where.textContent = document.querySelector(`#side [data-go="${view}"]`)?.title ?? 'Configuración';
  };

  const label = el('span');
  $('acc').append($('head'), label);
  const name = () => { label.textContent = user || 'Iniciar sesión'; };
  new MutationObserver(name).observe($('popname'), { childList: true });
  name();

  const settings = make('settings', 'Configuración', 'M8 5.8a2.2 2.2 0 1 0 0 4.4 2.2 2.2 0 0 0 0-4.4zM6.9 1.8h2.2l.4 1.700 1.500-.9 1.500 1.500-.9 1.500 1.700.4v2.2l-1.700.4.9 1.500-1.500 1.500-1.500-.9-.4 1.700H6.900l-.4-1.700-1.500.9-1.500-1.500.9-1.500L2.700 9.100V6.900l1.700-.4-.9-1.500L5 3.500l1.500.9z');
  settings.onclick = () => go('opts');
  const controls = el('div', 'controls'), buttons = [...header.querySelectorAll('.win')];
  header.insertBefore(settings, buttons[0]);
  settings.after(controls);
  controls.append(...buttons);
  const shapes = { minimize: 'M0 5h10', toggleMaximize: 'M.5.5h9v9h-9z', close: 'M0 0l10 10M10 0L0 10' };
  const draw10 = (b, d) => { b.innerHTML = `<svg viewBox="0 0 10 10"><path d="${d}"/></svg>`; };
  buttons.forEach(b => draw10(b, shapes[b.dataset.win]));
  const restore = async () => draw10(buttons[1], await win.isMaximized() ? 'M.5 2.5h7v7h-7zM2.500 2.500v-2h7v7h-2' : shapes.toggleMaximize);
  window.addEventListener('resize', () => restore().catch(console.warn));
  restore().catch(console.warn);
  go(document.body.dataset.view || 'home');
})();
