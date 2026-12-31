//! The physical world: terrain generation, regrowth and land claims.

use crate::model::{CLAY, COPPER, GOLD, IRON, SALT, TIN};
use crate::rng::{fbm, Rng};
use crate::Config;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const NO_OWNER: u16 = u16::MAX;
pub const NO_BUILDING: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Biome {
    Ocean, Shallow, Lake, River, Beach, Grass, Steppe, Desert, Forest, Taiga, Tundra, Snow, Hills, Mountain,
    Jungle, Savanna, Marsh, Ice,
}

impl Biome {
    pub fn is_water(self) -> bool { matches!(self, Biome::Ocean | Biome::Shallow | Biome::Lake | Biome::Ice) }
    pub fn is_sea(self) -> bool { matches!(self, Biome::Ocean | Biome::Shallow | Biome::Ice) }
    pub fn is_fresh(self) -> bool { matches!(self, Biome::Lake | Biome::River) }
    pub fn is_rocky(self) -> bool { matches!(self, Biome::Hills | Biome::Mountain) }
    /// Walking cost in tenths of a flat tile. `None` cannot be walked.
    pub fn walk_cost(self) -> Option<u32> {
        Some(match self {
            Biome::Ocean | Biome::Shallow | Biome::Lake | Biome::Ice => return None,
            Biome::River => 30,
            Biome::Mountain => 45,
            Biome::Hills => 20,
            Biome::Forest | Biome::Taiga => 15,
            Biome::Snow | Biome::Jungle => 22,
            Biome::Marsh => 26,
            Biome::Desert | Biome::Tundra | Biome::Beach => 13,
            Biome::Grass | Biome::Steppe | Biome::Savanna => 10,
        })
    }
}

/// Everything marked `skip` follows from the seed, so saves leave it out and [`World::restore`] rebuilds it.
#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub w: i32,
    pub h: i32,
    #[serde(skip)]
    pub biome: Vec<Biome>,
    #[serde(skip)]
    pub elev: Vec<u8>,
    /// Yearly mean warmth: about 0 at the poles, 1 at the equator.
    #[serde(skip)]
    pub temp: Vec<f32>,
    /// How far the climate has wandered from that mean by now.
    pub shift: f32,
    /// Regions where useful plants and animals grow wild: species, centre, radius.
    #[serde(skip)]
    pub wild: Vec<(u8, u32, f32)>,
    /// Current soil quality; farming lowers it, fallow restores it to `soil_max`.
    pub soil: Vec<f32>,
    #[serde(skip)]
    pub soil_max: Vec<f32>,
    pub food: Vec<f32>,
    pub wood: Vec<f32>,
    #[serde(skip)]
    pub wood_max: Vec<f32>,
    pub stone: Vec<f32>,
    /// What lies in the ground (a good's index, 0 = nothing) and how much is left.
    #[serde(skip)]
    pub lode: Vec<u8>,
    pub ore: Vec<f32>,
    /// How trodden a tile is. Above [`PATH`] it counts as a path, above [`ROAD`] as a road.
    pub wear: Vec<f32>,
    #[serde(with = "none16")]
    pub owner: Vec<u16>,
    #[serde(with = "none32")]
    pub building: Vec<u32>,
    /// Connected landmass id; 0 is water.
    #[serde(skip)]
    pub land: Vec<u16>,
    /// Tiles per landmass id.
    #[serde(skip)]
    pub land_size: Vec<u32>,
    #[serde(skip)]
    pub fresh_dist: Vec<u8>,
    /// Next to a sea or a lake.
    #[serde(skip)]
    pub coast: Vec<bool>,
    /// Water: distance to the nearest shore. Land: 0.
    #[serde(skip)]
    pub off: Vec<u8>,
    /// For each boat level, which tiles hang together when boats go that far out.
    #[serde(skip)]
    pub zones: Vec<Vec<u16>>,
}

/// Tiles from shore that each boat level dares; level 0 has no boats.
pub const OFFSHORE: [u8; 9] = [0, 1, 2, 3, 5, 8, 12, 18, 28];

// "None" is stored as 0, which the save then squeezes to nothing.
macro_rules! shifted { ($m:ident, $t:ty) => {
    mod $m {
        use serde::{Deserialize, Deserializer, Serializer};
        pub fn serialize<S: Serializer>(v: &[$t], s: S) -> Result<S::Ok, S::Error> { s.collect_seq(v.iter().map(|x| x.wrapping_add(1))) }
        pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<Vec<$t>, D::Error> { Ok(Vec::<$t>::deserialize(d)?.into_iter().map(|x| x.wrapping_sub(1)).collect()) }
    }
} }
shifted!(none16, u16);
shifted!(none32, u32);

pub const PATH: f32 = 14.0;
pub const ROAD: f32 = 45.0;

pub const DIRS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

impl World {
    pub fn idx(&self, x: i32, y: i32) -> usize { (y * self.w + x) as usize }
    pub fn xy(&self, i: usize) -> (i32, i32) { (i as i32 % self.w, i as i32 / self.w) }
    pub fn inside(&self, x: i32, y: i32) -> bool { x >= 0 && y >= 0 && x < self.w && y < self.h }
    pub fn dist(&self, a: usize, b: usize) -> f32 {
        let ((ax, ay), (bx, by)) = (self.xy(a), self.xy(b));
        let (dx, dy) = ((ax - bx) as f32, (ay - by) as f32);
        (dx * dx + dy * dy).sqrt()
    }
    pub fn tiles_near(&self, c: usize, r: i32) -> impl Iterator<Item = usize> + '_ {
        let (cx, cy) = self.xy(c);
        (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy))).filter_map(move |(dx, dy)| {
            let (x, y) = (cx + dx, cy + dy);
            (dx * dx + dy * dy <= r * r && self.inside(x, y)).then(|| self.idx(x, y))
        })
    }
    pub fn walkable(&self, i: usize) -> bool { self.biome[i].walk_cost().is_some() }
    /// Mean warmth in the present climate.
    pub fn mild(&self, i: usize) -> f32 { self.temp[i] + self.shift }
    pub fn buildable(&self, i: usize) -> bool {
        self.building[i] == NO_BUILDING
            && !matches!(self.biome[i], Biome::River | Biome::Mountain | Biome::Snow | Biome::Marsh)
            && !self.biome[i].is_water()
    }
    /// Movement cost in tenths of a flat tile; `boat` is the level of the boats at hand.
    pub fn cost(&self, i: usize, boat: u8) -> Option<u32> {
        match self.biome[i].walk_cost() {
            Some(c) if self.wear[i] >= ROAD => Some((c / 2).clamp(5, 9)),
            Some(c) if self.wear[i] >= PATH => Some((c * 7 / 10).clamp(7, 18)),
            Some(c) => Some(c),
            None if boat > 0 && self.biome[i] != Biome::Ice && self.off[i] <= OFFSHORE[boat as usize] => Some(8),
            None => None,
        }
    }
    pub fn connected(&self, a: usize, b: usize, boat: u8) -> bool {
        let z = if boat == 0 { &self.land } else { &self.zones[boat as usize - 1] };
        z[a] != 0 && z[a] == z[b]
    }
    /// Warmth right now; seasons swing harder away from the equator.
    pub fn warmth(&self, i: usize, tick: u32) -> f32 {
        let swing = (1.1 - self.mild(i)).clamp(0.05, 0.8) * 0.5;
        self.mild(i) + swing * [0.0, 0.55, 0.0, -0.6][(tick % crate::model::YEAR / 90) as usize]
    }
    /// Richness of fishing off a landing place; the open sea beats a pond.
    pub fn fish(&self, i: usize) -> f32 { let n = self.tiles_near(i, 4).filter(|j| self.biome[*j].is_water() && self.biome[*j] != Biome::Ice).count(); (0.35 + n as f32 / 30.0).min(1.0) }
    /// Rebuilds the parts a save leaves out. False when the save does not fit its own settings.
    pub fn restore(&mut self, cfg: &Config) -> bool {
        let f = World::generate(cfg, &mut Rng::new(cfg.seed as u64));
        let n = f.biome.len();
        if f.w != self.w || f.h != self.h || [self.soil.len(), self.food.len(), self.wood.len(), self.stone.len(), self.ore.len(), self.wear.len(), self.owner.len(), self.building.len()].iter().any(|l| *l != n) { return false; }
        (self.biome, self.elev, self.temp, self.soil_max, self.wood_max, self.lode) = (f.biome, f.elev, f.temp, f.soil_max, f.wood_max, f.lode);
        self.wild = f.wild;
        (self.land, self.land_size, self.fresh_dist, self.coast, self.off, self.zones) = (f.land, f.land_size, f.fresh_dist, f.coast, f.off, f.zones);
        true
    }

    pub fn generate(cfg: &Config, rng: &mut Rng) -> World {
        let (w, h) = (cfg.width as i32, cfg.height as i32);
        let n = (w * h) as usize;
        let seed = rng.next() as u32;
        // Bigger maps get more land shapes, not just bigger ones.
        let scale = 1.0 / (35.0 * (w.min(h) as f32 / 160.0).sqrt());

        // Continents: noisy blobs, then the sea level is picked so the land share is as asked.
        let blobs: Vec<(f32, f32, f32)> = (0..cfg.continents + cfg.islands)
            .map(|k| {
                let big = k < cfg.continents;
                let r = if big { rng.range(0.17, 0.30) } else { rng.range(0.03, 0.08) } * w.min(h) as f32;
                let m = if big { 0.18 } else { 0.07 };
                (rng.range(m, 1.0 - m) * w as f32, rng.range(m, 1.0 - m) * h as f32, r)
            })
            .collect();
        let mut raw = vec![0f32; n];
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f32, y as f32);
                let wx = fx + (fbm(fx * scale * 1.6, fy * scale * 1.6, seed ^ 11, 3) - 0.5) * 34.0;
                let wy = fy + (fbm(fx * scale * 1.6, fy * scale * 1.6, seed ^ 23, 3) - 0.5) * 34.0;
                let mut b = 0f32;
                for &(cx, cy, r) in &blobs {
                    let d2 = ((wx - cx) * (wx - cx) + (wy - cy) * (wy - cy)) / (r * r);
                    b = b.max(1.0 / (1.0 + d2 * d2));
                }
                let edge = (fx.min(fy).min(w as f32 - 1.0 - fx).min(h as f32 - 1.0 - fy) / 9.0).min(1.0);
                raw[(y * w + x) as usize] = (b * 0.62 + fbm(fx * scale * 2.2, fy * scale * 2.2, seed, 5) * 0.62) * (0.25 + 0.75 * edge);
            }
        }
        let mut sorted = raw.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let sea = sorted[((1.0 - cfg.land_share.clamp(0.1, 0.9)) * (n - 1) as f32) as usize];
        let top = sorted[n - 1];

        let mut el = vec![0f32; n];
        for i in 0..n {
            let (x, y) = ((i as i32 % w) as f32, (i as i32 / w) as f32);
            let l = (raw[i] - sea) / (top - sea).max(1e-6);
            // Ridged noise gives mountain chains instead of round peaks.
            let ridge = 1.0 - (fbm(x * scale * 1.9, y * scale * 1.9, seed ^ 77, 4) * 2.0 - 1.0).abs() * 2.6;
            el[i] = if l > 0.0 { l * 0.45 + ridge.max(0.0) * 0.50 * (l * 5.0).min(1.0) } else { l };
        }

        // Priority flood: every land tile learns which neighbour drains it, so rivers always reach the sea.
        let mut down = vec![u32::MAX; n];
        let mut filled = el.clone();
        let mut order = Vec::with_capacity(n);
        let mut seen = vec![false; n];
        let mut heap = BinaryHeap::new();
        let key = |v: f32| ((v + 4.0) * 1_000_000.0) as i64;
        for i in 0..n {
            if el[i] <= 0.0 {
                seen[i] = true;
                heap.push(Reverse((key(el[i]), i)));
            }
        }
        while let Some(Reverse((_, i))) = heap.pop() {
            order.push(i);
            let (x, y) = (i as i32 % w, i as i32 / w);
            for (dx, dy) in &DIRS[..4] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w || ny >= h { continue; }
                let j = (ny * w + nx) as usize;
                if !seen[j] {
                    seen[j] = true;
                    down[j] = i as u32;
                    filled[j] = el[j].max(filled[i] + 1e-5);
                    heap.push(Reverse((key(filled[j]), j)));
                }
            }
        }
        // Winds carry moisture inland from the sea and drop it on rising ground,
        // so mountains cast a dry shadow. Trade winds blow west, mid-latitude winds east.
        let latitude = |y: i32| ((y as f32 + 0.5) / h as f32 - 0.5).abs() * 2.0;
        let mut air = vec![0f32; n];
        for y in 0..h {
            let lat = latitude(y);
            let east = lat > 0.36 && lat < 0.78;
            let mut m = 0.8f32;
            let mut before = 0f32;
            for k in 0..w {
                let i = (y * w + if east { k } else { w - 1 - k }) as usize;
                if el[i] <= 0.0 { m += (1.0 - m) * 0.10; } else { m -= m * (0.012 + (el[i] - before).max(0.0) * 0.9); }
                before = el[i].max(0.0);
                air[i] = m;
            }
        }
        let rain: Vec<f32> = (0..n)
            .map(|i| {
                let (x, y) = (i as i32 % w, i as i32 / w);
                let near = |d: i32| air[(((y + d).clamp(0, h - 1)) * w + x) as usize];
                let carried = (near(-6) + near(-3) + near(0) + near(3) + near(6)) / 5.0;
                let lat = latitude(y);
                // Wet equator, dry subtropics, wet middle latitudes, dry poles.
                let band = if lat < 0.32 { 0.95 - lat * 2.1 } else if lat < 0.60 { 0.28 + (lat - 0.32) * 1.5 } else { 0.70 - (lat - 0.60) * 0.9 };
                let noise = fbm(x as f32 * scale * 1.3, y as f32 * scale * 1.3, seed ^ 501, 4);
                (band * 0.42 + carried * 0.45 + (noise - 0.5) * 0.75 + 0.03).clamp(0.0, 1.0)
            })
            .collect();
        let mut flow = rain.iter().map(|r| (r - 0.25).max(0.05)).collect::<Vec<_>>();
        for &i in order.iter().rev() {
            if down[i] != u32::MAX { flow[down[i] as usize] += flow[i]; }
        }

        let river_at = 17.0 / cfg.rivers.max(0.05);
        let mut biome = vec![Biome::Ocean; n];
        for i in 0..n {
            if el[i] <= 0.0 { continue; }
            biome[i] = if filled[i] - el[i] > 0.060 { Biome::Lake } else if flow[i] > river_at { Biome::River } else { Biome::Grass };
        }
        let sea_dist = bfs(w, h, |i| el[i] <= 0.0);
        let land_dist = bfs(w, h, |i| el[i] > 0.0 && biome[i] != Biome::Lake);
        let fresh_dist = bfs(w, h, |i| biome[i].is_fresh());

        let mut world = World {
            w, h, biome,
            elev: el.iter().map(|e| if *e > 0.0 { 100.0 + (e * 155.0).min(155.0) } else { 100.0 + (e * 160.0).max(-100.0) } as u8).collect(),
            temp: vec![0.0; n], shift: 0.0, wild: vec![], lode: vec![0; n], ore: vec![0.0; n], off: land_dist.clone(), zones: vec![],
            soil: vec![0.0; n], soil_max: vec![0.0; n], food: vec![0.0; n],
            wood: vec![0.0; n], wood_max: vec![0.0; n], stone: vec![0.0; n],
            wear: vec![0.0; n], owner: vec![NO_OWNER; n], building: vec![NO_BUILDING; n], land: vec![0; n], land_size: vec![],
            fresh_dist, coast: vec![false; n],
        };
        for i in 0..n {
            let (x, y) = world.xy(i);
            let (fx, fy) = (x as f32, y as f32);
            let lat = latitude(y);
            let temp = 1.06 - lat * 1.12 - el[i].max(0.0) * 0.42 + (fbm(fx * scale * 1.6, fy * scale * 1.6, seed ^ 900, 3) - 0.5) * 0.30 + cfg.warmth;
            world.temp[i] = temp;
            if el[i] <= 0.0 {
                world.biome[i] = if temp < 0.05 { Biome::Ice } else if land_dist[i] <= 3 { Biome::Shallow } else { Biome::Ocean };
                continue;
            }
            world.coast[i] = DIRS[..4].iter().any(|(dx, dy)| world.inside(x + dx, y + dy) && { let j = world.idx(x + dx, y + dy); el[j] <= 0.0 || world.biome[j] == Biome::Lake });
            let near = (1.0 - world.fresh_dist[i] as f32 / 9.0).max(0.0);
            let wet = (rain[i] * 1.1 - 0.05 + near * 0.20).clamp(0.0, 1.0);
            let patch = fbm(fx * 0.16, fy * 0.16, seed ^ 303, 3);
            if !world.biome[i].is_fresh() {
                world.biome[i] = if el[i] > 0.74 { Biome::Mountain }
                    else if el[i] > 0.57 { Biome::Hills }
                    else if temp < 0.10 { Biome::Snow }
                    else if temp < 0.22 { Biome::Tundra }
                    else if sea_dist[i] == 1 && patch < 0.60 { Biome::Beach }
                    else if wet > 0.74 && el[i] < 0.16 && patch > 0.56 { Biome::Marsh }
                    else if temp < 0.38 { if wet * 0.6 + patch * cfg.forests > 0.66 { Biome::Taiga } else if wet < 0.30 { Biome::Steppe } else { Biome::Grass } }
                    else if temp > 0.70 {
                        if wet < 0.33 { Biome::Desert } else if wet > 0.62 && patch * cfg.forests > 0.36 { Biome::Jungle } else { Biome::Savanna }
                    }
                    else if temp > 0.56 && wet < 0.27 { Biome::Desert }
                    else if wet < 0.38 { Biome::Steppe }
                    else if wet * 0.55 + patch * cfg.forests > 0.78 { Biome::Forest }
                    else { Biome::Grass };
            }
            let warmth = (1.0 - (temp - 0.62).abs() * 1.3).clamp(0.15, 1.0);
            let base = match world.biome[i] {
                Biome::Grass => 1.0, Biome::Forest => 0.85, Biome::Steppe => 0.62, Biome::Taiga => 0.42,
                Biome::Beach => 0.25, Biome::Desert => 0.14, Biome::Tundra => 0.2, Biome::Hills => 0.32,
                Biome::Savanna => 0.74, Biome::Jungle => 0.62, Biome::Marsh => 0.3, _ => 0.0,
            };
            let soil = (base * (0.45 + wet * 0.75) * (0.55 + 0.45 * warmth) + if base > 0.0 { near * 0.22 } else { 0.0 }).clamp(0.0, 1.25);
            world.soil[i] = soil;
            world.soil_max[i] = soil;
            world.wood_max[i] = match world.biome[i] {
                Biome::Forest => 26.0 + patch * 22.0, Biome::Taiga => 22.0 + patch * 16.0,
                Biome::Jungle => 32.0 + patch * 20.0, Biome::Savanna if patch > 0.5 => 7.0, Biome::Tundra if patch > 0.55 => 4.0, Biome::Steppe if patch > 0.6 => 5.0, Biome::Marsh => 8.0,
                Biome::Hills if wet > 0.5 => 6.0, _ => 0.0,
            };
            world.wood[i] = world.wood_max[i] * rng.range(0.7, 1.0);
            world.food[i] = world.food_max(i) * rng.range(0.6, 1.0);
            // Each mineral has its own provinces, so few lands have everything.
            let rocky = world.biome[i].is_rocky();
            if rocky { world.stone[i] = rng.range(120.0, 320.0) * cfg.minerals; }
            else if el[i] > 0.30 && patch > 0.55 { world.stone[i] = rng.range(30.0, 90.0) * cfg.minerals; }
            let mut find = |good: usize, province: f32, cut: f32, amount: f32| {
                let k = good as u32 * 977;
                let region = fbm(fx * scale * 0.9 + 40.0, fy * scale * 0.9, seed ^ k, 2);
                let vein = fbm(fx * 0.23, fy * 0.23, seed ^ (k + 5), 2);
                if region > province && vein > cut && world.lode[i] == 0 {
                    world.lode[i] = good as u8;
                    world.ore[i] = (vein - cut + 0.08) * amount * cfg.minerals;
                }
            };
            if rocky {
                find(TIN, 0.60, 0.50, 500.0);
                find(GOLD, 0.58, 0.60, 300.0);
                find(COPPER, 0.50, 0.58, 1300.0);
                find(IRON, 0.50, 0.60, 2200.0);
            } else if !world.biome[i].is_fresh() {
                if world.fresh_dist[i] <= 2 && el[i] < 0.35 { find(CLAY, 0.32, 0.55, 1600.0); }
                if world.biome[i] == Biome::Desert || world.biome[i] == Biome::Steppe || sea_dist[i] <= 2 { find(SALT, 0.55, 0.60, 1600.0); }
            }
        }
        world.land = world.label(0);
        world.land_size = vec![0; *world.land.iter().max().unwrap() as usize + 1];
        for l in &world.land { world.land_size[*l as usize] += 1; }
        world.zones = (1..OFFSHORE.len()).map(|l| world.label(l as u8)).collect();
        world.wild = crate::nature::homelands(&world, cfg.seed);
        world
    }

    pub fn food_max(&self, i: usize) -> f32 {
        match self.biome[i] {
            Biome::Forest => 7.0, Biome::Taiga => 4.5, Biome::Grass => 3.0, Biome::Steppe => 2.0,
            Biome::Beach => 3.5, Biome::River => 5.0, Biome::Tundra => 1.2, Biome::Hills => 1.2, Biome::Desert => 0.4,
            Biome::Savanna => 3.4, Biome::Jungle => 6.5, Biome::Marsh => 5.0,
            _ => 0.0,
        }
    }

    /// Ids of tiles that hang together for travellers with boats of level `boat`; 0 = cannot be entered.
    fn label(&self, boat: u8) -> Vec<u16> {
        let ok = |i: usize| self.cost(i, boat).is_some();
        let mut out = vec![0u16; self.biome.len()];
        let mut next = 0u16;
        let mut stack = Vec::new();
        for start in 0..out.len() {
            if out[start] != 0 || !ok(start) { continue; }
            next = next.saturating_add(1);
            out[start] = next;
            stack.push(start);
            while let Some(i) = stack.pop() {
                let (x, y) = self.xy(i);
                for (dx, dy) in DIRS {
                    if self.inside(x + dx, y + dy) {
                        let j = self.idx(x + dx, y + dy);
                        if out[j] == 0 && ok(j) {
                            out[j] = next;
                            stack.push(j);
                        }
                    }
                }
            }
        }
        out
    }

    /// Regrows one of `SLICES` interleaved strips of the map; call once per tick.
    pub fn regrow(&mut self, tick: u32, drought: &dyn Fn(usize) -> f32) {
        const SLICES: usize = 40;
        for i in ((tick as usize % SLICES)..self.biome.len()).step_by(SLICES) {
            self.wear[i] *= if self.wear[i] >= ROAD { 0.992 } else { 0.97 };
            if self.wear[i] < 0.02 { self.wear[i] = 0.0; }
            if self.biome[i].is_water() { continue; }
            let g = crate::season_growth(tick, self.mild(i)) * drought(i);
            let fm = self.food_max(i);
            self.food[i] = (self.food[i] + fm * 0.09 * g).min(fm);
            let wm = self.wood_max[i];
            if wm > 0.0 && self.building[i] == NO_BUILDING {
                self.wood[i] = (self.wood[i] + 0.10 * g * (0.3 + self.wood[i] / wm)).min(wm);
            }
            self.soil[i] = (self.soil[i] + 0.004).min(self.soil_max[i]);
        }
    }
}

fn bfs(w: i32, h: i32, source: impl Fn(usize) -> bool) -> Vec<u8> {
    let n = (w * h) as usize;
    let mut d = vec![255u8; n];
    let mut q = std::collections::VecDeque::new();
    for i in 0..n {
        if source(i) {
            d[i] = 0;
            q.push_back(i);
        }
    }
    while let Some(i) = q.pop_front() {
        if d[i] >= 250 { continue; }
        let (x, y) = (i as i32 % w, i as i32 / w);
        for (dx, dy) in &DIRS[..4] {
            let (nx, ny) = (x + dx, y + dy);
            if nx >= 0 && ny >= 0 && nx < w && ny < h {
                let j = (ny * w + nx) as usize;
                if d[j] == 255 {
                    d[j] = d[i] + 1;
                    q.push_back(j);
                }
            }
        }
    }
    d
}
