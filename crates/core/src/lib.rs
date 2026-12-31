//! WorldSim core: a deterministic simulation of people, settlements and nations.
//!
//! There is no rendering, clock or I/O here. The same seed and configuration
//! give the same history on every platform, natively and in WebAssembly.

#![recursion_limit = "256"]

pub mod craft;
pub mod culture;
pub mod model;
pub mod names;
pub mod nature;
pub mod path;
pub mod rng;
pub mod view;
pub mod world;
mod group;
mod merchant;
mod people;
mod realm;
mod town;

use model::*;
use path::Paths;
use rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use world::{World, NO_OWNER};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub seed: u32,
    pub width: u32,
    pub height: u32,
    pub continents: u32,
    pub islands: u32,
    pub land_share: f32,
    pub rivers: f32,
    pub forests: f32,
    pub minerals: f32,
    pub people: u32,
    /// Births slow down as the population nears this number.
    pub people_cap: u32,
    /// Shifts the whole climate; 0 is as on Earth, roughly -0.2..0.2.
    pub warmth: f32,
    /// How often people try something new.
    pub ingenuity: f32,
    pub productivity: f32,
    pub disasters: f32,
    pub disease: bool,
    pub trade: bool,
    pub war: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            seed: 1, width: 480, height: 320, continents: 5, islands: 22, land_share: 0.42, warmth: 0.0, ingenuity: 1.0, rivers: 1.0, forests: 1.0,
            minerals: 1.0, people: 320, people_cap: 6000, productivity: 1.0, disasters: 1.0, disease: true, trade: true, war: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Sim {
    pub cfg: Config,
    pub tick: u32,
    pub rng: Rng,
    pub world: World,
    pub agents: Vec<Agent>,
    pub free_agents: Vec<u32>,
    pub families: Vec<Family>,
    pub buildings: Vec<Building>,
    pub settlements: Vec<Settlement>,
    pub groups: Vec<Group>,
    pub nations: Vec<Nation>,
    pub wars: Vec<War>,
    pub bonds: BTreeMap<u32, Bond>,
    pub droughts: Vec<Drought>,
    pub events: Vec<Event>,
    pub next_event: EventId,
    pub history: Vec<Sample>,
    pub totals: Totals,
    pub living: u32,
    /// First time each achievement was seen: mark, tick, settlement.
    pub firsts: Vec<(u8, u32, u16)>,
    /// First town to have bred each species: species, tick, settlement.
    pub tamed: Vec<(u8, u32, u16)>,
    pub tongues: Vec<Tongue>,
    pub creeds: Vec<Creed>,
    pub strains: Vec<Strain>,
    /// Pairs of lands whose people have met.
    pub contacts: BTreeSet<(u16, u16)>,
    /// Where the climate is heading, when it next changes course, and the event of the last turn.
    pub turn_to: f32,
    pub turn_at: u32,
    pub turn: Option<EventId>,
    #[serde(skip)]
    pub paths: Paths,
}

const SAVE_VERSION: u8 = 3;
const SLOT: u32 = 0xF_FFFF;

/// Crop growth now, for a place of the given mean warmth. The tropics grow all year,
/// the middle latitudes live off summer and autumn, the far north has one short season.
pub fn season_growth(tick: u32, temp: f32) -> f32 {
    let q = (tick % YEAR / 90) as usize;
    let mix = |a: [f32; 4], b: [f32; 4], k: f32| a[q] + (b[q] - a[q]) * k.clamp(0.0, 1.0);
    // Beyond a point heat scorches more than it grows.
    let scorch = 1.0 - ((temp - 0.92) * 1.3).clamp(0.0, 0.5);
    scorch * if temp < 0.45 { mix([0.3, 1.5, 0.9, 0.0], [0.9, 1.3, 1.6, 0.2], (temp - 0.12) / 0.33) } else { mix([0.9, 1.3, 1.6, 0.2], [1.0, 0.9, 1.1, 1.0], (temp - 0.45) / 0.35) }
}

/// Runs of zero bytes, common over the sea, become a zero and a count.
fn squeeze(raw: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while i < raw.len() {
        out.push(raw[i]);
        if raw[i] == 0 {
            let n = raw[i..].iter().take(255).take_while(|b| **b == 0).count();
            out.push(n as u8);
            i += n;
        } else { i += 1; }
    }
}
fn expand(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len() * 2);
    let mut i = 0;
    while i < data.len() {
        if data[i] == 0 { out.resize(out.len() + *data.get(i + 1)? as usize, 0); i += 2; } else { out.push(data[i]); i += 1; }
        if out.len() > 1 << 28 { return None; }
    }
    Some(out)
}

impl Sim {
    pub fn new(mut cfg: Config) -> Sim {
        cfg.width = cfg.width.clamp(80, 800);
        cfg.height = cfg.height.clamp(60, 540);
        cfg.people = cfg.people.clamp(20, 2000);
        cfg.people_cap = cfg.people_cap.clamp(100, 20000);
        cfg.continents = cfg.continents.clamp(1, 12);
        cfg.islands = cfg.islands.min(60);
        cfg.warmth = cfg.warmth.clamp(-0.3, 0.3);
        cfg.ingenuity = cfg.ingenuity.clamp(0.0, 10.0);
        let mut rng = Rng::new(cfg.seed as u64);
        let world = World::generate(&cfg, &mut rng);
        let mut sim = Sim {
            cfg, tick: 0, rng, world, agents: vec![], free_agents: vec![], families: vec![], buildings: vec![], settlements: vec![],
            groups: vec![], nations: vec![], wars: vec![], bonds: BTreeMap::new(), droughts: vec![], events: vec![], next_event: 0,
            history: vec![], totals: Totals::default(), living: 0, firsts: vec![], tamed: vec![], tongues: vec![], creeds: vec![], strains: vec![],
            contacts: BTreeSet::new(), turn_to: 0.0, turn_at: YEAR * 40, turn: None, paths: Paths::default(),
        };
        sim.populate();
        sim
    }

    /// Splits the first people into bands and settles each on good land.
    fn populate(&mut self) {
        let start = self.log(What::WorldBegan, None, 0, |_| {});
        let bands = (self.cfg.people as usize / 20).max(1);
        let mut left = self.cfg.people as usize;
        // Peoples of one land share a root; those of different lands have been apart for ages.
        let mut roots: BTreeMap<u16, ([f32; SOUNDS], [f32; CUSTOMS])> = BTreeMap::new();
        // Every sizeable land has its own first people; small islands wait to be found.
        for b in 0..bands {
            let size = left / (bands - b);
            left -= size;
            let Some(site) = self.find_site(None, 2500) else { continue };
            let mut ids = Vec::new();
            while ids.len() < size {
                let family = self.new_family();
                let (ma, pa) = (self.rng.range(17.0, 32.0), self.rng.range(17.0, 36.0));
                let mother = self.spawn(site as u32, true, ma, family, None);
                ids.push(mother);
                if ids.len() >= size { break; }
                let father = self.spawn(site as u32, false, pa, family, None);
                ids.push(father);
                self.marry(mother, father, false);
                for _ in 0..self.rng.below(3) {
                    if ids.len() >= size { break; }
                    let age = self.rng.range(0.0, (ma - 15.0).min(12.0));
                    let female = self.rng.chance(0.5);
                    ids.push(self.spawn(site as u32, female, age, family, Some((mother, father))));
                }
            }
            let root = *roots.entry(self.world.land[site]).or_insert_with(|| {
                let r = &mut self.rng;
                (std::array::from_fn(|_| r.bell() * 0.5), std::array::from_fn(|_| r.range(0.15, 0.85)))
            });
            let own: [f32; SOUNDS] = std::array::from_fn(|k| root.0[k] + self.rng.bell() * 0.09);
            let ways: [f32; CUSTOMS] = std::array::from_fn(|k| (root.1[k] + self.rng.bell() * 0.12).clamp(0.0, 1.0));
            for id in &ids {
                let i = self.slot(*id).unwrap();
                for k in 0..SOUNDS { self.agents[i].speech[k] = own[k] + self.rng.bell() * 0.03; }
                for k in 0..CUSTOMS { self.agents[i].custom[k] = (ways[k] + self.rng.bell() * 0.08).clamp(0.0, 1.0); }
            }
            let mut stock = [0.0; GOODS];
            stock[FOOD] = size as f32 * 26.0;
            stock[WOOD] = 40.0;
            stock[STONE] = 12.0;
            stock[TOOLS] = 2.0;
            self.found(site, ids, stock, None, Some(start));
        }
    }

    pub fn slot(&self, id: Id) -> Option<usize> {
        let i = (id & SLOT) as usize;
        self.agents.get(i).filter(|a| a.alive && a.id == id).map(|_| i)
    }
    pub fn agent(&self, id: Id) -> Option<&Agent> { self.slot(id).map(|i| &self.agents[i]) }
    pub fn full_name(&self, a: &Agent) -> String { self.decode_name(a.code()) }
    pub fn decode_name(&self, code: u32) -> String {
        let table = if code >> 7 & 1 == 1 { names::FEMALE } else { names::MALE };
        match self.families.get((code >> 8) as usize) {
            Some(f) => format!("{} {}", table[(code & 127) as usize % 40], f.name),
            None => String::new(),
        }
    }

    pub fn log(&mut self, what: What, cause: Option<EventId>, tile: u32, fill: impl FnOnce(&mut Event)) -> EventId {
        let id = self.next_event;
        self.next_event += 1;
        let mut e = Event { id, tick: self.tick, what, cause, tile, s: NONE16, s2: NONE16, n: NONE16, n2: NONE16, who: String::new(), val: 0.0 };
        fill(&mut e);
        self.events.push(e);
        // Old everyday events are forgotten, unless something still points at them as a cause.
        if self.events.len() > 6000 {
            let cut = self.events[3000].id;
            let causes: std::collections::BTreeSet<EventId> = self.events.iter().filter_map(|e| e.cause).collect();
            self.events.retain(|e| e.id >= cut || e.what.weight() == 2 || causes.contains(&e.id));
            if self.events.len() > 5000 { self.events.drain(1..1500); }
        }
        id
    }
    pub fn event(&self, id: EventId) -> Option<&Event> {
        self.events.binary_search_by_key(&id, |e| e.id).ok().map(|i| &self.events[i])
    }

    pub fn growth_at(&self, tile: usize) -> f32 {
        self.droughts.iter().filter(|d| self.world.dist(d.tile as usize, tile) < d.radius).fold(1.0, |g, d| g.min(d.growth))
    }

    pub fn step(&mut self) {
        self.tick += 1;
        let t = self.tick;
        self.weather();
        let droughts = std::mem::take(&mut self.droughts);
        let w = self.world.w;
        self.world.regrow(t, &|i| {
            droughts.iter().filter(|d| {
                let (dx, dy) = (i as i32 % w - d.tile as i32 % w, i as i32 / w - d.tile as i32 / w);
                ((dx * dx + dy * dy) as f32) < d.radius * d.radius
            }).fold(1.0, |g, d| g.min(d.growth))
        });
        self.droughts = droughts;
        for s in 0..self.settlements.len() {
            if self.settlements[s].alive && (t as usize + s) % 12 == 0 { self.update_settlement(s); }
        }
        for i in 0..self.agents.len() {
            if self.agents[i].alive { self.tick_agent(i); }
        }
        for g in 0..self.groups.len() {
            if self.groups[g].alive { self.tick_group(g); }
        }
        if t % 60 == 0 { self.update_nations(); }
        if t % 90 == 0 { self.count_minds(); }
        if t % 30 == 0 { self.sample(); }
    }

    fn weather(&mut self) {
        let t = self.tick;
        if t % 30 == 0 { self.climate(); }
        for k in (0..self.droughts.len()).rev() {
            if t >= self.droughts[k].until {
                let d = self.droughts.remove(k);
                self.log(What::DroughtEnded, Some(d.event), d.tile, |_| {});
            }
        }
        // Checked monthly, spring and summer only.
        if t % 30 == 0 && t > YEAR * 3 && t % YEAR < 180 {
            let area = (self.world.w * self.world.h) as f32 / 38400.0;
            if self.rng.chance((0.055 * self.cfg.disasters * area).min(0.9)) {
                let tile = self.rng.below(self.world.biome.len());
                // Hot lands dry out far more often than cool ones.
                if self.world.biome[tile].is_water() || !self.rng.chance(0.35 + self.world.mild(tile)) { return; }
                let radius = self.rng.range(16.0, 38.0);
                let last = self.rng.range(150.0, 560.0) as u32;
                let growth = self.rng.range(0.15, 0.45);
                let event = self.log(What::DroughtBegan, None, tile as u32, |e| e.val = radius);
                self.droughts.push(Drought { tile: tile as u32, radius, until: t + last, event, growth });
            }
        }
    }

    fn sample(&mut self) {
        let alive = self.settlements.iter().filter(|s| s.alive);
        let (mut n, mut food, mut welfare, mut heads) = (0, 0.0, 0.0, 0.0f32);
        for s in alive {
            n += 1;
            food += s.stock[FOOD];
            welfare += s.welfare * s.members.len() as f32;
            heads += s.members.len() as f32;
        }
        let sick = self.agents.iter().filter(|a| a.alive && a.sick > 0.0).count() as u16;
        let armed = self.groups.iter().filter(|g| g.alive && g.kind == GroupKind::Army).map(|g| g.members.len() as u16).sum();
        self.history.push(Sample {
            tick: self.tick, people: self.living, settlements: n, nations: self.nations.iter().filter(|n| n.alive).count() as u16,
            food: food / heads.max(1.0), welfare: welfare / heads.max(1.0), wars: self.wars.iter().filter(|w| !w.over).count() as u16, sick, armed,
        });
        // Halve the resolution instead of growing forever.
        if self.history.len() > 2400 {
            let mut k = 0;
            self.history.retain(|_| { k += 1; k % 2 == 0 });
        }
    }

    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![b'W', b'S', SAVE_VERSION];
        squeeze(&postcard::to_allocvec(self).expect("simulation state is always serialisable"), &mut out);
        out
    }
    pub fn load(bytes: &[u8]) -> Result<Sim, String> {
        match bytes {
            [b'W', b'S', SAVE_VERSION, rest @ ..] => {
                let raw = expand(rest).ok_or("damaged save: too long")?;
                let mut sim: Sim = postcard::from_bytes(&raw).map_err(|e| format!("damaged save: {e}"))?;
                let c = &sim.cfg;
                if c.width > 800 || c.height > 540 || !sim.world.restore(&sim.cfg) { return Err("damaged save: map does not match".into()); }
                Ok(sim)
            }
            [b'W', b'S', v, ..] => Err(format!("unsupported save version {v}")),
            _ => Err("not a WorldSim save".into()),
        }
    }
    /// FNV-1a over the full state; equal hashes mean identical worlds.
    pub fn hash(&self) -> u64 {
        self.save().iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
    }

    pub fn nation_of(&self, s: u16) -> u16 { self.settlements.get(s as usize).map_or(NONE16, |s| s.nation) }
    pub fn owner(&self, tile: usize) -> Option<usize> { Some(self.world.owner[tile]).filter(|o| *o != NO_OWNER).map(|o| o as usize) }
}
