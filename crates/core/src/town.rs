//! Settlements: markets, building plans, hardship, plague and trade offers.

use crate::craft::*;
use crate::model::*;
use crate::world::{NO_BUILDING, NO_OWNER, PATH};
use crate::Sim;

/// Prices when supply just meets need.
const BASE: [f32; GOODS] = [1.0, 0.8, 1.0, 1.8, 4.0, 4.0, 0.7, 1.8, 3.5, 1.6, 5.0, 2.4, 2.2, 3.0];

impl Sim {
    pub fn bond_key(a: u16, b: u16) -> u32 { (a.min(b) as u32) << 16 | a.max(b) as u32 }

    pub(crate) fn sway(&mut self, a: u16, b: u16, by: f32) {
        if a == b { return; }
        let v = &mut self.bonds.entry(Self::bond_key(a, b)).or_default().value;
        *v = (*v + by).clamp(-100.0, 100.0);
    }
    pub fn bond(&self, a: u16, b: u16) -> f32 { self.bonds.get(&Self::bond_key(a, b)).map_or(0.0, |b| b.value) }

    /// How promising a tile is as a new home; negative means unusable.
    fn site_score(&self, c: usize) -> f32 {
        let w = &self.world;
        if !w.buildable(c) || w.owner[c] != NO_OWNER || w.fresh_dist[c] > 4 { return -1.0; }
        let (mut soil, mut wood, mut stone, mut ore, mut open) = (0.0, 0f32, 0f32, 0f32, 0);
        for j in w.tiles_near(c, 7) {
            if w.owner[j] != NO_OWNER { return -1.0; }
            if w.land[j] == w.land[c] && w.buildable(j) { open += 1; }
            soil += w.soil[j];
            wood += w.wood[j];
            stone += w.stone[j].min(60.0);
            ore += w.ore[j].min(40.0);
        }
        if open < 45 { return -1.0; }
        soil + (wood / 30.0).min(22.0) + (stone / 60.0).min(14.0) + (ore / 40.0).min(10.0) - (0.30 - w.mild(c)).max(0.0) * 60.0 - (w.mild(c) - 0.95).max(0.0) * 50.0 + if w.coast[c] { 6.0 } else { 0.0 }
    }

    /// The best of `tries` random sites, near `origin` when given as `(tile, min, max, boat level)`.
    pub(crate) fn find_site(&mut self, origin: Option<(usize, f32, f32, u8)>, tries: usize) -> Option<usize> {
        let mut best = None;
        let mut top = if origin.is_some_and(|o| o.3 > 0) { 36.0 } else { 48.0 };
        for _ in 0..tries {
            let c = match origin {
                None => self.rng.below(self.world.biome.len()),
                Some((o, _, max, _)) => {
                    let (x, y) = self.world.xy(o);
                    let (nx, ny) = (x + self.rng.range(-max, max) as i32, y + self.rng.range(-max, max) as i32);
                    if !self.world.inside(nx, ny) { continue; }
                    self.world.idx(nx, ny)
                }
            };
            let mut score = self.site_score(c);
            if score < 0.0 { continue; }
            // Specks of land are left for seafarers to discover.
            if origin.is_none() && self.world.land_size[self.world.land[c] as usize] < 900 { continue; }
            if let Some((o, min, max, boat)) = origin {
                let d = self.world.dist(o, c);
                if d < min || d > max || !self.world.connected(o, c, boat) { continue; }
                score -= if boat > 0 { d * 0.18 } else { d * 0.35 };
                if self.world.land[c] != self.world.land[o] { score += 26.0; }
            }
            let nearest = self.settlements.iter().filter(|s| s.alive).map(|s| self.world.dist(s.tile as usize, c)).fold(999.0, f32::min);
            if nearest < 15.0 { continue; }
            if origin.is_none() { score += (nearest.min(45.0)) * 0.3; }
            if score > top {
                top = score;
                best = Some(c);
            }
        }
        best
    }

    pub(crate) fn found(&mut self, tile: usize, ids: Vec<Id>, stock: [f32; GOODS], parent: Option<u16>, cause: Option<EventId>) -> usize {
        let s = self.settlements.len();
        let towns = &self.settlements;
        let name = crate::names::settlement(&mut self.rng, &mut |n| towns.iter().any(|t| t.name == n));
        // Distant colonies and those overseas start out on their own.
        let nation = parent.map_or(NONE16, |p| {
            let home = self.settlements[p as usize].tile as usize;
            if self.world.dist(home, tile) < 32.0 && self.world.land[home] == self.world.land[tile] { self.settlements[p as usize].nation } else { NONE16 }
        });
        let mut wound = None;
        let elder = ids.iter().filter_map(|i| self.agent(*i)).max_by(|a, b| b.born.cmp(&a.born)).map(|a| (a.id, self.full_name(a)));
        let (leader, who) = elder.unwrap_or((NOBODY, String::new()));
        let e = self.log(What::Founded, cause, tile as u32, |e| {
            e.s = s as u16;
            e.s2 = parent.unwrap_or(NONE16);
            e.who = who;
            e.val = ids.len() as f32;
        });
        if parent.is_some() { wound = Some((e, self.tick)); }
        self.settlements.push(Settlement {
            id: s as u16, alive: true, name, tile: tile as u32, founded: self.tick, parent, nation, old_nation: NONE16, leader, stock,
            price: BASE, grade: [0.6; 2], welfare: 60.0, tongue: NONE16, creed: NONE16, star: NOBODY, slack: 0.3, custom: [0.5; CUSTOMS],
            shores: self.world.tiles_near(tile, 34).any(|j| self.world.land[j] != 0 && self.world.land[j] != self.world.land[tile] && self.world.land_size[self.world.land[j] as usize] > 60), settlers_after: self.tick + YEAR * 3, wound, ..Default::default()
        });
        let t = self.tick;
        for id in ids {
            if let Some(i) = self.slot(id) {
                self.join(i, s);
                self.agents[i].tell(t, Life::Founded, s as u32);
            }
        }
        self.place(s, Kind::Warehouse, tile, 1.0);
        if let Some(p) = parent {
            self.sway(p, s as u16, 45.0);
            self.settlements[s].tongue = self.settlements[p as usize].tongue;
        }
        self.breed(s, [0.0; 2]);
        self.take_stock_of_minds(s, 1);
        self.survey(s);
        self.meet_neighbours(s);
        self.update_market(s);
        s
    }

    pub(crate) fn join(&mut self, i: usize, s: usize) {
        let a = &mut self.agents[i];
        a.group = NONE16;
        a.settlement = s as u16;
        a.home = NO_BUILDING;
        a.task = Task { building: NO_BUILDING, ..Default::default() };
        let id = a.id;
        self.settlements[s].members.push(id);
    }

    pub(crate) fn place(&mut self, s: usize, kind: Kind, tile: usize, progress: f32) {
        let b = Building { alive: true, ruin: false, kind, tile: tile as u32, settlement: s as u16, progress, level: 1, residents: 0, workers: 0 };
        let id = match self.buildings.iter().position(|b| !b.alive) {
            Some(k) => { self.buildings[k] = b; k }
            None => { self.buildings.push(b); self.buildings.len() - 1 }
        };
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            if dx < kind.size() && dy < kind.size() {
                let (x, y) = self.world.xy(tile);
                if self.world.inside(x + dx, y + dy) {
                    let j = self.world.idx(x + dx, y + dy);
                    self.world.building[j] = id as u32;
                    self.world.wood[j] = 0.0;
                }
            }
        }
        self.settlements[s].buildings.push(id as u32);
        if progress >= 1.0 { self.claim(s, tile, kind.claim()); }
    }

    fn claim(&mut self, s: usize, tile: usize, r: i32) {
        let mut contested: Vec<u16> = Vec::new();
        let tiles: Vec<usize> = self.world.tiles_near(tile, r).collect();
        for j in tiles {
            if self.world.biome[j].is_sea() { continue; }
            match self.world.owner[j] {
                NO_OWNER => self.world.owner[j] = s as u16,
                o if o as usize != s => contested.push(o),
                _ => {}
            }
        }
        contested.sort();
        for o in contested.chunk_by(|a, b| a == b) {
            let n = o.len() as f32;
            if self.settlements[o[0] as usize].nation == self.settlements[s].nation && self.settlements[s].nation != NONE16 { continue; }
            let b = self.bonds.entry(Self::bond_key(s as u16, o[0])).or_default();
            b.contested += n;
            b.value = (b.value - n * 0.35).max(-100.0);
        }
    }

    pub(crate) fn raise(&mut self, b: usize, labour: f32) {
        if self.buildings[b].progress >= 1.0 { return; }
        let kind = self.buildings[b].kind;
        self.buildings[b].progress += labour / kind.labour();
        if self.buildings[b].progress < 1.0 { return; }
        self.buildings[b].progress = 1.0;
        let (s, tile) = (self.buildings[b].settlement as usize, self.buildings[b].tile as usize);
        self.claim(s, tile, kind.claim());
        if matches!(kind, Kind::Shrine | Kind::Castle | Kind::Port | Kind::Smithy) {
            self.log(What::Built, None, tile as u32, |e| { e.s = s as u16; e.val = kind as u8 as f32; });
        }
    }

    /// Maps what can be gathered around the warehouse, nearest first.
    fn survey(&mut self, s: usize) {
        let town = &self.settlements[s];
        let r = 120.0 + (town.members.len() as f32).sqrt() * 9.0;
        let reach = self.paths.reach(&self.world, town.tile as usize, r.min(330.0) as u32);
        let mine = |j: usize| { let o = self.world.owner[j]; o == NO_OWNER || o as usize == s };
        let ours: Vec<(u32, u16)> = reach.iter().filter(|(j, _)| mine(*j as usize)).map(|(j, c)| (*j, *c as u16)).collect();
        let free: Vec<(u32, u16)> = ours.iter().copied().filter(|(j, _)| self.world.building[*j as usize] == NO_BUILDING).collect();
        fn pick(free: &[(u32, u16)], test: impl Fn(usize) -> bool, cap: usize) -> Vec<(u32, u16)> { free.iter().copied().filter(|t| test(t.0 as usize)).take(cap).collect() }
        let w = &self.world;
        let forage = pick(&free, |j| w.food[j] > 1.6, 70);
        let chop = pick(&free, |j| w.wood[j] > 8.0, 40);
        let quarry = pick(&free, |j| w.stone[j] > 5.0, 24);
        let ground = pick(&free, |j| w.buildable(j), 900);
        let dig = pick(&free, |j| w.ore[j] > 5.0 && matches!(w.lode[j] as usize, CLAY | SALT), 24);
        let trap = pick(&free, |j| w.food[j] > 0.7 && crate::people::wild_good(w.biome[j]).is_some(), 40);
        // A handful of veins makes a rich place; a single one is easily overlooked.
        let (mut lodes, mut veins) = (0u32, [0f32; 4]);
        for (j, _) in &ours {
            let j = *j as usize;
            if w.lode[j] == 0 || w.ore[j] <= 5.0 { continue; }
            lodes |= 1 << w.lode[j];
            if let Some(k) = ORES.iter().position(|g| *g == w.lode[j] as usize) { veins[k] += 1.0; }
        }
        let town = &mut self.settlements[s];
        town.rich = veins.map(|v| (v / 45.0).min(1.0));
        town.forage = forage;
        town.chop = chop;
        town.quarry = quarry;
        town.ground = ground;
        town.dig = dig;
        town.trap = trap;
        town.lodes = lodes;
    }

    fn meet_neighbours(&mut self, s: usize) {
        let t = self.settlements[s].tile as usize;
        let mut near: Vec<(u16, u16)> = Vec::new();
        for o in 0..self.settlements.len() {
            if o == s || !self.settlements[o].alive { continue; }
            let d = self.world.dist(t, self.settlements[o].tile as usize);
            let same = self.world.land[t] == self.world.land[self.settlements[o].tile as usize];
            let boat = self.settlements[s].boat.max(self.settlements[o].boat);
            if (same && d < 60.0) || (boat > 0 && d < 45.0 + 14.0 * boat as f32 && self.world.connected(t, self.settlements[o].tile as usize, boat)) { near.push((o as u16, d as u16)); }
        }
        near.sort_by_key(|n| n.1);
        near.truncate(12);
        self.settlements[s].near = near;
    }

    pub(crate) fn update_settlement(&mut self, s: usize) {
        let t = self.tick;
        if self.settlements[s].members.is_empty() { return self.abandon(s); }
        let round = (t / 12) as usize + s;

        // Census.
        let (mut hunger, mut health, mut faith, mut adults, mut housed, mut sick) = (0.0, 0.0, 0.0, 0u32, 0.0, 0u32);
        let members = self.settlements[s].members.clone();
        for id in &members {
            let a = self.agent(*id).expect("members are alive");
            hunger += a.hunger;
            health += a.health;
            faith += a.faith;
            if a.adult(t) { adults += 1; }
            if a.home != NO_BUILDING { housed += 1.0; }
            if a.sick > 0.0 { sick += 1; }
        }
        self.take_stock_of_minds(s, round);
        let n = members.len() as f32;
        let safe = if self.settlements[s].wound.is_some_and(|w| t - w.1 < 90) { 0.0 } else { 1.0 };
        let hunger = hunger / n;
        let fed = (1.0 - (hunger - 30.0).max(0.0) / 55.0).clamp(0.0, 1.0);
        let comfort = { let x = &self.settlements[s]; [GOLD, POTS, FURS, SPICES].iter().map(|g| (x.stock[*g] / x.target[*g].max(0.5)).min(1.0)).sum::<f32>() * 1.5 };
        let welfare = fed * 40.0 + housed / n * 18.0 + health / n * 0.2 + faith / n * 0.10 + safe * 6.0 + comfort - self.settlements[s].freezing * 12.0;
        let beds: u32 = self.settlements[s].buildings.iter().map(|b| &self.buildings[*b as usize]).filter(|b| b.kind == Kind::House && b.progress >= 1.0).map(|b| 3 + b.level as u32 * 2).sum();
        {
            let town = &mut self.settlements[s];
            town.adults = adults;
            town.beds = beds;
            town.hunger = hunger;
            town.welfare += (welfare - town.welfare) * 0.25;
            let spare = town.stock[FOOD] / n;
            town.slack += (((spare - 3.0) / 9.0).clamp(0.0, 1.0) * ((town.welfare - 45.0) / 25.0).clamp(0.0, 1.0) - town.slack) * 0.1;
            town.peak = town.peak.max(members.len() as u32);
            if round % 5 == 0 {
                town.history.push(members.len() as u16);
                if town.history.len() > 160 { let mut k = 0; town.history.retain(|_| { k += 1; k % 2 == 0 }); }
            }
        }
        for m in [100u32, 250, 500, 1000] {
            if self.settlements[s].peak >= m && (members.len() as u32) == self.settlements[s].peak && self.settlements[s].peak < m + 6 && !self.events.iter().rev().take(900).any(|e| e.what == What::Milestone && e.s == s as u16 && e.val == m as f32) {
                let tile = self.settlements[s].tile;
                self.log(What::Milestone, None, tile, |e| { e.s = s as u16; e.val = m as f32; });
            }
        }
        if self.slot(self.settlements[s].leader).is_none() || self.agent(self.settlements[s].leader).unwrap().settlement as usize != s {
            // The wealthiest respected elder speaks for the settlement.
            let best = members.iter().filter_map(|i| self.agent(*i)).filter(|a| a.adult(t)).max_by(|a, b| (a.wealth * 0.1 + a.age(t)).total_cmp(&(b.wealth * 0.1 + b.age(t))));
            self.settlements[s].leader = best.map_or(NOBODY, |a| a.id);
        }

        self.births(s);
        if round % 3 == 0 { self.assign_homes(s); }
        if round % 4 == 0 { self.survey(s); }
        if round % 10 == 0 { self.meet_neighbours(s); }
        if round % 3 == 0 { self.take_stock_of_craft(s); }
        self.keep_warm(s);
        let busy = { let x = &self.settlements[s]; [Action::Farm, Action::Herd].map(|a| x.workers[a as usize] as f32 / 3.0) };
        self.breed(s, busy);
        self.update_market(s);
        if round % 2 == 0 { self.plan(s); }
        if round % 6 == 0 { self.drop_spent_fields(s); }
        self.hardship(s);
        if self.cfg.disease { self.disease(s, sick); }
        if self.cfg.trade && round % 3 == 1 { self.offer_trade(s); }
        if self.cfg.trade && round % 4 == 3 { self.consider_venture(s); }
        if round % 5 == 2 { self.consider_leaving(s); }
    }

    fn assign_homes(&mut self, s: usize) {
        let houses: Vec<u32> = self.settlements[s].buildings.iter().copied().filter(|b| self.buildings[*b as usize].kind == Kind::House && self.buildings[*b as usize].progress >= 1.0).collect();
        let mut h = 0;
        for id in self.settlements[s].members.clone() {
            let Some(i) = self.slot(id) else { continue };
            if self.agents[i].home != NO_BUILDING { continue; }
            // Families first try to stay under one roof.
            let kin = [self.agents[i].spouse, self.agents[i].mother].iter().filter_map(|k| self.agent(*k)).find(|k| k.settlement as usize == s && k.home != NO_BUILDING).map(|k| k.home);
            let fits = |sim: &Sim, b: u32| (sim.buildings[b as usize].residents as u32) < 3 + sim.buildings[b as usize].level as u32 * 2;
            if let Some(k) = kin {
                if fits(self, k) { self.move_in(i, k); continue; }
            }
            while h < houses.len() && !fits(self, houses[h]) { h += 1; }
            if h == houses.len() { break; }
            self.move_in(i, houses[h]);
        }
    }

    /// Burns wood against the cold; furs save fuel. Without enough of either, people suffer.
    fn keep_warm(&mut self, s: usize) {
        let town = &mut self.settlements[s];
        let chill = (0.34 - self.world.warmth(town.tile as usize, self.tick)).clamp(0.0, 0.6);
        town.freezing = 0.0;
        if chill <= 0.0 { return; }
        let heads = town.members.len() as f32;
        let clad = (town.stock[FURS] / (heads * 0.5)).min(1.0);
        let need = heads * chill * 0.9 * (1.0 - 0.5 * clad);
        town.stock[FURS] *= 0.985;
        let burnt = need.min(town.stock[WOOD]);
        town.stock[WOOD] -= burnt;
        let short = 1.0 - burnt / need;
        if short < 0.05 { return; }
        town.freezing = short;
        for id in town.members.clone() {
            if let Some(i) = self.slot(id) { self.agents[i].health -= short * chill * 16.0 * (1.0 - 0.6 * clad); }
        }
    }

    fn update_market(&mut self, s: usize) {
        let season = self.tick % YEAR / 90;
        let threat = self.settlements[s].near.iter().filter(|(o, _)| {
            let (x, y) = (self.settlements[s].nation, self.settlements[*o as usize].nation);
            y != NONE16 && x != y && self.bond(s as u16, *o) < -25.0
        }).count() as f32;
        // Labour, not materials, is what a building site waits for; count sites first.
        let town = &self.settlements[s];
        let mut open = [0u32; 9];
        let mut sites = 0;
        for b in &town.buildings {
            let b = &self.buildings[*b as usize];
            if b.progress >= 1.0 { open[b.kind as usize] += b.kind.slots() } else { sites += 1 }
        }
        let heads = town.members.len().max(1) as f32;
        let adults = town.adults.max(1) as f32;
        let growing = heads > town.beds as f32 * 0.9;
        let mut target = [0.0; GOODS];
        // Autumn stocks have to last the winter.
        target[FOOD] = heads * [11.0, 12.0, 20.0, 15.0][season as usize] * (0.75 + 0.5 * town.custom[THRIFT]);
        target[WOOD] = 26.0 + heads * if growing { 1.1 } else { 0.6 };
        target[STONE] = 12.0 + heads * if heads > 30.0 { 0.75 } else { 0.35 };
        // Ore is only worth something to people who can do something with it.
        let hot = if town.best[FURNACE].score > 0.0 { heat(&town.best[FURNACE].p) } else { 0.0 };
        let metals = if heads > 18.0 && open[Kind::Smithy as usize] > 0 { 4.0 + heads * 0.12 } else { 0.4 };
        target[IRON] = if hot > IRON_AT - 60.0 && reducing(&town.best[FURNACE].p) > 0.05 { metals } else { 0.15 };
        target[COPPER] = if hot > COPPER_AT - 90.0 { metals } else { 0.15 };
        target[TIN] = if hot > COPPER_AT - 90.0 { metals * 0.3 } else { 0.1 };
        target[CLAY] = if open[Kind::Smithy as usize] > 0 { 5.0 + heads * 0.12 } else { 0.4 };
        target[POTS] = 1.0 + heads * 0.22;
        target[SALT] = 1.0 + heads * 0.14;
        target[GOLD] = 0.3 + (heads - 40.0).max(0.0) * 0.06;
        target[SPICES] = 0.3 + (heads - 25.0).max(0.0) * 0.07;
        let chill = (0.42 - self.world.mild(town.tile as usize)).max(0.0);
        target[FURS] = 0.5 + heads * (0.04 + chill * 1.6);
        target[WOOD] += heads * chill * 5.0;
        target[TOOLS] = 1.0 + adults * 0.10;
        target[WEAPONS] = if heads > 40.0 { adults * (0.05 + 0.08 * threat.min(3.0)) } else { 0.3 };

        let mean = |l: &Vec<(u32, u16)>| if l.is_empty() { 0.0 } else { l.iter().map(|x| x.1 as f32).sum::<f32>() / l.len() as f32 / 10.0 };
        let trips = [mean(&town.forage), mean(&town.chop), mean(&town.quarry), mean(&town.dig), mean(&town.trap)];
        let shoal = town.buildings.iter().map(|b| &self.buildings[*b as usize]).filter(|b| b.kind == Kind::Port).map(|b| self.world.fish(b.tile as usize)).fold(0.0, f32::max);
        let wild = town.trap.first().and_then(|j| crate::people::wild_good(self.world.biome[j.0 as usize])).unwrap_or(FURS);
        let soil = self.farm_soil(s);
        let growth = crate::season_growth(self.tick, self.world.mild(town.tile as usize)) * self.growth_at(town.tile as usize);
        let kept_well = [self.husbandry(s, false), self.husbandry(s, true)];
        let town = &mut self.settlements[s];
        town.target = target;
        for g in 0..GOODS {
            let want = BASE[g] * libm::powf(target[g] / (town.stock[g] + target[g] * 0.05 + 0.2), 0.75).clamp(0.12, 6.0);
            town.price[g] += (want - town.price[g]) * 0.35;
        }
        // Stored food spoils, and heaps beyond what is needed spoil faster.
        let excess = (town.stock[FOOD] - target[FOOD]).max(0.0);
        let kept = 1.0 - 0.32 * (town.stock[POTS] / target[POTS]).min(1.0) - 0.28 * (town.stock[SALT] / target[SALT]).min(1.0);
        let warm = 0.6 + self.world.mild(town.tile as usize).clamp(0.0, 1.0) * 0.7;
        town.stock[FOOD] -= (town.stock[FOOD] * 0.013 + excess * 0.05) * kept * warm;
        // Pots break, salt is eaten, spices fade, gold gets lost.
        for (g, rate) in [(POTS, 0.012), (SALT, 0.020), (SPICES, 0.020), (GOLD, 0.003), (TOOLS, 0.003), (WEAPONS, 0.002)] { town.stock[g] *= 1.0 - rate; }
        let p = town.price;
        let mut set = |a: Action, value: f32, slots: f32| {
            town.wage[a as usize] = value;
            town.slots[a as usize] = slots.ceil().max(0.0) as u16;
        };
        let has = |n: usize| if n > 0 { 1.0 } else { 0.0 };
        // Value of a day's work = price x yield / (days on site + days walking).
        set(Action::Forage, p[FOOD] * 5.5 / (8.0 + trips[0] * 2.0) * has(town.forage.len()), (town.forage.len() as f32 * 0.4).min(adults * 0.7));
        set(Action::Chop, p[WOOD] * 8.5 / (12.0 + trips[1] * 2.0) * has(town.chop.len()), adults * 0.4);
        set(Action::Quarry, p[STONE] * 5.5 / (12.0 + trips[2] * 2.0) * has(town.quarry.len()), adults * 0.35);
        set(Action::Farm, p[FOOD] * 9.5 * soil * growth * kept_well[0] / 32.0, open[Kind::Farm as usize] as f32);
        set(Action::Herd, p[FOOD] * 5.0 * kept_well[1] / 30.0, open[Kind::Pasture as usize] as f32);
        let ores = ORES.iter().filter(|g| town.lodes >> **g & 1 == 1).map(|g| p[*g] * if *g == GOLD { 0.33 } else { 1.0 }).fold(0.0, f32::max);
        set(Action::Mine, ores * 6.0 / 36.0, open[Kind::Mine as usize] as f32);
        let made = {
            let way = &town.best[FURNACE].p;
            let clay = if town.stock[CLAY] > 1.0 && town.best[FURNACE].score > 0.0 { p[POTS] * 3.0 * pot_quality(heat(way)) - p[CLAY] * 3.0 } else { 0.0 };
            let edge = p[TOOLS].max(p[WEAPONS]);
            let flint = if town.stock[STONE] > 2.0 { edge * 1.1 - p[STONE] * 2.0 } else { 0.0 };
            clay.max(flint).max(0.0)
        };
        set(Action::Smith, if town.stock[WOOD] > 2.0 { made / 24.0 } else { 0.0 }, open[Kind::Smithy as usize] as f32);
        let boat = sail(&town.best[BOAT].p);
        set(Action::Fish, p[FOOD] * 5.6 * boat.catch.max(0.45) * shoal / 18.0, open[Kind::Port as usize] as f32);
        let dug = [CLAY, SALT].iter().filter(|g| town.lodes >> **g & 1 == 1).map(|g| p[*g]).fold(0.0, f32::max);
        set(Action::Dig, dug * 6.0 / (12.0 + trips[3] * 2.0) * has(town.dig.len()), adults * 0.15);
        set(Action::Trap, p[wild] * 2.0 / (12.0 + trips[4] * 2.0) * has(town.trap.len()), adults * 0.15);
        set(Action::Build, if sites > 0 { 0.75 } else { 0.0 }, (sites as f32 * 4.0).min(adults * 0.4));
    }

    fn farm_soil(&self, s: usize) -> f32 {
        let (mut sum, mut n) = (0.0, 0.0);
        for b in &self.settlements[s].buildings {
            let b = &self.buildings[*b as usize];
            if b.kind == Kind::Farm { sum += self.world.soil[b.tile as usize]; n += 1.0; }
        }
        if n > 0.0 { sum / n } else { 0.6 }
    }

    /// Gives up fields whose soil is spent, so they can recover.
    fn drop_spent_fields(&mut self, s: usize) {
        let spent = self.settlements[s].buildings.iter().copied().find(|b| {
            let b = &self.buildings[*b as usize];
            b.kind == Kind::Farm && b.progress >= 1.0 && b.workers == 0 && self.world.soil[b.tile as usize] < 0.24
        });
        let Some(b) = spent else { return };
        self.buildings[b as usize].alive = false;
        self.settlements[s].buildings.retain(|x| *x != b);
        self.clear_tiles(b as usize);
    }

    fn clear_tiles(&mut self, b: usize) {
        for j in self.world.tiles_near(self.buildings[b].tile as usize, 2).collect::<Vec<_>>() {
            if self.world.building[j] == b as u32 { self.world.building[j] = NO_BUILDING; }
        }
    }

    /// Weighs up what to build next and starts the most useful project it can afford.
    fn plan(&mut self, s: usize) {
        let town = &self.settlements[s];
        let heads = town.members.len() as f32;
        let adults = town.adults as f32;
        let mut count = [0u32; 9];
        let mut sites = 0;
        for b in &town.buildings {
            count[self.buildings[*b as usize].kind as usize] += 1;
            if self.buildings[*b as usize].progress < 1.0 { sites += 1; }
        }
        let c = |k: Kind| count[k as usize] as f32;
        let p = town.price;
        let busy = |a: Action| town.workers[a as usize] as f32 / town.slots[a as usize].max(1) as f32;
        let mut plans: Vec<Plan> = Vec::new();
        let mut add = |kind, score: f32, why| if score > 0.0 { plans.push(Plan { kind, score, why }) };
        let pending_beds = c(Kind::House) * 5.0;
        add(Kind::House, ((heads + 2.0 - (town.beds as f32).max(pending_beds)) / heads.max(6.0) * 160.0).min(85.0), PlanWhy::Homeless);
        let jobs = c(Kind::Farm) * 3.0 + c(Kind::Pasture) * 2.0;
        if jobs < adults * 0.75 {
            let need = 26.0 * p[FOOD] + 20.0 * (1.0 - jobs / (adults * 0.45).max(1.0));
            let full = if c(Kind::Farm) > 1.0 && busy(Action::Farm) < 0.35 { 0.4 } else { 1.0 };
            add(Kind::Farm, need * full, PlanWhy::FoodPrice);
            add(Kind::Pasture, need * full * (self.husbandry(s, true) / self.husbandry(s, false)).min(1.3) * if c(Kind::Pasture) * 2.5 < c(Kind::Farm) { 1.08 } else { 0.72 }, PlanWhy::FoodPrice);
        }
        if heads > 24.0 && c(Kind::Mine) < 1.0 + (heads / 90.0).floor() { add(Kind::Mine, 14.0 * ORES.iter().filter(|g| town.lodes >> **g & 1 == 1).map(|g| p[*g].min(6.0) * if *g == GOLD { 0.4 } else { 1.0 }).fold(0.0, f32::max), PlanWhy::IronPrice); }
        if heads > 18.0 && c(Kind::Smithy) < 1.0 + (heads / 110.0).floor() { add(Kind::Smithy, 9.0 * p[TOOLS].max(p[POTS] * 1.5).min(6.0), PlanWhy::ToolPrice); }
        if heads > 30.0 && c(Kind::Shrine) < 1.0 + (heads / 220.0).floor() { add(Kind::Shrine, 34.0, PlanWhy::Faith); }
        let coastal = town.ground.iter().take(500).any(|g| self.world.coast[g.0 as usize]);
        if coastal && heads > 14.0 && c(Kind::Port) < 1.0 + (heads / 120.0).floor() { add(Kind::Port, 24.0 + 14.0 * p[FOOD].min(3.0), if c(Kind::Port) < 1.0 { PlanWhy::Trade } else { PlanWhy::FoodPrice }); }
        let capital = town.nation != NONE16 && self.nations[town.nation as usize].capital as usize == s;
        if c(Kind::Castle) < 1.0 && heads > 60.0 { add(Kind::Castle, if capital { 52.0 } else { heads * 0.12 }, PlanWhy::Defence); }
        plans.sort_by(|a, b| b.score.total_cmp(&a.score));
        plans.truncate(5);

        // Crowded towns turn houses into taller ones rather than sprawl for ever.
        let upgrade = heads > 70.0 && town.stock[STONE] > 24.0 && town.stock[WOOD] > 24.0 && heads > town.beds as f32 * 0.85;
        let limit = 1 + (adults / 14.0) as usize;
        let chosen = if sites < limit {
            plans.iter().take(3).find(|p| p.score > 24.0 && p.kind.cost().iter().zip(town.stock).all(|(c, h)| *c <= h)).map(|p| p.kind)
        } else { None };
        self.settlements[s].plans = plans;
        if let Some(kind) = chosen {
            if let Some(tile) = self.building_spot(s, kind) {
                for (g, c) in kind.cost().iter().enumerate() { self.settlements[s].stock[g] -= c; }
                self.place(s, kind, tile, 0.0);
            }
        }
        if upgrade {
            let tile = self.settlements[s].tile as usize;
            let next = self.settlements[s].buildings.iter().copied().filter(|b| { let b = &self.buildings[*b as usize]; b.kind == Kind::House && b.progress >= 1.0 && b.level < 3 })
                .min_by_key(|b| (self.world.dist(self.buildings[*b as usize].tile as usize, tile) * 10.0) as u32 + self.buildings[*b as usize].level as u32 * 40);
            if let Some(b) = next {
                self.buildings[b as usize].level += 1;
                self.settlements[s].stock[STONE] -= 12.0;
                self.settlements[s].stock[WOOD] -= 10.0;
            }
        }
    }

    fn building_spot(&mut self, s: usize, kind: Kind) -> Option<usize> {
        let w = &self.world;
        let centre = self.settlements[s].tile as usize;
        let mut best = None;
        let mut top = -1e9;
        for &(j, cost) in &self.settlements[s].ground {
            let j = j as usize;
            let (x, y) = w.xy(j);
            let fits = (0..kind.size()).all(|dy| (0..kind.size()).all(|dx| {
                w.inside(x + dx, y + dy) && { let k = w.idx(x + dx, y + dy); w.buildable(k) && (w.owner[k] == NO_OWNER || w.owner[k] as usize == s) && w.wear[k] < PATH }
            }));
            if !fits || w.dist(centre, j) < 2.3 { continue; }
            let d = cost as f32 / 10.0;
            let score = match kind {
                Kind::Farm if w.soil[j] < 0.4 => continue,
                Kind::Farm => w.soil[j] * 34.0 - d * 0.9 - w.wood[j] * 0.12,
                Kind::Pasture => 8.0 - (w.soil[j] - 0.5).abs() * 14.0 - d * 0.8 - w.wood[j] * 0.2,
                Kind::Mine => {
                    let ore: f32 = w.tiles_near(j, 3).filter(|k| ORES.contains(&(w.lode[*k] as usize))).map(|k| w.ore[k] * self.settlements[s].price[w.lode[k] as usize].min(3.0) * 0.5).sum();
                    if ore < 40.0 { continue; }
                    ore.min(600.0) * 0.05 - d
                }
                Kind::Port => { if !w.coast[j] { continue; } w.fish(j) * 14.0 - d }
                Kind::Castle => w.elev[j] as f32 * 0.12 - d * 0.8,
                Kind::Shrine | Kind::Smithy => -(d - 4.0).abs(),
                // Houses keep off good soil and huddle near the centre.
                _ => -d * 1.3 - w.soil[j] * 5.0 - w.wood[j] * 0.05,
            } + self.rng.range(0.0, 3.5);
            if score > top {
                top = score;
                best = Some(j);
            }
        }
        best
    }

    /// Tracks droughts and famines, linking each to what brought it on.
    fn hardship(&mut self, s: usize) {
        let t = self.tick;
        let tile = self.settlements[s].tile;
        let dry = self.droughts.iter().find(|d| self.world.dist(d.tile as usize, tile as usize) < d.radius).map(|d| d.event);
        // Has the climate moved against this place?
        let (was, now) = (self.world.temp[tile as usize], self.world.mild(tile as usize));
        let hard = (now < 0.5 && now < was - 0.03) || (now > 0.85 && now > was + 0.03);
        let turn = self.turn;
        let town = &mut self.settlements[s];
        town.plight = (town.plight + if town.famine.is_some() || town.welfare < 44.0 { 1.0 } else { -0.4 }).clamp(0.0, 90.0);
        if dry.is_some() { town.wound = Some((dry.unwrap(), t)); }
        town.drought = dry;
        let per_head = town.stock[FOOD] / town.members.len().max(1) as f32;
        match town.famine {
            None if per_head < 0.6 && town.hunger > 62.0 => {
                let cold = turn.filter(|_| hard);
                let cause = dry.or(town.plague).or(town.wound.filter(|w| t - w.1 < YEAR * 2).map(|w| w.0)).or(cold);
                town.famine_deaths = 0;
                let e = self.log(What::FamineBegan, cause, tile, |e| e.s = s as u16);
                self.settlements[s].famine = Some(e);
                self.settlements[s].wound = Some((e, t));
            }
            Some(f) => {
                town.wound = Some((f, t));
                if per_head > 3.0 && town.hunger < 50.0 {
                    town.famine = None;
                    let dead = town.famine_deaths;
                    self.log(What::FamineEnded, Some(f), tile, |e| { e.s = s as u16; e.val = dead as f32; });
                }
            }
            _ => {}
        }
        // Discontent feeds on hardship and fades in good years.
        let town = &mut self.settlements[s];
        town.unrest = (town.unrest + if town.welfare < 48.0 { (48.0 - town.welfare) * 0.12 } else { -0.8 }).clamp(0.0, 100.0);
    }

    /// Sends a caravan where the price gap pays for the walk, or relief to a starving compatriot.
    fn offer_trade(&mut self, s: usize) {
        let town = &self.settlements[s];
        if town.adults < 9 || town.caravans as f32 > town.adults as f32 / 35.0 || town.famine.is_some() || town.plague.is_some() { return; }
        let mut best: Option<(f32, u16, usize, bool)> = None;
        for &(o, d) in &town.near {
            let other = &self.settlements[o as usize];
            if !other.alive || other.plague.is_some() || self.at_war(town.nation, other.nation) { continue; }
            let bond = self.bond(s as u16, o);
            if bond < -45.0 { continue; }
            let kin = town.nation != NONE16 && town.nation == other.nation || town.creed != NONE16 && town.creed == other.creed && town.devout > 0.6;
            let trust = 0.6 + 0.8 * self.affinity(s, o as usize);
            for g in 0..GOODS {
                let spare = town.stock[g] - town.target[g] * 0.55;
                if spare < 4.0 { continue; }
                let gain = (other.price[g] / town.price[g].max(0.05) - 1.35) * (spare.min(40.0) * town.price[g]).min(40.0) * trust - d as f32 * 0.32 + bond * 0.05;
                let relief = g == FOOD && other.famine.is_some() && (kin || bond > 35.0) && spare > 15.0;
                let score = gain + if relief { 60.0 } else { 0.0 };
                if score > best.map_or(3.0, |b| b.0) { best = Some((score, o, g, relief)); }
            }
        }
        let Some((_, o, g, relief)) = best else { return };
        let adults: Vec<Id> = self.free_adults(s, 2, |a| a.skill[Action::Socialize as usize] + a.sociable);
        if adults.len() < 2 { return; }
        let load = ((self.settlements[s].stock[g] - self.settlements[s].target[g] * 0.55) * 0.7).min(if g == TOOLS || g == WEAPONS || g == GOLD { 8.0 } else { 46.0 });
        let sea = self.settlements[s].boat;
        let mut cargo = [0.0; GOODS];
        cargo[g] = load;
        let cause = if relief { self.settlements[o as usize].famine } else { None };
        if self.depart(GroupKind::Caravan, s, o, self.settlements[o as usize].tile as usize, adults, cargo, sea, cause) {
            self.settlements[s].stock[g] -= load;
            let last = self.groups.len() - 1;
            self.provision(last, s);
            self.settlements[s].caravans += 1;
            self.totals.caravans += 1;
            self.groups.iter_mut().filter(|x| x.alive && x.from == s as u16 && x.to == o).last().unwrap().relief = relief;
        }
    }

    /// Up to `n` adults present in the settlement, ranked by `rank`.
    pub(crate) fn free_adults(&self, s: usize, n: usize, rank: impl Fn(&Agent) -> f32) -> Vec<Id> {
        let t = self.tick;
        let mut all: Vec<(f32, Id)> = self.settlements[s].members.iter().filter_map(|i| self.agent(*i))
            .filter(|a| a.group == NONE16 && (16.0..56.0).contains(&a.age(t)) && a.sick <= 0.0 && a.health > 50.0 && a.id != self.settlements[s].leader)
            .map(|a| (rank(a), a.id)).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        all.truncate(n);
        all.into_iter().map(|a| a.1).collect()
    }

    /// The parents and small children who would move together with `i`.
    fn household(&self, i: usize) -> Vec<Id> {
        let a = &self.agents[i];
        let mut out = vec![a.id];
        if let Some(sp) = self.agent(a.spouse) { if sp.group == NONE16 && sp.settlement == a.settlement { out.push(sp.id); } }
        for m in &self.settlements[a.settlement as usize].members {
            let Some(k) = self.agent(*m) else { continue };
            if !k.adult(self.tick) && k.group == NONE16 && (k.mother == a.id || k.father == a.id) { out.push(k.id); }
        }
        out
    }

    /// Crowding, hunger and ambition push people out: whole bands of settlers, or single families.
    fn consider_leaving(&mut self, s: usize) {
        let t = self.tick;
        let town = &self.settlements[s];
        let heads = town.members.len() as f32;
        let tile = town.tile as usize;
        let farmland = town.ground.iter().filter(|g| self.world.soil[g.0 as usize] > 0.55).count() as f32;
        let crowded = heads > 55.0 && (farmland < heads * 0.9 || heads > 130.0);
        let bitter = town.famine.is_some() || town.unrest > 45.0;
        let push = if crowded { 0.10 } else { 0.0 } + if bitter && heads > 34.0 { 0.10 } else { 0.0 } + if heads > 70.0 { 0.03 } else { 0.0 };
        if t >= town.settlers_after && town.plague.is_none() && self.rng.chance(push) {
            let sea = self.settlements[s].boat;
            self.settlements[s].settlers_after = t + 200;
            if let Some(site) = self.find_site(Some((tile, 15.0, 62.0 + 14.0 * sea as f32, sea)), 220) {
                let want = (heads * 0.22).clamp(12.0, 34.0) as usize;
                let mut going: Vec<Id> = Vec::new();
                for id in self.free_adults(s, want, |a| a.bold * 40.0 - a.age(t)) {
                    if going.len() >= want { break; }
                    if going.contains(&id) { continue; }
                    let i = self.slot(id).unwrap();
                    for m in self.household(i) { if !going.contains(&m) && m != self.settlements[s].leader { going.push(m); } }
                }
                if going.len() < 8 { return; }
                let share = (going.len() as f32 / heads).min(0.5);
                let mut cargo = [0.0; GOODS];
                for g in 0..GOODS { cargo[g] = self.settlements[s].stock[g] * share; }
                cargo[FOOD] = cargo[FOOD].min(going.len() as f32 * 22.0);
                cargo[WOOD] = cargo[WOOD].min(50.0);
                let wound = self.settlements[s].famine.or(self.settlements[s].wound.filter(|w| t - w.1 < YEAR).map(|w| w.0));
                let n = going.len() as f32;
                if self.depart(GroupKind::Settlers, s, NONE16, site, going, cargo, sea, None) {
                    for g in 0..GOODS { self.settlements[s].stock[g] -= cargo[g]; }
                    let e = self.log(What::SettlersLeft, wound, tile as u32, |e| { e.s = s as u16; e.val = n; });
                    self.groups.iter_mut().filter(|g| g.alive && g.kind == GroupKind::Settlers && g.from as usize == s).last().unwrap().cause = Some(e);
                    self.settlements[s].settlers_after = t + YEAR * 2;
                    self.settlements[s].unrest *= 0.5;
                }
                return;
            }
        }
        // When year after year brings nothing, everyone leaves together.
        if self.settlements[s].plight > 40.0 && (8.0..160.0).contains(&heads) && self.settlements[s].plague.is_none() && self.rng.chance(0.25) {
            let sea = self.settlements[s].boat;
            if let Some(site) = self.find_site(Some((tile, 18.0, 120.0, sea)), 400) {
                let all: Vec<Id> = self.settlements[s].members.iter().copied().filter(|m| self.agent(*m).is_some_and(|a| a.group == NONE16)).collect();
                let n = all.len() as f32;
                let cargo = self.settlements[s].stock.map(|v| v * 0.6);
                let cause = self.settlements[s].famine.or(self.settlements[s].wound.map(|w| w.0)).or(self.turn);
                if all.len() >= 6 && self.depart(GroupKind::Settlers, s, NONE16, site, all, cargo, sea, None) {
                    self.settlements[s].stock = [0.0; GOODS];
                    let e = self.log(What::Exodus, cause, tile as u32, |e| { e.s = s as u16; e.val = n; });
                    self.groups.last_mut().unwrap().cause = Some(e);
                    self.settlements[s].wound = Some((e, t));
                }
                return;
            }
        }
        // A single family looks for a better life nearby.
        let town = &self.settlements[s];
        if town.welfare > 62.0 || town.near.is_empty() || heads < 3.0 { return; }
        let better = town.near.iter().filter(|(o, _)| {
            let x = &self.settlements[*o as usize];
            x.alive && x.plague.is_none() && x.famine.is_none() && x.welfare > town.welfare + 14.0 && self.bond(s as u16, *o) > -30.0 && !self.at_war(town.nation, x.nation)
        }).max_by(|a, b| {
            let v = |n: &(u16, u16)| self.settlements[n.0 as usize].welfare - n.1 as f32 * 0.4 + self.affinity(s, n.0 as usize) * 22.0;
            v(a).total_cmp(&v(b))
        }).copied();
        let Some((o, _)) = better else { return };
        if !self.rng.chance((self.settlements[o as usize].welfare - town.welfare) / 70.0) { return; }
        let list = self.free_adults(s, 6, |a| 100.0 - a.wealth.min(60.0) - a.age(t) * 0.5);
        if list.is_empty() { return; }
        let k = self.rng.below(list.len());
        let pick = self.slot(list[k]).unwrap();
        let family = self.household(pick);
        let sea = if self.world.land[tile] != self.world.land[self.settlements[o as usize].tile as usize] { self.settlements[s].boat } else { 0 };
        let who = self.full_name(&self.agents[pick]);
        let n = family.len() as f32;
        let mut cargo = [0.0; GOODS];
        cargo[FOOD] = (n * 6.0).min(self.settlements[s].stock[FOOD] * 0.2);
        if self.depart(GroupKind::Migrants, s, o, self.settlements[o as usize].tile as usize, family, cargo, sea, None) {
            self.settlements[s].stock[FOOD] -= cargo[FOOD];
            let cause = self.settlements[s].famine.or(self.settlements[s].plague).or(self.settlements[s].drought);
            self.log(What::FamilyMoved, cause, tile as u32, |e| { e.s = s as u16; e.s2 = o; e.who = who; e.val = n; });
        }
    }

    pub(crate) fn abandon(&mut self, s: usize) {
        if self.groups.iter().any(|g| g.alive && g.from as usize == s && g.kind == GroupKind::Caravan) { return; }
        let t = self.tick;
        let tile = self.settlements[s].tile;
        let cause = self.settlements[s].wound.filter(|w| t - w.1 < YEAR * 3).map(|w| w.0);
        self.log(What::Abandoned, cause, tile, |e| { e.s = s as u16; });
        let town = &mut self.settlements[s];
        town.alive = false;
        let nation = town.nation;
        town.nation = NONE16;
        let buildings = std::mem::take(&mut town.buildings);
        for l in [&mut town.dig, &mut town.trap, &mut town.forage, &mut town.chop, &mut town.quarry, &mut town.ground] { *l = vec![]; }
        town.near = vec![];
        town.stock = [0.0; GOODS];
        town.plans = vec![];
        town.marks = 0;
        town.boat = 0;
        town.germs = 0;
        town.record = 0.0;
        for b in buildings {
            let b = &mut self.buildings[b as usize];
            b.ruin = true;
            b.workers = 0;
            b.residents = 0;
            b.progress = if matches!(b.kind, Kind::Castle | Kind::Shrine) { 3.0 } else { self.rng.range(0.5, 1.2) };
        }
        for o in &mut self.world.owner { if *o as usize == s { *o = NO_OWNER; } }
        self.bonds.retain(|k, _| (*k >> 16) as usize != s && (*k & 0xFFFF) as usize != s);
        if nation != NONE16 { self.lost_settlement(nation, s as u16); }
    }

    /// Ruins crumble over the years; called with the nations.
    pub(crate) fn crumble(&mut self) {
        for i in 0..self.buildings.len() {
            if !self.buildings[i].alive || !self.buildings[i].ruin { continue; }
            self.buildings[i].progress -= 60.0 / (YEAR as f32 * 18.0);
            if self.buildings[i].progress <= 0.0 {
                self.buildings[i].alive = false;
                self.clear_tiles(i);
            }
        }
    }
}
