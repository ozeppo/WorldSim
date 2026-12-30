//! A* over the tile grid, plus a cost field used to survey a settlement's surroundings.

use crate::world::{World, DIRS};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Scratch memory reused between searches. It never affects results, so it is not saved.
#[derive(Default, Clone)]
pub struct Paths {
    stamp: u32,
    seen: Vec<u32>,
    cost: Vec<u32>,
    from: Vec<u32>,
    heap: BinaryHeap<Reverse<(u32, u32)>>,
}

impl Paths {
    fn begin(&mut self, n: usize) {
        if self.seen.len() != n {
            self.seen = vec![0; n];
            self.cost = vec![0; n];
            self.from = vec![0; n];
            self.stamp = 0;
        }
        self.stamp += 1;
        self.heap.clear();
    }

    /// Steps from `a` to `b` in reverse order (pop to walk), or `None` when out of reach.
    pub fn find(&mut self, world: &World, a: usize, b: usize, sea: bool, budget: u32) -> Option<Vec<u32>> {
        if a == b { return Some(Vec::new()); }
        world.cost(b, sea)?;
        if !sea && world.land[a] != world.land[b] { return None; }
        self.begin(world.biome.len());
        let (bx, by) = world.xy(b);
        let guess = |i: usize| {
            let (x, y) = world.xy(i);
            let (dx, dy) = ((x - bx).unsigned_abs(), (y - by).unsigned_abs());
            7 * dx.max(dy) + 3 * dx.min(dy)
        };
        self.seen[a] = self.stamp;
        self.cost[a] = 0;
        self.heap.push(Reverse((guess(a), a as u32)));
        let mut left = budget;
        while let Some(Reverse((f, i))) = self.heap.pop() {
            let i = i as usize;
            if i == b {
                let mut out = Vec::new();
                let mut c = b;
                while c != a {
                    out.push(c as u32);
                    c = self.from[c] as usize;
                }
                return Some(out);
            }
            if f > self.cost[i] + guess(i) { continue; }
            left = left.checked_sub(1)?;
            let (x, y) = world.xy(i);
            for (k, (dx, dy)) in DIRS.iter().enumerate() {
                if !world.inside(x + dx, y + dy) { continue; }
                let j = world.idx(x + dx, y + dy);
                let Some(c) = world.cost(j, sea) else { continue };
                let g = self.cost[i] + if k < 4 { c } else { c * 14 / 10 };
                if self.seen[j] != self.stamp || g < self.cost[j] {
                    self.seen[j] = self.stamp;
                    self.cost[j] = g;
                    self.from[j] = i as u32;
                    self.heap.push(Reverse((g + guess(j), j as u32)));
                }
            }
        }
        None
    }

    /// Every tile reachable on foot within `max` cost, cheapest first.
    pub fn reach(&mut self, world: &World, a: usize, max: u32) -> Vec<(u32, u32)> {
        self.begin(world.biome.len());
        self.seen[a] = self.stamp;
        self.cost[a] = 0;
        self.heap.push(Reverse((0, a as u32)));
        let mut out = Vec::new();
        while let Some(Reverse((g, i))) = self.heap.pop() {
            if g > self.cost[i as usize] { continue; }
            out.push((i, g));
            let (x, y) = world.xy(i as usize);
            for (k, (dx, dy)) in DIRS.iter().enumerate() {
                if !world.inside(x + dx, y + dy) { continue; }
                let j = world.idx(x + dx, y + dy);
                let Some(c) = world.cost(j, false) else { continue };
                let ng = g + if k < 4 { c } else { c * 14 / 10 };
                if ng <= max && (self.seen[j] != self.stamp || ng < self.cost[j]) {
                    self.seen[j] = self.stamp;
                    self.cost[j] = ng;
                    self.heap.push(Reverse((ng, j as u32)));
                }
            }
        }
        out
    }
}
