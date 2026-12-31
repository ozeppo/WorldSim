//! Console runner: watch one world, or compare many in parallel.

use std::time::Instant;
use worldsim_core::{model::*, Config, Sim};

const HELP: &str = "worldsim - run the simulation without a view

  worldsim [run]  --seed=N --years=N [--report=N] [--events=major|all|none] [--save=FILE] [--load=FILE]
  worldsim batch  --seeds=N --years=N     many worlds in parallel, one line each plus averages
  worldsim arts   --seeds=N --years=N     when and in what order know-how appears, world by world
  worldsim map    --seed=N                print the terrain

World options: --width --height --people --cap --continents --islands --land --rivers --forests
               --minerals --productivity --disasters --no-war --no-trade --no-disease";

fn main() {
    let mut mode = "run".to_string();
    let mut cfg = Config::default();
    let (mut years, mut report, mut seeds, mut events) = (100u32, 10u32, 24u32, "major".to_string());
    let (mut save, mut load) = (None, None);
    for a in std::env::args().skip(1) {
        let (k, v) = a.split_once('=').unwrap_or((&a, ""));
        macro_rules! num { () => { v.parse().unwrap_or_else(|_| fail(&format!("{k} needs a number, got '{v}'"))) } }
        match k {
            "run" | "batch" | "map" | "arts" => mode = k.into(),
            "--help" | "-h" => return println!("{HELP}"),
            "--seed" => cfg.seed = num!(),
            "--years" => years = num!(),
            "--report" => report = num!(),
            "--seeds" => seeds = num!(),
            "--events" => events = v.into(),
            "--save" => save = Some(v.to_string()),
            "--load" => load = Some(v.to_string()),
            "--width" => cfg.width = num!(),
            "--height" => cfg.height = num!(),
            "--people" => cfg.people = num!(),
            "--cap" => cfg.people_cap = num!(),
            "--continents" => cfg.continents = num!(),
            "--islands" => cfg.islands = num!(),
            "--land" => cfg.land_share = num!(),
            "--rivers" => cfg.rivers = num!(),
            "--forests" => cfg.forests = num!(),
            "--minerals" => cfg.minerals = num!(),
            "--warmth" => cfg.warmth = num!(),
            "--ingenuity" => cfg.ingenuity = num!(),
            "--productivity" => cfg.productivity = num!(),
            "--disasters" => cfg.disasters = num!(),
            "--no-war" => cfg.war = false,
            "--no-trade" => cfg.trade = false,
            "--no-disease" => cfg.disease = false,
            _ => fail(&format!("unknown option '{a}' (see --help)")),
        }
    }
    match mode.as_str() {
        "map" => map(&Sim::new(cfg)),
        "arts" => arts(cfg, seeds, years),
        "batch" => batch(cfg, seeds, years),
        _ => {
            let mut sim = match load {
                Some(f) => Sim::load(&std::fs::read(&f).unwrap_or_else(|e| fail(&format!("{f}: {e}")))).unwrap_or_else(|e| fail(&e)),
                None => Sim::new(cfg),
            };
            run(&mut sim, years, report.max(1), &events);
            if let Some(f) = save { std::fs::write(&f, sim.save()).unwrap_or_else(|e| fail(&format!("{f}: {e}"))); }
        }
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(2)
}

fn run(sim: &mut Sim, years: u32, report: u32, events: &str) {
    let start = Instant::now();
    let mut seen = 0;
    let end = sim.tick + years * YEAR;
    while sim.tick < end {
        sim.step();
        for k in sim.events.partition_point(|e| e.id < seen)..sim.events.len() {
            let e = &sim.events[k];
            seen = e.id + 1;
            if events == "all" || (events == "major" && e.what.weight() == 2) { println!("  {}", describe(sim, e)); }
        }
        if sim.tick % (YEAR * report) == 0 {
            let s = sim.history.last().unwrap();
            println!("year {:>4}  people {:>5}  settlements {:>3}  nations {:>2}  food/head {:>5.1}  welfare {:>3.0}  wars {}  sick {}  | {:.0} ticks/s",
                sim.tick / YEAR, s.people, s.settlements, s.nations, s.food, s.welfare, s.wars, s.sick, sim.tick as f64 / start.elapsed().as_secs_f64());
        }
    }
    let t = &sim.totals;
    println!("births {}  deaths: age {} hunger {} plague {} war {}  caravans {}  hash {:016x}", t.born, t.age, t.hunger, t.plague, t.war, t.caravans, sim.hash());
}

fn describe(sim: &Sim, e: &Event) -> String {
    let s = |i: u16| sim.settlements.get(i as usize).map_or("-", |s| &s.name);
    let n = |i: u16| sim.nations.get(i as usize).map_or("-", |n| &n.name);
    let mut line = format!("y{:<4} #{} {:?}", e.tick / YEAR, e.id, e.what);
    if e.s != NONE16 { line += &format!(" {}", s(e.s)); }
    if e.s2 != NONE16 { line += &format!(" / {}", s(e.s2)); }
    if e.n != NONE16 { line += &format!(" [{}]", n(e.n)); }
    if e.n2 != NONE16 { line += &format!(" vs [{}]", n(e.n2)); }
    if !e.who.is_empty() { line += &format!(" ({})", e.who); }
    if e.val != 0.0 { line += &format!(" {:.0}", e.val); }
    if let Some(c) = e.cause.and_then(|c| sim.event(c)) { line += &format!("  <- #{} {:?}", c.id, c.what); }
    line
}

/// Runs `seeds` worlds on all cores and returns what `look` reads off each, by seed.
fn worlds<T: Send>(cfg: Config, seeds: u32, years: u32, look: impl Fn(&Sim, f64) -> T + Sync) -> Vec<(u32, T)> {
    let next = std::sync::atomic::AtomicU32::new(0);
    let rows = std::sync::Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if k >= seeds { break; }
                let seed = cfg.seed + k;
                let mut sim = Sim::new(Config { seed, ..cfg.clone() });
                let start = Instant::now();
                for _ in 0..years * YEAR { sim.step(); }
                let row = look(&sim, (years * YEAR) as f64 / start.elapsed().as_secs_f64());
                rows.lock().unwrap().push((seed, row));
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by_key(|r| r.0);
    rows
}

/// If know-how were scripted, every world would show the same order at about the same time.
fn arts(cfg: Config, seeds: u32, years: u32) {
    use worldsim_core::craft::*;
    const NAMES: [&str; MARKS] = ["pots", "copper", "bronze", "iron", "steel", "sail", "opensea", "writing"];
    let rows = worlds(cfg, seeds, years, |sim, _| {
        let mut first = [None; MARKS];
        for (m, t, _) in &sim.firsts { first[*m as usize] = Some(*t as f32 / YEAR as f32); }
        let held: [usize; MARKS] = std::array::from_fn(|m| sim.settlements.iter().filter(|s| s.alive && s.marks >> m & 1 == 1).count());
        let order: String = sim.firsts.iter().filter(|f| f.0 != POTTERY).map(|f| NAMES[f.0 as usize]).collect::<Vec<_>>().join(">");
        // How many towns, ever, had copper or tin in the ground nearby.
        let near = |g: usize| sim.settlements.iter().filter(|s| s.alive && s.lodes >> g & 1 == 1).count();
        let heats: Vec<f32> = sim.settlements.iter().filter(|s| s.alive && s.best[FURNACE].score > 0.0).map(|s| heat(&s.best[FURNACE].p)).collect();
        let (lo, hi) = heats.iter().fold((9999f32, 0f32), |a, h| (a.0.min(*h), a.1.max(*h)));
        let offs = |e: What| sim.events.iter().filter(|x| x.what == e).count();
        (first, held, order, [sim.living as usize, sim.settlements.iter().filter(|s| s.alive).count(), near(COPPER), near(TIN), near(IRON)], (lo, hi), [sim.totals.lost as usize, offs(What::ArtGone), offs(What::Landfall), offs(What::ShipLost)],
            [sim.tongues.iter().filter(|t| t.alive).count(), sim.creeds.iter().filter(|c| c.alive && c.believers > 20).count(), sim.tamed.len(), sim.contacts.len(), sim.strains.len(), sim.totals.ventures as usize, offs(What::Exodus)],
            // Share of towns smelting copper or iron, with a good deposit in their own ground and without.
            [true, false].map(|own| { let v: Vec<_> = sim.settlements.iter().filter(|s| s.alive && (s.rich[0].max(s.rich[1]) >= 0.12) == own).collect(); (v.len(), v.iter().filter(|s| s.marks & 0b11110 != 0).count()) }),
            // Where the first copper and the first iron came from: the ground of the inventors against that of everyone.
            [(SMELTING, 1), (IRONWORK, 0)].map(|(m, k)| (sim.events.iter().find(|e| e.what == What::ArtBorn && e.val as u8 == m).map(|e| sim.settlements[e.s as usize].rich[k] >= 0.12), sim.settlements.iter().filter(|s| s.alive && s.rich[k] >= 0.12).count())))
    });
    println!("{:>5} {}  people towns  Cu  Sn  Fe  heat lo..hi  lost gone land wreck tongues creeds tamed contacts strains ventures exodus", "seed", NAMES.map(|n| format!("{n:>11}")).join(""));
    for (s, (first, held, _, t, h, l, m, _, _)) in &rows {
        let cells: String = (0..MARKS).map(|m| first[m].map_or("          -".into(), |y| format!("{:>7.0}/{:<3}", y, held[m]))).collect();
        println!("{s:>5} {cells}  {:>6} {:>5} {:>3} {:>3} {:>3}  {:>4.0}..{:<4.0}  {:>4} {:>4} {:>4} {:>4}  {:?}", t[0], t[1], t[2], t[3], t[4], h.0, h.1, l[0], l[1], l[2], l[3], m);
    }
    println!("\nyear first seen (quartiles), and share of worlds that got there:");
    for m in 0..MARKS {
        let mut y: Vec<f32> = rows.iter().filter_map(|r| r.1 .0[m]).collect();
        y.sort_by(|a, b| a.total_cmp(b));
        if y.is_empty() { println!("  {:<8} never", NAMES[m]); continue; }
        let q = |p: f32| y[((y.len() - 1) as f32 * p) as usize];
        println!("  {:<8} {:>4.0} | {:>4.0} {:>4.0} {:>4.0} | {:>4.0}   {:>3.0}%", NAMES[m], q(0.0), q(0.25), q(0.5), q(0.75), q(1.0), 100.0 * y.len() as f32 / rows.len() as f32);
    }
    let sum = |k: usize| rows.iter().fold((0, 0), |a, r| (a.0 + r.1 .7[k].0, a.1 + r.1 .7[k].1));
    let (own, none) = (sum(0), sum(1));
    for (k, metal) in ["copper", "iron"].iter().enumerate() {
        let (born, own) = rows.iter().filter_map(|r| r.1.8[k].0).fold((0, 0), |a, o| (a.0 + 1, a.1 + o as usize));
        let (all, rich) = rows.iter().fold((0, 0), |a, r| (a.0 + r.1.3[1], a.1 + r.1.8[k].1));
        println!("first {metal}: {own} of {born} inventors sat on a good deposit, as do {:.0}% of all towns", 100.0 * rich as f32 / all.max(1) as f32);
    }
    println!("\nsmelting towns: {:.0}% of {} with a good deposit, {:.0}% of {} without", 100.0 * own.1 as f32 / own.0.max(1) as f32, own.0, 100.0 * none.1 as f32 / none.0.max(1) as f32, none.0);
    let mut orders = std::collections::BTreeMap::new();
    for r in &rows { *orders.entry(&r.1 .2).or_insert(0) += 1; }
    let mut orders: Vec<_> = orders.into_iter().collect();
    orders.sort_by_key(|o| std::cmp::Reverse(o.1));
    println!("\n{} different orders (pottery left out); most common:", orders.len());
    for (o, n) in orders.iter().take(8) { println!("  {n:>3}  {}", if o.is_empty() { "nothing" } else { o }); }
}

fn batch(cfg: Config, seeds: u32, years: u32) {
    let rows = worlds(cfg, seeds, years, |sim, speed| {
        let count = |w: What| sim.events.iter().filter(|e| e.what == w).count() as f64;
        let last = sim.history.last().cloned().unwrap_or_default();
        let peak = sim.history.iter().map(|h| h.people).max().unwrap_or(0);
        let t = &sim.totals;
        [last.people as f64, peak as f64, last.settlements as f64, last.nations as f64, last.welfare as f64, last.food as f64,
            t.age as f64, t.hunger as f64, t.plague as f64, t.war as f64, t.cold as f64, t.sea as f64, t.caravans as f64, count(What::WarDeclared), count(What::Captured), count(What::FamineBegan),
            count(What::PlagueBegan), count(What::Seceded), count(What::Abandoned), speed]
    });
    let head = ["people", "peak", "towns", "nations", "welfare", "food/h", "d.age", "d.hung", "d.plag", "d.war", "d.cold", "d.sea", "carav", "wars", "captur", "famine", "plague", "seced", "aband", "ticks/s"];
    println!("{:>5} {}", "seed", head.map(|h| format!("{h:>7}")).join(" "));
    for (s, r) in &rows { println!("{s:>5} {}", r.map(|v| format!("{v:>7.0}")).join(" ")); }
    let mut mean = [0.0; 20];
    for (_, r) in &rows { for k in 0..20 { mean[k] += r[k] / rows.len() as f64; } }
    println!("{:>5} {}", "mean", mean.map(|v| format!("{v:>7.0}")).join(" "));
}

fn map(sim: &Sim) {
    let w = &sim.world;
    for y in (0..w.h).step_by(3) {
        println!("{}", (0..w.w).step_by(2).map(|x| {
            let i = w.idx(x, y);
            if sim.settlements.iter().any(|s| { let (a, b) = w.xy(s.tile as usize); a / 2 == x / 2 && b / 3 == y / 3 }) { '@' } else { b" .o~,\"-:&%_*n^#;=#"[w.biome[i] as usize] as char }
        }).collect::<String>());
    }
}
