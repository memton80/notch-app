/* Page de propositions : planches statiques, aperçu en direct, commandes. */
{
  const STATES = [
    ['repos', 'Repos'],
    ['musique', 'Musique, réduite'],
    ['lecteur', 'Lecteur ouvert'],
    ['notif', 'Notification'],
    ['volume', 'Volume'],
    ['minuteur', 'Minuteur']
  ];
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const root = document.documentElement;
  const live = document.getElementById('live');
  const D = Island.sample();
  const S = { style: 'obs', state: 'musique' };

  /* Fonds d'écran */
  for (const w of document.querySelectorAll('.wp')) w.innerHTML = Island.wall;

  /* Planches : les six états de chaque style, figés */
  const still = Island.sample();
  for (const b of document.querySelectorAll('.board')) {
    const s = b.dataset.style;
    b.innerHTML = STATES.map(([k, label]) =>
      `<figure class="cell"><div class="mini"><div class="wp">${Island.wall}</div><div class="slot"><div class="isl s-${s}" data-state="${k}" inert>${Island.render(k, still)}</div></div></div><figcaption>${label}</figcaption></figure>`
    ).join('');
  }

  /* Aperçu en direct */
  const morph = () => {
    live.classList.remove('morph');
    void live.offsetWidth;
    live.classList.add('morph');
  };
  const press = (id, v) => {
    for (const b of document.querySelectorAll(`#${id} button`)) b.setAttribute('aria-pressed', String(b.dataset.v === v));
  };
  const draw = () => {
    live.className = `isl s-${S.style}${D.playing ? '' : ' paused'}`;
    live.dataset.state = S.state;
    live.innerHTML = Island.render(S.state, D);
    morph();
  };
  const go = state => { S.state = state; press('pick-state', state); draw(); };
  const setStyle = style => { S.style = style; press('pick-style', style); draw(); };

  const tickView = () => {
    const q = sel => live.querySelector(sel);
    if (S.state === 'lecteur') {
      q('.t0').textContent = Island.fmt(D.track.pos);
      q('.t1').textContent = `-${Island.fmt(D.track.dur - D.track.pos)}`;
      q('progress').value = D.track.pos;
    }
    if (S.state === 'minuteur') {
      q('.tm').textContent = Island.fmt(D.timer.left);
      q('.rg-v').setAttribute('stroke-dasharray', Island.dash(D.timer.left, D.timer.total));
    }
  };
  const timer = setInterval(() => {
    if (D.playing) D.track.pos = D.track.pos >= D.track.dur ? 0 : D.track.pos + 1;
    D.timer.left = D.timer.left <= 0 ? D.timer.total : D.timer.left - 1;
    tickView();
  }, 1000);

  const act = a => {
    if (a === 'play') {
      D.playing = !D.playing;
      live.classList.toggle('paused', !D.playing);
      const b = live.querySelector('.play');
      b.innerHTML = D.playing ? Island.I.pause : Island.I.play;
      b.setAttribute('aria-label', D.playing ? 'Pause' : 'Lecture');
    } else {
      D.track.pos = 0;
      tickView();
    }
  };

  live.addEventListener('click', e => {
    const b = e.target.closest('button[data-a]');
    if (b) { act(b.dataset.a); return; }
    if (S.state === 'musique') go('lecteur');
    else if (S.state === 'lecteur') go('musique');
  });

  document.getElementById('pick-style').addEventListener('click', e => {
    const b = e.target.closest('button');
    if (b) setStyle(b.dataset.v);
  });
  document.getElementById('pick-state').addEventListener('click', e => {
    const b = e.target.closest('button');
    if (b) go(b.dataset.v);
  });
  document.getElementById('pick-wall').addEventListener('click', e => {
    const b = e.target.closest('button');
    if (!b) return;
    root.dataset.wall = b.dataset.v;
    press('pick-wall', b.dataset.v);
  });
  for (const b of document.querySelectorAll('.try')) {
    b.addEventListener('click', () => {
      setStyle(b.dataset.style);
      document.getElementById('demo').scrollIntoView({ behavior: reduced.matches ? 'auto' : 'smooth', block: 'start' });
    });
  }

  /* Tableau : libellés pour l'affichage empilé sur téléphone */
  for (const t of document.querySelectorAll('table.stack')) {
    const heads = [...t.tHead.rows[0].cells].map(c => c.textContent);
    for (const r of t.tBodies[0].rows) [...r.cells].forEach((c, i) => { c.dataset.l = heads[i] || ''; });
  }

  draw();
  live.classList.remove('morph');
  window.addEventListener('pagehide', () => clearInterval(timer));
}
