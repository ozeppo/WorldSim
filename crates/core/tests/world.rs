use std::collections::BTreeSet;
use worldsim_core::{model::*, world::NO_BUILDING, Config, Sim};

fn small(seed: u32) -> Config {
    Config { seed, width: 140, height: 100, people: 120, continents: 2, islands: 3, ..Config::default() }
}
fn run(sim: &mut Sim, years: u32) { for _ in 0..years * YEAR { sim.step(); } }

#[test]
fn same_seed_same_history() {
    let (mut a, mut b) = (Sim::new(small(7)), Sim::new(small(7)));
    run(&mut a, 25);
    run(&mut b, 25);
    assert_eq!(a.hash(), b.hash());
    let mut c = Sim::new(small(8));
    run(&mut c, 25);
    assert_ne!(a.hash(), c.hash());
}

#[test]
fn a_loaded_world_continues_exactly() {
    let mut a = Sim::new(small(3));
    run(&mut a, 20);
    let mut b = Sim::load(&a.save()).unwrap();
    run(&mut a, 15);
    run(&mut b, 15);
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn broken_saves_are_refused() {
    assert!(Sim::load(b"nonsense").is_err());
    let save = Sim::new(small(1)).save();
    assert!(Sim::load(&save[..save.len() / 2]).is_err());
}

/// Everyone belongs to exactly one place, and the books balance, over many years and worlds.
#[test]
fn state_stays_consistent() {
    std::thread::scope(|scope| {
        for seed in 1..=4 {
            scope.spawn(move || {
                let mut sim = Sim::new(small(seed));
                for year in 0..70 {
                    run(&mut sim, 1);
                    check(&sim, seed, year);
                }
                assert!(sim.living > 0, "seed {seed}: everyone died");
            });
        }
    });
}

fn check(sim: &Sim, seed: u32, year: u32) {
    let at = format!("seed {seed}, year {year}");
    let mut placed = BTreeSet::new();
    for s in sim.settlements.iter().filter(|s| s.alive) {
        for m in &s.members {
            let a = sim.agent(*m).unwrap_or_else(|| panic!("{at}: dead member"));
            assert_eq!(a.settlement, s.id, "{at}");
            assert!(placed.insert(*m), "{at}: listed twice");
        }
        for g in 0..GOODS { assert!(s.stock[g].is_finite() && s.stock[g] > -0.01, "{at}: stock {g} is {}", s.stock[g]); }
        assert!(s.speech.iter().chain(&s.custom).chain(&s.seeds).all(|v| v.is_finite()), "{at}: culture of {}", s.name);
        assert!(s.seeds.iter().all(|v| (0.0..=1.0).contains(v)), "{at}: seeds");
        assert!(s.tongue == NONE16 || (s.tongue as usize) < sim.tongues.len(), "{at}: unknown language");
        assert!(s.creed == NONE16 || (s.creed as usize) < sim.creeds.len(), "{at}: unknown faith");
        assert!(s.germs == 0 || s.germs.ilog2() < sim.strains.len() as u32, "{at}: unknown disease");
        for o in sim.settlements.iter().filter(|o| o.alive).take(3) { assert!((0.0..=1.0).contains(&sim.affinity(s.id as usize, o.id as usize)), "{at}"); }
        if s.nation != NONE16 { assert!(sim.nations[s.nation as usize].alive, "{at}: belongs to a fallen nation"); }
    }
    for g in sim.groups.iter().filter(|g| g.alive) {
        for m in &g.members {
            let a = sim.agent(*m).unwrap_or_else(|| panic!("{at}: dead traveller"));
            if a.settlement == NONE16 { assert!(placed.insert(*m), "{at}"); }
        }
    }
    assert_eq!(placed.len() as u32, sim.living, "{at}: people without a place");
    let mut residents = vec![0u16; sim.buildings.len()];
    let mut workers = vec![0u16; sim.buildings.len()];
    for a in sim.agents.iter().filter(|a| a.alive) {
        if a.home != NO_BUILDING { residents[a.home as usize] += 1; }
        if a.task.stage != Stage::Done && a.task.building != NO_BUILDING { workers[a.task.building as usize] += 1; }
        assert!(a.fx.is_finite() && a.hunger.is_finite(), "{at}");
    }
    for (i, b) in sim.buildings.iter().enumerate().filter(|b| b.1.alive && !b.1.ruin) {
        assert_eq!(b.residents, residents[i], "{at}: residents of {:?} {i}", b.kind);
        assert_eq!(b.workers, workers[i], "{at}: workers of {:?} {i}", b.kind);
    }
    for n in sim.nations.iter().filter(|n| n.alive) { assert_eq!(sim.nation_of(n.capital), n.id, "{at}: capital lost"); }
    for e in &sim.events { if let Some(c) = e.cause { assert!(c < e.id, "{at}: effect before cause"); } }
}

#[test]
fn switches_turn_systems_off() {
    let mut sim = Sim::new(Config { war: false, trade: false, disease: false, ..small(5) });
    run(&mut sim, 60);
    assert_eq!((sim.totals.war, sim.totals.caravans, sim.totals.plague), (0, 0, 0));
    assert_eq!((sim.totals.ventures, sim.strains.len()), (0, 0));
}

#[test]
fn views_serialise() {
    let mut sim = Sim::new(small(2));
    run(&mut sim, 30);
    let (mut a, mut b, mut f) = (vec![], vec![], vec![]);
    sim.draw_tiles(0, &mut a, &mut b);
    assert_eq!((a.len(), b.len()), (140 * 100 * 4, 140 * 100 * 4));
    sim.draw_agents(0.5, &mut f);
    assert!(f.len() > 100);
    for x in sim.agents.iter().filter(|a| a.alive) { assert!(sim.json_agent(x.id).is_object()); }
    for s in 0..sim.settlements.len() { assert!(sim.json_settlement(s).is_object()); }
    assert!(sim.json_chain(sim.events.last().unwrap().id).is_object());
}

/// Know-how follows from physics: naive ways make poor pots and leaky logs, and good ways need their parts together.
#[test]
fn craft_has_no_shortcuts() {
    use worldsim_core::craft::*;
    let all = u32::MAX;
    assert!(best_metal(&[0.1, 0.1, 0.1, 0.0], all).is_none());
    assert!(best_metal(&[0.8, 0.8, 0.6, 0.0], all).is_some());
    assert!(best_metal(&[0.8, 0.8, 0.6, 0.0], 0).is_none(), "no ore, no metal");
    assert!(heat(&[0.9, 0.0, 0.3, 0.0]) < heat(&[0.9, 0.9, 0.3, 0.0]) - 300.0, "draught needs walls");
    assert!(sail(&[0.5, 0.5, 0.9, 0.0]).safe < sail(&[0.5, 0.5, 0.0, 0.0]).safe, "sails without a keel capsize");
    assert!(boat_level(&sail(&[0.1, 0.1, 0.0, 0.0])) <= 1);
    assert!(boat_level(&sail(&[0.9, 0.9, 0.8, 0.8])) >= 7);
}

/// Without boats nobody crosses water, and boats only reach what their level allows.
#[test]
fn land_and_sea_zones_nest() {
    let w = Sim::new(small(4)).world;
    for l in 1..worldsim_core::world::OFFSHORE.len() as u8 {
        for i in (0..w.biome.len()).step_by(37) {
            if w.connected(0, i, l - 1) { assert!(w.connected(0, i, l)); }
            assert_eq!(w.cost(i, l).is_some(), w.zones[l as usize - 1][i] != 0);
        }
    }
}

/// Two roads to metal: a strong draught melts copper, a calm charcoal fire draws out iron.
#[test]
fn iron_does_not_need_copper() {
    use worldsim_core::craft::*;
    let (only_iron, only_copper) = (1 << IRON, 1 << COPPER);
    let (calm, windy) = ([0.55, 0.9, 0.85, 0.0], [1.0, 0.9, 0.35, 0.0]);
    assert!(matches!(best_metal(&calm, only_iron).unwrap().mark, IRONWORK | STEEL));
    assert!(best_metal(&windy, only_iron).is_none());
    assert_eq!(best_metal(&windy, only_copper).unwrap().mark, SMELTING);
    // A kiln past its best burns more wood for no better pots.
    assert!(pot_quality(930.0) > pot_quality(1050.0));
    assert!(fuel(&calm) > fuel(&[0.4, 0.6, 0.2, 0.0]));
}

#[test]
fn writing_needs_more_than_many_signs() {
    use worldsim_core::craft::fidelity;
    assert!(fidelity(&[1.0, 0.0, 0.8, 0.8]) < fidelity(&[0.4, 0.8, 0.8, 0.8]), "signs for sounds are easier to learn");
    assert!(fidelity(&[0.5, 0.8, 0.8, 0.0]) < 0.5 * fidelity(&[0.5, 0.8, 0.8, 1.0]), "without teaching it stays with a few");
}

/// Knowledge has a price: where nothing is tried, nothing is spent, and the reverse.
#[test]
fn trials_happen_only_with_ingenuity() {
    let mut dull = Sim::new(Config { ingenuity: 0.0, ..small(6) });
    let mut keen = Sim::new(Config { ingenuity: 3.0, ..small(6) });
    run(&mut dull, 50);
    run(&mut keen, 50);
    assert_eq!(dull.totals.trials, 0);
    assert!(keen.totals.trials > 0);
}

/// A steady climate stays put; a restless one wanders, within limits.
#[test]
fn climate_wanders_only_when_asked() {
    let mut calm = Sim::new(Config { disasters: 0.0, ..small(2) });
    run(&mut calm, 60);
    assert_eq!(calm.world.shift, 0.0);
    let mut wild = Sim::new(Config { disasters: 2.0, ..small(2) });
    run(&mut wild, 60);
    assert!(wild.world.shift != 0.0 && wild.world.shift.abs() <= 0.15);
}

/// The same disease is far deadlier to a people who never met it than to one that grew up with it.
#[test]
fn isolation_leaves_people_defenceless() {
    let mut sim = Sim::new(Config { trade: false, war: false, ..small(9) });
    run(&mut sim, 40);
    sim.strains = vec![Strain { virulence: 1.5, spread: 0.9, since: 0, town: 0, dead: 0, alive: true }];
    for t in &mut sim.settlements { t.germs = 0; t.plague = None; }
    for a in &mut sim.agents { a.immune = 0; a.sick = 0.0; }
    let mut used = sim.clone();
    for a in &mut used.agents { a.immune = 1; }
    for w in [&mut sim, &mut used] {
        w.totals.plague = 0;
        for t in w.settlements.iter_mut().filter(|t| t.alive) { t.germs = 1; }
        run(w, 6);
    }
    assert!(sim.totals.plague > 10 && sim.totals.plague > used.totals.plague * 3, "{} against {}", sim.totals.plague, used.totals.plague);
}
