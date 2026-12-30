//! Plain data describing people, settlements, groups, nations and events.

use serde::{Deserialize, Serialize};

pub type Id = u32;
pub type EventId = u32;
pub const NONE16: u16 = u16::MAX;
pub const NOBODY: Id = u32::MAX;
/// Days in a year; one tick is one day.
pub const YEAR: u32 = 360;
pub const ADULT: f32 = 14.0;

pub const GOODS: usize = 6;
pub const FOOD: usize = 0;
pub const WOOD: usize = 1;
pub const STONE: usize = 2;
pub const IRON: usize = 3;
pub const TOOLS: usize = 4;
pub const WEAPONS: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum Action {
    #[default]
    Idle, Rest, Eat, Forage, Farm, Herd, Chop, Quarry, Mine, Smith, Build, Socialize, Pray, Play, Travel,
}
pub const ACTIONS: usize = 15;
pub const WORK: [Action; 8] = [Action::Forage, Action::Farm, Action::Herd, Action::Chop, Action::Quarry, Action::Mine, Action::Smith, Action::Build];

/// What pushed a decision up or down. The UI turns these into sentences.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum Factor {
    #[default]
    Base, Hunger, Fatigue, Loneliness, Doubt, Demand, Skill, Crowding, Habit, Whim,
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
    pub immune_until: u32,
    pub pouch: f32,
    pub wealth: f32,
    pub tool: f32,
    pub weapon: bool,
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
    pub fn might(&self) -> f32 { (0.5 + self.bold) * (self.health / 100.0) * if self.weapon { 2.0 } else { 1.0 } }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Family { pub name: String, pub living: u32, pub total: u32, pub peak: u32, pub since: u32, pub rulers: u16 }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Kind { Warehouse, House, Farm, Pasture, Mine, Smithy, Shrine, Port, Castle }
pub const KINDS: [Kind; 9] = [Kind::Warehouse, Kind::House, Kind::Farm, Kind::Pasture, Kind::Mine, Kind::Smithy, Kind::Shrine, Kind::Port, Kind::Castle];

impl Kind {
    pub fn cost(self) -> [f32; GOODS] {
        match self {
            Kind::Warehouse => [0.0, 10.0, 0.0, 0.0, 0.0, 0.0],
            Kind::House => [0.0, 12.0, 4.0, 0.0, 0.0, 0.0],
            Kind::Farm => [0.0, 8.0, 0.0, 0.0, 0.0, 0.0],
            Kind::Pasture => [0.0, 14.0, 0.0, 0.0, 0.0, 0.0],
            Kind::Mine => [0.0, 20.0, 8.0, 0.0, 0.0, 0.0],
            Kind::Smithy => [0.0, 16.0, 16.0, 0.0, 0.0, 0.0],
            Kind::Shrine => [0.0, 14.0, 26.0, 0.0, 0.0, 0.0],
            Kind::Port => [0.0, 40.0, 14.0, 0.0, 0.0, 0.0],
            Kind::Castle => [0.0, 40.0, 110.0, 14.0, 0.0, 0.0],
        }
    }
    pub fn labour(self) -> f32 {
        match self { Kind::House => 45.0, Kind::Farm => 40.0, Kind::Pasture => 40.0, Kind::Castle => 320.0, Kind::Port => 110.0, Kind::Shrine => 100.0, _ => 70.0 }
    }
    /// Footprint side in tiles.
    pub fn size(self) -> i32 { if matches!(self, Kind::Warehouse | Kind::Farm | Kind::Pasture | Kind::Castle) { 2 } else { 1 } }
    pub fn claim(self) -> i32 { match self { Kind::Warehouse => 6, Kind::Castle => 10, Kind::House => 3, Kind::Port => 4, _ => 4 } }
    pub fn slots(self) -> u32 { match self { Kind::Farm => 3, Kind::Pasture => 2, Kind::Mine => 3, Kind::Smithy => 2, _ => 0 } }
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
pub enum GroupKind { Settlers, Migrants, Caravan, Army }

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
    pub sea: bool,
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
}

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
}

impl What {
    /// 2 = shapes the world, 1 = notable, 0 = everyday.
    pub fn weight(self) -> u8 {
        match self {
            What::ArmyMarched | What::FamilyMoved | What::DroughtEnded | What::Relief | What::Built | What::TradeOpened => 0,
            What::NationFounded | What::NationFell | What::WarDeclared | What::Captured | What::Peace | What::Seceded | What::WorldBegan => 2,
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
pub struct Totals { pub born: u32, pub age: u32, pub hunger: u32, pub plague: u32, pub war: u32, pub caravans: u32 }
