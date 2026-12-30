//! A small C-style interface for the browser. JavaScript reads results straight
//! out of WebAssembly memory, so no binding generator is needed.

use std::cell::RefCell;
use worldsim_core::{Config, Sim};

#[derive(Default)]
struct App { sim: Option<Sim>, bytes: Vec<u8>, floats: Vec<f32>, tiles: Vec<u8>, land: Vec<u8> }

thread_local!(static APP: RefCell<App> = RefCell::new(App::default()));

fn with<R: Default>(f: impl FnOnce(&mut App) -> R) -> R { APP.with(|a| f(&mut a.borrow_mut())) }
fn json(f: impl FnOnce(&Sim) -> serde_json::Value) -> usize {
    with(|a| match &a.sim { Some(s) => { a.bytes = f(s).to_string().into_bytes(); a.bytes.len() } None => 0 })
}
fn floats(f: impl FnOnce(&Sim, &mut Vec<f32>)) -> usize {
    with(|a| match &a.sim { Some(s) => { f(s, &mut a.floats); a.floats.len() } None => 0 })
}

/// Makes room for `n` input bytes and returns where to write them.
#[no_mangle]
pub extern "C" fn input(n: usize) -> *mut u8 { APP.with(|a| { let a = &mut a.borrow_mut(); a.bytes = vec![0; n]; a.bytes.as_mut_ptr() }) }
#[no_mangle]
pub extern "C" fn bytes() -> *const u8 { APP.with(|a| a.borrow().bytes.as_ptr()) }
#[no_mangle]
pub extern "C" fn floats_ptr() -> *const f32 { APP.with(|a| a.borrow().floats.as_ptr()) }
#[no_mangle]
pub extern "C" fn tiles_ptr() -> *const u8 { APP.with(|a| a.borrow().tiles.as_ptr()) }
#[no_mangle]
pub extern "C" fn land_ptr() -> *const u8 { APP.with(|a| a.borrow().land.as_ptr()) }

/// Creates a world from the JSON configuration in the input buffer. 1 on success.
#[no_mangle]
pub extern "C" fn create() -> u32 {
    with(|a| match serde_json::from_slice::<Config>(&a.bytes) { Ok(c) => { a.sim = Some(Sim::new(c)); 1 } Err(_) => 0 })
}
#[no_mangle]
pub extern "C" fn load() -> u32 {
    with(|a| match Sim::load(&a.bytes) { Ok(s) => { a.sim = Some(s); 1 } Err(_) => 0 })
}
#[no_mangle]
pub extern "C" fn save() -> usize { with(|a| match &a.sim { Some(s) => { a.bytes = s.save(); a.bytes.len() } None => 0 }) }
#[no_mangle]
pub extern "C" fn step(n: u32) -> u32 { with(|a| a.sim.as_mut().map_or(0, |s| { for _ in 0..n { s.step(); } s.tick })) }
#[no_mangle]
pub extern "C" fn hash() -> u64 { with(|a| a.sim.as_ref().map_or(0, |s| s.hash())) }

#[no_mangle]
pub extern "C" fn draw_tiles(show: u32) -> usize {
    with(|a| { let App { sim, tiles, land, .. } = a; if let Some(s) = sim { s.draw_tiles(show, tiles, land); } tiles.len() })
}
#[no_mangle]
pub extern "C" fn draw_agents(blend: f32) -> usize { floats(|s, o| s.draw_agents(blend, o)) }
#[no_mangle]
pub extern "C" fn draw_buildings() -> usize { floats(|s, o| s.draw_buildings(o)) }
#[no_mangle]
pub extern "C" fn draw_groups() -> usize { floats(|s, o| s.draw_groups(o)) }
/// Id of the nearest person, or `u32::MAX`.
#[no_mangle]
pub extern "C" fn agent_at(x: f32, y: f32, r: f32) -> u32 { APP.with(|a| a.borrow().sim.as_ref().and_then(|s| s.agent_at(x, y, r)).unwrap_or(u32::MAX)) }

#[no_mangle]
pub extern "C" fn json_world() -> usize { json(|s| s.json_world()) }
#[no_mangle]
pub extern "C" fn json_agent(id: u32) -> usize { json(|s| s.json_agent(id)) }
#[no_mangle]
pub extern "C" fn json_settlement(id: u32) -> usize { json(|s| s.json_settlement(id as usize)) }
#[no_mangle]
pub extern "C" fn json_nation(id: u32) -> usize { json(|s| s.json_nation(id as usize)) }
#[no_mangle]
pub extern "C" fn json_events(since: u32, limit: u32) -> usize { json(|s| s.json_events(since, limit as usize)) }
#[no_mangle]
pub extern "C" fn json_chain(id: u32) -> usize { json(|s| s.json_chain(id)) }
#[no_mangle]
pub extern "C" fn json_history() -> usize { json(|s| s.json_history()) }
