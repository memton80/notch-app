/* Rendu des activités de la pastille. Le balisage est le même pour tous les styles :
   l'apparence vient entièrement des feuilles de style (css/). Aucun style en ligne. */
{
  const ic = body => `<svg class="ic" viewBox="0 0 20 20" aria-hidden="true">${body}</svg>`;

  const I = {
    play: ic('<path class="f" d="M6.5 4.3v11.4c0 .5.5.8.9.5l8.4-5.7a.6.6 0 0 0 0-1L7.4 3.8c-.4-.3-.9 0-.9.5z"/>'),
    pause: ic('<rect class="f" x="5" y="4" width="3.4" height="12" rx="1"/><rect class="f" x="11.6" y="4" width="3.4" height="12" rx="1"/>'),
    prev: ic('<path d="M5 4.5v11"/><path class="f" d="M15.5 4.9v10.2c0 .4-.5.7-.8.4L7.6 10.4a.5.5 0 0 1 0-.8l7.1-5.1c.3-.3.8 0 .8.4z"/>'),
    next: ic('<path d="M15 4.5v11"/><path class="f" d="M4.5 4.9v10.2c0 .4.5.7.8.4l7.1-5.1a.5.5 0 0 0 0-.8L5.3 4.5c-.3-.3-.8 0-.8.4z"/>'),
    spk: ic('<path d="M3.5 7.8h2.8L10 4.6v10.8l-3.7-3.2H3.5z"/><path d="M13.2 7.6a3.4 3.4 0 0 1 0 4.8M15.4 5.4a6.6 6.6 0 0 1 0 9.2"/>'),
    batt: ic('<rect x="2.5" y="6.5" width="13" height="7" rx="1.8"/><path d="M17.5 9v2"/><rect class="f" x="4" y="8" width="8.2" height="4" rx=".6"/>'),
    msg: ic('<path d="M4.2 4.5h11.6c.9 0 1.7.8 1.7 1.7v6.6c0 .9-.8 1.7-1.7 1.7H9.6L6 17.3v-2.8H4.2c-.9 0-1.7-.8-1.7-1.7V6.2c0-.9.8-1.7 1.7-1.7z"/>')
  };

  const cover = '<span class="cov"><svg viewBox="0 0 40 40" aria-hidden="true"><rect class="cv-bg" width="40" height="40"/><circle class="cv-sun" cx="20" cy="18" r="9"/><rect class="cv-b1" y="25" width="40" height="4"/><rect class="cv-b2" y="29" width="40" height="11"/></svg></span>';

  const eq = '<span class="eq" aria-hidden="true"><i></i><i></i><i></i><i></i></span>';

  const fmt = s => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;

  const dash = (left, total) => `${(left / total * 100).toFixed(1)} 100`;

  const ring = (left, total) => `<svg class="ring" viewBox="0 0 20 20" aria-hidden="true"><circle class="rg-t" cx="10" cy="10" r="8" pathLength="100"/><circle class="rg-v" cx="10" cy="10" r="8" pathLength="100" transform="rotate(-90 10 10)" stroke-dasharray="${dash(left, total)}"/></svg>`;

  const meter = (v, n = 16) => {
    const on = Math.round(v / 100 * n);
    return `<span class="meter" aria-hidden="true">${Array.from({ length: n }, (_, i) => i < on ? '<i class="on"></i>' : '<i></i>').join('')}</span>`;
  };

  /* Données d'exemple : un morceau, un message, un minuteur. */
  const sample = () => ({
    clock: '10:42',
    batt: 82,
    playing: true,
    track: { title: 'Marée basse', artist: 'Les Ondes Courtes', pos: 82, dur: 227 },
    msg: { from: 'Camille', text: 'Je passe vers 18 h, tu es là ?', when: 'maintenant' },
    vol: 62,
    timer: { label: 'Pâtes', left: 272, total: 540 }
  });

  const views = {
    repos: d => `<div class="c c-repos"><span class="clock">${d.clock}</span><span class="batt">${I.batt}<span>${d.batt} %</span></span></div>`,

    musique: d => `<div class="c c-mus">${cover}<span class="mus-t">${d.track.title}</span>${eq}</div>`,

    lecteur: d => `<div class="c c-lec">${cover}<span class="meta"><b class="ttl">${d.track.title}</b><span class="art">${d.track.artist}</span></span>${eq}<span class="prog"><span class="t0">${fmt(d.track.pos)}</span><progress max="${d.track.dur}" value="${d.track.pos}" aria-label="Position dans le morceau"></progress><span class="t1">-${fmt(d.track.dur - d.track.pos)}</span></span><span class="ctl"><button type="button" data-a="prev" aria-label="Morceau précédent">${I.prev}</button><button type="button" class="play" data-a="play" aria-label="${d.playing ? 'Pause' : 'Lecture'}">${d.playing ? I.pause : I.play}</button><button type="button" data-a="next" aria-label="Morceau suivant">${I.next}</button></span></div>`,

    notif: d => `<div class="c c-not"><span class="app">${I.msg}</span><span class="nt"><span class="nh"><b>${d.msg.from}</b><span class="when">${d.msg.when}</span></span><span class="msg">${d.msg.text}</span></span></div>`,

    volume: d => `<div class="c c-vol">${I.spk}${meter(d.vol)}<span class="val">${d.vol}</span></div>`,

    minuteur: d => `<div class="c c-min">${ring(d.timer.left, d.timer.total)}<span class="lbl">${d.timer.label}</span><span class="tm">${fmt(d.timer.left)}</span></div>`
  };

  const wall = '<svg viewBox="0 0 1200 320" preserveAspectRatio="xMidYMax slice" aria-hidden="true"><rect class="k" width="1200" height="320"/><circle class="o" cx="930" cy="92" r="24"/><path class="f" d="M0 200C150 160 300 182 450 170S750 128 900 160S1100 182 1200 150V320H0Z"/><path class="m" d="M0 244C200 204 350 236 520 220S820 184 1000 214S1150 230 1200 214V320H0Z"/><path class="n" d="M0 290C180 262 380 284 600 268S950 252 1200 274V320H0Z"/></svg>';

  window.Island = { render: (state, d) => views[state](d), sample, fmt, dash, I, wall };
}
