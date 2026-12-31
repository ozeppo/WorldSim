// Panel contents as HTML strings. Every name from the simulation goes through esc().
import { css, flag, ORE } from './render';
import { picture } from './sprites';
import * as t from './text';
import type { State } from './main';
import type { Config } from './engine';

const { esc, num } = t;
/** Replaces a panel's content only when it changed, so scrolling, focus and clicks survive. */
export function set(el: HTMLElement, html: string) {
  const b = el.querySelector<HTMLElement & { _h?: string }>('.body')!;
  if (b._h === html && b.childNodes.length) return;
  const y = b.scrollTop, f = document.activeElement, i = f && b.contains(f) ? [...b.querySelectorAll('button')].indexOf(f as HTMLButtonElement) : -1;
  b._h = html;
  b.innerHTML = html;
  b.scrollTop = y;
  if (i >= 0) b.querySelectorAll('button')[i]?.focus({ preventScroll: true });
}
const flagOf = (n: any): [string, string] => { const c = flag(n ? n.hue : -1); return [css(c), css(c, 0.72)]; };
const swatch = (n: any) => `<i class="swatch" style="background:${flagOf(n)[0]}"></i>`;
const bar = (label: string, v: number, bad = false, text = num(v)) => `<div class="row"><span>${label}</span><div class="bar"><i class="${bad ? 'bad' : ''}" style="width:${Math.max(0, Math.min(100, v))}%"></i></div><span>${text}</span></div>`;

/** What someone, or the best hands of a town, can do with a furnace and a boat. */
function ways(w: any[], whole: boolean) {
  const [f, b, r] = w, out = [];
  if (f) out.push(`${bar('Piec', (f.heat - 520) / 8.6, false, `${num(f.heat)}°`)}<p class="soft">${whole ? 'Najlepszy piec' : 'Ten piec'} ${t.furnace(f.heat)}</p>`);
  if (b) out.push(`${bar('Łodzie', b.safe, b.safe < 25)}<p class="soft">Pewność na fali: ${b.safe}%. Takie łodzie ${t.reach(b.off)}</p>`);
  if (r) out.push(`${bar('Zapiski', r.keeps)}<p class="soft">Taki zapis ${t.keeps(r.keeps)}</p>`);
  return out.length ? `<h3>${whole ? 'Co potrafią tu najlepsi' : 'Wiedza'}</h3>${out.join('')}` : '';
}

const hued = (x: any) => x ? `${swatch(x)}${esc(x.name)}` : '';
/** Languages and faiths carry their own colours, shown on their map layers. */
function mind(x: any, whole: boolean) {
  const c = x.creed, tongue = whole ? x.tongue : x.speech;
  return `<h3>Kultura</h3><p>Język: ${hued(tongue)}<br>Wiara: ${c ? `${hued(c)} <span class="soft">${whole ? `${x.devout}% osady` : x.zeal > 65 ? 'gorliwie' : x.zeal > 30 ? 'umiarkowanie' : 'letnio'}${t.TABOO[c.taboo] ? `, zakazuje ${t.TABOO[c.taboo]}` : ''}</span>` : '<span class="soft">tylko dawne obyczaje</span>'}</p>${x.custom.map((v: number, i: number) => bar(t.CUSTOMS[i], v * 10)).join('')}`;
}

export function person(a: any, follow: boolean) {
  if (!a) return '<h2>Ta osoba już nie żyje</h2><p class="soft">Jej dzieci i dokonania zostały w świecie. Wybierz kogoś innego na mapie.</p>';
  const art = a.age < 14 ? 'child' : a.group?.kind === 3 ? 'soldier' : a.age > 58 ? 'elder' : a.female ? 'woman' : 'man';
  const n = a.needs, r = a.reason, most = Math.max(20, ...r.factors.map((f: any) => Math.abs(f[1])));
  const kin = (x: any) => x.ref ? t.person(x.ref) : x.name ? `${esc(x.name)} (nie żyje)` : 'nieznane';
  return `<div class="top">${picture(art, ...flagOf(a.nation))}<div><h2>${esc(a.name)}</h2><p class="soft">${t.plural(a.age, 'rok', 'lata', 'lat')}${a.settlement ? `, osada ${t.town(a.settlement)}` : ''}${a.nation ? `, naród ${t.nation(a.nation)}` : ''}</p></div></div>
  ${a.ruler ? `<p><b>Rządzi narodem ${t.nation(a.ruler)}</b></p>` : a.leader ? '<p><b>Przewodzi osadzie</b></p>' : ''}${a.sick ? '<p class="alarm">Choruje na zarazę</p>' : ''}
  <div class="now"><b>${esc(t.doing(a))}</b>${a.group ? '' : `<p class="soft">Dlaczego?</p>${r.factors.map((f: any) => `<div class="row"><span>${t.FACTORS[f[0]]}</span><div class="bar"><i class="${f[1] < 0 ? 'neg' : ''}" style="width:${Math.abs(f[1]) / most * 100}%"></i></div><span>${f[1] > 0 ? '+' : '−'}${Math.abs(Math.round(f[1]))}</span></div>`).join('')}
  ${r.rivals.length ? `<p class="soft">Rozważane też: ${r.rivals.map((x: any) => `${t.wish(x[0])} (${Math.round(x[1])})`).join(', ')}. Wygrało ${Math.round(r.score)}.</p>` : ''}`}</div>
  <div class="actions"><button class="btn" data-do="follow" aria-pressed="${follow}">${follow ? 'Śledzisz tę osobę' : 'Śledź na mapie'}</button></div>
  <h3>Potrzeby</h3>${bar('Zdrowie', n.health, n.health < 50)}${bar('Najedzenie', 100 - n.hunger, n.hunger > 70)}${bar('Siły', n.energy, n.energy < 25)}${bar('Towarzystwo', 100 - n.social, n.social > 85)}${bar('Wiara', n.faith, n.faith < 15)}
  ${ways(a.ways, false)}
  ${mind(a, false)}
  <h3>Odporność</h3>${bar('Wrodzona', a.resist)}<p class="soft">Przebyte choroby zakaźne: ${a.immune}</p>
  <h3>Rodzina</h3><p>Matka: ${kin(a.mother)}<br>Ojciec: ${kin(a.father)}${a.spouse ? `<br>W parze z: ${t.person(a.spouse)}` : ''}${a.children ? `<br>Dzieci: ${a.children}` : ''}</p>
  <p class="soft">Ród ${esc(a.family.name)}: ${t.plural(a.family.living, 'żyjący', 'żyjących', 'żyjących')} z ${num(a.family.total)}${a.family.rulers ? `, ${t.plural(a.family.rulers, 'raz', 'razy', 'razy')} u władzy` : ''}</p>
  ${a.friends.length ? `<h3>Relacje</h3><p>${a.friends.sort((x: any, y: any) => y.warmth - x.warmth).map((f: any) => `${t.person(f.who)} <span class="soft">${f.warmth > 60 ? 'bliska przyjaźń' : f.warmth > 20 ? 'przyjaźń' : f.warmth > -5 ? 'znajomość' : 'niechęć'}</span>`).join('<br>')}</p>` : ''}
  ${a.age >= 14 ? `<h3>Umiejętności</h3>${a.skills.sort((x: any, y: any) => y[1] - x[1]).slice(0, 4).map((s: any) => bar(t.WORK[s[0]], s[1])).join('')}` : ''}
  <h3>Życie</h3><p>${a.story.map((s: any) => `<span class="soft">Rok ${t.year(s.tick)}:</span> ${esc(s.what === 0 && s.tick === 0 ? 'jest wśród pierwszych ludzi' : t.LIFE[s.what](s.name))}`).join('<br>')}</p>`;
}

export function town(s: any, events: any[]) {
  if (!s) return '';
  const art = s.alive ? s.capital ? 'capital' : 'warehouse' : 'ruin';
  const mine = events.filter(e => e.s?.id === s.id || e.s2?.id === s.id).slice(-9).reverse();
  const story = mine.length ? `<h3>Ostatnie wydarzenia</h3><ul class="events">${mine.map(e => item(e, events)).join('')}</ul>` : '';
  if (!s.alive) return `<div class="top">${picture(art)}<div><h2>${esc(s.name)}</h2><p class="soft">Opuszczona osada, założona w roku ${t.year(s.founded)}. W najlepszych czasach: ${t.people(s.peak)}.</p></div></div>${story}`;
  return `<div class="top">${picture(art, ...flagOf(s.nation))}<div><h2>${esc(s.name)}</h2><p class="soft">${s.nation ? `${s.capital ? 'Stolica narodu' : 'Naród'} ${t.nation(s.nation)}` : 'Niezależna osada'}, od roku ${t.year(s.founded)}${s.parent ? `<br>Założona przez ludzi z osady ${t.town(s.parent)}` : ''}</p></div></div>
  ${s.famine !== null ? `<p class="alarm">Trwa głód <button class="ref" data-chain="${s.famine}">Skąd się wziął?</button></p>` : ''}${s.plague !== null ? `<p class="alarm">Szaleje zaraza <button class="ref" data-chain="${s.plague}">Skąd się wzięła?</button></p>` : ''}${s.drought !== null ? '<p class="alarm">Okolicę wysusza susza</p>' : ''}
  <h3>${t.people(s.people)}</h3><canvas class="chart" aria-hidden="true"></canvas><p class="soft">Dorośli: ${num(s.adults)}, miejsca w domach: ${num(s.beds)}. Od założenia: ${t.plural(s.born, 'narodziny', 'narodziny', 'narodzin')}, ${t.plural(s.died, 'zgon', 'zgony', 'zgonów')}.</p>
  ${bar('Dobrobyt', s.welfare, s.welfare < 50)}${bar('Niepokój', s.unrest, s.unrest > 40)}${s.leader ? `<p>Przewodzi ${t.person(s.leader)}</p>` : ''}
  ${s.freezing ? '<p class="alarm">Brakuje opału, ludzie marzną</p>' : ''}<p class="soft">Średnia temperatura: ${num(s.warmth)}°C</p>
  ${ways(s.ways, true)}${s.marks ? `<p>Opanowane: ${t.ARTS.filter((_, i) => s.marks >> i & 1).join(', ')}</p>` : ''}${s.archive.some(Boolean) ? `<p class="soft">W zapiskach przetrwa: ${['budowa pieców', 'budowa łodzi'].filter((_, i) => s.archive[i]).join(', ')}</p>` : ''}
  ${bar('Swoboda prób', s.slack, s.slack < 20)}<p class="soft">Tyle zostaje jedzenia i spokoju na eksperymenty</p>
  ${mind(s, true)}
  <h3>Uprawy i zwierzęta</h3>${s.seeds.map((v: number, i: number) => [i, v]).filter((x: number[]) => x[1] > 0).sort((a: number[], b: number[]) => b[1] - a[1]).slice(0, 6).map(([i, v]: number[]) => bar(t.BREEDS[i][0].toUpperCase() + t.BREEDS[i].slice(1), v)).join('') || '<p class="soft">Żadnych wartych hodowli</p>'}<p class="soft">Krążące choroby: ${s.germs}</p>
  <h3>Rynek</h3><table><tr><th>Towar</th><th>Zapas</th><th>Potrzeba</th><th>Cena</th></tr>${s.goods.map((g: any, i: number) => i > 5 && g[0] < 0.5 && g[1] < 1.5 ? '' : `<tr><td>${t.GOODS[i]}</td><td>${num(g[0])}</td><td>${num(g[1])}</td><td class="${g[0] < g[1] * 0.6 ? 'up' : g[0] > g[1] * 1.2 ? 'down' : ''}">${g[2].toFixed(1).replace('.', ',')}</td></tr>`).join('')}</table>
  <h3>Kto co robi</h3>${s.work.filter((x: any) => x[1]).sort((a: any, b: any) => b[1] - a[1]).map((x: any) => bar(t.WORK[x[0]], x[1] / Math.max(1, s.adults) * 100, false, x[1])).join('')}
  <h3>Zabudowa</h3><div class="kinds">${s.buildings.map((n: number, k: number) => n ? `<span title="${t.KINDS[k]}">${picture(t.KIND_ART[k], ...flagOf(s.nation))}${n}</span>` : '').join('')}</div>
  ${s.sites.length ? `<p>W budowie: ${s.sites.map((x: any) => `${t.KINDS[x[0]].toLowerCase()} (${x[1]}%)`).join(', ')}</p>` : ''}
  ${s.plans.length ? `<h3>Plany</h3><p>${s.plans.slice(0, 3).map((p: any) => `${t.KINDS[p[0]]}: <span class="soft">${t.WHY[p[2]]}</span>`).join('<br>')}</p>` : ''}
  ${s.near.length ? `<h3>Sąsiedzi</h3><p>${s.near.slice(0, 7).map((n: any) => `${swatch(n.nation)}${t.town(n.town)} <span class="soft">${n.war ? 'wojna' : n.bond > 40 ? 'bliskie więzi' : n.bond > 10 ? 'życzliwość' : n.bond > -15 ? 'obojętność' : n.bond > -45 ? 'niechęć' : 'wrogość'}${n.trade > 0.5 ? ', handel' : ''}${n.alike < 45 ? ', obcy obyczajem' : ''}</span>`).join('<br>')}</p>` : ''}${story}`;
}

export function nation(n: any, events: any[]) {
  if (!n) return '';
  const mine = events.filter(e => (e.n?.id === n.id || e.n2?.id === n.id) && e.what !== 'ArmyMarched').slice(-14).reverse();
  return `<div class="top">${picture(n.alive ? 'banner' : 'ruin', ...flagOf(n))}<div><h2>${esc(n.name)}</h2><p class="soft">${n.alive ? 'Naród istnieje' : 'Upadły naród, powstał'} od roku ${t.year(n.founded)}</p></div></div>
  ${n.alive ? `<h3>${t.people(n.people)}</h3><p>Stolica: ${t.town(n.capital)}${n.ruler ? `<br>Na czele: ${t.person(n.ruler)}, od roku ${t.year(n.since)}` : ''}<br>Ród panujący: ${esc(n.dynasty)}</p>${bar('Znużenie wojną', n.weary, n.weary > 40)}
  <h3>Osady</h3><table><tr><th>Osada</th><th>Ludzie</th><th>Dobrobyt</th><th>Niepokój</th></tr>${n.towns.sort((a: any, b: any) => b.n - a.n).map((s: any) => `<tr><td>${t.town(s)}</td><td>${num(s.n)}</td><td>${s.welfare}</td><td class="${s.unrest > 40 ? 'up' : ''}">${s.unrest}</td></tr>`).join('')}</table>` : ''}
  ${n.wars.length ? `<h3>Wojny</h3><p>${n.wars.slice(-6).reverse().map((w: any) => `${swatch(w.foe)}${t.nation(w.foe)} <span class="soft">rok ${t.year(w.since)}, ${w.over ? 'zakończona' : 'trwa'}, ofiary: ${num(w.fallen)}</span>`).join('<br>')}</p>` : ''}
  <h3>Dzieje</h3><ul class="events">${mine.map(e => item(e, events)).join('')}</ul>`;
}

// Which events led to something else; rebuilt only when the list changes.
let causes = new Set<number>(), causesOf = -1;
function caused(events: any[]) {
  const key = events.length ? events.at(-1).id * 7 + events.length : 0;
  if (key !== causesOf) { causesOf = key; causes = new Set(events.map(e => e.cause)); }
  return causes;
}
const tint = (e: any): [string, string] => (e.what.startsWith('Art') && t.ART_TINT[e.val]) || flagOf(e.n ?? null);
function item(e: any, events: any[], here = false) {
  const d = t.event(e), why = e.cause === null ? null : events.find(x => x.id === e.cause);
  return `<li class="${e.weight === 2 ? 'big ' : ''}${d.tone}${here ? ' this' : ''}">${picture(d.art, ...tint(e))}<div><p>${d.html}</p><div class="meta"><button data-at="${e.x},${e.y}">rok ${t.year(e.tick)}, pokaż</button>${why && !here ? `<button data-chain="${e.id}">powód: ${t.cause(why)}</button>` : here || !caused(events).has(e.id) ? '' : `<button data-chain="${e.id}">skutki</button>`}</div></div></li>`;
}
/** An outbreak matters once it has killed a few people; the rest is everyday illness. */
export function matters(events: any[]) {
  const deadly = new Set<number>();
  for (const e of events) if (e.what === 'PlagueEnded' && e.val >= 5) { deadly.add(e.id); deadly.add(e.cause); }
  return (e: any) => e.weight >= 1 && (!e.what.startsWith('Plague') || deadly.has(e.id));
}
export function chronicle(events: any[], s: State) {
  const list = events.filter(s.all ? () => true : matters(events)).slice(-70).reverse();
  return `<h2>Kronika</h2><div class="group filter"><button data-do="all" data-v="0" aria-pressed="${!s.all}">Ważne</button><button data-do="all" data-v="1" aria-pressed="${s.all}">Wszystko</button></div><ul class="events">${list.map(e => item(e, events)).join('')}</ul>`;
}
export function chain(c: any, s: State) {
  if (!c.event) return '<h2>Tego jeszcze nie było</h2><div class="actions"><button class="btn" data-do="back">Wróć do kroniki</button></div>';
  const block = (title: string, l: any[]) => l.length ? `<h3>${title}</h3><ul class="events">${l.map(e => item(e, s.events)).join('')}</ul>` : '';
  return `<h2>Skąd się to wzięło</h2><div class="actions"><button class="btn" data-do="back">Wróć do kroniki</button><button class="btn" data-jump="${Math.max(0, c.event.tick - 20)}">Cofnij świat do tej chwili</button></div>
  ${block('Najpierw', c.before)}<h3>${c.before.length ? 'Dlatego' : 'Zdarzenie'}</h3><ul class="events">${item(c.event, s.events, true)}</ul>${c.before.length ? '' : '<p class="soft">Bez wcześniejszej przyczyny.</p>'}${block('Co z tego wynikło', c.after) || '<p class="soft">Na razie nic z tego nie wynikło.</p>'}`;
}

/** What the colours of a map layer mean; must follow the ramps in the terrain shader. */
export function legend(layer: number, w?: any) {
  const ramp = (from: string, to: string, stops: string) => `<span>${from}</span><i class="ramp" style="background:linear-gradient(90deg,${stops})"></i><span>${to}</span>`;
  if (layer === 1) return ramp('jałowa', 'żyzna', '#8c3833,#edcc6b,#338547');
  if (layer === 3) return ramp('mróz', 'upał', '#dbedff,#73ade6 25%,#8cc773 55%,#f7cc59 80%,#d1402e');
  if (layer === 5) return ramp('520°', '1380°', '#4d1f29,#d9401f,#ffed8c');
  if (layer === 6) return ramp('brzeg', 'ocean', '#1f3361,#73f2fa');
  if (layer === 4) return Object.entries(ORE).map(([g, c]) => `<span><i class="swatch" style="background:${css(c)}"></i>${t.GOODS[+g]}</span>`).join('');
  if (layer === 7 || layer === 8) {
    const l = [...(w?.[layer === 7 ? 'tongues' : 'creeds'] ?? [])].sort((a: any, b: any) => b.n - a.n).slice(0, 6);
    return l.map((x: any) => `<span>${hued(x)}</span>`).join('') || `<span>${layer === 7 ? 'Jeszcze bez języków' : 'Jeszcze bez wyznań'}</span>`;
  }
  if (layer === 9) return ramp('bez chorób', 'wiele chorób', '#26402f,#d9c14a,#b5452f') + '<span><i class="swatch" style="background:#ff4fa0"></i>zaraza</span>';
  return '';
}

const CHARTS = [['people', 'Ludność', '#8fe3b0'], ['welfare', 'Dobrobyt', '#ffe08a'], ['food', 'Żywność na osobę', '#f2b66d'], ['sick', 'Chorzy', '#d9a6ff'], ['armed', 'Pod bronią', '#ff8674']];
export function world(w: any, h: any) {
  const last = (k: string) => { const i = h.tick.findIndex((x: number) => x > w.tick); return h[k][(i < 0 ? h.tick.length : i) - 1] ?? 0; }, d = w.totals, dead = d.age + d.hunger + d.plague + d.war + d.cold + d.sea || 1;
  return `<h2>Świat ${w.seed}</h2><p class="soft">${t.when(w.tick)}</p><div class="actions"><button class="btn" data-do="random">Pokaż kogoś</button><button class="btn" data-do="save">Zapisz świat</button></div>
  ${w.arts.length ? `<h3>Co ludzie już umieją</h3><table><tr><th>Umiejętność</th><th>Pierwsza osada</th><th>Dziś w osadach</th></tr>${w.arts.map((a: any) => `<tr><td>${t.ARTS[a.mark]}</td><td>${t.town(a.town)}, rok ${t.year(a.tick)}</td><td class="${a.held ? '' : 'up'}">${a.held || 'zapomniana'}</td></tr>`).join('')}</table>` : ''}
  <h3>Narody</h3>${w.nations.length ? `<table><tr><th>Naród</th><th>Osady</th><th>Ludzie</th></tr>${w.nations.sort((a: any, b: any) => b.people - a.people).map((n: any) => `<tr><td>${swatch(n)}${t.nation(n)}</td><td>${n.towns}</td><td>${num(n.people)}</td></tr>`).join('')}</table>` : '<p class="soft">Jeszcze żadnych. Naród powstanie, gdy któraś osada urośnie i okrzepnie.</p>'}
  <h3>Największe osady</h3><table>${w.settlements.sort((a: any, b: any) => b.n - a.n).slice(0, 8).map((s: any) => `<tr><td>${t.town(s)}</td><td>${s.famine ? '<span class="up">głód</span>' : s.plague ? '<span class="up">zaraza</span>' : ''}</td><td>${num(s.n)}</td></tr>`).join('')}</table>
  <h3>Języki</h3><table><tr><th>Język</th><th>Skąd</th><th>Ludzie</th></tr>${w.tongues.sort((a: any, b: any) => b.n - a.n).slice(0, 10).map((x: any) => `<tr><td>${hued(x)}</td><td>${x.from ? `z języka ${esc(x.from.name)}` : 'pierwotny'}</td><td>${num(x.n)}</td></tr>`).join('')}</table>
  <h3>Wyznania</h3>${w.creeds.length ? `<table><tr><th>Wiara</th><th>Skąd</th><th>Ludzie</th></tr>${w.creeds.sort((a: any, b: any) => b.n - a.n).slice(0, 10).map((x: any) => `<tr><td>${hued(x)}</td><td>${x.from ? `odłam: ${esc(x.from.name)}` : `${esc(x.founder)}, rok ${t.year(x.since)}`}${t.TABOO[x.taboo] ? `<br><span class="soft">zakaz ${t.TABOO[x.taboo]}</span>` : ''}</td><td>${num(x.n)}</td></tr>`).join('')}</table>` : '<p class="soft">Jeszcze żadnych.</p>'}
  ${w.tamed.length ? `<h3>Wyhodowane gatunki</h3><table><tr><th>Gatunek</th><th>Najpierw</th><th>Dziś w osadach</th></tr>${w.tamed.map((x: any) => `<tr><td>${t.BREEDS[x.kind]}</td><td>${t.town(x.town)}, rok ${t.year(x.tick)}</td><td>${x.held}</td></tr>`).join('')}</table>` : ''}
  <h3>Klimat i choroby</h3><p>${Math.abs(w.climate.shift) < 0.3 ? 'Temperatura jak na początku świata' : `${w.climate.shift > 0 ? 'Cieplej' : 'Chłodniej'} niż na początku o ${Math.abs(w.climate.shift).toFixed(1).replace('.', ',')}°C`}<br>Krążące choroby: ${w.strains}</p>
  ${CHARTS.map(([k, name]) => `<h3>${name}: ${num(last(k))}</h3><canvas class="chart" data-k="${k}" aria-hidden="true"></canvas>`).join('')}
  <h3>Przyczyny śmierci</h3>${[['Starość i choroby', d.age], ['Głód', d.hunger], ['Zaraza', d.plague], ['Wojna', d.war], ['Mróz', d.cold], ['Morze', d.sea]].map(([n, v]) => bar(n, v / dead * 100, false, num(v))).join('')}`;
}
function plot(c: HTMLCanvasElement, v: number[], color: string, cut = 1) {
  const d = Math.min(devicePixelRatio || 1, 2), w = c.clientWidth, h = c.clientHeight, g = c.getContext('2d')!, top = Math.max(1, ...v) * 1.08;
  c.width = w * d; c.height = h * d; g.scale(d, d);
  if (v.length < 2) return;
  g.beginPath(); v.forEach((y, i) => g.lineTo(i / (v.length - 1) * w, h - 1 - y / top * (h - 6)));
  g.strokeStyle = color; g.lineWidth = 2; g.stroke(); g.lineTo(w, h); g.lineTo(0, h); g.globalAlpha = 0.28; g.fillStyle = color; g.fill();
  if (cut < 1) { g.globalAlpha = 0.65; g.fillStyle = '#2f1b33'; g.fillRect(cut * w, 0, w, h); }
}
export const spark = (c: HTMLCanvasElement | null, v: number[]) => { if (c) plot(c, v, '#8fe3b0'); };
export function charts(el: HTMLElement, h: any, tick: number) { for (const [k, , color] of CHARTS) { const c = el.querySelector<HTMLCanvasElement>(`canvas[data-k=${k}]`); if (c) plot(c, h[k] ?? [], color, tick / (h.tick?.at(-1) || 1)); } }

const FIELDS: [keyof Config, string, number, number, number, number][] = [
  ['people', 'Ludzie na starcie', 100, 1000, 20, 320], ['land_share', 'Udział lądu', 0.2, 0.75, 0.02, 0.42], ['continents', 'Kontynenty', 1, 10, 1, 5], ['islands', 'Wyspy', 0, 50, 1, 22], ['forests', 'Lasy', 0.5, 1.4, 0.1, 1], ['rivers', 'Rzeki', 0.3, 2.5, 0.1, 1],
  ['warmth', 'Klimat', -0.2, 0.2, 0.05, 0], ['ingenuity', 'Pomysłowość ludzi', 0, 3, 0.25, 1],
  ['minerals', 'Złoża', 0.3, 2.5, 0.1, 1], ['productivity', 'Wydajność pracy', 0.7, 1.6, 0.05, 1], ['disasters', 'Susze i zmiany klimatu', 0, 4, 0.25, 1],
];
const SIZES = [[240, 160], [360, 240], [480, 320], [640, 426]];
export const shown = (k: string, v: number) => k === 'size' ? SIZES[v].join(' × ') : k === 'warmth' ? (Math.abs(v) < 0.01 ? 'jak na Ziemi' : v < 0 ? 'chłodniejszy' : 'cieplejszy') : k === 'land_share' ? Math.round(v * 100) + '%' : ['people', 'continents', 'islands'].includes(k) ? num(v) : Math.round(v * 100) + '%';
export function form(c: Partial<Config>, saved: boolean) {
  const size = Math.max(0, SIZES.findIndex(s => s[0] === (c.width ?? 480)));
  const slide = (k: string, name: string, lo: number, hi: number, st: number, v: number) => `<label for="f-${k}">${name}<output>${shown(k, v)}</output><input id="f-${k}" name="${k}" type="range" min="${lo}" max="${hi}" step="${st}" value="${v}"></label>`;
  return `<h2>Nowy świat</h2><form><label for="f-seed">Ziarno<input id="f-seed" name="seed" type="number" min="0" max="999999999" value="${Math.floor(Math.random() * 1e6)}"></label><p class="soft">To samo ziarno i ustawienia zawsze dają tę samą historię.</p><div class="actions"><button type="button" class="btn" data-do="dice">Losuj ziarno</button></div>
  ${slide('size', 'Rozmiar mapy', 0, 3, 1, size)}${FIELDS.map(([k, n, lo, hi, st, def]) => slide(k, n, lo, hi, st, (c[k] as number) ?? def)).join('')}
  ${[['war', 'Wojny'], ['trade', 'Handel'], ['disease', 'Zarazy']].map(([k, n]) => `<label class="check"><input type="checkbox" id="f-${k}" name="${k}" ${c[k as keyof Config] === false ? '' : 'checked'}>${n}</label>`).join('')}
  <div class="actions"><button class="btn main">Stwórz świat</button>${saved ? '<button type="button" class="btn" data-do="load">Wczytaj zapisany</button>' : ''}</div></form>`;
}
export function read(f: HTMLFormElement): Partial<Config> {
  const d = new FormData(f), [width, height] = SIZES[+d.get('size')!], c: any = { width, height, seed: Math.max(0, Math.min(4294967295, Math.floor(+d.get('seed')! || 0))) };
  for (const [k] of FIELDS) c[k] = +d.get(k)!;
  for (const k of ['war', 'trade', 'disease']) c[k] = d.has(k);
  return c;
}
