//! Speech, customs and faith. All three spread the way know-how does: people copy those around
//! them, never quite exactly. Villages that seldom meet drift apart; languages and faiths are
//! names given to groups that have become different.

use crate::model::*;
use crate::Sim;
use std::collections::BTreeMap;

/// Beyond this distance a way of speaking counts as another language.
const APART: f32 = 0.34;

fn gap<const N: usize>(a: &[f32; N], b: &[f32; N]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum::<f32>().sqrt()
}
/// Moves `a` towards `b` by `k`; a negative `k` sets them apart.
fn lean<const N: usize>(a: &mut [f32; N], b: &[f32; N], k: f32) {
    for (x, y) in a.iter_mut().zip(b) { *x += (y - *x) * k; }
}
fn tame(c: &mut [f32; CUSTOMS]) { for v in c { *v = v.clamp(0.0, 1.0); } }

impl Sim {
    /// How well two towns follow each other's speech, 0..1.
    pub fn understanding(&self, a: usize, b: usize) -> f32 {
        (1.0 - gap(&self.settlements[a].speech, &self.settlements[b].speech) / 0.8).clamp(0.0, 1.0)
    }
    /// How much two towns feel alike, 0..1: speech, customs and faith.
    pub fn affinity(&self, a: usize, b: usize) -> f32 {
        let (x, y) = (&self.settlements[a], &self.settlements[b]);
        let faith = if x.creed == NONE16 || y.creed == NONE16 { 0.5 } else if x.creed == y.creed { 0.5 + 0.5 * x.devout.min(y.devout) } else { 0.5 - 0.5 * x.devout.min(y.devout) };
        let manners = (1.0 - gap(&x.custom, &y.custom) / 0.7).max(0.0);
        self.understanding(a, b) * 0.38 + faith * 0.34 + manners * 0.28
    }

    /// Two people of one town talk: speech and manners rub off, and now and then a conviction.
    pub(crate) fn rub_off(&mut self, i: usize, j: usize, s: usize) {
        let (a, b) = (self.agents[i].speech, self.agents[j].speech);
        let (ca, cb) = (self.agents[i].custom, self.agents[j].custom);
        lean(&mut self.agents[i].speech, &b, 0.16);
        lean(&mut self.agents[j].speech, &a, 0.16);
        lean(&mut self.agents[i].custom, &cb, 0.12);
        lean(&mut self.agents[j].custom, &ca, 0.12);
        // Everyone would like to sound a bit like the person people talk about.
        if let Some(k) = self.slot(self.settlements[s].star) {
            if k != i && self.rng.chance(0.45) {
                let (sp, cu) = (self.agents[k].speech, self.agents[k].custom);
                lean(&mut self.agents[i].speech, &sp, 0.35);
                lean(&mut self.agents[i].custom, &cu, 0.30);
            }
        }
        self.persuade(i, j, 1.0);
        self.persuade(j, i, 1.0);
    }

    /// `i` tries to win `j` over.
    fn persuade(&mut self, i: usize, j: usize, ease: f32) {
        let (mine, theirs) = (self.agents[i].creed, self.agents[j].creed);
        if mine == NONE16 { return; }
        if mine == theirs {
            // Talking to fellow believers keeps the faith warm.
            let z = &mut self.agents[j].zeal;
            *z = (*z + 0.02).min(1.0);
            return;
        }
        let c = &self.creeds[mine as usize];
        let hold = if theirs == NONE16 { 0.25 } else { self.agents[j].zeal * (0.6 + 0.4 * self.creeds[theirs as usize].strict) };
        // Most people side with the majority around them.
        let town = self.settlements.get(self.agents[j].settlement as usize);
        let crowd = town.map_or(1.0, |t| if t.creed == mine { 0.6 + t.devout } else if t.creed == NONE16 { 0.9 } else { 0.9 - 0.8 * t.devout });
        let p = self.agents[i].zeal * (0.15 + 0.85 * c.mission) * 0.16 * crowd * (1.0 - hold).max(0.02) * ease;
        if self.rng.chance(p) {
            self.agents[j].creed = mine;
            self.agents[j].zeal = 0.45;
            self.totals.converts += 1;
        } else if theirs != NONE16 {
            self.agents[j].zeal = (self.agents[j].zeal - 0.01).max(0.05);
        }
    }

    /// A child speaks, behaves and believes like its parents, almost.
    pub(crate) fn bring_up(&mut self, c: usize, m: usize, f: usize) {
        let (ma, fa) = (&self.agents[m], &self.agents[f]);
        let (mut sp, mut cu) = (ma.speech, ma.custom);
        lean(&mut sp, &fa.speech, 0.4);
        lean(&mut cu, &fa.custom, 0.5);
        let from = if ma.creed == NONE16 || (fa.creed != NONE16 && fa.zeal > ma.zeal) { fa.creed } else { ma.creed };
        let resist = (ma.resist + fa.resist) * 0.5;
        for v in &mut sp { *v += self.rng.bell() * 0.03; }
        for v in &mut cu { *v += self.rng.bell() * 0.05; }
        tame(&mut cu);
        let resist = (resist + self.rng.bell() * 0.07).clamp(0.0, 1.0);
        let a = &mut self.agents[c];
        a.speech = sp;
        a.custom = cu;
        a.creed = from;
        a.zeal = 0.45;
        a.resist = resist;
    }

    /// Travellers from `home` spend some days in `host`. `ease` scales how much comes of it.
    pub(crate) fn mingle_abroad(&mut self, guests: &[Id], home: usize, host: usize, ease: f32) {
        if home == host || self.settlements[host].members.is_empty() { return; }
        // People imitate those already much like themselves, and the better-off among them;
        // that is what lets borders between peoples form and last.
        let alike = self.affinity(home, host);
        let ease = ease * alike * alike;
        // The better-off are copied more readily.
        let shine = ((self.settlements[home].welfare - self.settlements[host].welfare) / 60.0).clamp(-0.6, 0.6);
        let grasp = 0.3 + 0.7 * self.understanding(home, host);
        let open = [self.settlements[home].custom[OPEN], self.settlements[host].custom[OPEN]];
        let (hs, hc) = (self.settlements[host].speech, self.settlements[host].custom);
        for g in guests {
            let Some(i) = self.slot(*g) else { continue };
            lean(&mut self.agents[i].speech, &hs, 0.05 * ease);
            lean(&mut self.agents[i].custom, &hc, 0.05 * ease * (0.4 + open[0]) * (1.0 - shine));
            for k in 0..4 {
                let n = self.settlements[host].members.len();
                let id = if k == 0 { self.settlements[host].star } else { self.settlements[host].members[self.rng.below(n)] };
                let Some(j) = self.slot(id) else { continue };
                if self.agents[j].settlement as usize != host || !self.agents[j].adult(self.tick) { continue; }
                let (sp, cu) = (self.agents[i].speech, self.agents[i].custom);
                lean(&mut self.agents[j].speech, &sp, 0.045 * ease * (1.0 + shine));
                lean(&mut self.agents[j].custom, &cu, 0.05 * ease * (0.4 + open[1]) * (1.0 + shine));
                self.persuade(i, j, 1.6 * grasp * (0.4 + open[1]) * ease);
                self.persuade(j, i, 1.2 * grasp * (0.4 + open[0]) * ease);
            }
        }
    }

    /// Takes the measure of a town: how people speak, what they hold proper, what they believe.
    pub(crate) fn take_stock_of_minds(&mut self, s: usize, round: usize) {
        let (mut sp, mut cu) = ([0.0; SOUNDS], [0.0; CUSTOMS]);
        let mut faiths: BTreeMap<u16, (u32, f32)> = BTreeMap::new();
        let mut n = 0.0;
        for id in &self.settlements[s].members {
            let Some(a) = self.agent(*id) else { continue };
            for k in 0..SOUNDS { sp[k] += a.speech[k]; }
            for k in 0..CUSTOMS { cu[k] += a.custom[k]; }
            if a.creed != NONE16 { let f = faiths.entry(a.creed).or_default(); f.0 += 1; f.1 += a.zeal; }
            n += 1.0;
        }
        if n == 0.0 { return; }
        let top = faiths.iter().max_by_key(|f| (f.1 .0, std::cmp::Reverse(*f.0))).map(|f| (*f.0, f.1 .0 as f32 / n));
        let old = self.settlements[s].creed;
        let town = &mut self.settlements[s];
        town.speech = sp.map(|v| v / n);
        town.custom = cu.map(|v| v / n);
        let new = top.filter(|t| t.1 > if t.0 == old { 0.35 } else { 0.5 });
        (town.creed, town.devout) = new.map_or((NONE16, 0.0), |t| (t.0, t.1));
        let now = town.creed;
        if now != old && now != NONE16 && self.creeds[now as usize].seat != s as u16 {
            let (tile, name) = (self.settlements[s].tile, self.creeds[now as usize].name.clone());
            self.log(What::CreedTaken, None, tile, |e| { e.s = s as u16; e.who = name; e.val = now as f32; });
        }
        if round % 30 == 0 || self.slot(self.settlements[s].star).is_none() { self.new_star(s); }
        if round % 10 == 0 || self.settlements[s].tongue == NONE16 { self.name_tongue(s); }
        if round % 5 == 0 { self.prophets(s); }
    }

    /// Every year someone else sets the tone, with a few odd habits of their own.
    fn new_star(&mut self, s: usize) {
        let n = self.settlements[s].members.len();
        let mut best = (-1.0, NOBODY);
        for _ in 0..5 {
            let id = self.settlements[s].members[self.rng.below(n)];
            let Some(a) = self.agent(id) else { continue };
            let v = if a.adult(self.tick) { a.wealth.min(80.0) / 80.0 + a.sociable + a.bold * 0.5 } else { -0.5 };
            if v > best.0 { best = (v, id); }
        }
        self.settlements[s].star = best.1;
        let Some(i) = self.slot(best.1) else { return };
        let k = self.rng.below(SOUNDS);
        self.agents[i].speech[k] += self.rng.bell() * 0.30;
        let k = self.rng.below(CUSTOMS);
        self.agents[i].custom[k] += self.rng.bell() * 0.26;
        // Where neighbours are hated, being unlike them is a point of pride.
        let foe = self.settlements[s].near.iter().map(|(o, _)| (self.bond(s as u16, *o), *o)).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((bond, o)) = foe {
            if bond < -30.0 {
                let (sp, cu) = (self.settlements[o as usize].speech, self.settlements[o as usize].custom);
                let away = |d: f32| -(0.09 / d.max(0.09)).min(0.5);
                let (ds, dc) = (gap(&self.agents[i].speech, &sp), gap(&self.agents[i].custom, &cu));
                lean(&mut self.agents[i].speech, &sp, away(ds));
                lean(&mut self.agents[i].custom, &cu, away(dc));
            }
        }
        tame(&mut self.agents[i].custom);
    }

    /// Finds the language a town speaks now, and names a new one when none fits any more.
    fn name_tongue(&mut self, s: usize) {
        let (speech, old, tile) = { let t = &self.settlements[s]; (t.speech, t.tongue, t.tile) };
        if old != NONE16 && gap(&self.tongues[old as usize].speech, &speech) < APART { return; }
        let near = self.tongues.iter().enumerate().filter(|t| t.1.alive).map(|(k, t)| (gap(&t.speech, &speech), k)).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((d, k)) = near { if d < APART * 0.8 { self.settlements[s].tongue = k as u16; return; } }
        let taken = &self.tongues;
        let name = crate::names::tongue(&mut self.rng, &mut |n| taken.iter().any(|t| t.name == n));
        let id = self.tongues.len() as u16;
        let hue = ((id as u32 * 137 + 40) % 360) as u16;
        self.tongues.push(Tongue { name: name.clone(), speech, parent: old, since: self.tick, town: s as u16, hue, speakers: 0, peak: 0, alive: true });
        self.settlements[s].tongue = id;
        if old != NONE16 { self.log(What::TongueBorn, None, tile, |e| { e.s = s as u16; e.who = name; e.val = id as f32; }); }
    }

    /// Hard times and empty hearts make people listen to someone with a new answer.
    fn prophets(&mut self, s: usize) {
        let town = &self.settlements[s];
        let heads = town.members.len();
        if heads < 25 { return; }
        let hurt = town.wound.filter(|w| self.tick - w.1 < YEAR * 2);
        let mut p = 0.0040 * if hurt.is_some() { 3.0 } else { 1.0 };
        let old = town.creed;
        if old != NONE16 {
            // Breaking away takes distance: from the holy town, its language or its rulers.
            let seat = self.creeds[old as usize].seat as usize;
            if seat == s { return; }
            let far = &self.settlements[seat];
            let lost = if !far.alive || far.creed != old { 0.5 } else { 0.0 };
            let apart = (1.0 - self.understanding(s, seat)) + if far.nation != town.nation { 0.35 } else { 0.0 } + lost + if self.at_war(far.nation, town.nation) { 0.6 } else { 0.0 };
            p *= apart * (0.5 + self.creeds[old as usize].peak as f32 / 500.0).min(1.5);
        }
        if !self.rng.chance(p) { return; }
        let n = self.rng.below(heads);
        let Some(i) = self.slot(self.settlements[s].members[n]) else { return };
        if !self.agents[i].adult(self.tick) || self.agents[i].group != NONE16 { return; }
        let from = self.agents[i].creed;
        let taken = &self.creeds;
        let name = crate::names::creed(&mut self.rng, &mut |n| taken.iter().any(|t| t.name == n));
        const FORBID: [Action; 5] = [Action::Fish, Action::Herd, Action::Trap, Action::Smith, Action::Mine];
        let mut c = Creed {
            name: name.clone(), founder: self.full_name(&self.agents[i]), parent: from, since: self.tick, seat: s as u16, hue: ((self.creeds.len() * 137 + 200) % 360) as u16,
            strict: self.rng.f(), mission: self.rng.f(), taboo: if self.rng.chance(0.45) { FORBID[self.rng.below(5)] } else { Action::Idle }, believers: 0, peak: 0, alive: true,
        };
        if from != NONE16 {
            // Heirs of a faith keep most of it and quarrel about the rest.
            let p = &self.creeds[from as usize];
            c.strict = (p.strict + (c.strict - 0.5) * 0.7).clamp(0.0, 1.0);
            c.mission = (p.mission + (c.mission - 0.5) * 0.7).clamp(0.0, 1.0);
            if self.rng.chance(0.65) { c.taboo = p.taboo; }
        }
        let id = self.creeds.len() as u16;
        self.creeds.push(c);
        self.agents[i].creed = id;
        self.agents[i].zeal = 1.0;
        // The first to follow are friends, and those who had been waiting for it.
        for m in self.settlements[s].members.clone() {
            let Some(j) = self.slot(m) else { continue };
            let friend = self.agents[j].friends.iter().any(|f| f.0 == self.agents[i].id && f.1 > 15.0);
            let yes = if friend { 0.8 } else if hurt.is_some() { 0.45 } else { 0.25 };
            if self.rng.chance(yes * (1.0 - self.agents[j].zeal * 0.5)) { self.agents[j].creed = id; self.agents[j].zeal = 0.7; }
        }
        let (tile, cause, who) = (self.settlements[s].tile, hurt.map(|h| h.0), self.creeds[id as usize].name.clone());
        self.log(if from == NONE16 { What::CreedBorn } else { What::Schism }, cause, tile, |e| { e.s = s as u16; e.who = who; e.val = id as f32; });
    }

    /// Yearly head count of languages and faiths.
    pub(crate) fn count_minds(&mut self) {
        let mut speakers = vec![0u32; self.tongues.len()];
        let mut sum = vec![[0f32; SOUNDS]; self.tongues.len()];
        let mut last = vec![NONE16; self.tongues.len()];
        for t in self.settlements.iter().filter(|t| t.alive && t.tongue != NONE16) {
            let (k, n) = (t.tongue as usize, t.members.len());
            speakers[k] += n as u32;
            for i in 0..SOUNDS { sum[k][i] += t.speech[i] * n as f32; }
            last[k] = t.id;
        }
        for k in 0..self.tongues.len() {
            let t = &mut self.tongues[k];
            t.speakers = speakers[k];
            t.peak = t.peak.max(speakers[k]);
            if speakers[k] > 0 {
                for i in 0..SOUNDS { t.speech[i] = sum[k][i] / speakers[k] as f32; }
                t.town = last[k];
            } else if t.alive {
                t.alive = false;
                let (name, town) = (t.name.clone(), t.town);
                let tile = self.settlements[town as usize].tile;
                self.log(What::TongueGone, None, tile, |e| { e.s = town; e.who = name; e.val = k as f32; });
            }
        }
        let mut believers = vec![0u32; self.creeds.len()];
        for a in self.agents.iter().filter(|a| a.alive && a.creed != NONE16) { believers[a.creed as usize] += 1; }
        for k in 0..self.creeds.len() {
            let c = &mut self.creeds[k];
            c.believers = believers[k];
            c.peak = c.peak.max(believers[k]);
            if believers[k] == 0 && c.alive {
                c.alive = false;
                let (name, seat, great) = (c.name.clone(), c.seat, c.peak >= 60);
                let tile = self.settlements[seat as usize].tile;
                if great { self.log(What::CreedGone, None, tile, |e| { e.s = seat; e.who = name; e.val = k as f32; }); }
            }
        }
    }
}
