//! Read-only snapshots for a viewer: flat buffers for drawing, JSON for panels.
//! Text is left to the viewer; everything here is ids, names, numbers and codes.

use crate::model::*;
use crate::world::{Biome, NO_BUILDING, NO_OWNER, PATH, ROAD};
use crate::Sim;
use serde_json::{json, Value};

pub const AGENT_STRIDE: usize = 8;
pub const BUILDING_STRIDE: usize = 8;
pub const GROUP_STRIDE: usize = 7;

fn r1(v: f32) -> f64 { (v as f64 * 10.0).round() / 10.0 }

impl Sim {
    /// Hue 0..359 of a settlement's flag, or -1 without a nation.
    pub fn hue(&self, s: u16) -> f32 { self.nations.get(self.nation_of(s) as usize).map_or(-1.0, |n| n.hue as f32) }

    /// Two RGBA layers per tile. Layer one: biome, height, tree cover, road.
    /// Layer two: owner code, nation code, soil, drought.
    /// `show` picks the third byte of layer two: 0 soil, 1 climate, 2 furnaces, 3 boats, 4 what lies in the ground,
    /// 5 languages, 6 faiths (both 1 + hue/360*250, 0 = none), 7 diseases known.
    pub fn draw_tiles(&self, show: u32, a: &mut Vec<u8>, b: &mut Vec<u8>) {
        let w = &self.world;
        let n = w.biome.len();
        a.clear();
        b.clear();
        a.reserve(n * 4);
        b.reserve(n * 4);
        let codes: Vec<(u8, u8)> = self.settlements.iter().map(|s| {
            let hue = self.hue(s.id);
            ((s.id % 250) as u8 + 1, if hue < 0.0 { 0 } else { (hue / 360.0 * 250.0) as u8 + 1 })
        }).collect();
        for i in 0..n {
            let trees = if w.wood_max[i] > 0.0 { (w.wood[i] / 48.0 * 255.0).min(255.0) as u8 } else { 0 };
            let road = if w.wear[i] >= ROAD { 255 } else if w.wear[i] >= PATH { 150 } else { (w.wear[i] * 6.0) as u8 };
            // Snow line and tundra follow the climate of the day.
            let warm = w.mild(i);
            let look = match w.biome[i] {
                b if w.shift == 0.0 || b.is_water() || b.is_rocky() || b == Biome::River => b,
                Biome::Snow if warm > 0.10 => Biome::Tundra,
                Biome::Tundra if warm > 0.22 => Biome::Steppe,
                _ if warm < 0.10 => Biome::Snow,
                _ if warm < 0.22 => Biome::Tundra,
                b => b,
            };
            a.extend([look as u8, w.elev[i], trees, road]);
            let (o, nat) = if w.owner[i] == NO_OWNER { (0, 0) } else { codes[w.owner[i] as usize] };
            let dry = if self.droughts.is_empty() { 0 } else { ((1.0 - self.growth_at(i)) * 255.0) as u8 };
            let town = self.settlements.get(w.owner[i] as usize);
            let third = match show {
                1 => (w.mild(i) * 200.0).clamp(0.0, 255.0),
                2 => town.filter(|t| t.best[0].score > 0.0).map_or(0.0, |t| ((crate::craft::heat(&t.best[0].p) - 520.0) / 860.0 * 200.0).clamp(1.0, 200.0)),
                3 => town.filter(|t| t.boat > 0).map_or(0.0, |t| (t.boat as f32 * 25.0).min(200.0)),
                5 => town.and_then(|t| self.tongues.get(t.tongue as usize)).map_or(0.0, |t| 1.0 + t.hue as f32 / 360.0 * 250.0),
                6 => town.and_then(|t| self.creeds.get(t.creed as usize)).map_or(0.0, |t| 1.0 + t.hue as f32 / 360.0 * 250.0),
                7 => town.map_or(0.0, |t| if t.plague.is_some() { 255.0 } else { 1.0 + (t.germs.count_ones() as f32 * 14.0).min(200.0) }),
                4 => if w.ore[i] > 1.0 { w.lode[i] as f32 } else { 0.0 },
                _ => w.soil[i] * 200.0,
            };
            b.extend([o, nat, third as u8, dry]);
        }
    }

    /// `[x, y, look, hue, action, facing, slot, marks]`; marks: 1 sick, 2 carrying, 4 starving.
    pub fn draw_agents(&self, blend: f32, out: &mut Vec<f32>) {
        out.clear();
        for (i, a) in self.agents.iter().enumerate() {
            if !a.alive { continue; }
            let age = a.age(self.tick);
            let group = self.groups.get(a.group as usize);
            let (x, y) = (a.pfx + (a.fx - a.pfx) * blend, a.pfy + (a.fy - a.pfy) * blend);
            let afloat = group.is_some_and(|g| self.world.biome[g.tile as usize].is_water());
            // People at home are indoors.
            if a.task.action == Action::Rest && a.task.stage == Stage::Working && a.home != NO_BUILDING { continue; }
            if afloat { continue; }
            let look = if group.is_some_and(|g| g.kind == GroupKind::Army) { 4.0 } else if age < ADULT { 2.0 } else if age > 58.0 { 3.0 } else if a.female { 0.0 } else { 1.0 };
            let hue = self.hue(if a.settlement != NONE16 { a.settlement } else { group.map_or(NONE16, |g| g.from) });
            let marks = (a.sick > 0.0) as u8 + 2 * (a.task.cargo > 0.0) as u8 + 4 * (a.hunger > 90.0) as u8;
            out.extend([x, y, look, hue, a.task.action as u8 as f32, if a.fx < a.pfx { -1.0 } else { 1.0 }, i as f32, marks as f32]);
        }
    }

    /// `[x, y, kind, level, progress, hue, ruin, index]`
    pub fn draw_buildings(&self, out: &mut Vec<f32>) {
        out.clear();
        for (i, b) in self.buildings.iter().enumerate() {
            if !b.alive { continue; }
            let (x, y) = self.world.xy(b.tile as usize);
            let capital = b.kind == Kind::Warehouse && self.nations.iter().any(|n| n.alive && n.capital == b.settlement);
            out.extend([x as f32, y as f32, b.kind as u8 as f32, if capital { 9.0 } else { b.level as f32 }, b.progress.min(1.0), self.hue(b.settlement), b.ruin as u8 as f32, i as f32]);
        }
    }

    /// `[x, y, kind, hue, afloat, people, index]`
    pub fn draw_groups(&self, out: &mut Vec<f32>) {
        out.clear();
        for (i, g) in self.groups.iter().enumerate() {
            if !g.alive { continue; }
            let afloat = self.world.biome[g.tile as usize].is_water();
            out.extend([g.fx, g.fy, g.kind as u8 as f32 + if g.fighting > 0 { 10.0 } else { 0.0 }, self.hue(g.from), afloat as u8 as f32, g.members.len() as f32, i as f32]);
        }
    }

    /// The person nearest to a point within `r` tiles.
    pub fn agent_at(&self, x: f32, y: f32, r: f32) -> Option<Id> {
        self.agents.iter().filter(|a| a.alive && !(a.task.action == Action::Rest && a.task.stage == Stage::Working && a.home != NO_BUILDING))
            .map(|a| ((a.fx - x) * (a.fx - x) + (a.fy - y) * (a.fy - y), a.id)).filter(|a| a.0 < r * r).min_by(|a, b| a.0.total_cmp(&b.0)).map(|a| a.1)
    }

    pub fn json_world(&self) -> Value {
        let season = self.tick % YEAR / 90;
        json!({
            "tick": self.tick, "year": self.tick / YEAR, "season": season, "people": self.living, "w": self.world.w, "h": self.world.h,
            "seed": self.cfg.seed, "wars": self.wars.iter().filter(|w| !w.over).map(|w| json!([w.a, w.b])).collect::<Vec<_>>(),
            "droughts": self.droughts.len(), "last_event": self.next_event,
            "totals": self.totals,
            "arts": self.firsts.iter().map(|(m, t, s)| json!({"mark": m, "tick": t, "town": self.town_ref(*s), "held": self.settlements.iter().filter(|x| x.alive && x.marks >> m & 1 == 1).count()})).collect::<Vec<_>>(),
            "climate": {"shift": r1(self.world.shift * 40.0), "to": r1(self.turn_to * 40.0)},
            "tamed": self.tamed.iter().map(|(k, t, s)| json!({"kind": k, "tick": t, "town": self.town_ref(*s), "held": self.settlements.iter().filter(|x| x.alive && x.seeds[*k as usize] >= 0.5).count()})).collect::<Vec<_>>(),
            "tongues": self.tongues.iter().enumerate().filter(|t| t.1.alive).map(|(k, t)| json!({"id": k, "name": t.name, "hue": t.hue, "n": t.speakers, "since": t.since, "from": self.tongue_ref(t.parent)})).collect::<Vec<_>>(),
            "creeds": self.creeds.iter().enumerate().filter(|t| t.1.alive && t.1.believers > 0).map(|(k, t)| json!({"id": k, "name": t.name, "hue": t.hue, "n": t.believers, "since": t.since, "from": self.creed_ref(t.parent),
                "founder": t.founder, "seat": self.town_ref(t.seat), "strict": r1(t.strict * 10.0), "mission": r1(t.mission * 10.0), "taboo": t.taboo as u8})).collect::<Vec<_>>(),
            "strains": self.strains.iter().filter(|x| x.alive).count(), "contacts": self.contacts.len(),
            "settlements": self.settlements.iter().filter(|s| s.alive).map(|s| {
                let (x, y) = self.world.xy(s.tile as usize);
                let capital = self.nations.get(s.nation as usize).is_some_and(|n| n.capital == s.id);
                json!({"id": s.id, "name": s.name, "x": x, "y": y, "n": s.members.len(), "nation": if s.nation == NONE16 { -1 } else { s.nation as i32 }, "capital": capital,
                    "famine": s.famine.is_some(), "plague": s.plague.is_some(), "welfare": s.welfare.round()})
            }).collect::<Vec<_>>(),
            "nations": self.nations.iter().filter(|n| n.alive).map(|n| {
                let towns: Vec<_> = self.towns_of(n.id).collect();
                json!({"id": n.id, "name": n.name, "hue": n.hue, "towns": towns.len(), "people": towns.iter().map(|s| s.members.len()).sum::<usize>()})
            }).collect::<Vec<_>>(),
        })
    }

    /// Furnace heat and boat qualities behind someone's way of working; null when unknown.
    fn json_ways(w: &[crate::craft::Way; crate::craft::CRAFTS]) -> Value {
        let b = crate::craft::sail(&w[1].p);
        let pct = |p: &[f32; 4]| p.map(|v| (v * 100.0).round());
        json!([
            if w[0].score > 0.0 { json!({"p": pct(&w[0].p), "heat": crate::craft::heat(&w[0].p).round()}) } else { Value::Null },
            if w[1].score > 0.0 { json!({"p": pct(&w[1].p), "safe": (b.safe * 100.0).round(), "speed": r1(b.speed), "off": crate::world::OFFSHORE[crate::craft::boat_level(&b) as usize]}) } else { Value::Null },
            if w[2].score > 0.0 { json!({"p": pct(&w[2].p), "keeps": (crate::craft::fidelity(&w[2].p) * 100.0).round()}) } else { Value::Null },
        ])
    }

    fn tongue_ref(&self, k: u16) -> Value { self.tongues.get(k as usize).map_or(Value::Null, |t| json!({"id": k, "name": t.name, "hue": t.hue})) }
    fn creed_ref(&self, k: u16) -> Value { self.creeds.get(k as usize).map_or(Value::Null, |t| json!({"id": k, "name": t.name, "hue": t.hue, "taboo": t.taboo as u8})) }
    fn town_ref(&self, s: u16) -> Value { self.settlements.get(s as usize).map_or(Value::Null, |x| json!({"id": s, "name": x.name, "alive": x.alive})) }
    fn nation_ref(&self, n: u16) -> Value { self.nations.get(n as usize).map_or(Value::Null, |x| json!({"id": n, "name": x.name, "hue": x.hue, "alive": x.alive})) }
    fn person_ref(&self, id: Id) -> Value { self.agent(id).map_or(Value::Null, |a| json!({"id": id, "name": self.full_name(a), "age": a.age(self.tick) as u32})) }

    pub fn json_agent(&self, id: Id) -> Value {
        let Some(a) = self.agent(id) else { return Value::Null };
        let t = self.tick;
        let group = self.groups.get(a.group as usize);
        json!({
            "id": id, "name": self.full_name(a), "age": a.age(t) as u32, "female": a.female, "x": a.fx, "y": a.fy,
            "settlement": self.town_ref(a.settlement), "nation": self.nation_ref(self.nation_of(a.settlement)),
            "group": group.map(|g| json!({"kind": g.kind as u8, "purse": g.purse.round(), "stops": g.stops, "to": self.town_ref(g.to), "from": self.town_ref(g.from), "returning": g.returning, "fighting": g.fighting > 0})),
            "ruler": self.nations.iter().find(|n| n.alive && n.ruler == id).map(|n| self.nation_ref(n.id)),
            "leader": self.settlements.get(a.settlement as usize).is_some_and(|s| s.leader == id),
            "needs": {"hunger": a.hunger.round(), "energy": a.energy.round(), "social": a.social.round(), "faith": a.faith.round(), "health": a.health.round()},
            "sick": a.sick > 0.0, "home": a.home != NO_BUILDING, "wealth": a.wealth.round(), "pouch": r1(a.pouch), "tool": a.tool > 0.0, "weapon": a.weapon > 0.0, "ways": Self::json_ways(&a.ways),
            "speech": self.settlements.get(a.settlement as usize).map(|t| self.tongue_ref(t.tongue)), "creed": self.creed_ref(a.creed), "zeal": (a.zeal * 100.0).round(),
            "custom": a.custom.map(|v| r1(v * 10.0)), "immune": a.immune.count_ones(), "resist": (a.resist * 100.0).round(),
            "bold": r1(a.bold * 10.0), "sociable": r1(a.sociable * 10.0),
            "action": a.task.action as u8, "stage": a.task.stage as u8, "cargo": r1(a.task.cargo), "good": a.task.good,
            "reason": {"score": r1(a.reason.score), "factors": a.reason.factors.iter().filter(|f| f.1.abs() > 0.5).map(|f| json!([f.0 as u8, r1(f.1)])).collect::<Vec<_>>(),
                "rivals": a.reason.rivals.iter().filter(|f| f.1 > 1.0).map(|f| json!([f.0 as u8, r1(f.1)])).collect::<Vec<_>>()},
            "skills": WORK.iter().map(|w| json!([*w as u8, (a.skill[*w as usize] * 100.0).round()])).collect::<Vec<_>>(),
            "mother": {"name": self.decode_name(a.parents[0]), "ref": self.person_ref(a.mother)}, "father": {"name": self.decode_name(a.parents[1]), "ref": self.person_ref(a.father)},
            "spouse": self.person_ref(a.spouse), "children": a.children,
            "family": {"name": self.families[a.family as usize].name, "living": self.families[a.family as usize].living, "total": self.families[a.family as usize].total, "rulers": self.families[a.family as usize].rulers},
            "friends": a.friends.iter().filter(|f| self.agent(f.0).is_some()).map(|f| json!({"who": self.person_ref(f.0), "warmth": f.1.round()})).collect::<Vec<_>>(),
            "story": a.story.iter().map(|(when, what, who)| json!({"tick": when, "what": *what as u8, "name": match what {
                Life::Married | Life::Child | Life::Widowed => self.decode_name(*who),
                Life::Moved | Life::Founded | Life::Fought | Life::Trade => self.settlements.get(*who as usize).map(|s| s.name.clone()).unwrap_or_default(),
                Life::Ruler => self.nations.get(*who as usize).map(|s| s.name.clone()).unwrap_or_default(),
                _ => String::new() }})).collect::<Vec<_>>(),
        })
    }

    pub fn json_settlement(&self, s: usize) -> Value {
        let Some(x) = self.settlements.get(s) else { return Value::Null };
        let (px, py) = self.world.xy(x.tile as usize);
        let mut count = [0u32; 9];
        let mut sites = Vec::new();
        for b in &x.buildings {
            let b = &self.buildings[*b as usize];
            if b.progress >= 1.0 { count[b.kind as usize] += 1 } else { sites.push(json!([b.kind as u8, (b.progress * 100.0).round()])) }
        }
        json!({
            "id": s, "name": x.name, "alive": x.alive, "x": px, "y": py, "founded": x.founded, "parent": x.parent.map(|p| self.town_ref(p)), "nation": self.nation_ref(x.nation),
            "capital": self.nations.get(x.nation as usize).is_some_and(|n| n.capital as usize == s), "leader": self.person_ref(x.leader),
            "people": x.members.len(), "adults": x.adults, "beds": x.beds, "peak": x.peak, "born": x.born, "died": x.died,
            "welfare": x.welfare.round(), "hunger": x.hunger.round(), "unrest": x.unrest.round(), "gold": x.gold.round(),
            "famine": x.famine, "plague": x.plague, "drought": x.drought,
            "goods": (0..GOODS).map(|g| json!([r1(x.stock[g]), r1(x.target[g]), (x.price[g] * 100.0).round() / 100.0])).collect::<Vec<_>>(),
            "work": WORK.iter().map(|w| json!([*w as u8, x.workers[*w as usize], x.slots[*w as usize], (x.wage[*w as usize] * 100.0).round() / 100.0])).collect::<Vec<_>>(),
            "ways": Self::json_ways(&x.best), "boat": x.boat, "marks": x.marks, "warmth": r1(self.world.mild(x.tile as usize) * 40.0 - 8.0), "freezing": x.freezing > 0.05, "lodes": x.lodes,
            "tongue": self.tongue_ref(x.tongue), "creed": self.creed_ref(x.creed), "devout": (x.devout * 100.0).round(), "custom": x.custom.map(|v| r1(v * 10.0)),
            "seeds": x.seeds.map(|v| (v * 100.0).round()), "germs": x.germs.count_ones(), "record": (x.record * 100.0).round(), "slack": (x.slack * 100.0).round(),
            "archive": x.archive.map(|w| w.score > 0.0),
            "buildings": count, "sites": sites, "history": x.history,
            "plans": x.plans.iter().map(|p| json!([p.kind as u8, p.score.round(), p.why as u8])).collect::<Vec<_>>(),
            "near": x.near.iter().filter(|n| self.settlements[n.0 as usize].alive).map(|(o, d)| { let b = self.bonds.get(&Self::bond_key(s as u16, *o)).cloned().unwrap_or_default();
                json!({"town": self.town_ref(*o), "nation": self.nation_ref(self.nation_of(*o)), "dist": d, "bond": b.value.round(), "alike": (self.affinity(s, *o as usize) * 100.0).round(), "trade": r1(b.trade), "war": self.at_war(x.nation, self.nation_of(*o))}) }).collect::<Vec<_>>(),
        })
    }

    pub fn json_nation(&self, n: usize) -> Value {
        let Some(x) = self.nations.get(n) else { return Value::Null };
        let towns: Vec<&Settlement> = self.towns_of(n as u16).collect();
        json!({
            "id": n, "name": x.name, "hue": x.hue, "alive": x.alive, "founded": x.founded, "capital": self.town_ref(x.capital), "ruler": self.person_ref(x.ruler), "since": x.ruler_since,
            "dynasty": self.families[x.dynasty as usize].name, "weary": x.weary.round(), "people": towns.iter().map(|s| s.members.len()).sum::<usize>(), "strength": self.strength(n as u16).round(),
            "towns": towns.iter().map(|s| json!({"id": s.id, "name": s.name, "n": s.members.len(), "welfare": s.welfare.round(), "unrest": s.unrest.round()})).collect::<Vec<_>>(),
            "wars": self.wars.iter().filter(|w| w.a as usize == n || w.b as usize == n).map(|w| json!({"foe": self.nation_ref(if w.a as usize == n { w.b } else { w.a }), "since": w.since, "over": w.over, "fallen": w.fallen, "event": w.event})).collect::<Vec<_>>(),
        })
    }

    fn json_event(&self, e: &Event) -> Value {
        let (x, y) = self.world.xy(e.tile as usize);
        json!({"id": e.id, "tick": e.tick, "what": format!("{:?}", e.what), "weight": e.what.weight(), "cause": e.cause.filter(|c| self.event(*c).is_some()), "x": x, "y": y,
            "s": self.town_ref(e.s), "s2": self.town_ref(e.s2), "n": self.nation_ref(e.n), "n2": self.nation_ref(e.n2), "who": e.who, "val": r1(e.val)})
    }
    /// Events from `since` on, newest `limit` at most.
    pub fn json_events(&self, since: EventId, limit: usize) -> Value {
        let from = self.events.partition_point(|e| e.id < since).max(self.events.len().saturating_sub(limit));
        self.events[from..].iter().map(|e| self.json_event(e)).collect()
    }
    /// An event with its chain of causes and what it led to, oldest first.
    pub fn json_chain(&self, id: EventId) -> Value {
        let mut before = Vec::new();
        let mut c = self.event(id).and_then(|e| e.cause);
        while let Some(e) = c.and_then(|c| self.event(c)) {
            before.push(self.json_event(e));
            c = e.cause;
            if before.len() > 12 { break; }
        }
        before.reverse();
        let after: Vec<Value> = self.events.iter().filter(|e| e.cause == Some(id)).take(24).map(|e| self.json_event(e)).collect();
        json!({"before": before, "event": self.event(id).map(|e| self.json_event(e)), "after": after})
    }
    pub fn json_history(&self) -> Value {
        let h = &self.history;
        json!({"tick": h.iter().map(|s| s.tick).collect::<Vec<_>>(), "people": h.iter().map(|s| s.people).collect::<Vec<_>>(), "settlements": h.iter().map(|s| s.settlements).collect::<Vec<_>>(),
            "nations": h.iter().map(|s| s.nations).collect::<Vec<_>>(), "food": h.iter().map(|s| r1(s.food)).collect::<Vec<_>>(), "welfare": h.iter().map(|s| r1(s.welfare)).collect::<Vec<_>>(),
            "sick": h.iter().map(|s| s.sick).collect::<Vec<_>>(), "armed": h.iter().map(|s| s.armed).collect::<Vec<_>>()})
    }
}
