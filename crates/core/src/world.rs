//! The physical world: terrain generation, regrowth and land claims.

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
}

impl Biome {
    pub fn is_water(self) -> bool { matches!(self, Biome::Ocean | Biome::Shallow | Biome::Lake) }
    pub fn is_sea(self) -> bool { matches!(self, Biome::Ocean | Biome::Shallow) }
    pub fn is_fresh(self) -> bool { matches!(self, Biome::Lake | Biome::River) }
    pub fn is_rocky(self) -> bool { matches!(self, Biome::Hills | Biome::Mountain) }
    /// Walking cost in tenths of a flat tile. `None` cannot be walked.
    pub fn walk_cost(self) -> Option<u32> {
        Some(match self {
            Biome::Ocean | Biome::Shallow | Biome::Lake => return None,
            Biome::River => 30,
            Biome::Mountain => 45,
            Biome::Hills => 20,
            Biome::Forest | Biome::Taiga => 15,
            Biome::Snow => 22,
            Biome::Desert | Biome::Tundra | Biome::Beach => 13,
            Biome::Grass | Biome::Steppe => 10,
        })
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub w: i32,
    pub h: i32,
    pub biome: Vec<Biome>,
    pub elev: Vec<u8>,
    /// Current soil quality; farming lowers it, fallow restores it to `soil_max`.
    pub soil: Vec<f32>,
    pub soil_max: Vec<f32>,
    pub food: Vec<f32>,
    pub wood: Vec<f32>,
    pub wood_max: Vec<f32>,
    pub stone: Vec<f32>,
    pub iron: Vec<f32>,
    /// How trodden a tile is. Above [`PATH`] it counts as a path, above [`ROAD`] as a road.
    pub wear: Vec<f32>,
    pub owner: Vec<u16>,
    pub building: Vec<u32>,
    /// Connected landmass id; 0 is water.
    pub land: Vec<u16>,
    pub fresh_dist: Vec<u8>,
    pub coast: Vec<bool>,
}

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
    pub fn buildable(&self, i: usize) -> bool {
        self.building[i] == NO_BUILDING
            && !matches!(self.biome[i], Biome::River | Biome::Mountain | Biome::Snow)
            && !self.biome[i].is_water()
    }
    /// Movement cost in tenths of a flat tile; `sea` lets boats onto water.
    pub fn cost(&self, i: usize, sea: bool) -> Option<u32> {
        match self.biome[i].walk_cost() {
            Some(c) if self.wear[i] >= ROAD => Some((c / 2).clamp(5, 9)),
            Some(c) if self.wear[i] >= PATH => Some((c * 7 / 10).clamp(7, 18)),
            Some(c) => Some(c),
            None if sea => Some(if self.biome[i] == Biome::Ocean { 8 } else { 6 }),
            None => None,
        }
    }

    pub fn generate(cfg: &Config, rng: &mut Rng) -> World {
        let (w, h) = (cfg.width as i32, cfg.height as i32);
        let n = (w * h) as usize;
        let seed = rng.next() as u32;
        let scale = 1.0 / (w.min(h) as f32 * 0.22);

        // Continents: noisy blobs, then the sea level is picked so the land share is as asked.
        let blobs: Vec<(f32, f32, f32)> = (0..cfg.continents + cfg.islands)
            .map(|k| {
                let big = k < cfg.continents;
                let r = if big { rng.range(0.20, 0.32) } else { rng.range(0.05, 0.10) } * w.min(h) as f32;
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
        let rain: Vec<f32> = (0..n)
            .map(|i| {
                let (x, y) = ((i as i32 % w) as f32, (i as i32 / w) as f32);
                fbm(x * scale * 1.3, y * scale * 1.3, seed ^ 501, 4)
            })
            .collect();
        let mut flow = rain.iter().map(|r| (r - 0.25).max(0.05)).collect::<Vec<_>>();
        for &i in order.iter().rev() {
            if down[i] != u32::MAX { flow[down[i] as usize] += flow[i]; }
        }

        let river_at = 26.0 / cfg.rivers.max(0.05);
        let mut biome = vec![Biome::Ocean; n];
        for i in 0..n {
            if el[i] <= 0.0 { continue; }
            biome[i] = if filled[i] - el[i] > 0.060 { Biome::Lake } else if flow[i] > river_at { Biome::River } else { Biome::Grass };
        }
        let sea_dist = bfs(w, h, |i| el[i] <= 0.0);
        let land_dist = bfs(w, h, |i| el[i] > 0.0);
        let fresh_dist = bfs(w, h, |i| biome[i].is_fresh());

        let mut world = World {
            w, h, biome,
            elev: el.iter().map(|e| if *e > 0.0 { 100.0 + (e * 155.0).min(155.0) } else { 100.0 + (e * 160.0).max(-100.0) } as u8).collect(),
            soil: vec![0.0; n], soil_max: vec![0.0; n], food: vec![0.0; n],
            wood: vec![0.0; n], wood_max: vec![0.0; n], stone: vec![0.0; n], iron: vec![0.0; n],
            wear: vec![0.0; n], owner: vec![NO_OWNER; n], building: vec![NO_BUILDING; n], land: vec![0; n],
            fresh_dist, coast: vec![false; n],
        };
        for i in 0..n {
            let (x, y) = world.xy(i);
            let (fx, fy) = (x as f32, y as f32);
            if el[i] <= 0.0 {
                world.biome[i] = if land_dist[i] <= 3 { Biome::Shallow } else { Biome::Ocean };
                continue;
            }
            world.coast[i] = sea_dist[i] == 1;
            let lat = (fy / h as f32 - 0.5).abs() * 2.0;
            let temp = 1.05 - lat * 1.0 - el[i].max(0.0) * 0.55 + (fbm(fx * scale * 2.0, fy * scale * 2.0, seed ^ 900, 3) - 0.5) * 0.35;
            let near = (1.0 - world.fresh_dist[i] as f32 / 9.0).max(0.0);
            let wet = (rain[i] * 1.25 - 0.12 + near * 0.28 + (1.0 - sea_dist[i] as f32 / 14.0).max(0.0) * 0.12).clamp(0.0, 1.0);
            let patch = fbm(fx * 0.16, fy * 0.16, seed ^ 303, 3);
            if !world.biome[i].is_fresh() {
                world.biome[i] = if el[i] > 0.74 { Biome::Mountain }
                    else if el[i] > 0.57 { Biome::Hills }
                    else if temp < 0.10 { Biome::Snow }
                    else if temp < 0.25 { if wet + patch * 0.5 > 0.78 { Biome::Taiga } else { Biome::Tundra } }
                    else if sea_dist[i] == 1 && patch < 0.60 { Biome::Beach }
                    else if temp > 0.72 && wet < 0.40 { Biome::Desert }
                    else if wet < 0.42 { Biome::Steppe }
                    else if wet * 0.55 + patch * cfg.forests > 0.80 { if temp < 0.40 { Biome::Taiga } else { Biome::Forest } }
                    else { Biome::Grass };
            }
            let warmth = (1.0 - (temp - 0.6).abs() * 1.5).clamp(0.15, 1.0);
            let base = match world.biome[i] {
                Biome::Grass => 1.0, Biome::Forest => 0.85, Biome::Steppe => 0.62, Biome::Taiga => 0.42,
                Biome::Beach => 0.25, Biome::Desert => 0.14, Biome::Tundra => 0.2, Biome::Hills => 0.32, _ => 0.0,
            };
            let soil = (base * (0.45 + wet * 0.75) * (0.55 + 0.45 * warmth) + if base > 0.0 { near * 0.22 } else { 0.0 }).clamp(0.0, 1.25);
            world.soil[i] = soil;
            world.soil_max[i] = soil;
            world.wood_max[i] = match world.biome[i] {
                Biome::Forest => 26.0 + patch * 22.0, Biome::Taiga => 22.0 + patch * 16.0,
                Biome::Hills if wet > 0.5 => 6.0, _ => 0.0,
            };
            world.wood[i] = world.wood_max[i] * rng.range(0.7, 1.0);
            world.food[i] = world.food_max(i) * rng.range(0.6, 1.0);
            if world.biome[i].is_rocky() {
                world.stone[i] = rng.range(120.0, 320.0) * cfg.minerals;
                let vein = fbm(fx * 0.21, fy * 0.21, seed ^ 4242, 2);
                if vein > 0.56 { world.iron[i] = (vein - 0.5) * 1100.0 * cfg.minerals; }
            }
        }
        world.label_land();
        world
    }

    pub fn food_max(&self, i: usize) -> f32 {
        match self.biome[i] {
            Biome::Forest => 7.0, Biome::Taiga => 4.5, Biome::Grass => 3.0, Biome::Steppe => 2.0,
            Biome::Beach => 3.5, Biome::River => 5.0, Biome::Tundra => 1.2, Biome::Hills => 1.2, Biome::Desert => 0.4,
            _ => 0.0,
        }
    }

    fn label_land(&mut self) {
        let mut next = 0u16;
        let mut stack = Vec::new();
        for start in 0..self.biome.len() {
            if self.land[start] != 0 || !self.walkable(start) { continue; }
            next = next.saturating_add(1);
            self.land[start] = next;
            stack.push(start);
            while let Some(i) = stack.pop() {
                let (x, y) = self.xy(i);
                for (dx, dy) in DIRS {
                    if self.inside(x + dx, y + dy) {
                        let j = self.idx(x + dx, y + dy);
                        if self.land[j] == 0 && self.walkable(j) {
                            self.land[j] = next;
                            stack.push(j);
                        }
                    }
                }
            }
        }
    }

    /// Regrows one of `SLICES` interleaved strips of the map; call once per tick.
    pub fn regrow(&mut self, tick: u32, growth: f32, drought: &dyn Fn(usize) -> f32) {
        const SLICES: usize = 40;
        for i in ((tick as usize % SLICES)..self.biome.len()).step_by(SLICES) {
            self.wear[i] *= if self.wear[i] >= ROAD { 0.992 } else { 0.97 };
            if self.biome[i].is_water() { continue; }
            let g = growth * drought(i);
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
