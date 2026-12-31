import './style.css';
import { Engine, type Config } from './engine';
import { css, flag, Renderer } from './render';
import * as ui from './panels';
import { num, SEASONS, year, YEAR, event as describe } from './text';

const $ = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector<T>(s)!;
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const veil = (text: string | null, thin = false) => { $('#veil').hidden = text === null; $('#veil').classList.toggle('thin', thin); if (text) $('#veil-text').textContent = text; };

const SPEEDS = [['1×', 8], ['4×', 32], ['16×', 128], ['Maks.', Infinity]] as const;
const state = {
  playing: true, speed: 1, acc: 0, follow: false,
  pick: null as null | { kind: 'person' | 'town' | 'nation'; id: number },
  tab: null as null | 'chronicle' | 'world' | 'new', chain: null as number | null, all: false,
  world: null as any, events: [] as any[], history: { tick: [], people: [] } as any,
  seek: null as number | null, snaps: [] as { tick: number; data: Uint8Array }[], cfg: {} as Partial<Config>,
};
export type State = typeof state;

let engine: Engine, view: Renderer;

// ---------- world lifecycle ----------
function begin(cfg: Partial<Config>) {
  engine.create(cfg);
  state.cfg = cfg;
  opened();
  state.playing = true;
  // Start over the busiest corner of the map, close enough to see people.
  const s = state.world.settlements;
  if (s.length) { const c = s.map((a: any) => [s.reduce((n: number, b: any) => n + 1 / (6 + Math.hypot(a.x - b.x, a.y - b.y)), 0), a]).sort((a: any, b: any) => b[0] - a[0])[0][1]; look(c.x, c.y, innerWidth < 760 ? 15 : 20); }
}
function opened() {
  state.world = engine.json('world');
  Object.assign(state, { events: [], history: { tick: [], people: [] }, snaps: [], pick: null, chain: null, follow: false, seek: null, acc: 0 });
  view.setTiles(engine, state.world.w, state.world.h);
  snapshot();
  refresh(true);
}
/** Snapshots let the timeline jump back; the gaps widen as history grows. */
function snapshot() {
  const last = state.snaps.at(-1);
  if (last && last.tick >= engine.tick) return;
  state.snaps.push({ tick: engine.tick, data: engine.save() });
  if (state.snaps.length > 24) state.snaps = state.snaps.filter((_, i, a) => i === 0 || i === a.length - 1 || i % 2 === 0);
}
const gap = () => Math.max(YEAR * 2, (state.snaps.at(-1)!.tick / 14) | 0);
function jump(tick: number) {
  tick = Math.max(0, Math.min(tick, known()));
  const s = state.snaps.filter(s => s.tick <= tick).at(-1)!;
  if (engine.tick > tick || s.tick > engine.tick) engine.load(s.data);
  state.seek = tick;
  state.chain = null;
}
const known = () => Math.max(state.history.tick.at(-1) ?? 0, engine.tick);

function look(x: number, y: number, scale?: number) { view.cam.x = x; view.cam.y = y; if (scale) view.cam.scale = scale; clampCam(); }
function clampCam() {
  const c = view.cam, fit = Math.min(innerWidth / view.w, innerHeight / view.h);
  c.scale = Math.min(72, Math.max(fit * 0.7, c.scale));
  c.x = Math.min(view.w, Math.max(0, c.x));
  c.y = Math.min(view.h, Math.max(0, c.y));
}

// ---------- data refresh ----------
let lastTiles = 0, lastData = 0;
function refresh(force = false) {
  const now = performance.now();
  if (force || now - lastTiles > 500) { view.setTiles(engine, view.w, view.h); lastTiles = now; }
  if (!force && now - lastData < 250) return;
  lastData = now;
  state.world = engine.json('world');
  const next = state.events.length ? state.events.at(-1).id + 1 : 0;
  if (state.world.last_event > next) state.events.push(...engine.json('events', next, 5000));
  const h = engine.json('history');
  if (!state.history.tick.length || (h.tick.at(-1) ?? 0) >= state.history.tick.at(-1)) state.history = h;
  if (state.pick?.kind === 'person' && !engine.json('agent', state.pick.id)) state.follow = false;
  header();
  labels(true); legend();
  panels();
  river();
}
function header() {
  const w = state.world;
  $('#year').textContent = `Rok ${year(w.tick)}`;
  $('#season').textContent = SEASONS[w.season];
  $('#stats').innerHTML = [['Ludzie', num(w.people)], ['Osady', w.settlements.length], ['Narody', w.nations.length], ['Wojny', w.wars.length, 'opt']].map(([a, b, c]) => `<div class="${c ?? ''}"><dt>${a}</dt><dd>${b}</dd></div>`).join('');
}
function panels() {
  const past = state.events.filter(e => e.id < state.world.last_event);
  const p = $('#panel'), i = $('#inspect');
  p.hidden = !state.tab;
  i.hidden = !state.pick;
  if (state.tab === 'chronicle') ui.set(p, state.chain !== null ? ui.chain(engine.json('chain', state.chain), state) : ui.chronicle(past, state));
  if (state.tab === 'world') { ui.set(p, ui.world(state.world, state.history)); ui.charts(p, state.history, engine.tick); }
  if (state.tab === 'new' && !p.querySelector('form')) ui.set(p, ui.form(state.cfg, !!saved));
  if (state.pick) {
    const d = engine.json(state.pick.kind === 'person' ? 'agent' : state.pick.kind === 'town' ? 'settlement' : 'nation', state.pick.id);
    ui.set(i, state.pick.kind === 'person' ? ui.person(d, state.follow) : state.pick.kind === 'town' ? ui.town(d, past) : ui.nation(d, past));
    if (state.pick.kind === 'town' && d) ui.spark(i.querySelector('canvas'), d.history);
  }
  document.querySelectorAll<HTMLElement>('#tabs button').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.tab === state.tab)));
}

// ---------- labels over the map ----------
const pool = new Map<string, HTMLElement>();
let spots: { key: string; x: number; y: number; dy: number }[] = [];
function labels(rebuild = false) {
  if (rebuild) {
    const px = view.cam.scale, box = $('#labels'), keep = new Set<string>();
    spots = [];
    const add = (key: string, cls: string, html: string, x: number, y: number, dy: number, color = '') => {
      let el = pool.get(key);
      if (!el) { el = document.createElement('div'); pool.set(key, el); box.append(el); }
      if (el.dataset.h !== html + cls + color) { el.className = cls; el.innerHTML = html; el.style.color = color; el.dataset.h = html + cls + color; }
      keep.add(key);
      spots.push({ key, x, y, dy });
    };
    for (const s of state.world.settlements) {
      if (px < 5 && !s.capital) continue;
      if (px < 9 && s.n < 25 && !s.capital) continue;
      add('s' + s.id, s.capital ? 'capital' : '', `${s.name}${s.famine ? ' <small>głód</small>' : s.plague ? ' <small>zaraza</small>' : ''}`, s.x + 1, s.y + 2, 8);
    }
    if (view.layer === 2 && px < 14) for (const n of state.world.nations) {
      const t = state.world.settlements.filter((s: any) => s.nation === n.id);
      if (t.length > 1) add('n' + n.id, 'realm', n.name, t.reduce((a: number, s: any) => a + s.x, 0) / t.length, t.reduce((a: number, s: any) => a + s.y, 0) / t.length, -20, '#fff');
    }
    for (const [k, el] of pool) if (!keep.has(k)) { el.remove(); pool.delete(k); }
  }
  for (const s of spots) {
    const p = view.toScreen(s.x, s.y);
    pool.get(s.key)!.style.transform = `translate(${p.x.toFixed(1)}px,${(p.y + s.dy).toFixed(1)}px) translateX(-50%)`;
  }
}

// ---------- the river of time ----------
function river() {
  const box = $('#river'), c = box.querySelector('canvas')!, d = Math.min(devicePixelRatio || 1, 2), w = box.clientWidth, h = box.clientHeight;
  c.width = w * d; c.height = h * d;
  const g = c.getContext('2d')!;
  g.scale(d, d);
  const T = state.history, end = Math.max(known(), YEAR), top = Math.max(50, ...T.people) * 1.12, X = (t: number) => t / end * w, Y = (v: number) => h - 14 - v / top * (h - 34);
  const band = (from: number, to: number, fill: string) => {
    g.save(); g.beginPath(); g.rect(from, 0, to - from, h); g.clip();
    g.beginPath(); g.moveTo(0, h);
    g.lineTo(0, Y(T.people[0] ?? 0));
    T.tick.forEach((t: number, i: number) => g.lineTo(X(t), Y(T.people[i])));
    g.lineTo(X(T.tick.at(-1) ?? 0), h); g.fillStyle = fill; g.fill(); g.restore();
  };
  const now = X(engine.tick);
  band(0, now, '#6fc593'); band(now, w, '#55405a');
  const step = [1, 2, 5, 10, 20, 50, 100, 200, 500].find(s => w * s * YEAR / end > 64) ?? 1000;
  g.font = '500 14px "Alegreya Sans", sans-serif';
  for (let y = step; y * YEAR < end; y += step) { g.fillStyle = '#f8f1f633'; g.fillRect(X(y * YEAR), 0, 1, h); g.fillStyle = '#e8dbe8'; if (X(y * YEAR) < w - 34) g.fillText(String(y), X(y * YEAR) + 4, 15); }
  const big = ui.matters(state.events);
  for (const e of state.events) {
    const tone = describe(e).tone;
    if (e.what === 'WarDeclared' || e.what === 'NationFell') { g.fillStyle = '#ff8674'; g.fillRect(X(e.tick) - 1, h - 12, 2, 12); }
    else if (e.what === 'NationFounded') { g.fillStyle = '#ffe08a'; g.fillRect(X(e.tick) - 1, h - 12, 2, 12); }
    else if (tone === 'bad' && big(e)) { g.fillStyle = '#d9a6ff'; g.fillRect(X(e.tick) - 0.5, h - 6, 1, 6); }
  }
  g.fillStyle = '#fff'; g.fillRect(Math.min(w - 2, now - 1), 0, 2, h);
  box.setAttribute('aria-valuemax', String(year(end))); box.setAttribute('aria-valuenow', String(year(engine.tick))); box.setAttribute('aria-valuetext', `Rok ${year(engine.tick)}`);
}
{
  const box = $('#river'), tip = $('#tip');
  const tickAt = (e: PointerEvent) => { const r = box.getBoundingClientRect(); return Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * Math.max(known(), YEAR); };
  box.addEventListener('pointermove', e => { const r = box.getBoundingClientRect(), t = tickAt(e); tip.hidden = false; tip.textContent = `Rok ${year(t)}`; tip.style.left = Math.max(36, Math.min(r.width - 36, e.clientX - r.left)) + 'px'; });
  box.addEventListener('pointerleave', () => { tip.hidden = true; });
  box.addEventListener('click', e => jump(Math.round(tickAt(e as PointerEvent))));
  box.addEventListener('keydown', e => { const d = { ArrowLeft: -YEAR, ArrowRight: YEAR, PageDown: -YEAR * 10, PageUp: YEAR * 10 }[e.key]; if (d) { e.preventDefault(); e.stopPropagation(); jump(engine.tick + d); } });
}

// ---------- main loop ----------
let before = 0, spin = 0, drawn = -1000;
function frame(now: number) {
  requestAnimationFrame(frame);
  const dt = Math.min(0.1, (now - before) / 1000);
  before = now;
  const started = performance.now();
  let blend = 1;
  const advance = (n: number) => { engine.step(n); if (engine.tick - state.snaps.at(-1)!.tick >= gap()) snapshot(); };
  if (state.seek !== null) {
    while (engine.tick < state.seek && performance.now() - started < 45) advance(Math.min(10, state.seek - engine.tick));
    if (engine.tick >= state.seek) { state.seek = null; veil(null); refresh(true); } else {
      veil(`Odtwarzam historię: rok ${year(engine.tick)}`, true);
      // While catching up, the map only needs a glimpse now and then.
      if (now - drawn < 400) return;
    }
    drawn = now;
  } else if (state.playing) {
    const rate = SPEEDS[state.speed][1];
    if (rate === Infinity) while (performance.now() - started < 13) advance(4);
    else {
      state.acc += dt * rate;
      while (state.acc >= 1 && performance.now() - started < 13) { advance(1); state.acc--; }
      if (state.acc > 3) state.acc = 0;
      blend = rate < 60 ? Math.min(1, state.acc) : 1;
    }
  } else blend = Math.min(1, state.acc);
  refresh();
  if (!calm.matches) spin = now / 1000;
  const slot = state.pick?.kind === 'person' ? state.pick.id & 0xfffff : null;
  if (state.follow && state.pick?.kind === 'person' && followed) { view.cam.x += (followed[0] - view.cam.x) * 0.12; view.cam.y += (followed[1] - view.cam.y) * 0.12; }
  const ring = view.draw(engine, blend, spin, (engine.tick % YEAR) / YEAR, slot);
  if (state.pick?.kind === 'person' && !ring && now - asked > 200) { asked = now; const a = engine.json('agent', state.pick.id); followed = a ? [a.x + 0.5, a.y + 0.5] : null; }
  if (ring) followed = ring;
  const mark = $('#ring'), at = ring ?? (state.pick?.kind === 'person' ? followed : null);
  mark.hidden = !at;
  if (at) { const p = view.toScreen(at[0], at[1]); mark.style.transform = `translate(${p.x}px,${p.y}px)`; }
  labels();
}
let followed: [number, number] | null = null, asked = 0;

// ---------- input ----------
function pick(p: typeof state.pick, go = false) {
  state.pick = p;
  state.follow = go && p?.kind === 'person';
  followed = null;
  if (innerWidth < 760 && p) state.tab = null;
  if (p && go) {
    if (p.kind === 'town') { const s = engine.json('settlement', p.id); if (s) look(s.x + 1, s.y + 1, Math.max(view.cam.scale, 14)); }
    if (p.kind === 'person') { const a = engine.json('agent', p.id); if (a) look(a.x, a.y, Math.max(view.cam.scale, 24)); }
  }
  $('#inspect .body').scrollTop = 0;
  if (state.world) refresh(true);
}
function clicked(sx: number, sy: number) {
  const p = view.toWorld(sx, sy), px = view.cam.scale;
  const id = px >= 9 ? engine.agentAt(p.x - 0.5, p.y - 0.4, Math.max(0.65, 13 / px)) : null;
  if (id !== null) return pick({ kind: 'person', id });
  const reach = Math.max(2.4, 22 / px), s = state.world.settlements.map((s: any) => [Math.hypot(s.x + 1 - p.x, s.y + 1 - p.y), s]).sort((a: any, b: any) => a[0] - b[0])[0];
  pick(s && s[0] < reach ? { kind: 'town', id: s[1].id } : null);
}
function zoom(f: number, sx = innerWidth / 2, sy = innerHeight / 2) {
  const a = view.toWorld(sx, sy);
  view.cam.scale *= f;
  clampCam();
  const b = view.toWorld(sx, sy);
  view.cam.x += a.x - b.x; view.cam.y += a.y - b.y;
  clampCam();
  labels(true);
}
{
  const map = $<HTMLCanvasElement>('#map'), fingers = new Map<number, { x: number; y: number }>();
  let moved = 0;
  map.addEventListener('pointerdown', e => { map.setPointerCapture(e.pointerId); fingers.set(e.pointerId, { x: e.clientX, y: e.clientY }); if (fingers.size === 1) moved = 0; });
  map.addEventListener('pointermove', e => {
    const f = fingers.get(e.pointerId);
    if (!f) return;
    const other = [...fingers].find(([k]) => k !== e.pointerId)?.[1];
    const dx = e.clientX - f.x, dy = e.clientY - f.y;
    moved += Math.abs(dx) + Math.abs(dy);
    if (other) { const was = Math.hypot(f.x - other.x, f.y - other.y), is = Math.hypot(e.clientX - other.x, e.clientY - other.y); if (was > 0) zoom(is / was, (e.clientX + other.x) / 2, (e.clientY + other.y) / 2); }
    if (moved > 5) { const k = other ? 2 : 1; view.cam.x -= dx / k / view.cam.scale; view.cam.y -= dy / k / view.cam.scale; clampCam(); state.follow = false; map.classList.add('drag'); }
    f.x = e.clientX; f.y = e.clientY;
  });
  const up = (e: PointerEvent) => { const had = fingers.delete(e.pointerId); map.classList.remove('drag'); if (had && !fingers.size && moved <= 5 && e.type === 'pointerup') clicked(e.clientX, e.clientY); };
  map.addEventListener('pointerup', up);
  map.addEventListener('pointercancel', up);
  map.addEventListener('wheel', e => { e.preventDefault(); zoom(Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0016)), e.clientX, e.clientY); }, { passive: false });
  addEventListener('resize', () => { if (!state.world) return; clampCam(); river(); });
}
function speeds() {
  $('#speeds').innerHTML = SPEEDS.map(([t], i) => `<button role="radio" data-speed="${i}" aria-checked="${i === state.speed}">${t}</button>`).join('');
  $('#play').classList.toggle('paused', !state.playing);
  $('#play').setAttribute('aria-label', state.playing ? 'Pauza' : 'Wznów');
}
addEventListener('keydown', e => {
  if ((e.target as HTMLElement).matches('input, select') || e.ctrlKey || e.metaKey || e.altKey) return;
  const step = 60 / view.cam.scale, k = e.key;
  if (k === ' ' && !(e.target as HTMLElement).matches('button')) { e.preventDefault(); state.playing = !state.playing; speeds(); }
  else if ('1234'.includes(k)) { state.speed = +k - 1; state.playing = true; speeds(); }
  else if (k === '+' || k === '=') zoom(1.25); else if (k === '-') zoom(0.8);
  else if (k === 'Escape') { if (state.pick) pick(null); else { state.tab = null; panels(); } }
  else if (k.startsWith('Arrow')) { state.follow = false; look(view.cam.x + (k === 'ArrowRight' ? step : k === 'ArrowLeft' ? -step : 0), view.cam.y + (k === 'ArrowDown' ? step : k === 'ArrowUp' ? -step : 0)); }
});
document.addEventListener('click', async e => {
  const b = (e.target as HTMLElement).closest<HTMLElement>('button');
  if (!b) return;
  const d = b.dataset;
  if (b.id === 'play') { state.playing = !state.playing; speeds(); }
  else if (d.speed) { state.speed = +d.speed; state.playing = true; speeds(); }
  else if (d.tab) { state.tab = state.tab === d.tab ? null : d.tab as any; state.chain = null; if (innerWidth < 760) state.pick = null; $('#panel .body').replaceChildren(); panels(); }
  else if (b.classList.contains('close')) { if (b.parentElement!.id === 'panel') { state.tab = null; panels(); } else pick(null); }
  else if (d.town) pick({ kind: 'town', id: +d.town }, true);
  else if (d.nation) pick({ kind: 'nation', id: +d.nation });
  else if (d.person) pick({ kind: 'person', id: +d.person }, true);
  else if (d.chain) { state.chain = +d.chain; state.tab = 'chronicle'; $('#panel .body').scrollTop = 0; panels(); }
  else if (d.at) { const [x, y] = d.at.split(',').map(Number); state.follow = false; look(x + 0.5, y + 0.5, Math.max(view.cam.scale, 12)); if (innerWidth < 760) { state.tab = null; panels(); } }
  else if (d.jump) jump(+d.jump);
  else if (d.do === 'back') { state.chain = null; panels(); }
  else if (d.do === 'all') { state.all = d.v === '1'; panels(); }
  else if (d.do === 'follow') { state.follow = !state.follow; if (state.follow && followed) look(followed[0], followed[1], Math.max(view.cam.scale, 22)); panels(); }
  else if (d.do === 'random') { const s = state.world.settlements; let id: number | null = null; for (let i = 0; i < 40 && id === null; i++) { const t = s[Math.floor(Math.random() * s.length)]; id = engine.agentAt(t.x + Math.random() * 12 - 6, t.y + Math.random() * 12 - 6, 5); } if (id !== null) pick({ kind: 'person', id }, true); }
  else if (d.do === 'save') { try { await store('put', engine.save()); saved = true; b.textContent = 'Zapisano'; } catch { b.textContent = 'Przeglądarka nie pozwala zapisać'; } }
  else if (d.do === 'load') { const s = await store('get').catch(() => null); if (s && engine.load(s as Uint8Array)) { opened(); state.tab = null; panels(); } else b.textContent = 'Tego zapisu nie da się wczytać'; }
  else if (d.do === 'dice') { const i = $<HTMLInputElement>('#f-seed'); i.value = String(Math.floor(Math.random() * 1e6)); }
});
document.addEventListener('input', e => { const i = e.target as HTMLInputElement; if (i.type === 'range') i.parentElement!.querySelector('output')!.textContent = ui.shown(i.name, +i.value); });
function legend() { const l = $('#legend'), h = ui.legend(view.layer, state.world); if (l.dataset.h !== h) { l.dataset.h = h; l.innerHTML = h; } l.hidden = !h; }
$('#layer').addEventListener('change', e => { view.layer = +(e.target as HTMLSelectElement).value; view.setTiles(engine, view.w, view.h); labels(true);
  legend(); });
document.addEventListener('submit', e => {
  e.preventDefault();
  const cfg = ui.read(e.target as HTMLFormElement);
  veil('Powstaje świat…');
  setTimeout(() => { begin(cfg); state.tab = null; $('#panel .body').replaceChildren(); speeds(); panels(); veil(null); }, 40);
});

// ---------- one save slot in this browser ----------
let saved = false;
function store(what: 'put' | 'get', data?: Uint8Array): Promise<unknown> {
  return new Promise((ok, no) => {
    const o = indexedDB.open('worldsim', 1);
    o.onupgradeneeded = () => o.result.createObjectStore('saves');
    o.onerror = () => no(o.error);
    o.onsuccess = () => { const t = o.result.transaction('saves', what === 'put' ? 'readwrite' : 'readonly').objectStore('saves'); const r = what === 'put' ? t.put(data, 'slot') : t.get('slot'); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); };
  });
}

(async () => {
  try {
    [engine] = await Promise.all([Engine.start(), store('get').then(s => { saved = !!s; }).catch(() => {})]);
    view = new Renderer($<HTMLCanvasElement>('#map'));
    await view.init();
    begin({ seed: 12 });
    // Let a few decades pass so the first look already has a history to read.
    state.seek = YEAR * 40;
    if (innerWidth >= 1020) state.tab = 'chronicle';
    speeds();
    (window as any).worldsim = { state, view, engine, jump, css, flag };
    requestAnimationFrame(frame);
  } catch (e) { veil((e as Error).message); console.error(e); }
})();
