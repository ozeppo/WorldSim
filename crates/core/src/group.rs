//! Bands on the move: settlers, migrating families, caravans and armies.

use crate::model::*;
use crate::world::NO_BUILDING;
use crate::Sim;

impl Sim {
    /// Takes `ids` out of daily life and sends them off. False when there is no way there.
    pub(crate) fn depart(&mut self, kind: GroupKind, from: usize, to: u16, target: usize, ids: Vec<Id>, cargo: [f32; GOODS], sea: u8, cause: Option<EventId>) -> bool {
        let start = self.settlements[from].tile as usize;
        let Some(path) = self.paths.find(&self.world, start, target, sea, 150000) else { return false };
        let (x, y) = self.world.xy(start);
        let boat = crate::craft::sail(&self.settlements[from].best[crate::craft::BOAT].p);
        let g = Group {
            alive: true, kind, from: from as u16, to, target: target as u32, tile: start as u32, path, mv: 0, sea, speed: boat.speed, safe: boat.safe, grade: self.settlements[from].grade, fx: x as f32, fy: y as f32,
            start_size: ids.len() as u32, members: ids.clone(), cargo, returning: false, relief: false, fighting: 0, defenders: 0, fallen: 0, cause,
        };
        // Reuse a slot only behind every live group, so "last" keeps meaning "newest".
        while self.groups.last().is_some_and(|g| !g.alive) { self.groups.pop(); }
        let slot = self.groups.len();
        self.groups.push(g);
        let stays = matches!(kind, GroupKind::Caravan | GroupKind::Army);
        for id in ids {
            let i = self.slot(id).expect("travellers are alive");
            self.leave_work(i);
            self.agents[i].group = slot as u16;
            self.agents[i].path = vec![];
            self.agents[i].task = Task { action: Action::Travel, building: NO_BUILDING, ..Default::default() };
            if !stays {
                self.move_in(i, NO_BUILDING);
                self.settlements[from].members.retain(|m| *m != id);
                self.agents[i].settlement = NONE16;
            }
        }
        true
    }

    pub(crate) fn tick_group(&mut self, g: usize) {
        if self.groups[g].members.is_empty() {
            self.disband(g);
            return;
        }
        // The road rations food.
        for k in 0..self.groups[g].members.len() {
            let i = self.slot(self.groups[g].members[k]).expect("travellers are alive");
            if self.agents[i].hunger > 45.0 && self.agents[i].pouch <= 0.0 && self.groups[g].cargo[FOOD] > 0.0 {
                let eat = self.groups[g].cargo[FOOD].min(4.0);
                self.groups[g].cargo[FOOD] -= eat;
                self.agents[i].hunger -= eat * 8.0;
            }
        }
        if self.groups[g].fighting > 0 {
            self.fight(g);
        } else {
            let gr = &mut self.groups[g];
            let pace = if gr.kind == GroupKind::Army { 13 } else { 11 };
            let off = self.world.off[gr.tile as usize];
            if off > 0 {
                // Far from shore a poor boat is a gamble.
                let risk = 0.0006 * off as f32 * (1.0 - gr.safe) * (1.0 - gr.safe);
                if self.rng.chance(risk) { return self.sink(g); }
                gr.mv += (pace as f32 * gr.speed) as u32;
            } else { gr.mv += pace; }
            let mut there = true;
            while let Some(&next) = gr.path.last() {
                let (x, y) = self.world.xy(gr.tile as usize);
                let (nx, ny) = self.world.xy(next as usize);
                let mut cost = self.world.cost(next as usize, gr.sea).unwrap_or(10);
                if x != nx && y != ny { cost = cost * 14 / 10; }
                if gr.mv < cost {
                    let k = gr.mv as f32 / cost as f32;
                    gr.fx = x as f32 + (nx - x) as f32 * k;
                    gr.fy = y as f32 + (ny - y) as f32 * k;
                    there = false;
                    break;
                }
                gr.mv -= cost;
                gr.tile = next;
                gr.path.pop();
                self.world.wear[next as usize] += if gr.kind == GroupKind::Caravan { 0.9 } else { 0.4 };
            }
            if there {
                let (x, y) = self.world.xy(gr.tile as usize);
                gr.fx = x as f32;
                gr.fy = y as f32;
                gr.mv = 0;
                self.group_arrives(g);
            }
        }
        if !self.groups[g].alive { return; }
        // Members walk in a loose column around the leader.
        let (fx, fy, tile, war) = { let gr = &self.groups[g]; (gr.fx, gr.fy, gr.tile, gr.fighting > 0) };
        for k in 0..self.groups[g].members.len() {
            let Some(i) = self.slot(self.groups[g].members[k]) else { continue };
            let ring = ((k + 1) as f32).sqrt() * if war { 0.62 } else { 0.42 };
            let (cx, cy) = SPIRAL[k % SPIRAL.len()];
            let a = &mut self.agents[i];
            a.tile = tile;
            // Ease into formation instead of jumping there.
            a.fx += (fx + cx * ring - a.fx) * 0.5;
            a.fy += (fy + cy * ring - a.fy) * 0.5;
        }
    }

    fn sink(&mut self, g: usize) {
        let (from, to, tile, cause) = { let x = &self.groups[g]; (x.from, x.to, x.tile, x.cause) };
        let lost = self.groups[g].members.clone();
        self.log(What::ShipLost, cause, tile, |e| { e.s = from; e.s2 = to; e.val = lost.len() as f32; });
        self.totals.sea += lost.len() as u32;
        for id in lost { if let Some(i) = self.slot(id) { self.kill(i); } }
        self.disband(g);
    }

    fn disband(&mut self, g: usize) {
        self.groups[g].alive = false;
        if self.groups[g].kind == GroupKind::Caravan {
            let c = &mut self.settlements[self.groups[g].from as usize].caravans;
            *c = c.saturating_sub(1);
        }
    }

    /// Everyone in the group becomes a member of settlement `s`.
    fn settle_down(&mut self, g: usize, s: usize) {
        let ids = std::mem::take(&mut self.groups[g].members);
        let stays = matches!(self.groups[g].kind, GroupKind::Caravan | GroupKind::Army);
        let (t, tile) = (self.tick, self.settlements[s].tile);
        for id in ids {
            let i = self.slot(id).unwrap();
            self.agents[i].tile = tile;
            if stays && self.agents[i].settlement as usize == s {
                self.agents[i].group = NONE16;
                self.agents[i].task = Task { building: NO_BUILDING, ..Default::default() };
            } else {
                let old = self.agents[i].settlement;
                if old != NONE16 {
                    self.move_in(i, NO_BUILDING);
                    self.settlements[old as usize].members.retain(|m| *m != id);
                }
                self.join(i, s);
                self.agents[i].tell(t, Life::Moved, s as u32);
            }
        }
        let (cargo, grade) = (self.groups[g].cargo, self.groups[g].grade);
        self.store_all(s, cargo, grade);
        self.disband(g);
    }

    pub(crate) fn send_home(&mut self, g: usize) {
        let from = self.groups[g].from as usize;
        let here = self.groups[g].tile as usize;
        self.groups[g].returning = true;
        self.groups[g].fighting = 0;
        if self.settlements[from].alive {
            self.groups[g].target = self.settlements[from].tile;
            if let Some(p) = self.paths.find(&self.world, here, self.settlements[from].tile as usize, self.groups[g].sea, 150000) {
                self.groups[g].path = p;
                return;
            }
        }
        self.stranded(g);
    }

    /// With no way on or back, the group joins the nearest settlement it can walk to, or starts one.
    fn stranded(&mut self, g: usize) {
        let here = self.groups[g].tile as usize;
        let near = self.settlements.iter().filter(|s| s.alive && self.world.land[s.tile as usize] == self.world.land[here])
            .min_by(|a, b| self.world.dist(a.tile as usize, here).total_cmp(&self.world.dist(b.tile as usize, here))).map(|s| s.id as usize);
        match near {
            Some(s) => self.settle_down(g, s),
            None => {
                let ids = std::mem::take(&mut self.groups[g].members);
                for id in &ids {
                    let i = self.slot(*id).unwrap();
                    let old = self.agents[i].settlement;
                    if old != NONE16 {
                        self.move_in(i, NO_BUILDING);
                        self.settlements[old as usize].members.retain(|m| m != id);
                    }
                }
                let here = if self.world.walkable(here) { here } else { self.settlements[self.groups[g].from as usize].tile as usize };
                let (cargo, cause) = (self.groups[g].cargo, self.groups[g].cause);
                self.found(here, ids, cargo, None, cause);
                self.disband(g);
            }
        }
    }

    fn group_arrives(&mut self, g: usize) {
        let gr = &self.groups[g];
        let (kind, from, to, target) = (gr.kind, gr.from as usize, gr.to as usize, gr.target as usize);
        match kind {
            GroupKind::Settlers => {
                let taken = self.world.owner[target] != crate::world::NO_OWNER || self.world.building[target] != NO_BUILDING;
                if taken { return self.stranded(g); }
                let ids = std::mem::take(&mut self.groups[g].members);
                let (cargo, cause) = (self.groups[g].cargo, self.groups[g].cause);
                let parent = self.settlements[from].alive.then_some(from as u16);
                let new_land = self.world.land[target];
                let empty = !self.settlements.iter().any(|s| self.world.land[s.tile as usize] == new_land);
                let grade = self.groups[g].grade;
                let s = self.found(target, ids, cargo, parent, cause);
                self.settlements[s].grade = grade;
                if empty { self.log(What::Landfall, cause, target as u32, |e| { e.s = s as u16; e.s2 = from as u16; }); }
                self.disband(g);
            }
            GroupKind::Migrants => {
                if !self.settlements[to].alive { return self.stranded(g); }
                self.carry_plague(g, to);
                self.settle_down(g, to);
            }
            GroupKind::Caravan => {
                if gr.returning {
                    self.carry_plague(g, from);
                    return self.settle_down(g, from);
                }
                if !self.settlements[to].alive { return self.send_home(g); }
                self.carry_plague(g, to);
                self.barter(g, from, to);
                self.send_home(g);
            }
            GroupKind::Army => {
                if gr.returning { return self.settle_down(g, from); }
                self.siege(g, to);
            }
        }
    }

    fn carry_plague(&mut self, g: usize, to: usize) {
        let ill = self.groups[g].members.iter().filter_map(|i| self.agent(*i)).any(|a| a.sick > 0.0);
        if ill && self.cfg.disease {
            let from = self.groups[g].from as usize;
            let (cause, v) = (self.settlements[from].plague.or(self.settlements[from].wound.map(|w| w.0)), self.settlements[from].virulence.max(0.5));
            self.outbreak(to, v, cause);
        }
    }

    /// Adds goods to a warehouse, blending the grades of tools and weapons.
    pub(crate) fn store_all(&mut self, s: usize, cargo: [f32; GOODS], grade: [f32; 2]) {
        let town = &mut self.settlements[s];
        for k in 0..2 {
            let (old, new) = (town.stock[TOOLS + k], cargo[TOOLS + k]);
            if new > 0.0 { town.grade[k] = (town.grade[k] * old + grade[k] * new) / (old + new); }
        }
        for k in 0..GOODS { town.stock[k] += cargo[k]; }
    }

    fn barter(&mut self, g: usize, from: usize, to: usize) {
        let t = self.tick;
        let price = self.settlements[to].price;
        let mut value = 0.0;
        for k in 0..GOODS {
            value += self.groups[g].cargo[k] * price[k];
        }
        let (cargo, grade) = (std::mem::take(&mut self.groups[g].cargo), self.groups[g].grade);
        self.store_all(to, cargo, grade);
        self.groups[g].grade = self.settlements[to].grade;
        let relief = self.groups[g].relief;
        let key = Self::bond_key(from as u16, to as u16);
        let bond = self.bonds.entry(key).or_default();
        let first = bond.trade == 0.0;
        bond.trade += 1.0;
        bond.value = (bond.value + if relief { 14.0 } else { 4.0 }).min(100.0);
        let tile = self.settlements[to].tile;
        if relief {
            let cause = self.groups[g].cause;
            self.log(What::Relief, cause, tile, |e| { e.s = from as u16; e.s2 = to as u16; e.val = value; });
        } else {
            // Pay in whatever the sellers lack most, then in coin.
            let home = self.settlements[from].price;
            let mut order: Vec<usize> = (0..GOODS).filter(|k| home[*k] > price[*k] * 1.1).collect();
            order.sort_by(|a, b| (home[*b] / price[*b]).total_cmp(&(home[*a] / price[*a])));
            for k in order {
                let spare = (self.settlements[to].stock[k] - self.settlements[to].target[k] * 0.6).max(0.0);
                let n = (value / price[k].max(0.05)).min(spare).min(50.0);
                self.settlements[to].stock[k] -= n;
                self.groups[g].cargo[k] += n;
                value -= n * price[k];
            }
            let coin = value.min(self.settlements[to].gold + 30.0).max(0.0);
            self.settlements[to].gold -= coin;
            self.settlements[from].gold += coin;
        }
        if first { self.log(What::TradeOpened, None, tile, |e| { e.s = from as u16; e.s2 = to as u16; }); }
        for id in self.groups[g].members.clone() {
            if let Some(i) = self.slot(id) {
                self.swap_ways(i, to);
                self.agents[i].wealth += 6.0;
                self.agents[i].skill[Action::Socialize as usize] = (self.agents[i].skill[Action::Socialize as usize] + 0.05).min(1.0);
                if first { self.agents[i].tell(t, Life::Trade, to as u32); }
            }
        }
    }
}

/// Unit vectors at golden-angle steps, precomputed so no trigonometry runs in the simulation.
const SPIRAL: [(f32, f32); 16] = [
    (1.0, 0.0), (-0.737, 0.676), (0.087, -0.996), (0.608, 0.794), (-0.985, -0.174), (0.844, -0.536), (-0.259, 0.966), (-0.461, -0.887),
    (0.940, 0.342), (-0.924, 0.382), (0.423, -0.906), (0.301, 0.954), (-0.866, -0.500), (0.976, -0.216), (-0.573, 0.819), (-0.131, -0.991),
];
