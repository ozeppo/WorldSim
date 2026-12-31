//! Individual lives: needs, decisions, work, marriage, birth and death.

use crate::craft::*;
use crate::model::*;
use crate::names;
use crate::world::{Biome, NO_BUILDING};
use crate::{season_growth, Sim, SLOT};

/// Collects scored options and keeps the winner's reasons.
struct Choice {
    best: Action,
    reason: Reason,
    all: [(Action, f32); ACTIONS],
    n: usize,
}

impl Choice {
    fn offer(&mut self, action: Action, factors: &[(Factor, f32)]) {
        let score: f32 = factors.iter().map(|f| f.1).sum();
        self.all[self.n] = (action, score);
        self.n += 1;
        if score > self.reason.score {
            self.best = action;
            self.reason.score = score;
            self.reason.factors = Default::default();
            for (k, f) in factors.iter().take(5).enumerate() { self.reason.factors[k] = *f; }
        }
    }
    fn finish(mut self) -> (Action, Reason) {
        let all = &mut self.all[..self.n];
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (k, r) in all.iter().filter(|a| a.0 != self.best).take(3).enumerate() { self.reason.rivals[k] = *r; }
        (self.best, self.reason)
    }
}

pub(crate) fn good_of(a: Action) -> usize {
    match a { Action::Chop => WOOD, Action::Quarry => STONE, Action::Mine => IRON, Action::Smith => TOOLS, Action::Dig => CLAY, Action::Trap => FURS, _ => FOOD }
}

/// What trappers and pickers bring home from a kind of land.
pub(crate) fn wild_good(b: Biome) -> Option<usize> {
    match b { Biome::Taiga | Biome::Tundra => Some(FURS), Biome::Jungle | Biome::Savanna => Some(SPICES), _ => None }
}

impl Sim {
    pub(crate) fn new_family(&mut self) -> u32 {
        let fams = &self.families;
        // Extinct houses may lend their name again once the living ones have used the table up.
        let name = names::family(&mut self.rng, &mut |n| fams.iter().any(|f| f.living > 0 && f.name == n));
        self.families.push(Family { name, living: 0, total: 0, peak: 0, since: self.tick, rulers: 0 });
        self.families.len() as u32 - 1
    }

    pub(crate) fn spawn(&mut self, tile: u32, female: bool, age: f32, family: u32, parents: Option<(Id, Id)>) -> Id {
        let slot = self.free_agents.pop().unwrap_or(self.agents.len() as u32);
        let id = match self.agents.get(slot as usize) {
            Some(old) => (((old.id >> 20) + 1) % 4095) << 20 | slot,
            None => slot,
        };
        let r = &mut self.rng;
        let (x, y) = self.world.xy(tile as usize);
        let mut a = Agent {
            id, alive: true, name: r.below(40) as u8, female, family, born: self.tick as i32 - (age * YEAR as f32) as i32,
            settlement: NONE16, group: NONE16, home: NO_BUILDING, tile, mv: 0, path: vec![],
            fx: x as f32, fy: y as f32, pfx: x as f32, pfy: y as f32,
            hunger: r.range(5.0, 30.0), energy: r.range(60.0, 100.0), social: r.range(0.0, 60.0), faith: r.range(40.0, 90.0),
            health: 100.0, sick: 0.0, pouch: 3.0, wealth: 5.0, tool: 0.0, tool_grade: 0.0, weapon: 0.0, ways: Default::default(),
            speech: [0.0; SOUNDS], custom: [0.5; CUSTOMS], creed: NONE16, zeal: 0.0, immune: 0, strain: 0, resist: r.range(0.1, 0.6),
            bold: r.f(), sociable: r.f(), skill: [0.0; ACTIONS], mother: NOBODY, father: NOBODY, parents: [NOBODY; 2], spouse: NOBODY, children: 0,
            friends: vec![], task: Task::default(), reason: Reason::default(), story: vec![(self.tick, Life::Born, NOBODY)],
        };
        for s in &mut a.skill { *s = r.range(0.0, 0.35); }
        let mut bred = None;
        if let Some((m, f)) = parents {
            a.mother = m;
            a.father = f;
            // Traits and aptitude run in families, with some drift.
            if let (Some(m), Some(f)) = (self.slot(m), self.slot(f)) {
                a.parents = [self.agents[m].code(), self.agents[f].code()];
                let mix = |x: f32, y: f32, d: f32| ((x + y) * 0.5 + d).clamp(0.0, 1.0);
                let (d1, d2) = (self.rng.bell() * 0.16, self.rng.bell() * 0.16);
                a.bold = mix(self.agents[m].bold, self.agents[f].bold, d1);
                a.sociable = mix(self.agents[m].sociable, self.agents[f].sociable, d2);
                bred = Some((m, f));
                for k in 0..ACTIONS { a.skill[k] += (self.agents[m].skill[k] + self.agents[f].skill[k]) * 0.08; }
            }
        }
        if slot as usize == self.agents.len() { self.agents.push(a) } else { self.agents[slot as usize] = a }
        if let Some((m, f)) = bred { self.bring_up(slot as usize, m, f); }
        let fam = &mut self.families[family as usize];
        fam.living += 1;
        fam.total += 1;
        fam.peak = fam.peak.max(fam.living);
        self.living += 1;
        id
    }

    pub(crate) fn marry(&mut self, a: Id, b: Id, tell: bool) {
        if let (Some(i), Some(j)) = (self.slot(a), self.slot(b)) {
            self.agents[i].spouse = b;
            self.agents[j].spouse = a;
            if tell {
                let t = self.tick;
                let (ca, cb) = (self.agents[i].code(), self.agents[j].code());
                self.agents[i].tell(t, Life::Married, cb);
                self.agents[j].tell(t, Life::Married, ca);
            }
        }
    }

    pub(crate) fn kill(&mut self, i: usize) {
        let (id, spouse, family, s, g, home) = {
            let a = &mut self.agents[i];
            if !a.alive { return; }
            a.alive = false;
            (a.id, a.spouse, a.family, a.settlement, a.group, a.home)
        };
        self.leave_work(i);
        self.agents[i].path = vec![];
        self.agents[i].friends = vec![];
        if let Some(j) = self.slot(spouse) {
            self.agents[j].spouse = NOBODY;
            let (t, code) = (self.tick, self.agents[i].code());
            self.agents[j].tell(t, Life::Widowed, code);
        }
        if home != NO_BUILDING { self.buildings[home as usize].residents = self.buildings[home as usize].residents.saturating_sub(1); }
        if s != NONE16 {
            self.settlements[s as usize].members.retain(|m| *m != id);
            self.settlements[s as usize].died += 1;
        }
        if g != NONE16 { self.groups[g as usize].members.retain(|m| *m != id); }
        self.families[family as usize].living -= 1;
        self.living -= 1;
        self.free_agents.push(id & SLOT);
    }

    /// Releases the workplace taken by the current task.
    pub(crate) fn leave_work(&mut self, i: usize) {
        let (action, building, s) = (self.agents[i].task.action, self.agents[i].task.building, self.agents[i].settlement);
        if self.agents[i].task.stage == Stage::Done { return; }
        if building != NO_BUILDING {
            let b = &mut self.buildings[building as usize];
            b.workers = b.workers.saturating_sub(1);
        }
        if s != NONE16 {
            let w = &mut self.settlements[s as usize].workers[action as usize];
            *w = w.saturating_sub(1);
        }
        let task = &mut self.agents[i].task;
        task.stage = Stage::Done;
        task.building = NO_BUILDING;
    }

    pub(crate) fn tick_agent(&mut self, i: usize) {
        let t = self.tick;
        let a = &mut self.agents[i];
        a.pfx = a.fx;
        a.pfy = a.fy;
        let age = a.age(t);
        let grown = age >= ADULT;
        a.hunger = (a.hunger + if grown { 0.8 } else { 0.5 }).min(100.0);
        a.social = (a.social + 0.18 + a.sociable * 0.3).min(100.0);
        a.faith = (a.faith - 0.10 - 0.05 * a.zeal).max(0.0);
        let busy = matches!(a.task.stage, Stage::Going | Stage::Working | Stage::Returning);
        if busy && a.task.action != Action::Rest { a.energy = (a.energy - if a.task.stage == Stage::Working { 0.8 } else { 0.4 }).max(0.0); }
        if a.hunger > 40.0 && a.pouch > 0.0 {
            let eat = a.pouch.min(a.hunger / 8.0);
            a.pouch -= eat;
            a.hunger -= eat * 8.0;
        }
        if a.hunger >= 100.0 { a.health -= 0.55 } else if a.hunger < 60.0 && a.sick <= 0.0 { a.health = (a.health + 0.2).min(100.0) }
        if a.sick > 0.0 {
            a.sick -= 1.0;
            a.energy = (a.energy - 0.3).max(0.0);
            if a.sick <= 0.0 {
                a.immune |= 1 << a.strain;
                a.tell(t, Life::SurvivedPlague, NOBODY);
            }
        }
        if (t + i as u32) % 12 == 0 && self.reaper(i, age) { return; }
        let a = &self.agents[i];
        if a.group != NONE16 { return; }
        let s = a.settlement as usize;
        // Children eat at the common table.
        if !grown && a.hunger > 45.0 && self.settlements[s].stock[FOOD] > 0.0 {
            let eat = self.settlements[s].stock[FOOD].min(5.0);
            self.settlements[s].stock[FOOD] -= eat;
            self.agents[i].hunger -= eat * 8.0;
        }
        match self.agents[i].task.stage {
            Stage::Done => self.decide(i, grown),
            Stage::Going | Stage::Returning => {
                if self.walk(i) { self.arrive(i) }
            }
            Stage::Working => {
                if self.agents[i].task.action == Action::Rest {
                    let a = &mut self.agents[i];
                    a.energy = (a.energy + if a.home != NO_BUILDING { 3.4 } else { 2.2 }).min(100.0);
                    if a.energy >= 97.0 || a.hunger > 85.0 { a.task.left = 0 }
                }
                self.agents[i].task.left -= 1;
                if self.agents[i].task.left <= 0 { self.complete(i) }
            }
        }
    }

    /// Checks for death by age, hunger or plague. True when the person died.
    fn reaper(&mut self, i: usize, age: f32) -> bool {
        let t = self.tick;
        let s = self.agents[i].settlement;
        if self.agents[i].sick > 0.0 {
            let v = self.strains[self.agents[i].strain as usize].virulence * (1.30 - 0.85 * self.agents[i].resist);
            let frail = if age < 5.0 || age > 50.0 { 1.6 } else { 1.0 };
            self.agents[i].health -= v * frail * self.rng.range(4.0, 14.0);
        }
        if (t as i32 - self.agents[i].born) / 12 == (ADULT * YEAR as f32) as i32 / 12 { self.agents[i].tell(t, Life::CameOfAge, NOBODY); }
        let old = ((age - 45.0) / 30.0).max(0.0);
        let hazard = if age < 3.0 { 0.0022 } else { 0.00022 + old * old * old * 0.006 };
        if self.agents[i].health <= 0.0 {
            let famished = self.agents[i].hunger >= 95.0;
            if self.agents[i].sick > 0.0 && !famished {
                self.totals.plague += 1;
                if s != NONE16 { self.settlements[s as usize].plague_deaths += 1; }
            } else if self.agents[i].hunger < 70.0 && s != NONE16 && self.settlements[s as usize].freezing > 0.0 {
                self.totals.cold += 1;
            } else {
                self.totals.hunger += 1;
                if s != NONE16 { self.settlements[s as usize].famine_deaths += 1; }
            }
        } else if self.rng.chance(hazard) {
            self.totals.age += 1;
        } else {
            return false;
        }
        self.kill(i);
        true
    }

    fn decide(&mut self, i: usize, grown: bool) {
        let s = self.agents[i].settlement as usize;
        let town = &self.settlements[s];
        let a = &self.agents[i];
        let mut c = Choice { best: Action::Idle, reason: Reason { score: 8.0, ..Default::default() }, all: [(Action::Idle, 0.0); ACTIONS], n: 0 };
        let mut whim = [0f32; ACTIONS];
        let taboo = if a.creed == NONE16 { Action::Idle } else { self.creeds[a.creed as usize].taboo };
        for w in &mut whim { *w = self.rng.range(-5.0, 5.0); }
        let tired = 1.0 - a.energy / 100.0;
        c.offer(Action::Rest, &[(Factor::Fatigue, tired * tired * 115.0)]);
        if !grown {
            c.offer(Action::Play, &[(Factor::Base, 30.0), (Factor::Whim, whim[0])]);
        } else {
            if a.pouch < 1.0 && town.stock[FOOD] > 0.5 { c.offer(Action::Eat, &[(Factor::Hunger, a.hunger * 1.25)]); }
            if town.members.len() > 1 { c.offer(Action::Socialize, &[(Factor::Loneliness, a.social * 0.5), (Factor::Whim, whim[1])]); }
            if self.has(s, Kind::Shrine) { c.offer(Action::Pray, &[(Factor::Doubt, (100.0 - a.faith) * 0.5), (Factor::Whim, whim[2])]); }
            for (k, w) in WORK.iter().enumerate() {
                let n = *w as usize;
                let value = town.wage[n];
                if value <= 0.0 || town.slots[n] == 0 { continue; }
                let load = town.workers[n] as f32 / town.slots[n] as f32;
                if load >= 1.0 { continue; }
                let pull = 60.0 * value / (value + 0.4);
                let habit = if a.task.action == *w { 4.0 } else { 0.0 };
                c.offer(*w, &[(Factor::Demand, 18.0 + pull), (Factor::Skill, (a.skill[n] - 0.3) * 16.0), (Factor::Crowding, -22.0 * load), (Factor::Habit, habit), (if *w == taboo { Factor::Taboo } else { Factor::Whim }, if *w == taboo { -55.0 * a.zeal } else { whim[k + 3] })]);
            }
        }
        let (action, reason) = c.finish();
        self.agents[i].reason = reason;
        if !self.begin(i, action) {
            // The spot is gone or unreachable: look around and think again tomorrow.
            self.agents[i].task = Task { action: Action::Idle, stage: Stage::Working, left: 3 + self.rng.below(5) as i16, building: NO_BUILDING, ..Default::default() };
            self.settlements[s].workers[Action::Idle as usize] += 1;
        }
    }

    pub(crate) fn has(&self, s: usize, kind: Kind) -> bool {
        self.settlements[s].buildings.iter().any(|b| self.buildings[*b as usize].kind == kind && self.buildings[*b as usize].progress >= 1.0)
    }

    fn begin(&mut self, i: usize, action: Action) -> bool {
        let s = self.agents[i].settlement as usize;
        let centre = self.settlements[s].tile;
        let home = self.agents[i].home;
        let mut building = NO_BUILDING;
        let target = match action {
            Action::Idle | Action::Travel => return false,
            Action::Rest | Action::Play => {
                let base = if home != NO_BUILDING { self.buildings[home as usize].tile } else { centre };
                if action == Action::Play || home == NO_BUILDING { self.stroll(base as usize, 3) as u32 } else { base }
            }
            Action::Eat => centre,
            Action::Socialize => self.stroll(centre as usize, 4) as u32,
            Action::Pray => match self.pick_building(s, Kind::Shrine, false) { Some(b) => self.buildings[b].tile, None => return false },
            Action::Forage | Action::Chop | Action::Quarry | Action::Dig | Action::Trap => {
                let town = &self.settlements[s];
                let list = match action { Action::Forage => &town.forage, Action::Chop => &town.chop, Action::Dig => &town.dig, Action::Trap => &town.trap, _ => &town.quarry };
                if list.is_empty() { return false; }
                // The lists are sorted by distance; two draws favour nearer spots.
                let k = self.rng.below(list.len()).min(self.rng.below(list.len()));
                list[k].0
            }
            Action::Farm | Action::Herd | Action::Mine | Action::Smith | Action::Fish => {
                let kind = match action { Action::Fish => Kind::Port, Action::Farm => Kind::Farm, Action::Herd => Kind::Pasture, Action::Mine => Kind::Mine, _ => Kind::Smithy };
                let Some(b) = self.pick_building(s, kind, true) else { return false };
                building = b as u32;
                let tile = self.buildings[b].tile as usize;
                let (dx, dy) = if kind.size() == 2 { (self.rng.below(2), self.rng.below(2)) } else { (0, 0) };
                (tile + dx + dy * self.world.w as usize) as u32
            }
            Action::Build => {
                let site = self.settlements[s].buildings.iter().copied().filter(|b| self.buildings[*b as usize].progress < 1.0 && self.buildings[*b as usize].workers < 5).next();
                let Some(b) = site else { return false };
                building = b;
                self.buildings[b as usize].tile
            }
        };
        let from = self.agents[i].tile as usize;
        let Some(path) = self.paths.find(&self.world, from, target as usize, 0, 4000) else { return false };
        if building != NO_BUILDING { self.buildings[building as usize].workers += 1; }
        self.settlements[s].workers[action as usize] += 1;
        let a = &mut self.agents[i];
        a.path = path;
        a.mv = 0;
        a.task = Task { action, stage: Stage::Going, target, building, left: 0, good: good_of(action) as u8, cargo: 0.0 };
        true
    }

    fn pick_building(&mut self, s: usize, kind: Kind, free: bool) -> Option<usize> {
        let list: Vec<usize> = self.settlements[s].buildings.iter().map(|b| *b as usize)
            .filter(|b| { let b = &self.buildings[*b]; b.kind == kind && b.progress >= 1.0 && (!free || (b.workers as u32) < kind.slots()) }).collect();
        if list.is_empty() { return None; }
        // Of two draws the better soil wins, which leaves tired fields fallow.
        let (a, b) = (list[self.rng.below(list.len())], list[self.rng.below(list.len())]);
        let soil = |b: usize| self.world.soil[self.buildings[b].tile as usize];
        Some(if soil(a) >= soil(b) { a } else { b })
    }

    /// A walkable tile near `c`, or `c` itself.
    pub(crate) fn stroll(&mut self, c: usize, r: i32) -> usize {
        let (x, y) = self.world.xy(c);
        for _ in 0..6 {
            let (nx, ny) = (x + self.rng.below((r * 2 + 1) as usize) as i32 - r, y + self.rng.below((r * 2 + 1) as usize) as i32 - r);
            if self.world.inside(nx, ny) {
                let j = self.world.idx(nx, ny);
                if self.world.land[j] == self.world.land[c] && self.world.walkable(j) && !self.world.biome[j].is_fresh() { return j; }
            }
        }
        c
    }

    /// Advances along the path. True once the end is reached.
    fn walk(&mut self, i: usize) -> bool {
        let a = &mut self.agents[i];
        a.mv += 11;
        while let Some(&next) = a.path.last() {
            let (x, y) = self.world.xy(a.tile as usize);
            let (nx, ny) = self.world.xy(next as usize);
            let mut cost = self.world.cost(next as usize, 0).unwrap_or(10);
            if x != nx && y != ny { cost = cost * 14 / 10; }
            if a.mv < cost {
                let k = a.mv as f32 / cost as f32;
                a.fx = x as f32 + (nx - x) as f32 * k;
                a.fy = y as f32 + (ny - y) as f32 * k;
                return false;
            }
            a.mv -= cost;
            a.tile = next;
            a.path.pop();
            self.world.wear[next as usize] += 0.075;
        }
        let (x, y) = self.world.xy(a.tile as usize);
        a.fx = x as f32;
        a.fy = y as f32;
        a.mv = 0;
        true
    }

    fn arrive(&mut self, i: usize) {
        let s = self.agents[i].settlement as usize;
        if self.agents[i].task.stage == Stage::Returning {
            let (good, amount) = (self.agents[i].task.good as usize, self.agents[i].task.cargo);
            self.settlements[s].stock[good] += amount;
            self.agents[i].wealth += amount * self.settlements[s].price[good];
            self.agents[i].task.cargo = 0.0;
            self.visit_store(i, s);
            self.leave_work(i);
            return;
        }
        let left = match self.agents[i].task.action {
            Action::Eat => 1,
            Action::Rest => 60,
            Action::Socialize => 9,
            Action::Pray => 10,
            Action::Play => 6 + self.rng.below(14) as i16,
            Action::Forage => 8,
            Action::Chop | Action::Quarry | Action::Dig | Action::Trap => 12,
            Action::Fish => 14,
            Action::Mine => 14,
            _ => 20,
        };
        self.agents[i].task.left = left;
        self.agents[i].task.stage = Stage::Working;
    }

    /// Fills the pouch, and picks up a tool if one is for sale.
    fn visit_store(&mut self, i: usize, s: usize) {
        let town = &mut self.settlements[s];
        let a = &mut self.agents[i];
        let heads = town.members.len().max(1) as f32;
        let ration = (town.stock[FOOD] / heads).clamp(0.0, 5.0);
        let want = (ration + a.hunger / 8.0 - a.pouch).min(town.stock[FOOD]).clamp(0.0, 9.0);
        town.stock[FOOD] -= want;
        a.pouch += want;
        a.wealth = (a.wealth - want * town.price[FOOD]).max(0.0);
        if a.tool <= 0.0 && town.stock[TOOLS] >= 1.0 && a.wealth >= town.price[TOOLS] * 0.5 {
            town.stock[TOOLS] -= 1.0;
            a.wealth = (a.wealth - town.price[TOOLS]).max(0.0);
            a.tool = 700.0 + 200.0 * town.grade[0];
            a.tool_grade = town.grade[0];
        }
    }

    fn complete(&mut self, i: usize) {
        let (t, s) = (self.tick, self.agents[i].settlement as usize);
        let task = self.agents[i].task.clone();
        let n = task.action as usize;
        let tile = task.target as usize;
        let grip = if self.agents[i].tool > 0.0 { 0.10 + 0.24 * self.agents[i].tool_grade } else { 0.0 };
        // In the fiercest heat people rest through the middle of the day.
        let swelter = 1.0 - (self.world.warmth(tile, t) - 0.98).clamp(0.0, 0.3);
        let craft = (0.75 + self.agents[i].skill[n] * 0.7) * (1.0 + grip) * swelter * self.cfg.productivity;
        let mut yielded = 0.0;
        match task.action {
            Action::Eat => self.visit_store(i, s),
            Action::Pray => {
                let creed = self.agents[i].creed;
                let strict = if creed == NONE16 { 0.0 } else { self.creeds[creed as usize].strict };
                let a = &mut self.agents[i];
                a.faith = (a.faith + 70.0).min(100.0);
                if creed != NONE16 { a.zeal += (0.45 + 0.5 * strict - a.zeal) * 0.25; }
                // Temples and stores are where counting and noting down pays.
                if self.settlements[s].members.len() > 45 && self.rng.chance(0.10) { self.practise(i, s, RECORD); }
            }
            Action::Socialize => self.mingle(i, s),
            Action::Forage => {
                yielded = (7.0 * craft).min(self.world.food[tile]);
                self.world.food[tile] -= yielded;
            }
            Action::Chop => {
                yielded = (9.0 * craft).min(self.world.wood[tile]);
                self.world.wood[tile] -= yielded;
            }
            Action::Quarry => {
                yielded = (6.0 * craft).min(self.world.stone[tile]);
                self.world.stone[tile] -= yielded;
            }
            Action::Farm if self.buildings[task.building as usize].kind == Kind::Farm => {
                let growth = season_growth(t, self.world.mild(tile)) * self.growth_at(tile);
                let mut soil = 0.0;
                let base = self.buildings[task.building as usize].tile as usize;
                for k in [0, 1, self.world.w as usize, self.world.w as usize + 1] {
                    soil += self.world.soil[base + k] * 0.25;
                    self.world.soil[base + k] = (self.world.soil[base + k] - 0.0024 * growth).max(0.05);
                }
                yielded = 8.6 * craft * soil * growth * self.husbandry(s, false);
            }
            Action::Herd => {
                let growth = 0.5 + 0.5 * self.growth_at(tile);
                yielded = 5.0 * craft * (0.45 + self.world.soil[tile].min(0.7)) * growth * self.husbandry(s, true);
            }
            Action::Mine => {
                // Miners follow whichever ore around the shaft fetches the most.
                let near: Vec<usize> = self.world.tiles_near(tile, 3).filter(|j| self.world.ore[*j] > 0.0 && ORES.contains(&(self.world.lode[*j] as usize))).collect();
                let price = self.settlements[s].price;
                if let Some(good) = near.iter().map(|j| self.world.lode[*j] as usize).max_by(|a, b| price[*a].total_cmp(&price[*b]).then(a.cmp(b))) {
                    let mut left = if good == GOLD { 2.0 } else { 6.0 } * craft;
                    for j in near {
                        if self.world.lode[j] as usize != good { continue; }
                        let take = left.min(self.world.ore[j]);
                        self.world.ore[j] -= take;
                        left -= take;
                        yielded += take;
                    }
                    self.agents[i].task.good = good as u8;
                }
            }
            Action::Dig => {
                yielded = (7.0 * craft).min(self.world.ore[tile]);
                self.world.ore[tile] -= yielded;
                self.agents[i].task.good = self.world.lode[tile];
            }
            Action::Trap => {
                // Furs and spices come from the wild, which feeds fewer foragers afterwards.
                yielded = (0.55 * self.world.food[tile] * craft).min(3.5);
                self.world.food[tile] = (self.world.food[tile] - yielded).max(0.0);
                self.agents[i].task.good = wild_good(self.world.biome[tile]).unwrap_or(FURS) as u8;
            }
            Action::Fish => {
                self.practise(i, s, BOAT);
                let boat = sail(&self.agents[i].ways[BOAT].p);
                let ice = if self.world.warmth(tile, t) < 0.12 { 0.3 } else { 1.0 };
                yielded = 6.6 * craft * boat.catch * ice * self.world.fish(tile);
            }
            Action::Smith => {
                self.practise(i, s, FURNACE);
                yielded = self.fire(i, s, craft);
            }
            Action::Build => self.raise(task.building as usize, 20.0 * craft),
            _ => {}
        }
        let a = &mut self.agents[i];
        if WORK.contains(&task.action) {
            a.skill[n] = (a.skill[n] + 0.006 * (1.0 - a.skill[n])).min(1.0);
            a.tool = (a.tool - 14.0).max(0.0);
        }
        if yielded > 0.05 {
            // Someone going hungry fills their own pouch before the warehouse.
            if a.task.good as usize == FOOD && a.hunger > 45.0 {
                let keep = yielded.min(5.0);
                a.pouch += keep;
                yielded -= keep;
            }
            a.task.cargo = yielded;
            let from = a.tile as usize;
            if let Some(path) = self.paths.find(&self.world, from, self.settlements[s].tile as usize, 0, 6000) {
                self.agents[i].path = path;
                self.agents[i].task.stage = Stage::Returning;
                return;
            }
        }
        self.leave_work(i);
    }

    /// One firing of the furnace: pots, tools or weapons, whichever is worth most right now.
    fn fire(&mut self, i: usize, s: usize, craft: f32) -> f32 {
        let way = self.agents[i].ways[FURNACE].p;
        let have = self.at_hand(s);
        let metal = best_metal(&way, have);
        let pots = pot_quality(heat(&way));
        let town = &mut self.settlements[s];
        let p = town.price;
        let enough = |used: &[(usize, f32); 2], per: f32| used.iter().filter(|u| u.1 > 0.0).fold(9.0f32, |m, u| m.min(town.stock[u.0] / (u.1 * per)));
        let mut best = (0.4, POTS, 0.0, 0.0, [(STONE, 0.0); 2], 0u8);
        let clay = [(CLAY, 1.0), (CLAY, 0.0)];
        let n = (3.4 * craft * pots).min(enough(&clay, 2.0));
        if n > 0.2 { best = (n * p[POTS] - n * 2.0 * p[CLAY], POTS, n, 1.0, clay, 0); }
        for good in [TOOLS, WEAPONS] {
            // Flint and stone need no furnace at all.
            let flint = [(STONE, 1.0), (STONE, 0.0)];
            let n = (1.6 * craft).min(enough(&flint, 1.5));
            let gain = n * p[good] * 0.7 - n * 1.5 * p[STONE];
            if n > 0.2 && gain > best.0 { best = (gain, good, n, 0.6, flint, 99); }
            if let Some(m) = metal {
                let n = (2.2 * craft * m.yields).min(enough(&m.used, 1.5));
                let gain = n * p[good] * (0.5 + 0.5 * m.quality) - n * 1.5 * m.used.iter().map(|u| u.1 * p[u.0]).sum::<f32>() * 0.5;
                if n > 0.2 && gain > best.0 { best = (gain, good, n, m.quality, m.used, m.mark); }
            }
        }
        let (_, good, n, grade, used, mark) = best;
        let fuel = n * if mark == 99 { 0.1 } else { fuel(&way) };
        if n <= 0.2 || town.stock[WOOD] < fuel { return 0.0; }
        town.stock[WOOD] -= fuel;
        for (g, share) in used { town.stock[g] = (town.stock[g] - n * share * if good == POTS { 2.0 } else { 1.5 }).max(0.0); }
        self.agents[i].task.good = good as u8;
        if good != POTS {
            let k = good - TOOLS;
            let old = town.stock[good];
            town.grade[k] = (town.grade[k] * old + grade * n) / (old + n);
        }
        // Only now, with the thing in hand, does anyone have a name for it.
        if good == POTS { if pots > 0.45 { self.mark(s, POTTERY); } } else if mark != 99 {
            self.mark(s, mark);
            if mark == BRONZE { self.mark(s, SMELTING); }
            if mark == STEEL { self.mark(s, IRONWORK); }
        }
        n
    }

    /// Two people of the same settlement talk; friendships and marriages start here.
    fn mingle(&mut self, i: usize, s: usize) {
        self.agents[i].social = (self.agents[i].social - 75.0).max(0.0);
        let members = &self.settlements[s].members;
        if members.len() < 2 { return; }
        let other = members[self.rng.below(members.len())];
        let Some(j) = self.slot(other) else { return };
        if i == j || !self.agents[j].adult(self.tick) || self.agents[j].group != NONE16 { return; }
        let warmth = 12.0 + 10.0 * (self.agents[i].sociable + self.agents[j].sociable) - 26.0 * (self.agents[i].bold * self.agents[j].bold) * self.rng.f();
        for (p, q) in [(i, j), (j, i)] {
            let qid = self.agents[q].id;
            let f = &mut self.agents[p].friends;
            match f.iter_mut().find(|x| x.0 == qid) {
                Some(x) => x.1 = (x.1 + warmth).clamp(-100.0, 100.0),
                None => {
                    if f.len() >= 6 {
                        let (weakest, _) = f.iter().enumerate().min_by(|a, b| a.1 .1.abs().total_cmp(&b.1 .1.abs())).unwrap();
                        f.remove(weakest);
                    }
                    f.push((qid, warmth));
                }
            }
        }
        self.agents[j].social = (self.agents[j].social - 30.0).max(0.0);
        self.rub_off(i, j, s);
        self.court(i, s);
    }

    /// Single adults look for a match among the settlement's singles.
    fn court(&mut self, i: usize, s: usize) {
        let a = &self.agents[i];
        let age = a.age(self.tick);
        if a.spouse != NOBODY || age > 50.0 { return; }
        let members = self.settlements[s].members.clone();
        for _ in 0..8 {
            let k = self.rng.below(members.len());
            let Some(j) = self.slot(members[k]) else { continue };
            let (a, b) = (&self.agents[i], &self.agents[j]);
            let gap = b.age(self.tick);
            let kin = a.family == b.family && (a.mother == b.mother || a.mother == b.id || b.mother == a.id || a.father == b.id || b.father == a.id);
            if b.spouse != NOBODY || b.female == a.female || kin || gap < 16.0 || (gap - age).abs() > 14.0 || b.group != NONE16 { continue; }
            let (x, y) = (a.id, b.id);
            self.marry(x, y, true);
            // The couple shares the roomier home.
            let (hi, hj) = (self.agents[i].home, self.agents[j].home);
            if hi == NO_BUILDING && hj != NO_BUILDING { self.move_in(i, hj) } else if hi != NO_BUILDING { self.move_in(j, hi) }
            return;
        }
    }

    pub(crate) fn move_in(&mut self, i: usize, home: u32) {
        let old = self.agents[i].home;
        if old != NO_BUILDING { self.buildings[old as usize].residents = self.buildings[old as usize].residents.saturating_sub(1); }
        self.agents[i].home = home;
        if home != NO_BUILDING { self.buildings[home as usize].residents += 1; }
    }

    /// Births for one settlement; called every 12 ticks.
    pub(crate) fn births(&mut self, s: usize) {
        let t = self.tick;
        let room = (1.0 - self.living as f32 / self.cfg.people_cap as f32).max(0.0);
        let town = &self.settlements[s];
        let heads = town.members.len() as f32;
        let plenty = (town.stock[FOOD] / heads.max(1.0) / 5.0).clamp(0.0, 1.3);
        let beds = (town.beds as f32 * 1.15 / heads.max(1.0)).clamp(0.25, 1.0);
        let p = 0.0135 * plenty * beds * (room * 3.0).min(1.0);
        for id in town.members.clone() {
            let Some(i) = self.slot(id) else { continue };
            let a = &self.agents[i];
            let age = a.age(t);
            if !a.female || a.spouse == NOBODY || !(16.0..43.0).contains(&age) || a.hunger > 70.0 || a.group != NONE16 { continue; }
            let Some(f) = self.slot(a.spouse) else { continue };
            if self.agents[f].group != NONE16 || self.agents[f].settlement as usize != s { continue; }
            let chance = p * if age > 35.0 { 0.5 } else { 1.0 } / (1.0 + a.children as f32 * 0.09);
            if !self.rng.chance(chance) { continue; }
            let (tile, father, home) = (self.agents[i].tile, self.agents[f].id, self.agents[i].home);
            // Children take the family name of the father, unless the mother rules.
            let family = if self.nations.iter().any(|n| n.alive && n.ruler == id) { self.agents[i].family } else { self.agents[f].family };
            let female = self.rng.chance(0.5);
            let child = self.spawn(tile, female, 0.0, family, Some((id, father)));
            let c = self.slot(child).unwrap();
            self.agents[c].settlement = s as u16;
            self.move_in(c, home);
            self.settlements[s].members.push(child);
            self.settlements[s].born += 1;
            self.totals.born += 1;
            let code = self.agents[c].code();
            for p in [i, f] {
                self.agents[p].children += 1;
                self.agents[p].tell(t, Life::Child, code);
            }
        }
    }
}
