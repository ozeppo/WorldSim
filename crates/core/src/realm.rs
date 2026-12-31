//! Nations: founding, rulers, unrest, diplomacy and war.

use crate::model::*;
use crate::Sim;

impl Sim {
    pub fn at_war(&self, a: u16, b: u16) -> bool {
        a != b && self.wars.iter().any(|w| !w.over && ((w.a == a && w.b == b) || (w.a == b && w.b == a)))
    }
    pub fn towns_of(&self, n: u16) -> impl Iterator<Item = &Settlement> + '_ { self.settlements.iter().filter(move |s| s.alive && s.nation == n) }

    pub(crate) fn update_nations(&mut self) {
        self.crumble();
        for b in self.bonds.values_mut() {
            b.trade *= 0.985;
            b.contested *= 0.97;
        }
        for s in 0..self.settlements.len() {
            if self.settlements[s].alive { self.politics(s); }
        }
        for n in 0..self.nations.len() {
            if self.nations[n].alive { self.reign(n); }
        }
        if self.cfg.war {
            for n in 0..self.nations.len() {
                if self.nations[n].alive { self.consider_war(n as u16); }
            }
            for w in 0..self.wars.len() {
                if !self.wars[w].over { self.campaign(w); }
            }
        }
    }

    /// One settlement's stance: found a nation, join one, or break away.
    fn politics(&mut self, s: usize) {
        let t = self.tick;
        let id = s as u16;
        let near = self.settlements[s].near.clone();
        for (o, _) in &near {
            let (x, y) = (self.settlements[s].nation, self.settlements[*o as usize].nation);
            let drift = if x != NONE16 && x == y { (28.0 + 24.0 * self.affinity(s, *o as usize) - self.bond(id, *o)) * 0.04 } else {
                let contested = self.bonds.get(&Self::bond_key(id, *o)).map_or(0.0, |b| b.contested);
                -self.bond(id, *o) * 0.012 - (contested * 0.02).min(1.4) + (self.affinity(s, *o as usize) - 0.70) * 1.5
            };
            self.sway(id, *o, drift);
        }
        let town = &self.settlements[s];
        let (heads, tile) = (town.members.len(), town.tile);
        if town.nation == NONE16 {
            if heads >= 42 && town.welfare > 50.0 && t - town.founded > YEAR * 4 && self.rng.chance(0.12) {
                self.crown(s);
                return;
            }
            let offer = near.iter().filter(|(o, d)| self.settlements[*o as usize].nation != NONE16 && *d < 48)
                .map(|(o, d)| (self.bond(id, *o) - *d as f32 * 0.3 + self.settlements[*o as usize].welfare * 0.2 + (self.affinity(s, *o as usize) - 0.6) * 30.0, *o)).max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((v, o)) = offer {
                if v > 26.0 && heads < 45 && self.settlements[s].unrest < 40.0 && self.rng.chance(0.2) {
                    let n = self.settlements[o as usize].nation;
                    self.settlements[s].nation = n;
                    self.log(What::NationJoined, None, tile, |e| { e.s = id; e.n = n; });
                }
            }
            return;
        }
        let n = town.nation;
        let capital = self.nations[n as usize].capital;
        if capital == id { return; }
        let d = self.world.dist(tile as usize, self.settlements[capital as usize].tile as usize);
        let conquered = town.old_nation != NONE16 && town.old_nation != n;
        // A town that speaks and prays differently from the capital feels ruled by strangers.
        let alien = (0.55 - self.affinity(s, capital as usize)).max(0.0) * 6.0;
        // Distance, sheer size and memories of the old flag strain a realm.
        let size = self.towns_of(n).count() as f32;
        self.settlements[s].unrest += ((d - 30.0).max(0.0) * 0.10).min(5.0) + ((size - 9.0).max(0.0) * 0.22).min(3.0) + if conquered { 5.5 } else { 0.0 } + alien;
        if conquered && self.rng.chance(0.015) { self.settlements[s].old_nation = NONE16; }
        if self.settlements[s].unrest >= 80.0 && heads >= 20 && self.rng.chance(0.12) {
            let old = self.settlements[s].old_nation;
            let back = conquered && old != NONE16 && self.nations[old as usize].alive;
            let cause = self.settlements[s].famine.or(self.settlements[s].wound.filter(|w| t - w.1 < YEAR * 3).map(|w| w.0));
            self.settlements[s].nation = if back { old } else { NONE16 };
            self.settlements[s].old_nation = NONE16;
            self.settlements[s].unrest = 15.0;
            let e = self.log(What::Seceded, cause, tile, |e| { e.s = id; e.n = n; e.n2 = if back { old } else { NONE16 }; });
            self.settlements[s].wound = Some((e, t));
            for o in self.towns_of(n).map(|x| x.id).collect::<Vec<_>>() {
                self.sway(id, o, -45.0);
                self.bonds.entry(Self::bond_key(id, o)).or_default().last = Some(e);
            }
            self.lost_settlement(n, id);
        }
    }

    fn crown(&mut self, s: usize) {
        let n = self.nations.len() as u16;
        let nations = &self.nations;
        let name = crate::names::nation(&mut self.rng, &mut |x| nations.iter().any(|n| n.name == x));
        let (leader, tile, cause) = { let town = &self.settlements[s]; (town.leader, town.tile, None) };
        let who = self.agent(leader).map(|a| self.full_name(a)).unwrap_or_default();
        let dynasty = self.agent(leader).map_or(0, |a| a.family);
        self.nations.push(Nation {
            id: n, alive: true, name, founded: self.tick, capital: s as u16, ruler: leader, ruler_since: self.tick, dynasty,
            // Golden-angle steps keep neighbouring nations' colours apart.
            hue: ((n as u32 * 137 + self.cfg.seed % 360) % 360) as u16, weary: 0.0,
        });
        self.families[dynasty as usize].rulers += 1;
        self.settlements[s].nation = n;
        self.log(What::NationFounded, cause, tile, |e| { e.s = s as u16; e.n = n; e.who = who; });
        let t = self.tick;
        if let Some(i) = self.slot(leader) { self.agents[i].tell(t, Life::Ruler, n as u32); }
        // Daughter settlements on good terms come along.
        for o in 0..self.settlements.len() {
            let x = &self.settlements[o];
            let kin = x.parent == Some(s as u16) || self.settlements[s].parent == Some(o as u16);
            if x.alive && x.nation == NONE16 && kin && self.bond(s as u16, o as u16) > 15.0 { self.settlements[o].nation = n; }
        }
    }

    fn reign(&mut self, n: usize) {
        let t = self.tick;
        self.nations[n].weary = (self.nations[n].weary - 2.5).max(0.0);
        let ruler = self.nations[n].ruler;
        if self.slot(ruler).is_some() { return; }
        let capital = self.nations[n].capital as usize;
        let tile = self.settlements[capital].tile;
        let dynasty = self.nations[n].dynasty;
        let died = {
            let reigned = (t - self.nations[n].ruler_since) as f32 / YEAR as f32;
            self.log(What::RulerDied, None, tile, |e| { e.n = n as u16; e.val = reigned.max(1.0); })
        };
        // The crown passes to a child, then to kin in their prime; failing that, to the wealthiest.
        let subjects: Vec<Id> = self.towns_of(n as u16).flat_map(|s| s.members.iter().copied()).collect();
        let rank = |a: &Agent| if a.family == dynasty { 1000.0 - (a.age(t) - 32.0).abs() + if a.mother == ruler || a.father == ruler { 100.0 } else { 0.0 } } else { a.wealth.min(500.0) };
        let heir = subjects.iter().filter_map(|i| self.agent(*i)).filter(|a| a.adult(t)).max_by(|a, b| rank(a).total_cmp(&rank(b))).map(|a| (a.id, a.family, self.full_name(a)));
        let Some((id, family, who)) = heir else { return };
        let kept = family == dynasty;
        self.nations[n].ruler = id;
        self.nations[n].ruler_since = t;
        self.nations[n].dynasty = family;
        self.families[family as usize].rulers += 1;
        let i = self.slot(id).unwrap();
        self.agents[i].tell(t, Life::Ruler, n as u32);
        let e = self.log(What::RulerCrowned, Some(died), tile, |e| { e.n = n as u16; e.who = who; e.val = kept as u8 as f32; });
        if !kept {
            // A new dynasty unsettles the provinces.
            for s in self.towns_of(n as u16).map(|s| s.id as usize).collect::<Vec<_>>() {
                if s != capital {
                    self.settlements[s].unrest += self.rng.range(5.0, 35.0);
                    self.settlements[s].wound = Some((e, t));
                }
            }
        }
    }

    /// Tidies up after a nation loses a settlement: new capital, or the end.
    pub(crate) fn lost_settlement(&mut self, n: u16, s: u16) {
        let next = self.towns_of(n).max_by_key(|s| s.members.len()).map(|s| s.id);
        match next {
            Some(c) => if self.nations[n as usize].capital == s { self.nations[n as usize].capital = c; },
            None => {
                self.nations[n as usize].alive = false;
                for w in &mut self.wars { if w.a == n || w.b == n { w.over = true; } }
                let cause = self.settlements[s as usize].wound.map(|w| w.0);
                let tile = self.settlements[s as usize].tile;
                self.log(What::NationFell, cause, tile, |e| { e.n = n; e.s = s; });
            }
        }
    }

    pub fn strength(&self, n: u16) -> f32 {
        self.towns_of(n).map(|s| s.adults as f32 * (0.6 + 0.4 * (s.stock[WEAPONS] / (s.adults as f32 * 0.2).max(1.0)).min(1.5))).sum()
    }

    /// Hunger, border quarrels, old grudges and a bold ruler add up; trade and weariness hold back.
    fn consider_war(&mut self, n: u16) {
        let t = self.tick;
        if self.wars.iter().any(|w| !w.over && (w.a == n || w.b == n)) || self.nations[n as usize].weary > 20.0 { return; }
        let bold = self.agent(self.nations[n as usize].ruler).map_or(0.5, |a| a.bold);
        let mine = self.strength(n);
        let mut best: Option<(f32, u16, u16, Option<EventId>)> = None;
        for town in self.towns_of(n) {
            for &(o, d) in &town.near {
                let other = &self.settlements[o as usize];
                if other.nation == n || !other.alive || self.garrisoned(o) { continue; }
                let Some(b) = self.bonds.get(&Self::bond_key(town.id, o)) else { continue };
                if b.truce_until > t { continue; }
                let theirs = if other.nation == NONE16 { other.adults as f32 } else { self.strength(other.nation) };
                let greed = (town.price[FOOD] - 1.3).clamp(0.0, 3.0) * 11.0 + if other.stock[FOOD] > town.stock[FOOD] { 7.0 } else { 0.0 };
                let score = greed - b.value * 0.55 + b.contested.min(60.0) * 0.45 + (bold * 0.6 + town.custom[VALOUR] * 0.4) * 24.0 + ((mine / theirs.max(1.0)).min(2.5) - 1.0) * 14.0 - b.trade.min(12.0) * 2.4 - d as f32 * 0.25;
                if score > best.map_or(44.0, |b| b.0) {
                    let hunger = town.famine.or(town.drought).or(b.last);
                    best = Some((score, town.id, o, hunger));
                }
            }
        }
        let Some((score, from, to, cause)) = best else { return };
        if !self.rng.chance(((score - 40.0) / 90.0).min(0.5)) { return; }
        let foe = self.settlements[to as usize].nation;
        let tile = self.settlements[to as usize].tile;
        if foe == NONE16 {
            // Lone settlements are simply marched upon.
            self.march(n, from as usize, to, cause);
            return;
        }
        let e = self.log(What::WarDeclared, cause, tile, |e| { e.n = n; e.n2 = foe; e.s = from; e.s2 = to; });
        self.wars.push(War { a: n, b: foe, since: t, event: e, fallen: 0, won: [0, 0], last: t, over: false });
        for (x, y) in self.front(n, foe) { self.sway(x, y, -30.0); }
        self.march(n, from as usize, to, Some(e));
    }

    fn garrisoned(&self, s: u16) -> bool { let x = &self.settlements[s as usize]; x.taken > 0 && self.tick - x.taken < YEAR }

    fn front(&self, a: u16, b: u16) -> Vec<(u16, u16)> {
        self.towns_of(a).flat_map(|s| s.near.iter().filter(|(o, _)| self.settlements[*o as usize].nation == b).map(|(o, _)| (s.id, *o)).collect::<Vec<_>>()).collect()
    }

    fn march(&mut self, n: u16, from: usize, to: u16, cause: Option<EventId>) -> bool {
        let town = &self.settlements[from];
        if town.famine.is_some() && town.stock[FOOD] < 5.0 || town.plague.is_some() { return false; }
        let want = (town.adults as f32 * (0.26 + 0.16 * town.custom[VALOUR])) as usize;
        if want < 6 { return false; }
        let men = self.free_adults(from, want, |a| a.bold * 1.5 + a.health / 100.0 + if a.female { 0.0 } else { 0.7 });
        if men.len() < 6 { return false; }
        for id in &men {
            let i = self.slot(*id).unwrap();
            if self.agents[i].weapon <= 0.0 && self.settlements[from].stock[WEAPONS] >= 1.0 {
                self.settlements[from].stock[WEAPONS] -= 1.0;
                self.agents[i].weapon = self.settlements[from].grade[1].max(0.5);
            }
        }
        let mut cargo = [0.0; GOODS];
        cargo[FOOD] = (men.len() as f32 * 7.0).min(self.settlements[from].stock[FOOD] * 0.3);
        let (count, tile) = (men.len() as f32, self.settlements[from].tile);
        let target = self.settlements[to as usize].tile as usize;
        let sea = if self.world.land[tile as usize] != self.world.land[target] { self.settlements[from].boat } else { 0 };
        if !self.depart(GroupKind::Army, from, to, target, men, cargo, sea, cause) { return false; }
        self.settlements[from].stock[FOOD] -= cargo[FOOD];
        self.log(What::ArmyMarched, cause, tile, |e| { e.n = n; e.s = from as u16; e.s2 = to; e.val = count; });
        true
    }

    /// Sends the next armies of a running war, or ends it.
    fn campaign(&mut self, w: usize) {
        let t = self.tick;
        let (a, b, since, last) = { let w = &self.wars[w]; (w.a, w.b, w.since, w.last) };
        let armies = |sim: &Sim, n: u16| sim.groups.iter().filter(|g| g.alive && g.kind == GroupKind::Army && sim.nation_of(g.from) == n).count();
        let tired = self.nations[a as usize].weary.max(self.nations[b as usize].weary);
        let front = self.front(a, b);
        if armies(self, a) + armies(self, b) == 0 && (tired > 55.0 || t - since > YEAR * 4 || t - last > 260 || front.is_empty()) {
            self.wars[w].over = true;
            let (e, dead, won) = (self.wars[w].event, self.wars[w].fallen, self.wars[w].won);
            let tile = self.settlements[self.nations[a as usize].capital as usize].tile;
            let (x, y) = if won[1] > won[0] { (b, a) } else { (a, b) };
            self.log(What::Peace, Some(e), tile, |e| { e.n = x; e.n2 = y; e.val = dead as f32; });
            for (x, y) in front {
                let bond = self.bonds.entry(Self::bond_key(x, y)).or_default();
                bond.truce_until = t + YEAR * 6;
                bond.contested = 0.0;
                bond.value = bond.value.max(-55.0);
                bond.last = Some(e);
            }
            return;
        }
        for (n, foe) in [(a, b), (b, a)] {
            if armies(self, n) > 0 || self.nations[n as usize].weary > 45.0 || !self.rng.chance(0.4) { continue; }
            let choice = self.front(n, foe).into_iter().filter(|p| !self.garrisoned(p.1)).max_by(|x, y| {
                let v = |p: &(u16, u16)| self.settlements[p.0 as usize].adults as f32 - self.settlements[p.1 as usize].adults as f32 * 0.8 - self.world.dist(self.settlements[p.0 as usize].tile as usize, self.settlements[p.1 as usize].tile as usize) * 0.5;
                v(x).total_cmp(&v(y))
            });
            if let Some((from, to)) = choice {
                let e = self.wars[w].event;
                self.march(n, from as usize, to, Some(e));
            }
        }
    }

    pub(crate) fn siege(&mut self, g: usize, to: usize) {
        let mine = self.nation_of(self.groups[g].from);
        if !self.settlements[to].alive || self.settlements[to].nation == mine { return self.send_home(g); }
        self.groups[g].fighting = 1;
        self.groups[g].defenders = self.guards(to).len() as u32;
        self.groups[g].start_size = self.groups[g].members.len() as u32;
    }

    fn guards(&self, s: usize) -> Vec<usize> {
        let t = self.tick;
        self.settlements[s].members.iter().filter_map(|i| self.slot(*i)).filter(|i| { let a = &self.agents[*i]; a.group == NONE16 && (15.0..62.0).contains(&a.age(t)) }).collect()
    }

    /// One day of battle before a settlement.
    pub(crate) fn fight(&mut self, g: usize) {
        let to = self.groups[g].to as usize;
        if !self.settlements[to].alive { return self.send_home(g); }
        self.groups[g].fighting += 1;
        let guards = self.guards(to);
        let men: Vec<usize> = self.groups[g].members.iter().filter_map(|i| self.slot(*i)).collect();
        let walls = if self.has(to, Kind::Castle) { 1.7 } else { 1.0 };
        let arms = (self.settlements[to].stock[WEAPONS] / guards.len().max(1) as f32).min(1.0);
        let a: f32 = men.iter().map(|i| self.agents[*i].might()).sum::<f32>() * 1.25;
        let d: f32 = guards.iter().map(|i| self.agents[*i].might()).sum::<f32>() * 0.72 * walls * (1.0 + arms);
        let (pa, pd) = (0.075 * d / (a + d).max(0.1), 0.075 * a / (a + d).max(0.1));
        let (mut fa, mut fd) = (0, 0);
        for i in men { if self.rng.chance(pa) { self.kill(i); fa += 1; } }
        for i in guards { if self.rng.chance(pd * 0.7) { self.kill(i); fd += 1; } }
        self.totals.war += fa + fd;
        self.groups[g].fallen += fd;
        let foe = self.settlements[to].nation;
        let from = self.groups[g].from;
        let mine = self.nation_of(from);
        if let Some(w) = self.wars.iter_mut().find(|w| !w.over && ((w.a == mine && w.b == foe) || (w.a == foe && w.b == mine))) {
            w.fallen += fa + fd;
            w.last = self.tick;
        }
        let gr = &self.groups[g];
        let left = gr.members.len() as f32 / gr.start_size.max(1) as f32;
        let held = 1.0 - gr.fallen as f32 / gr.defenders.max(1) as f32;
        if left < 0.62 || gr.fighting > 45 { self.battle_over(g, to, false) } else if held < 0.72 || gr.defenders == 0 { self.battle_over(g, to, true) }
    }

    fn battle_over(&mut self, g: usize, to: usize, won: bool) {
        let t = self.tick;
        let from = self.groups[g].from;
        let (mine, foe, tile) = (self.nation_of(from), self.settlements[to].nation, self.settlements[to].tile);
        let lost = self.groups[g].start_size - self.groups[g].members.len() as u32;
        let dead = (lost + self.groups[g].fallen) as f32;
        let cause = self.groups[g].cause;
        let e = self.log(if won { What::BattleWon } else { What::BattleLost }, cause, tile, |e| { e.s = from; e.s2 = to as u16; e.n = mine; e.n2 = foe; e.val = dead; });
        self.settlements[to].wound = Some((e, t));
        if mine != NONE16 { self.nations[mine as usize].weary += if won { 14.0 } else { 34.0 }; }
        if foe != NONE16 { self.nations[foe as usize].weary += if won { 26.0 } else { 9.0 }; }
        if let Some(w) = self.wars.iter_mut().find(|w| !w.over && ((w.a == mine && w.b == foe) || (w.a == foe && w.b == mine))) {
            w.won[((w.a == mine) != won) as usize] += 1;
        }
        self.sway(from, to as u16, -18.0);
        self.bonds.entry(Self::bond_key(from, to as u16)).or_default().last = Some(e);
        for id in self.groups[g].members.clone() {
            if let Some(i) = self.slot(id) { self.agents[i].tell(t, Life::Fought, to as u32); }
        }
        if won && mine != NONE16 {
            for k in 0..GOODS {
                let loot = self.settlements[to].stock[k] * 0.3;
                self.settlements[to].stock[k] -= loot;
                self.groups[g].cargo[k] += loot;
            }
            self.settlements[to].nation = mine;
            // Clay tablets and scrolls rarely survive a sack.
            if self.settlements[to].archive.iter().any(|w| w.score > 0.0) && self.rng.chance(0.4) {
                self.settlements[to].archive = Default::default();
                self.settlements[to].record *= 0.5;
                self.log(What::ArchiveLost, Some(e), tile, |x| x.s = to as u16);
            }
            if self.settlements[to].old_nation == NONE16 { self.settlements[to].old_nation = foe; }
            if self.settlements[to].old_nation == mine { self.settlements[to].old_nation = NONE16; }
            self.settlements[to].unrest = 40.0;
            self.settlements[to].taken = t;
            let c = self.log(What::Captured, Some(e), tile, |x| { x.s = to as u16; x.n = mine; x.n2 = foe; });
            self.settlements[to].wound = Some((c, t));
            if foe != NONE16 { self.lost_settlement(foe, to as u16); }
        } else if foe == NONE16 {
            self.bonds.entry(Self::bond_key(from, to as u16)).or_default().truce_until = t + YEAR * 3;
        }
        self.send_home(g);
    }
}
