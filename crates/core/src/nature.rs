//! Plants and animals worth breeding, diseases, and the slow wandering of the climate.

use crate::model::*;
use crate::rng::Rng;
use crate::world::World;
use crate::Sim;

pub const SPECIES: usize = 10;
/// A plant or animal: the warmth it likes, what it yields at best, and how much faster it carries people.
pub struct Species { pub animal: bool, pub cold: f32, pub hot: f32, pub yields: f32, pub speed: f32 }
const fn sp(animal: bool, cold: f32, hot: f32, yields: f32, speed: f32) -> Species { Species { animal, cold, hot, yields, speed } }
/// Wheat, rice, maize, potatoes, millet; cattle, sheep, horses, camels, reindeer.
pub const BREEDS: [Species; SPECIES] = [
    sp(false, 0.28, 0.66, 1.0, 0.0), sp(false, 0.62, 1.2, 1.15, 0.0), sp(false, 0.45, 0.95, 1.05, 0.0), sp(false, 0.12, 0.50, 1.0, 0.0), sp(false, 0.58, 1.3, 0.8, 0.0),
    sp(true, 0.22, 0.95, 1.0, 0.1), sp(true, 0.20, 0.75, 0.8, 0.0), sp(true, 0.25, 0.70, 0.5, 0.6), sp(true, 0.60, 1.4, 0.55, 0.5), sp(true, -0.20, 0.30, 0.9, 0.2),
];

/// How well a species does in a climate, 0..1.
pub fn suits(k: usize, temp: f32) -> f32 {
    let b = &BREEDS[k];
    (1.0 - (b.cold - temp).max(temp - b.hot).max(0.0) / 0.12).max(0.0)
}

/// Where each species grows wild: a couple of regions in the whole world.
pub fn homelands(w: &World, seed: u32) -> Vec<(u8, u32, f32)> {
    let mut rng = Rng::new(seed as u64 ^ 0x5EED_BEEF);
    let mut out = Vec::new();
    let span = w.w.min(w.h) as f32;
    for k in 0..SPECIES {
        for _ in 0..1 + rng.below(2) {
            for _ in 0..4000 {
                let i = rng.below(w.biome.len());
                if w.land[i] == 0 || w.land_size[w.land[i] as usize] < 400 || suits(k, w.temp[i]) < 0.9 || w.soil[i] < 0.2 { continue; }
                out.push((k as u8, i as u32, span * rng.range(0.10, 0.20)));
                break;
            }
        }
    }
    out
}

impl Sim {
    /// Yield factor of the best crop or herd a town keeps: a little even without any.
    pub fn husbandry(&self, s: usize, animals: bool) -> f32 {
        let t = &self.settlements[s];
        let temp = self.world.mild(t.tile as usize);
        let best = (0..SPECIES).filter(|k| BREEDS[*k].animal == animals).map(|k| t.seeds[k] * suits(k, temp) * BREEDS[k].yields).fold(0.0, f32::max);
        0.84 + 0.52 * best
    }
    /// How much faster than on foot people of this town travel on land.
    pub(crate) fn mounts(seeds: &[f32; SPECIES]) -> f32 {
        (0..SPECIES).map(|k| (seeds[k] - 0.4).max(0.0) / 0.6 * BREEDS[k].speed).fold(0.0, f32::max)
    }

    /// Whoever sows and herds keeps the best for next year, and the species slowly changes.
    pub(crate) fn breed(&mut self, s: usize, busy: [f32; 2]) {
        let tile = self.settlements[s].tile as usize;
        let temp = self.world.mild(tile);
        for h in 0..self.world.wild.len() {
            let (k, c, r) = self.world.wild[h];
            if self.world.dist(c as usize, tile) < r && self.settlements[s].seeds[k as usize] < 0.10 { self.settlements[s].seeds[k as usize] = 0.10; }
        }
        for animals in [false, true] {
            let value = |t: &Settlement, k: usize| (t.seeds[k] + 0.15) * suits(k, temp) * (BREEDS[k].yields + BREEDS[k].speed * 0.5);
            let t = &self.settlements[s];
            let mut kept: Vec<usize> = (0..SPECIES).filter(|k| BREEDS[*k].animal == animals && t.seeds[*k] > 0.0).collect();
            kept.sort_by(|a, b| value(t, *b).total_cmp(&value(t, *a)).then(a.cmp(b)));
            for (n, k) in kept.into_iter().enumerate() {
                let v = &mut self.settlements[s].seeds[k];
                let was = *v;
                // Nobody has fields for everything: the third best is neglected.
                if n < 2 && suits(k, temp) > 0.2 { *v += 0.00042 * (1.02 - *v) * busy[animals as usize].min(1.0) * if n == 0 { 1.0 } else { 0.5 }; } else { *v -= 0.0004; }
                if *v < 0.02 { *v = 0.0; }
                *v = v.min(1.0);
                if was < 0.5 && *v >= 0.5 && !self.tamed.iter().any(|t| t.0 == k as u8) {
                    self.tamed.push((k as u8, self.tick, s as u16));
                    self.log(What::Tamed, None, tile as u32, |e| { e.s = s as u16; e.val = k as f32; });
                }
            }
        }
    }

    /// Seeds and young animals change hands.
    pub(crate) fn swap_seeds(&mut self, from: [f32; SPECIES], home: usize, to: usize) {
        let temp = self.world.mild(self.settlements[to].tile as usize);
        for k in 0..SPECIES {
            let have = self.settlements[to].seeds[k];
            if from[k] < have + 0.12 || from[k] < 0.2 || suits(k, temp) < 0.3 || !self.rng.chance(0.14) { continue; }
            self.settlements[to].seeds[k] = from[k] * 0.88;
            if have < 0.05 {
                let tile = self.settlements[to].tile;
                self.log(What::SeedsCame, None, tile, |e| { e.s = to as u16; e.s2 = home as u16; e.val = k as f32; });
            }
        }
    }

    /// Travellers from one land set foot in another. The first time makes history.
    pub(crate) fn meet(&mut self, home: usize, to: usize) {
        let (a, b) = (self.world.land[self.settlements[home].tile as usize], self.world.land[self.settlements[to].tile as usize]);
        if a == b { return; }
        let key = (a.min(b), a.max(b));
        if self.contacts.contains(&key) { return; }
        self.contacts.insert(key);
        let tile = self.settlements[to].tile;
        let e = self.log(What::Contact, None, tile, |e| { e.s = home as u16; e.s2 = to as u16; });
        for s in [home, to] { self.settlements[s].wound = Some((e, self.tick)); }
    }

    // --- Diseases ---

    /// A disease nobody has met before, in a free one of the 64 places.
    fn new_strain(&mut self, s: usize) -> Option<u8> {
        let virulence = self.rng.range(0.4, 1.7);
        let spread = self.rng.range(0.45, 0.95);
        let strain = Strain { virulence, spread, since: self.tick, town: s as u16, dead: 0, alive: true };
        if self.strains.len() < 64 { self.strains.push(strain); return Some(self.strains.len() as u8 - 1); }
        let k = self.strains.iter().position(|x| !x.alive)?;
        self.strains[k] = strain;
        for a in &mut self.agents { a.immune &= !(1 << k); }
        Some(k as u8)
    }

    pub(crate) fn disease(&mut self, s: usize, sick: u32) {
        let t = self.tick;
        let town = &self.settlements[s];
        let (tile, germs) = (town.tile, town.germs);
        let heads = town.members.len() as f32;
        if let Some(e) = town.plague {
            let strain = town.strain;
            if sick == 0 {
                let dead = town.plague_deaths;
                let v = &mut self.strains[strain as usize];
                v.dead += dead;
                // Milder strains leave more people walking about to pass them on.
                v.virulence = (v.virulence * 0.985).max(0.25);
                self.settlements[s].plague = None;
                self.settlements[s].wound = Some((e, t));
                self.log(What::PlagueEnded, Some(e), tile, |x| { x.s = s as u16; x.val = dead as f32; });
                return;
            }
            let p = (sick as f32 / heads * self.strains[strain as usize].spread + 0.01).min(0.55);
            for id in town.members.clone() {
                let Some(i) = self.slot(id) else { continue };
                if self.agents[i].sick <= 0.0 && self.agents[i].immune >> strain & 1 == 0 && self.rng.chance(p) { self.infect(i, strain); }
            }
            return;
        }
        // Crowds, hunger, heat and life beside animals breed new diseases.
        let crowd = (heads / (town.beds as f32 + 8.0)).min(2.5);
        let herds: f32 = (0..SPECIES).filter(|k| BREEDS[*k].animal).map(|k| town.seeds[k]).sum();
        let risk = 0.000014 * (heads - 35.0).max(0.0) * crowd * (0.6 + herds) * if self.world.mild(tile as usize) > 0.75 { 1.7 } else { 1.0 } * if town.hunger > 60.0 { 2.5 } else { 1.0 };
        let cause = town.famine;
        if self.rng.chance(risk.min(0.02)) {
            if let Some(k) = self.new_strain(s) { self.outbreak(s, k, NONE16, cause); }
            return;
        }
        if germs == 0 { return; }
        // Old diseases smoulder on among the children; small places lose them.
        if self.rng.chance(if heads < 45.0 { 0.010 } else { 0.0008 }) {
            let k = (0..64).filter(|k| germs >> k & 1 == 1).nth(self.rng.below(germs.count_ones() as usize)).unwrap();
            self.settlements[s].germs &= !(1 << k);
            self.strains[k].alive = self.settlements.iter().any(|x| x.alive && x.germs >> k & 1 == 1) || self.agents.iter().any(|a| a.alive && a.sick > 0.0 && a.strain as usize == k);
        }
        let mut naive = [0u32; 64];
        for id in self.settlements[s].members.clone() {
            let Some(i) = self.slot(id) else { continue };
            let new = germs & !self.agents[i].immune;
            if new == 0 { continue; }
            let k = new.trailing_zeros() as usize;
            naive[k] += 1;
            if self.agents[i].adult(t) || !self.rng.chance(0.035) { continue; }
            // Children mostly get off lightly and are safe for life.
            self.agents[i].immune |= 1 << k;
            let v = self.strains[k].virulence * (1.25 - self.agents[i].resist);
            if self.rng.chance(0.018 * v) {
                self.totals.plague += 1;
                self.strains[k].dead += 1;
                self.kill(i);
            }
        }
        if let Some(k) = (0..64).find(|k| naive[*k] as f32 > heads * 0.55) {
            if self.rng.chance(0.03) { self.outbreak(s, k as u8, NONE16, cause); }
        }
    }

    fn infect(&mut self, i: usize, strain: u8) {
        self.agents[i].sick = self.rng.range(30.0, 75.0);
        self.agents[i].strain = strain;
    }

    /// A disease breaks out; `from` is the town it came from, if known.
    pub(crate) fn outbreak(&mut self, s: usize, strain: u8, from: u16, cause: Option<EventId>) {
        if self.settlements[s].plague.is_some() || self.settlements[s].members.is_empty() { return; }
        let open: Vec<Id> = self.settlements[s].members.iter().copied().filter(|m| self.agent(*m).is_some_and(|a| a.immune >> strain & 1 == 0 && a.group == NONE16)).collect();
        self.settlements[s].germs |= 1 << strain;
        // Where most have had it already, it goes unnoticed.
        if (open.len() as f32) < self.settlements[s].members.len() as f32 * 0.4 { return; }
        let tile = self.settlements[s].tile;
        let e = self.log(What::PlagueBegan, cause, tile, |e| { e.s = s as u16; e.s2 = from; e.val = strain as f32; });
        let town = &mut self.settlements[s];
        town.plague = Some(e);
        town.strain = strain;
        town.plague_deaths = 0;
        town.virulence = self.strains[strain as usize].virulence;
        town.wound = Some((e, self.tick));
        for _ in 0..3 {
            let id = open[self.rng.below(open.len())];
            if let Some(i) = self.slot(id) { self.infect(i, strain); }
        }
    }

    /// Travellers leave their germs behind and take others along.
    pub(crate) fn share_germs(&mut self, g: usize, to: usize) {
        if !self.cfg.disease { return; }
        let from = self.groups[g].from;
        let theirs = self.settlements[to].germs;
        let ill = self.groups[g].members.iter().filter_map(|i| self.agent(*i)).find(|a| a.sick > 0.0).map(|a| a.strain);
        let new = self.groups[g].germs & !theirs;
        let k = match ill {
            Some(k) => Some(k as usize),
            None if new != 0 && self.rng.chance(0.30) => (0..64).filter(|k| new >> k & 1 == 1).nth(self.rng.below(new.count_ones() as usize)),
            None => None,
        };
        self.groups[g].germs |= theirs;
        if let Some(k) = k {
            let cause = self.settlements[from as usize].plague.or(self.settlements[from as usize].wound.filter(|w| self.tick - w.1 < YEAR).map(|w| w.0));
            self.outbreak(to, k as u8, if from as usize == to { NONE16 } else { from }, cause);
        }
        // Strangers may fall ill where everyone else is used to it.
        for id in self.groups[g].members.clone() {
            let Some(i) = self.slot(id) else { continue };
            let new = theirs & !self.agents[i].immune;
            if new != 0 && self.agents[i].sick <= 0.0 && self.rng.chance(0.06) { self.infect(i, new.trailing_zeros() as u8); }
        }
    }

    // --- Climate ---

    /// The mean temperature wanders over generations; called monthly.
    pub(crate) fn climate(&mut self) {
        if self.tick >= self.turn_at {
            let old = self.turn_to;
            self.turn_to = (self.rng.bell() * 0.065 * self.cfg.disasters.min(2.0)).clamp(-0.15, 0.15);
            self.turn_at = self.tick + (self.rng.range(30.0, 90.0) * YEAR as f32) as u32;
            let by = self.turn_to - old;
            if by.abs() > 0.045 {
                let e = self.log(What::ClimateTurn, None, (self.world.w * self.world.h / 2 + self.world.w / 2) as u32, |e| e.val = by * 40.0);
                self.turn = Some(e);
            }
        }
        self.world.shift += (self.turn_to - self.world.shift) * 0.012;
    }
}
