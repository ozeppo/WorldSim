//! Console runner: watch one world, or compare many in parallel.

use std::time::Instant;
use worldsim_core::{model::*, Config, Sim};

const HELP: &str = "worldsim - run the simulation without a view

  worldsim [run]  --seed=N --years=N [--report=N] [--events=major|all|none] [--save=FILE] [--load=FILE]
  worldsim batch  --seeds=N --years=N     many worlds in parallel, one line each plus averages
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
            "run" | "batch" | "map" => mode = k.into(),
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

fn batch(cfg: Config, seeds: u32, years: u32) {
    let next = std::sync::atomic::AtomicU32::new(0);
    let rows = std::sync::Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if k >= seeds { break; }
                let mut c = cfg.clone();
                c.seed = cfg.seed + k;
                let seed = c.seed;
                let mut sim = Sim::new(c);
                let start = Instant::now();
                for _ in 0..years * YEAR { sim.step(); }
                let count = |w: What| sim.events.iter().filter(|e| e.what == w).count() as f64;
                let last = sim.history.last().cloned().unwrap_or_default();
                let peak = sim.history.iter().map(|h| h.people).max().unwrap_or(0);
                let t = &sim.totals;
                let row = [last.people as f64, peak as f64, last.settlements as f64, last.nations as f64, last.welfare as f64, last.food as f64,
                    t.age as f64, t.hunger as f64, t.plague as f64, t.war as f64, t.caravans as f64, count(What::WarDeclared), count(What::Captured), count(What::FamineBegan),
                    count(What::PlagueBegan), count(What::Seceded), count(What::Abandoned), (years * YEAR) as f64 / start.elapsed().as_secs_f64()];
                rows.lock().unwrap().push((seed, row));
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by_key(|r| r.0);
    let head = ["people", "peak", "towns", "nations", "welfare", "food/h", "d.age", "d.hung", "d.plag", "d.war", "carav", "wars", "captur", "famine", "plague", "seced", "aband", "ticks/s"];
    println!("{:>5} {}", "seed", head.map(|h| format!("{h:>7}")).join(" "));
    for (s, r) in &rows { println!("{s:>5} {}", r.map(|v| format!("{v:>7.0}")).join(" ")); }
    let mut mean = [0.0; 18];
    for (_, r) in &rows { for k in 0..18 { mean[k] += r[k] / rows.len() as f64; } }
    println!("{:>5} {}", "mean", mean.map(|v| format!("{v:>7.0}")).join(" "));
}

fn map(sim: &Sim) {
    let w = &sim.world;
    for y in (0..w.h).step_by(3) {
        println!("{}", (0..w.w).step_by(2).map(|x| {
            let i = w.idx(x, y);
            if sim.settlements.iter().any(|s| { let (a, b) = w.xy(s.tile as usize); a / 2 == x / 2 && b / 3 == y / 3 }) { '@' } else { b" .o~,\"-:&%_*n^"[w.biome[i] as usize] as char }
        }).collect::<String>());
    }
}
