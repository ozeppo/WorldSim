//! Know-how without an invention list.
//!
//! A person's way of doing something is four numbers. Simple physics turns them into results,
//! people copy whoever seems to do well, copies are imperfect, and small trials are kept when
//! they seem to help. "Bronze" or "sailing" are only names the chronicle gives to results
//! after they happen; nothing in here unlocks them.

use crate::model::*;
use crate::Sim;
use serde::{Deserialize, Serialize};

pub const FURNACE: usize = 0;
pub const BOAT: usize = 1;
pub const RECORD: usize = 2;
pub const CRAFTS: usize = 3;
/// Extra bit in the list of things at hand: another shore lies within reach.
pub const SHORES: u32 = 1 << 30;

/// One person's way of doing a craft. `score` is how well it seems to work; 0 = knows nothing of it.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct Way { pub p: [f32; 4], pub score: f32 }

/// Furnace, `p` = draught, wall, charcoal, share of tin. Temperature in degrees Celsius.
pub fn heat(p: &[f32; 4]) -> f32 {
    let [draught, wall, coal, _] = *p;
    // A strong draught through thin walls blows the heat away.
    520.0 + 440.0 * draught * (0.25 + 0.75 * wall) + 330.0 * coal + 190.0 * wall - 160.0 * draught * (1.0 - wall)
}
/// Clay is well fired at some 920 degrees; much hotter and pots warp and slump.
pub fn pot_quality(t: f32) -> f32 { (((t - 560.0) / 360.0).clamp(0.0, 1.0) - ((t - 960.0) / 200.0).clamp(0.0, 0.6)).max(0.0) }
/// Wood burnt per piece made. Charcoal is mostly lost in the making.
pub fn fuel(p: &[f32; 4]) -> f32 { 0.45 + 0.35 * p[0] + 0.95 * p[2] }

/// What a furnace can make of the metals at hand.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Metal { pub quality: f32, pub yields: f32, pub used: [(usize, f32); 2], pub mark: u8 }

pub const COPPER_AT: f32 = 1085.0;
pub const IRON_AT: f32 = 1120.0;
/// How well a fire draws iron out of its ore: much charcoal and not too much air.
pub fn reducing(p: &[f32; 4]) -> f32 { ((p[2] - 0.45) / 0.35).clamp(0.0, 1.0) * (1.0 - (p[0] - 0.55).max(0.0) * 1.9).max(0.0) }

/// `have` is a bit per good that can be had in this town.
pub fn best_metal(p: &[f32; 4], have: u32) -> Option<Metal> {
    let t = heat(p);
    let has = |g: usize| have >> g & 1 == 1;
    let mut best: Option<Metal> = None;
    let mut offer = |m: Metal| if m.yields > 0.05 && best.is_none_or(|b| m.quality * m.yields > b.quality * b.yields) { best = Some(m) };
    if has(COPPER) {
        // Tin lowers the melting point and hardens the metal, but too much makes it brittle.
        let tin = if has(TIN) { p[3] * 0.4 } else { 0.0 };
        let hard = (1.0 - ((tin - 0.12) / 0.12).abs()).max(0.0);
        let margin = t - (COPPER_AT - 350.0 * tin.min(0.2));
        let quality = (1.0 + 0.55 * hard - (tin - 0.2).max(0.0) * 3.0).max(0.4);
        if margin > 0.0 { offer(Metal { quality, yields: (0.45 + margin / 260.0).min(1.0), used: [(COPPER, 1.0 - tin), (TIN, tin)], mark: if hard > 0.75 { BRONZE } else { SMELTING } }); }
    }
    // Copper has to melt, which wants a strong draught. Iron never melts here: it is drawn
    // out by charcoal in a calmer fire. Whoever has only iron ore can go straight to iron.
    if has(IRON) && t > IRON_AT && reducing(p) > 0.05 {
        let carbon = (reducing(p) * ((t - IRON_AT) / 110.0)).clamp(0.0, 1.0);
        offer(Metal { quality: 1.15 + 0.75 * carbon, yields: ((0.4 + (t - IRON_AT) / 220.0) * (0.35 + 0.65 * reducing(p))).min(1.0), used: [(IRON, 1.0), (IRON, 0.0)], mark: if carbon > 0.85 { STEEL } else { IRONWORK } });
    }
    best
}

/// Boat, `p` = length, tightness, sail, keel.
#[derive(Clone, Copy, Default)]
pub struct Craft { pub safe: f32, pub speed: f32, pub catch: f32 }
pub fn sail(p: &[f32; 4]) -> Craft {
    let [len, tight, sail, keel] = *p;
    // Long hulls ride waves but leak unless well built; sails without a keel capsize.
    let topple = (sail - 0.15 - 0.95 * keel * (0.4 + 0.6 * len)).max(0.0);
    let safe = (0.12 + 0.38 * tight + 0.30 * len * tight + 0.22 * keel * len - 0.30 * len * (1.0 - tight) - 0.75 * topple).clamp(0.02, 1.0);
    let speed = 0.7 + 1.5 * sail * (1.0 - topple).max(0.0) + 0.25 * len - 0.15 * keel;
    let catch = (0.45 + 0.75 * safe) * (0.75 + 0.22 * speed) * (1.0 - 0.10 * keel);
    Craft { safe, speed, catch }
}
/// How far from shore such a boat dares go, as an index into [`crate::world::OFFSHORE`].
pub fn boat_level(c: &Craft) -> u8 {
    let tiles = 1.2 + 34.0 * c.safe * c.safe * c.safe * c.speed;
    crate::world::OFFSHORE.iter().rposition(|o| *o as f32 <= tiles).unwrap_or(0) as u8
}

/// How well a way of working seems to pay, given what the town can get.
fn worth(d: usize, p: &[f32; 4], have: u32) -> f32 {
    if d == BOAT {
        // Big hulls cost timber and labour; on a lonely coast they are not worth it.
        let b = sail(p);
        let cost = 0.12 * p[0] + 0.09 * p[2] + 0.09 * p[3];
        return b.catch - cost + if have & SHORES != 0 { 0.30 * b.speed + 0.40 * b.safe } else { 0.0 };
    }
    if d == RECORD { return 0.3 + fidelity(p); }
    let t = heat(p);
    // Between a good pottery kiln and the first metal lies a stretch where more heat only burns more wood.
    // Some peoples never cross it. Ore that sweats beads or turns to sponge shows that something is there to be had.
    let hint = |g: usize, near: f32| if have >> g & 1 == 1 { near.clamp(0.0, 1.0) * 0.26 } else { 0.0 };
    let promise = hint(COPPER, (t - 1010.0) / 75.0).max(hint(IRON, (t - 980.0) / 140.0 * (p[2] * 1.6).min(1.0) * 1.25));
    0.4 + pot_quality(t) * 0.8 - fuel(p) * 0.20 + promise + best_metal(p, have).map_or(0.0, |m| 0.3 + m.quality * m.yields)
}

/// Keeping records, `p` = number of signs, signs for sounds, lasting material, teaching.
/// Gives the share of what is known that survives on clay or hide.
pub fn fidelity(p: &[f32; 4]) -> f32 {
    let [signs, sounds, lasting, school] = *p;
    let covers = 1.0 - (1.0 - signs) * (1.0 - 0.9 * sounds);
    // Thousands of signs that stand for nothing audible take a lifetime to learn.
    let learnt = 1.0 - 0.7 * signs * (1.0 - sounds);
    (covers * learnt * (0.3 + 0.7 * lasting) * (0.35 + 0.65 * school)).clamp(0.0, 1.0)
}

/// Marks the chronicle recognises after the fact.
pub const POTTERY: u8 = 0;
pub const SMELTING: u8 = 1;
pub const BRONZE: u8 = 2;
pub const IRONWORK: u8 = 3;
pub const STEEL: u8 = 4;
pub const SAILING: u8 = 5;
pub const OPEN_SEA: u8 = 6;
pub const WRITING: u8 = 7;
pub const MARKS: usize = 8;

/// Chance of a trial each time someone practises, with plenty at hand and an average temper.
const TRIALS: f32 = 0.032;
const WILD: f32 = 0.05;
/// Ore for one honest firing.
const CHARGE: f32 = 6.0;

impl Sim {
    /// Goods a town has in store or in the ground, one bit each.
    pub(crate) fn at_hand(&self, s: usize) -> u32 {
        let town = &self.settlements[s];
        let mut have = (0..GOODS).filter(|g| town.stock[*g] > 0.8).fold(if town.shores { SHORES } else { 0 }, |m, g| m | 1 << g);
        // A handful of traded ore or one thin vein keeps no furnace going.
        for (k, g) in ORES.iter().enumerate() {
            if town.stock[*g] < CHARGE && town.rich[k] < 0.12 { have &= !(1 << g); }
        }
        have
    }

    /// Practice: learn from someone first, then now and then imitate a better hand or try something new.
    pub(crate) fn practise(&mut self, i: usize, s: usize, d: usize) {
        let have = self.at_hand(s);
        let town = &self.settlements[s];
        // Trying things out needs spare food, spare fuel and people who put up with it.
        let rate = self.cfg.ingenuity * town.slack * (0.25 + 1.5 * town.custom[OPEN]);
        let price: &[(usize, f32)] = match d { FURNACE => &[(WOOD, 5.0), (CLAY, 1.0)], BOAT => &[(WOOD, 6.0)], _ => &[(WOOD, 1.0)] };
        let affords = price.iter().all(|(g, n)| town.stock[*g] > n * 2.0);
        if self.agents[i].ways[d].score <= 0.0 {
            match self.model_for(i, s, d) {
                Some(w) => self.copy_way(i, d, w, 1.0, have),
                None => {
                    // Nobody to learn from: a hole in the ground, a hollow log.
                    let mut p = [0.0; 4];
                    for v in &mut p { *v = self.rng.range(0.0, 0.16); }
                    if d == FURNACE { p[3] *= 0.3; }
                    if d == RECORD { p = [p[0] * 1.5, 0.0, p[2], p[3]]; }
                    self.agents[i].ways[d] = Way { p, score: worth(d, &p, have) };
                }
            }
            return;
        }
        let now = worth(d, &self.agents[i].ways[d].p, have);
        self.agents[i].ways[d].score = now;
        if self.rng.chance(0.045) {
            if let Some(w) = self.model_for(i, s, d) {
                // Take over some of a better neighbour's habits, whether or not they are what matters.
                if w.score > now * 1.03 {
                    let mut p = self.agents[i].ways[d].p;
                    for k in 0..4 { if self.rng.chance(0.6) { p[k] = (w.p[k] + self.rng.bell() * 0.035).clamp(0.0, 1.0); } }
                    if worth(d, &p, have) > now * 0.97 { self.agents[i].ways[d] = Way { p, score: worth(d, &p, have) }; }
                }
            }
        } else if affords && self.rng.chance(TRIALS * rate) {
            for (g, n) in price { self.settlements[s].stock[*g] -= n; }
            self.totals.trials += 1;
            // Whether ore ends up in the fire depends on how much of it lies about.
            let mut have = have;
            for (k, g) in ORES.iter().enumerate() { 
                let (stock, rich) = (self.settlements[s].stock[*g], self.settlements[s].rich[k]);
                if have >> g & 1 == 0 { continue; }
                if !self.rng.chance(rich.max((stock / 40.0).min(0.5))) { have &= !(1 << g); }
                else if d == FURNACE && rich < 0.12 { self.settlements[s].stock[*g] = (stock - 2.0).max(0.0); }
            }
            let now = worth(d, &self.agents[i].ways[d].p, have);
            let mut p = self.agents[i].ways[d].p;
            // Mostly small changes to what already works; rarely a wild idea.
            let step = if self.rng.chance(WILD) { 0.20 } else { 0.055 };
            for _ in 0..1 + self.rng.below(2) {
                let k = self.rng.below(4);
                p[k] = (p[k] + self.rng.bell() * step).clamp(0.0, 1.0);
            }
            // Results are judged by eye, so useless and slightly harmful changes slip through too.
            let seen = worth(d, &p, have) * (1.0 + self.rng.bell() * 0.02);
            if seen > now { self.agents[i].ways[d] = Way { p, score: worth(d, &p, have) }; }
        }
    }

    /// Of a handful of acquaintances who know the craft, the one who seems best at it.
    fn model_for(&mut self, i: usize, s: usize, d: usize) -> Option<Way> {
        let mut best: Option<(f32, Way)> = None;
        let kin = [self.agents[i].mother, self.agents[i].father];
        let n = self.settlements[s].members.len();
        if n == 0 { return None; }
        for k in 0..8 {
            let id = if k < 2 { kin[k] } else { self.settlements[s].members[self.rng.below(n)] };
            let Some(j) = self.slot(id) else { continue };
            let w = self.agents[j].ways[d];
            if j == i || w.score <= 0.0 { continue; }
            let look = w.score * (1.0 + self.rng.bell() * 0.07);
            if best.is_none_or(|b| look > b.0) { best = Some((look, w)); }
        }
        // What was written down can be read long after its author is gone.
        if d != RECORD {
            let (old, record) = (self.settlements[s].archive[d], self.settlements[s].record);
            if old.score > 0.0 && self.rng.chance(record) && best.is_none_or(|b| old.score > b.0) { best = Some((old.score, old)); }
        }
        best.map(|b| b.1)
    }

    /// A copy is never exact, and what is hard to see tends to get lost. `gap` grows with distance and hearsay.
    fn copy_way(&mut self, i: usize, d: usize, from: Way, gap: f32, have: u32) {
        let mut p = from.p;
        let s = self.agents[i].settlement;
        let gap = gap * (1.0 - 0.55 * self.settlements.get(s as usize).map_or(0.0, |t| t.record));
        for v in &mut p { *v = (*v * (1.0 - 0.038 * gap) + self.rng.bell() * 0.036 * gap).clamp(0.0, 1.0); }
        self.agents[i].ways[d] = Way { p, score: worth(d, &p, have) };
    }

    /// Travellers and hosts pick up each other's ways.
    pub(crate) fn swap_ways(&mut self, guest: usize, host_town: usize) {
        let home = self.agents[guest].settlement;
        if home == NONE16 { return; }
        // People who hardly understand each other learn little.
        let grasp = 0.25 + 0.75 * self.understanding(home as usize, host_town);
        for d in 0..CRAFTS {
            if !self.rng.chance(grasp) { continue; }
            let Some(theirs) = self.model_for(guest, host_town, d) else {
                // The visitor may be the first to show it here.
                let mine = self.agents[guest].ways[d];
                if mine.score > 0.0 && self.rng.chance(0.15) { self.teach_someone(host_town, d, mine); }
                continue;
            };
            let mine = self.agents[guest].ways[d];
            if theirs.score > mine.score * 1.04 && self.rng.chance(0.10) {
                let have = self.at_hand(home as usize);
                self.copy_way(guest, d, theirs, 2.0, have);
            } else if mine.score > theirs.score * 1.04 && self.rng.chance(0.07) {
                self.teach_someone(host_town, d, mine);
            }
        }
    }
    fn teach_someone(&mut self, s: usize, d: usize, way: Way) {
        let n = self.settlements[s].members.len();
        if n == 0 { return; }
        let id = self.settlements[s].members[self.rng.below(n)];
        let Some(j) = self.slot(id) else { return };
        if !self.agents[j].adult(self.tick) || self.agents[j].ways[d].score > way.score { return; }
        let have = self.at_hand(s);
        self.copy_way(j, d, way, 2.0, have);
    }

    /// Finds the best living hands of a town; what they can do is what the town can do.
    pub(crate) fn take_stock_of_craft(&mut self, s: usize) {
        let have = self.at_hand(s);
        let mut best = [Way::default(); CRAFTS];
        for id in &self.settlements[s].members {
            let Some(a) = self.agent(*id) else { continue };
            for d in 0..CRAFTS {
                if a.ways[d].score > 0.0 {
                    let v = worth(d, &a.ways[d].p, have);
                    if v > best[d].score { best[d] = Way { p: a.ways[d].p, score: v }; }
                }
            }
        }
        let port = self.has(s, Kind::Port);
        let boat = sail(&best[BOAT].p);
        let town = &mut self.settlements[s];
        town.best = best;
        let record = if best[RECORD].score > 0.0 { fidelity(&best[RECORD].p) } else { 0.0 };
        // Old tablets stay readable for a while after the last scribe.
        town.record = record.max(town.record * 0.97);
        for d in 0..2 {
            if record > 0.2 && best[d].score > town.archive[d].score {
                let w = &mut town.archive[d];
                w.score = best[d].score;
                // What the signs cannot express is left out.
                for k in 0..4 { w.p[k] = best[d].p[k] * (0.90 + 0.10 * record); }
            }
        }
        town.boat = if port && best[BOAT].score > 0.0 { boat_level(&boat) } else { 0 };
        if town.boat > 0 && boat.speed > 1.35 { self.mark(s, SAILING); }
        if self.settlements[s].boat >= 7 { self.mark(s, OPEN_SEA); }
        if record > 0.45 { self.mark(s, WRITING); }
        // Skills die out with the last people who had them.
        let marks = self.settlements[s].marks;
        if marks == 0 { return; }
        let t = if best[FURNACE].score > 0.0 { heat(&best[FURNACE].p) } else { 0.0 };
        for m in 0..MARKS as u8 {
            if marks >> m & 1 == 0 { continue; }
            let lost = match m {
                POTTERY => t < 700.0,
                SMELTING | BRONZE => t < COPPER_AT - 130.0,
                IRONWORK | STEEL => t < IRON_AT - 40.0,
                SAILING => boat.speed < 1.2 || best[BOAT].score <= 0.0,
                WRITING => self.settlements[s].record < 0.3,
                _ => boat_level(&boat) < 6 || best[BOAT].score <= 0.0,
            };
            if lost {
                self.settlements[s].marks &= !(1 << m);
                let (tile, cause) = (self.settlements[s].tile, self.settlements[s].wound.filter(|w| self.tick - w.1 < YEAR * 3).map(|w| w.0));
                let last = !self.settlements.iter().any(|x| x.alive && x.marks >> m & 1 == 1);
                self.totals.lost += 1;
                self.log(if last { What::ArtGone } else { What::ArtLost }, cause, tile, |e| { e.s = s as u16; e.val = m as f32; });
            }
        }
    }

    /// Notes that a town has achieved something; the first in the world makes history.
    pub(crate) fn mark(&mut self, s: usize, m: u8) {
        if self.settlements[s].marks >> m & 1 == 1 { return; }
        self.settlements[s].marks |= 1 << m;
        let first = !self.firsts.iter().any(|f| f.0 == m);
        if first { self.firsts.push((m, self.tick, s as u16)); }
        let (tile, n) = (self.settlements[s].tile, self.settlements[s].nation);
        self.log(if first { What::ArtBorn } else { What::ArtSpread }, None, tile, |e| { e.s = s as u16; e.n = n; e.val = m as f32; });
    }
}
