//! Merchants: people with some savings who follow price gaps from town to town on their own account.

use crate::model::*;
use crate::Sim;

struct Deal { to: u16, good: usize, count: f32, gain: f32 }

impl Sim {
    /// The best thing to buy in `s` and where to take it, among the places people here know of.
    fn deal(&self, s: usize, home: u16, purse: f32) -> Option<Deal> {
        let town = &self.settlements[s];
        let flag = self.nation_of(home);
        let mut best: Option<Deal> = None;
        for &(o, d) in &town.near {
            let x = &self.settlements[o as usize];
            if !x.alive || x.plague.is_some() || o as usize == s || self.at_war(flag, x.nation) || self.bond(home, o) < -50.0 { continue; }
            for g in 1..GOODS {
                let spare = (town.stock[g] - town.target[g] * 0.45).min(if g == TOOLS || g == WEAPONS || g == GOLD { 10.0 } else { 30.0 });
                let count = spare.min(purse / town.price[g].max(0.05));
                if count < 1.0 { continue; }
                // Among one's own there is less haggling and less cheating.
                let trust = 0.78 + 0.18 * self.affinity(home as usize, o as usize);
                let gain = count * (x.price[g] * trust - town.price[g]) - 1.0 - d as f32 * 0.07;
                if gain > best.as_ref().map_or(1.5, |b| b.gain) { best = Some(Deal { to: o, good: g, count, gain }); }
            }
        }
        best
    }

    /// Someone with savings and an eye for a bargain sets out.
    pub(crate) fn consider_venture(&mut self, s: usize) {
        let town = &self.settlements[s];
        let heads = town.members.len();
        if heads < 30 || town.plague.is_some() || town.famine.is_some() || town.near.is_empty() { return; }
        let out = self.groups.iter().filter(|g| g.alive && g.kind == GroupKind::Merchant && g.from as usize == s).count();
        if out > heads / 80 || !self.rng.chance(0.15 + 0.35 * town.custom[OPEN]) { return; }
        let ids = self.free_adults(s, 2, |a| a.wealth.min(120.0) * 0.02 + a.sociable + a.bold + a.skill[Action::Socialize as usize]);
        if ids.len() < 2 { return; }
        let i = self.slot(ids[0]).unwrap();
        let purse = (self.agents[i].wealth * 0.6).min(150.0);
        if purse < 12.0 { return; }
        let Some(deal) = self.deal(s, s as u16, purse) else { return };
        let target = self.settlements[deal.to as usize].tile as usize;
        let sea = self.settlements[s].boat;
        if !self.depart(GroupKind::Merchant, s, deal.to, target, ids, [0.0; GOODS], sea, None) { return; }
        self.agents[i].wealth -= purse;
        self.totals.ventures += 1;
        let g = self.groups.len() - 1;
        self.groups[g].purse = purse;
        self.take_on(g, s, &deal);
    }

    /// Food for the road, paid for at the going price.
    pub(crate) fn provision(&mut self, g: usize, s: usize) {
        for id in self.groups[g].members.clone() {
            let Some(i) = self.slot(id) else { continue };
            let town = &mut self.settlements[s];
            let n = (14.0 - self.agents[i].pouch).clamp(0.0, (town.stock[FOOD] * 0.5).max(0.0));
            town.stock[FOOD] -= n;
            self.agents[i].pouch += n;
            self.groups[g].purse = (self.groups[g].purse - n * town.price[FOOD] * 0.3).max(0.0);
        }
    }

    fn take_on(&mut self, g: usize, s: usize, deal: &Deal) {
        self.provision(g, s);
        let town = &mut self.settlements[s];
        let gr = &mut self.groups[g];
        let n = deal.count.min(town.stock[deal.good]).max(0.0);
        town.stock[deal.good] = (town.stock[deal.good] - n).max(0.0);
        town.gold += n * town.price[deal.good];
        gr.purse = (gr.purse - n * town.price[deal.good]).max(0.0);
        gr.cargo[deal.good] += n;
        if deal.good == TOOLS || deal.good == WEAPONS { gr.grade[deal.good - TOOLS] = town.grade[deal.good - TOOLS]; }
    }

    /// Sells everything here at the going price.
    fn unload(&mut self, g: usize, s: usize, trust: f32) {
        let (cargo, grade) = (std::mem::take(&mut self.groups[g].cargo), self.groups[g].grade);
        let price = self.settlements[s].price;
        let value: f32 = (0..GOODS).map(|k| cargo[k] * price[k]).sum::<f32>() * trust;
        let paid = value.min(self.settlements[s].gold + 60.0).max(0.0);
        self.settlements[s].gold -= paid;
        self.groups[g].purse += paid;
        self.store_all(s, cargo, grade);
    }

    pub(crate) fn merchant_arrives(&mut self, g: usize) {
        let (home, to, back) = { let x = &self.groups[g]; (x.from as usize, if x.returning { x.from as usize } else { x.to as usize }, x.returning) };
        if !self.settlements[to].alive { return if back { self.stranded(g) } else { self.send_home(g) }; }
        let trust = if to == home { 1.0 } else { 0.78 + 0.18 * self.affinity(home, to) };
        self.unload(g, to, trust);
        self.share_germs(g, to);
        let ids = self.groups[g].members.clone();
        if to != home && self.settlements[home].alive { self.visit(g, home, to, 0.3, 1.5); }
        self.groups[g].stops += 1;
        if back || to == home || ids.is_empty() { return self.retire(g, to); }
        // Onwards to the next bargain, or home when there is none or the road has grown long.
        let long = self.tick - self.groups[g].since > YEAR * 2 || self.groups[g].stops > 7;
        if !long && self.settlements[to].plague.is_none() {
            if let Some(deal) = self.deal(to, home as u16, self.groups[g].purse) {
                let (here, target, sea) = (self.settlements[to].tile as usize, self.settlements[deal.to as usize].tile as usize, self.groups[g].sea);
                if let Some(path) = self.paths.find(&self.world, here, target, sea, 60000) {
                    self.take_on(g, to, &deal);
                    let x = &mut self.groups[g];
                    x.path = path;
                    x.to = deal.to;
                    x.target = target as u32;
                    return;
                }
            }
        }
        self.provision(g, to);
        self.send_home(g);
    }

    /// Back home, or settled elsewhere for good: the capital becomes savings.
    fn retire(&mut self, g: usize, s: usize) {
        let share = self.groups[g].purse / self.groups[g].members.len().max(1) as f32;
        for id in self.groups[g].members.clone() {
            let Some(i) = self.slot(id) else { continue };
            self.agents[i].wealth += share;
            // Whoever trades keeps accounts.
            if self.settlements[s].members.len() > 45 && self.rng.chance(0.4) { self.practise(i, s, RECORD_KEEPING); }
        }
        self.settle_down(g, s);
    }

    /// What passes between hosts and guests besides goods. `weight` is how much it counts for the towns' friendship.
    pub(crate) fn visit(&mut self, g: usize, home: usize, to: usize, weight: f32, ease: f32) {
        let ids = self.groups[g].members.clone();
        let key = Self::bond_key(home as u16, to as u16);
        let bond = self.bonds.entry(key).or_default();
        let first = bond.trade == 0.0;
        bond.trade += weight;
        bond.value = (bond.value + 1.5 * weight).min(100.0);
        self.meet(home, to);
        let tile = self.settlements[to].tile;
        if first { self.log(What::TradeOpened, None, tile, |e| { e.s = home as u16; e.s2 = to as u16; }); }
        self.mingle_abroad(&ids, home, to, ease);
        let (carried, theirs) = (self.groups[g].seeds, self.settlements[to].seeds);
        self.swap_seeds(carried, home, to);
        for k in 0..theirs.len() { self.groups[g].seeds[k] = carried[k].max(theirs[k] * 0.9); }
        for id in ids {
            let Some(i) = self.slot(id) else { continue };
            self.swap_ways(i, to);
            self.agents[i].wealth += 3.0;
            let k = &mut self.agents[i].skill[Action::Socialize as usize];
            *k = (*k + 0.05).min(1.0);
            if first { let t = self.tick; self.agents[i].tell(t, Life::Trade, to as u32); }
        }
    }
}

const RECORD_KEEPING: usize = crate::craft::RECORD;
