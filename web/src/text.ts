// All wording lives here. The simulation only sends codes, names and numbers.
export const YEAR = 360;
export const SEASONS = ['wiosna', 'lato', 'jesień', 'zima'];
export const GOODS = ['Żywność', 'Drewno', 'Kamień', 'Żelazo', 'Narzędzia', 'Broń', 'Glina', 'Miedź', 'Cyna', 'Sól', 'Złoto', 'Garnki', 'Futra', 'Przyprawy'];
const CARRY = ['żywność', 'drewno', 'kamień', 'żelazo', 'narzędzia', 'broń', 'glinę', 'miedź', 'cynę', 'sól', 'złoto', 'garnki', 'futra', 'przyprawy'];
export const KINDS = ['Magazyn', 'Dom', 'Pole', 'Pastwisko', 'Kopalnia', 'Warsztat', 'Świątynia', 'Przystań', 'Zamek'];
export const KIND_ART = ['warehouse', 'house2', 'field_ripe', 'pasture', 'mine', 'smithy', 'shrine', 'port', 'castle'];
export const WORK: Record<number, string> = { 3: 'Zbieractwo', 4: 'Uprawa', 5: 'Hodowla', 6: 'Wyrąb', 7: 'Kamieniarstwo', 8: 'Górnictwo', 9: 'Rzemiosło', 10: 'Budowa', 15: 'Rybołówstwo', 16: 'Glina i sól', 17: 'Łowy i zbiory' };
const DOING: Record<number, [string, string]> = {
  0: ['Zastanawia się, co dalej', 'nic nie robić'], 1: ['Odpoczywa', 'odpocząć'], 2: ['Idzie zjeść do magazynu', 'zjeść'], 3: ['Zbiera dziką żywność', 'zbierać żywność'], 4: ['Pracuje na polu', 'pracować na polu'],
  5: ['Pilnuje stada', 'zająć się stadem'], 6: ['Ścina drzewa', 'ścinać drzewa'], 7: ['Łupie kamień', 'łupać kamień'], 8: ['Wydobywa rudę', 'wydobywać rudę'], 9: ['Pracuje przy piecu', 'pracować przy piecu'],
  10: ['Buduje', 'budować'], 11: ['Spotyka się z ludźmi', 'spotkać się z kimś'], 12: ['Modli się', 'pomodlić się'], 13: ['Bawi się', 'pobawić się'], 14: ['W drodze', 'podróżować'], 15: ['Łowi ryby', 'łowić ryby'], 16: ['Kopie glinę lub sól', 'kopać glinę lub sól'], 17: ['Poluje i zbiera w dziczy', 'ruszyć w dzicz'],
};
export const wish = (a: number) => DOING[a]?.[1] ?? '';
export function doing(a: any): string {
  if (a.group) {
    const g = a.group, to = g.to?.name;
    if (g.fighting) return `Walczy pod osadą ${to}`;
    return [`Szuka miejsca na nową osadę`, `Przeprowadza się do osady ${to}`, g.returning ? `Wraca z karawaną do osady ${g.from?.name}` : `Wiezie towary do osady ${to}`, g.returning ? 'Wraca z wyprawy wojennej' : `Maszeruje na osadę ${to}`, g.returning ? `Wraca z zarobkiem do osady ${g.from?.name}` : `Jako kupiec wiezie towary do osady ${to}`][g.kind];
  }
  if (a.stage === 3) return `Niesie do magazynu: ${CARRY[a.good]}`;
  return DOING[a.action][0];
}
export const FACTORS = ['Codzienność', 'Głód', 'Zmęczenie', 'Potrzeba towarzystwa', 'Wątpliwości', 'Zapotrzebowanie osady', 'Umiejętności', 'Inni już to robią', 'Przyzwyczajenie', 'Nastrój', 'Zakaz wiary'];
export const WHY = ['brakuje dachu nad głową', 'żywność jest droga', 'kamień jest drogi', 'rudy są drogie', 'narzędzia są drogie', 'ludzie potrzebują wiary', 'morze otwiera handel', 'trzeba się bronić'];

/** Names given to results after the fact; the simulation itself knows only numbers. */
export const ARTS = ['ceramika', 'wytop miedzi', 'brąz', 'żelazo', 'stal', 'żagle', 'żegluga pełnomorska', 'pismo'];
export const ART_ART = ['pot', 'ingot', 'ingot', 'ingot', 'ingot', 'boat', 'boat', 'tablet'];
export const ART_TINT: ([string, string] | null)[] = [null, ['#d9774a', '#a8522f'], ['#d8a53f', '#a57726'], ['#8d8f9c', '#666875'], ['#c9d6e2', '#93a3b3'], null, null, null];
const BORN = [(s: string) => `W osadzie ${s} wypalają pierwsze na świecie dobre garnki`, (s: string) => `W piecu osady ${s} pierwszy raz na świecie topi się miedź`, (s: string) => `W osadzie ${s} powstaje pierwszy na świecie brąz`,
  (s: string) => `W osadzie ${s} powstaje pierwsze na świecie żelazo`, (s: string) => `W osadzie ${s} powstaje pierwsza na świecie stal`, (s: string) => `Łodzie osady ${s} jako pierwsze na świecie łapią wiatr w żagle`, (s: string) => `Łodzie osady ${s} jako pierwsze na świecie wypływają na pełne morze`, (s: string) => `W osadzie ${s} powstaje pierwsze na świecie pismo, które da się odczytać po latach`];
/** Bred species, in the order of the simulation. */
export const BREEDS = ['pszenica', 'ryż', 'kukurydza', 'ziemniaki', 'proso', 'bydło', 'owce', 'konie', 'wielbłądy', 'renifery'];
const BRED = ['Pszenica daje', 'Ryż daje', 'Kukurydza daje', 'Ziemniaki dają', 'Proso daje', 'Bydło daje', 'Owce dają', 'Konie dają', 'Wielbłądy dają', 'Renifery dają'];
const BREED_ART = (k: number) => k < 5 ? 'field_ripe' : 'pasture';
export const TABOO: Record<number, string> = { 5: 'hodowli zwierząt', 8: 'kopania rud', 9: 'pracy przy piecu', 15: 'łowienia ryb', 17: 'polowań i zbiorów w dziczy' };
export const CUSTOMS = ['Otwartość na obcych', 'Wojowniczość', 'Zapobiegliwość'];
export const keeps = (v: number) => v < 15 ? 'to raczej karby i kreski niż pismo' : v < 45 ? 'zachowuje najprostsze zapiski' : 'pozwala zapisać, jak się coś robi';
/** What a furnace this hot is good for. */
export const furnace = (h: number) => h < 700 ? 'daje kruche garnki' : h < 1085 ? 'daje dobre garnki, za zimny na metale' : 'jest dość gorący na metale';
export const reach = (off: number) => off <= 1 ? 'trzymają się brzegu' : `odpływają do ${off} pól od brzegu`;

export const esc = (s: unknown) => String(s ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
export const num = (n: number) => Math.round(n).toLocaleString('pl-PL');
export function plural(n: number, one: string, few: string, many: string) {
  n = Math.round(n);
  const d = n % 10, h = n % 100;
  return `${num(n)} ${n === 1 ? one : d > 1 && d < 5 && (h < 12 || h > 14) ? few : many}`;
}
export const people = (n: number) => plural(n, 'osoba', 'osoby', 'osób');
export const year = (tick: number) => Math.floor(tick / YEAR) + 1;
export const when = (tick: number) => `rok ${year(tick)}, ${SEASONS[Math.floor((tick % YEAR) / 90)]}`;

export const town = (s: any) => s ? `<button class="ref" data-town="${s.id}">${esc(s.name)}</button>` : 'nieznana';
export const nation = (n: any) => n ? `<button class="ref" data-nation="${n.id}">${esc(n.name)}</button>` : 'nieznany';
export const person = (p: any) => p ? `<button class="ref" data-person="${p.id}">${esc(p.name)}</button>` : '';

/** Tone drives the colour of an event's mark: good, bad, war or plain. */
export function event(e: any): { tone: 'good' | 'bad' | 'war' | 'plain'; art: string; html: string } {
  const s = town(e.s), s2 = town(e.s2), n = nation(e.n), n2 = nation(e.n2), v = e.val, who = esc(e.who);
  const E: Record<string, () => [any, string, string]> = {
    WorldBegan: () => ['plain', 'banner', 'Pierwsi ludzie wyruszają w świat'],
    Founded: () => ['good', 'house1', `Powstaje osada ${s}${e.s2 ? `, założona przez ludzi z osady ${s2}` : ''} (${people(v)})`],
    Abandoned: () => ['bad', 'ruin', `Osada ${s} pustoszeje`],
    SettlersLeft: () => ['plain', 'banner', `Z osady ${s} wyrusza ${people(v)}, by założyć nową`],
    FamilyMoved: () => ['plain', 'cart', `Rodzina (${who}) opuszcza osadę ${s} i idzie do osady ${s2}`],
    NationFounded: () => ['good', 'capital', `Rodzi się naród ${n} ze stolicą ${s}. Na czele: ${who}`],
    NationJoined: () => ['good', 'banner', `Osada ${s} dołącza do narodu ${n}`],
    Seceded: () => ['war', 'banner', `Osada ${s} zrywa z narodem ${n}${e.n2 ? ` i wraca do narodu ${n2}` : ''}`],
    NationFell: () => ['bad', 'ruin', `Naród ${n} przestaje istnieć`],
    WarDeclared: () => ['war', 'swords', `Naród ${n} wypowiada wojnę narodowi ${n2}`],
    ArmyMarched: () => ['war', 'soldier', `Z osady ${s} wyrusza wojsko (${people(v)}) na osadę ${s2}`],
    BattleWon: () => ['war', 'swords', `Bitwa o osadę ${s2}: obrona pada, ginie ${people(v)}`],
    BattleLost: () => ['war', 'castle', `Osada ${s2} odpiera atak, ginie ${people(v)}`],
    Captured: () => ['war', 'banner', `Naród ${n} zajmuje osadę ${s}${e.n2 ? `, dotąd należącą do narodu ${n2}` : ''}`],
    Peace: () => ['good', 'shrine', `Pokój między narodami ${n} i ${n2}. Wojna pochłonęła ${plural(v, 'życie', 'życia', 'żyć')}`],
    DroughtBegan: () => ['bad', 'cactus', 'Nadchodzi susza'],
    DroughtEnded: () => ['good', 'birch', 'Wracają deszcze, susza się kończy'],
    FamineBegan: () => ['bad', 'hungry', `W osadzie ${s} zaczyna się głód`],
    FamineEnded: () => ['good', 'sack', `Koniec głodu w osadzie ${s}${v ? `, zmarło ${people(v)}` : ''}`],
    PlagueBegan: () => ['bad', 'ill', e.s2 ? `Zaraza dociera do osady ${s} z osady ${s2}` : `W osadzie ${s} wybucha zaraza`],
    PlagueEnded: () => ['good', 'elder', `Zaraza opuszcza osadę ${s}${v ? `, zmarło ${people(v)}` : ', nikt nie zmarł'}`],
    TradeOpened: () => ['good', 'cart', `Osady ${s} i ${s2} zaczynają handlować`],
    Relief: () => ['good', 'sack', `Osada ${s} wysyła żywność głodującej osadzie ${s2}`],
    RulerDied: () => ['plain', 'elder', `Umiera głowa narodu ${n} po ${plural(v, 'roku', 'latach', 'latach')} rządów`],
    RulerCrowned: () => ['plain', 'capital', v ? `W narodzie ${n} władzę dziedziczy ${who}` : `W narodzie ${n} władzę przejmuje nowy ród. Na czele: ${who}`],
    Built: () => ['good', KIND_ART[v], `W osadzie ${s} staje ${KINDS[v]?.toLowerCase()}`],
    ArtBorn: () => ['good', ART_ART[v], BORN[v](s)],
    ArtSpread: () => ['good', ART_ART[v], `Nowa umiejętność w osadzie ${s}: ${ARTS[v]}`],
    ArtLost: () => ['bad', 'ruin', `W osadzie ${s} przepada umiejętność: ${ARTS[v]}`],
    ArtGone: () => ['bad', 'ruin', `Świat zapomina umiejętność: ${ARTS[v]}. Ostatnia znała ją osada ${s}`],
    Landfall: () => ['good', 'boat', `Ludzie z osady ${s2} docierają na bezludny ląd i zakładają osadę ${s}`],
    ShipLost: () => ['bad', 'boat', `Łódź z osady ${s} ginie na morzu, tonie ${people(v)}`],
    TongueBorn: () => ['plain', 'elder', `Mowa osady ${s} oddala się od reszty tak bardzo, że to już osobny język: ${who}`],
    TongueGone: () => ['bad', 'ruin', `Milknie język ${who}. Ostatnia mówiła nim osada ${s}`],
    CreedBorn: () => ['plain', 'shrine', `W osadzie ${s} rodzi się nowa wiara: ${who}`],
    Schism: () => ['war', 'shrine', `Rozłam w wierze: osada ${s} idzie za nowym odłamem, ${who}`],
    CreedTaken: () => ['plain', 'shrine', `Większość w osadzie ${s} wyznaje teraz ${who}`],
    CreedGone: () => ['bad', 'ruin', `Umiera ostatni wyznawca. Wiara ${who} przechodzi do historii`],
    Contact: () => ['good', 'boat', `Dwa lądy spotykają się po raz pierwszy: ludzie z osady ${s} stają w osadzie ${s2}`],
    Tamed: () => ['good', BREED_ART(v), `${BRED[v]} pierwszą na świecie dobrą hodowlaną odmianę w osadzie ${s}`],
    SeedsCame: () => ['good', BREED_ART(v), `Do osady ${s} trafia nowy gatunek z osady ${s2}: ${BREEDS[v]}`],
    ClimateTurn: () => [v < 0 ? 'bad' : 'plain', v < 0 ? 'pine' : 'cactus', v < 0 ? 'Klimat zaczyna się ochładzać. Zimy będą coraz dłuższe' : 'Klimat zaczyna się ocieplać'],
    Exodus: () => ['bad', 'cart', `Cała osada ${s} (${people(v)}) porzuca domy i szuka lepszej ziemi`],
    ArchiveLost: () => ['bad', 'tablet', `W zdobytej osadzie ${s} przepadają zapiski`],
    Milestone: () => ['good', 'house3', `Osada ${s} liczy już ${people(v)}`],
  };
  const [tone, art, html] = E[e.what]?.() ?? ['plain', 'banner', esc(e.what)];
  return { tone, art, html };
}
const SHORT: Record<string, string> = {
  DroughtBegan: 'susza', FamineBegan: 'głód', PlagueBegan: 'zaraza', WarDeclared: 'wojna', BattleWon: 'przegrana obrona', BattleLost: 'odparty atak', Captured: 'podbój', Seceded: 'secesja', SettlersLeft: 'wyprawa osadników',
  RulerDied: 'śmierć władcy', RulerCrowned: 'zmiana dynastii', PlagueEnded: 'niedawna zaraza', Founded: 'założenie osady', ClimateTurn: 'zmiana klimatu', Exodus: 'wielka wędrówka', Contact: 'spotkanie lądów', Schism: 'rozłam w wierze', WorldBegan: 'początek świata',
};
export const cause = (e: any) => e ? `${SHORT[e.what] ?? 'wcześniejsze zdarzenie'}${e.s && e.what !== 'WorldBegan' ? ` (${esc(e.s.name)})` : ''}` : '';

export const LIFE = [() => 'przychodzi na świat', () => 'wkracza w dorosłość', (n: string) => `ślub, druga połowa: ${n}`, (n: string) => `rodzi się dziecko: ${n}`, (n: string) => `przeprowadzka do osady ${n}`, (n: string) => `współtworzy osadę ${n}`,
  (n: string) => `walczy w bitwie o osadę ${n}`, () => 'przeżywa zarazę', (n: string) => `obejmuje rządy w narodzie ${n}`, (n: string) => `żegna swoją drugą połowę: ${n}`, (n: string) => `przeciera szlak handlowy do osady ${n}`];
