//! Plain data describing people, settlements, groups, nations and events.

use serde::{Deserialize, Serialize};

pub type Id = u32;
pub type EventId = u32;
pub const NONE16: u16 = u16::MAX;
pub const NOBODY: Id = u32::MAX;
/// Days in a year; one tick is one day.
pub const YEAR: u32 = 360;
pub const ADULT: f32 = 14.0;

pub const GOODS: usize = 14;
pub const FOOD: usize = 0;
pub const WOOD: usize = 1;
pub const STONE: usize = 2;
pub const IRON: usize = 3;
pub const TOOLS: usize = 4;
pub const WEAPONS: usize = 5;
pub const CLAY: usize = 6;
pub const COPPER: usize = 7;
pub const TIN: usize = 8;
pub const SALT: usize = 9;
pub const GOLD: usize = 10;
pub const POTS: usize = 11;
pub const FURS: usize = 12;
pub const SPICES: usize = 13;
pub const SOUNDS: usize = 4;
/// Customs: how open to strangers and novelty, how warlike, how careful to lay up stores.
pub const CUSTOMS: usize = 3;
pub const OPEN: usize = 0;
pub const VALOUR: usize = 1;
pub const THRIFT: usize = 2;
pub const ORES: [usize; 4] = [IRON, COPPER, TIN, GOLD];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum Action {
    #[default]
    Idle, Rest, Eat, Forage, Farm, Herd, Chop, Quarry, Mine, Smith, Build, Socialize, Pray, Play, Travel, Fish, Dig, Trap,
}
pub const ACTIONS: usize = 18;
pub const WORK: [Action; 11] = [Action::Forage, Action::Farm, Action::Herd, Action::Chop, Action::Quarry, Action::Mine, Action::Smith, Action::Build, Action::Fish, Action::Dig, Action::Trap];

/// What pushed a decision up or down. The UI turns these into sentences.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum Factor {
    #[default]
    Base, Hunger, Fatigue, Loneliness, Doubt, Demand, Skill, Crowding, Habit, Whim, Taboo,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct Reason {
    pub factors: [(Factor, f32); 5],
    pub score: f32,
    /// The best options that lost, with their scores.
    pub rivals: [(Action, f32); 3],
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Stage {
    #[default]
    Done, Going, Working, Returning,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Task {
    pub action: Action,
    pub stage: Stage,
    pub target: u32,
    pub building: u32,
    pub left: i16,
    pub good: u8,
    pub cargo: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Life { Born, CameOfAge, Married, Child, Moved, Founded, Fought, SurvivedPlague, Ruler, Widowed, Trade }

#[derive(Clone, Serialize, Deserialize)]
pub struct Agent {
    pub id: Id,
    pub alive: bool,
    pub name: u8,
    pub female: bool,
    pub family: u32,
    pub born: i32,
    pub settlement: u16,
    pub group: u16,
    pub home: u32,
    pub tile: u32,
    pub mv: u32,
    pub path: Vec<u32>,
    pub fx: f32, pub fy: f32, pub pfx: f32, pub pfy: f32,
    pub hunger: f32,
    pub energy: f32,
    pub social: f32,
    pub faith: f32,
    pub health: f32,
    pub sick: f32,
    pub pouch: f32,
    pub wealth: f32,
    pub tool: f32,
    pub tool_grade: f32,
    /// Grade of the weapon carried, 0 without one.
    pub weapon: f32,
    /// Know-how: furnaces, boats and keeping records.
    pub ways: [crate::craft::Way; crate::craft::CRAFTS],
    /// How someone speaks and what they hold proper; learnt from others, never quite exactly.
    pub speech: [f32; SOUNDS],
    pub custom: [f32; CUSTOMS],
    pub creed: u16,
    pub zeal: f32,
    /// Strains survived, one bit each, the strain suffered now, and inborn resistance.
    pub immune: u64,
    pub strain: u8,
    pub resist: f32,
    pub bold: f32,
    pub sociable: f32,
    pub skill: [f32; ACTIONS],
    pub mother: Id, pub father: Id,
    /// Names of the parents; they outlive the people.
    pub parents: [u32; 2],
    pub spouse: Id,
    pub children: u8,
    pub friends: Vec<(Id, f32)>,
    pub task: Task,
    pub reason: Reason,
    pub story: Vec<(u32, Life, u32)>,
}

impl Agent {
    pub fn age(&self, tick: u32) -> f32 { (tick as i32 - self.born) as f32 / YEAR as f32 }
    pub fn adult(&self, tick: u32) -> bool { self.age(tick) >= ADULT }
    pub fn tell(&mut self, tick: u32, what: Life, who: u32) {
        if self.story.len() >= 14 { self.story.remove(1); }
        self.story.push((tick, what, who));
    }
    /// A name that stays readable after death: family, sex and first name in one number.
    pub fn code(&self) -> u32 { self.family << 8 | (self.female as u32) << 7 | self.name as u32 }
    pub fn might(&self) -> f32 { (0.5 + self.bold) * (self.health / 100.0) * (1.0 + self.weapon) }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Family { pub name: String, pub living: u32, pub total: u32, pub peak: u32, pub since: u32, pub rulers: u16 }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Kind { Warehouse, House, Farm, Pasture, Mine, Smithy, Shrine, Port, Castle }
pub const KINDS: [Kind; 9] = [Kind::Warehouse, Kind::House, Kind::Farm, Kind::Pasture, Kind::Mine, Kind::Smithy, Kind::Shrine, Kind::Port, Kind::Castle];

impl Kind {
    pub fn cost(self) -> [f32; GOODS] {
        let (wood, stone) = match self {
            Kind::Warehouse => (10.0, 0.0),
            Kind::House => (12.0, 4.0),
            Kind::Farm => (8.0, 0.0),
            Kind::Pasture => (14.0, 0.0),
            Kind::Mine => (20.0, 8.0),
            Kind::Smithy => (16.0, 12.0),
            Kind::Shrine => (14.0, 26.0),
            Kind::Port => (24.0, 6.0),
            Kind::Castle => (40.0, 120.0),
        };
        let mut c = [0.0; GOODS];
        c[WOOD] = wood;
        c[STONE] = stone;
        c
    }
    pub fn labour(self) -> f32 {
        match self { Kind::House => 45.0, Kind::Farm => 40.0, Kind::Pasture => 40.0, Kind::Castle => 320.0, Kind::Port => 80.0, Kind::Shrine => 100.0, _ => 70.0 }
    }
    /// Footprint side in tiles.
    pub fn size(self) -> i32 { if matches!(self, Kind::Warehouse | Kind::Farm | Kind::Pasture | Kind::Castle) { 2 } else { 1 } }
    pub fn claim(self) -> i32 { match self { Kind::Warehouse => 6, Kind::Castle => 10, Kind::House => 3, Kind::Port => 4, _ => 4 } }
    pub fn slots(self) -> u32 { match self { Kind::Farm => 3, Kind::Pasture => 2, Kind::Mine => 3, Kind::Smithy => 3, Kind::Port => 5, _ => 0 } }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Building {
    pub alive: bool,
    pub ruin: bool,
    pub kind: Kind,
    pub tile: u32,
    pub settlement: u16,
    /// 0..1 while under construction, 1 when finished; ruins count down.
    pub progress: f32,
    pub level: u8,
    pub residents: u16,
    pub workers: u16,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Plan { pub kind: Kind, pub score: f32, pub why: PlanWhy }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum PlanWhy { Homeless, FoodPrice, StonePrice, IronPrice, ToolPrice, Faith, Trade, Defence }

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Settlement {
    pub id: u16,
    pub alive: bool,
    pub name: String,
    pub tile: u32,
    pub founded: u32,
    pub parent: Option<u16>,
    pub nation: u16,
    pub old_nation: u16,
    pub leader: Id,
    pub members: Vec<Id>,
    pub adults: u32,
    pub beds: u32,
    pub buildings: Vec<u32>,
    pub stock: [f32; GOODS],
    pub price: [f32; GOODS],
    pub target: [f32; GOODS],
    pub gold: f32,
    pub workers: [u16; ACTIONS],
    pub slots: [u16; ACTIONS],
    /// Expected value of a day's work, per occupation.
    pub wage: [f32; ACTIONS],
    pub forage: Vec<(u32, u16)>,
    pub chop: Vec<(u32, u16)>,
    pub quarry: Vec<(u32, u16)>,
    pub ground: Vec<(u32, u16)>,
    pub dig: Vec<(u32, u16)>,
    pub trap: Vec<(u32, u16)>,
    /// Goods in the ground nearby, one bit each.
    pub lodes: u32,
    /// Average grade of the tools and weapons in store.
    pub grade: [f32; 2],
    /// The best ways of working among the living, boat level, and what has been achieved here.
    pub best: [crate::craft::Way; crate::craft::CRAFTS],
    /// Ways written down, and how much writing can hold here, 0..1.
    pub archive: [crate::craft::Way; 2],
    pub record: f32,
    /// How plentiful each of [`ORES`] is within reach, 0..1, and whether another shore is near.
    pub rich: [f32; 4],
    pub shores: bool,
    /// Food and calm to spare for trying things out, 0..1.
    pub slack: f32,
    /// What people here have in common.
    pub speech: [f32; SOUNDS],
    pub custom: [f32; CUSTOMS],
    pub tongue: u16,
    pub creed: u16,
    pub devout: f32,
    /// The person others imitate this year.
    pub star: Id,
    /// How far each plant and animal has been bred to use, 0..1.
    pub seeds: [f32; crate::nature::SPECIES],
    /// Diseases that circulate here, one bit each, and the one raging now.
    pub germs: u64,
    pub strain: u8,
    /// Bad seasons in a row.
    pub plight: f32,
    pub boat: u8,
    pub marks: u16,
    /// Fuel missing against the cold, 0..1.
    pub freezing: f32,
    pub near: Vec<(u16, u16)>,
    pub welfare: f32,
    pub hunger: f32,
    pub unrest: f32,
    /// When it last changed hands; a fresh garrison holds for a year.
    pub taken: u32,
    pub famine: Option<EventId>,
    pub famine_deaths: u32,
    pub plague: Option<EventId>,
    pub plague_deaths: u32,
    pub virulence: f32,
    pub drought: Option<EventId>,
    /// The latest hardship, used as the cause of whatever follows.
    pub wound: Option<(EventId, u32)>,
    pub settlers_after: u32,
    pub caravans: u16,
    pub plans: Vec<Plan>,
    pub history: Vec<u16>,
    pub peak: u32,
    pub born: u32,
    pub died: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum GroupKind { Settlers, Migrants, Caravan, Army, Merchant }
impl GroupKind {
    /// Travellers who still belong to the settlement they left.
    pub fn returns(self) -> bool { matches!(self, GroupKind::Caravan | GroupKind::Army | GroupKind::Merchant) }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Group {
    pub alive: bool,
    pub kind: GroupKind,
    pub from: u16,
    pub to: u16,
    pub target: u32,
    pub tile: u32,
    pub path: Vec<u32>,
    pub mv: u32,
    pub sea: u8,
    pub speed: f32,
    pub safe: f32,
    pub grade: [f32; 2],
    pub fx: f32, pub fy: f32,
    pub members: Vec<Id>,
    pub start_size: u32,
    pub cargo: [f32; GOODS],
    pub returning: bool,
    pub relief: bool,
    pub fighting: u16,
    pub defenders: u32,
    pub fallen: u32,
    pub cause: Option<EventId>,
    /// Seeds, herds and germs that travel along.
    pub seeds: [f32; crate::nature::SPECIES],
    pub germs: u64,
    /// A merchant's capital, stops made and the day of setting out.
    pub purse: f32,
    pub stops: u8,
    pub since: u32,
}

/// A language, recognised once its speakers have drifted away from everyone else.
#[derive(Clone, Serialize, Deserialize)]
pub struct Tongue { pub name: String, pub speech: [f32; SOUNDS], pub parent: u16, pub since: u32, pub town: u16, pub hue: u16, pub speakers: u32, pub peak: u32, pub alive: bool }

/// A faith. Tenets change only when someone breaks away.
#[derive(Clone, Serialize, Deserialize)]
pub struct Creed {
    pub name: String,
    pub founder: String,
    pub parent: u16,
    pub since: u32,
    /// Holy town.
    pub seat: u16,
    pub hue: u16,
    /// How much it asks of believers, and how eagerly they win others over.
    pub strict: f32,
    pub mission: f32,
    /// Work it forbids, `Idle` for none.
    pub taboo: Action,
    pub believers: u32,
    pub peak: u32,
    pub alive: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Strain { pub virulence: f32, pub spread: f32, pub since: u32, pub town: u16, pub dead: u32, pub alive: bool }

#[derive(Clone, Serialize, Deserialize)]
pub struct Nation {
    pub id: u16,
    pub alive: bool,
    pub name: String,
    pub founded: u32,
    pub capital: u16,
    pub ruler: Id,
    pub ruler_since: u32,
    pub dynasty: u32,
    pub hue: u16,
    pub weary: f32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct War { pub a: u16, pub b: u16, pub since: u32, pub event: EventId, pub fallen: u32, pub won: [u16; 2], pub last: u32, pub over: bool }

/// Standing between two settlements, keyed by `(low id << 16) | high id`.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Bond { pub value: f32, pub trade: f32, pub contested: f32, pub truce_until: u32, pub last: Option<EventId> }

#[derive(Clone, Serialize, Deserialize)]
pub struct Drought { pub tile: u32, pub radius: f32, pub until: u32, pub event: EventId, pub growth: f32 }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum What {
    WorldBegan, Founded, Abandoned, SettlersLeft, FamilyMoved, NationFounded, NationJoined, Seceded, NationFell,
    WarDeclared, ArmyMarched, BattleWon, BattleLost, Captured, Peace, DroughtBegan, DroughtEnded, FamineBegan, FamineEnded,
    PlagueBegan, PlagueEnded, TradeOpened, Relief, RulerDied, RulerCrowned, Built, Milestone,
    ArtBorn, ArtSpread, ArtLost, ArtGone, ShipLost, Landfall,
    TongueBorn, TongueGone, CreedBorn, Schism, CreedTaken, CreedGone, Contact, Tamed, SeedsCame, ClimateTurn, Exodus, ArchiveLost,
}

impl What {
    /// 2 = shapes the world, 1 = notable, 0 = everyday.
    pub fn weight(self) -> u8 {
        match self {
            What::ArmyMarched | What::FamilyMoved | What::DroughtEnded | What::Relief | What::Built | What::TradeOpened | What::ArtSpread | What::ArtLost | What::CreedTaken | What::SeedsCame => 0,
            What::NationFounded | What::NationFell | What::WarDeclared | What::Captured | What::Peace | What::Seceded | What::WorldBegan | What::ArtBorn | What::ArtGone | What::Landfall | What::CreedBorn | What::Contact | What::Tamed | What::ClimateTurn => 2,
            _ => 1,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Event {
    pub id: EventId,
    pub tick: u32,
    pub what: What,
    pub cause: Option<EventId>,
    pub tile: u32,
    pub s: u16,
    pub s2: u16,
    pub n: u16,
    pub n2: u16,
    pub who: String,
    pub val: f32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Sample { pub tick: u32, pub people: u32, pub settlements: u16, pub nations: u16, pub food: f32, pub welfare: f32, pub wars: u16, pub sick: u16, pub armed: u16 }

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Totals { pub born: u32, pub age: u32, pub hunger: u32, pub plague: u32, pub war: u32, pub caravans: u32, pub cold: u32, pub sea: u32, pub lost: u32, pub ventures: u32, pub converts: u32, pub trials: u32 }
