//! High-Speed Rail for Horizon: a port of pcal43's High-Speed Rail
//! (https://github.com/pcal43/highspeed-rail, MIT).
//!
//! The game-side changes are `[[native.mixin]]` rows in `horizon-mod.toml`; their helpers
//! (`src/mixins/`) and the support modules call the functions here.
use mod_api::{self, ConfigPath, Hooks, ServerAboutToStartEvent, ServerHost};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};

mod config;
mod default_config;
mod json5;

pub use config::{Config, PerBlock};

/// The config file, `config/highspeed-rail.json5`, the one the Java mod uses.
const CONFIG_FILE: &str = "highspeed-rail.json5";

/// `OldMinecartBehavior`'s top speed, in blocks per tick.
pub const VANILLA_MAX_SPEED: f64 = 8.0 / 20.0;
pub const SQRT_TWO: f64 = 1.414213;
/// The new physics speedometer shows every fifth tick, as the Java mod does.
const SPEEDOMETER_REFRESH_FREQUENCY: u32 = 4;

static CONFIG: RwLock<Option<Arc<Config>>> = RwLock::new(None);

/// The loaded config, or None (vanilla behaviour) before a world has started or when the
/// file could not be read.
pub fn config() -> Option<Arc<Config>> {
    CONFIG.read().ok()?.clone()
}

/// `AbstractMinecart.useExperimentalMovement`: the world's answer, or true when the
/// config forces the new physics.
pub fn use_new_physics(world_has_it: bool) -> bool {
    world_has_it || config().is_some_and(|c| c.force_new_physics)
}

/// `AbstractBoat.getGroundFriction` as `getStatus` reads it: ice no slipperier than
/// ground unless ice boats are allowed.
pub fn boat_ground_friction(friction: f32) -> f32 {
    match config() {
        Some(c) if !c.ice_boats => friction.clamp(0.0, 0.45),
        _ => friction,
    }
}

/// What the Java mod kept on each cart's behaviour object.
#[derive(Debug, Clone)]
pub struct CartState {
    /// The block the old physics last worked the top speed out for.
    pub last_pos: Option<[i32; 3]>,
    pub current_max_speed: f64,
    pub last_max_speed: f64,
    /// Where the cart was at the start of its last tick, for the speedometer.
    pub last_position: Option<[f64; 3]>,
    pub speedometer_refresh: u32,
    seen: u64,
}

impl Default for CartState {
    fn default() -> Self {
        CartState {
            last_pos: None,
            current_max_speed: VANILLA_MAX_SPEED,
            last_max_speed: VANILLA_MAX_SPEED,
            last_position: None,
            speedometer_refresh: 0,
            seen: 0,
        }
    }
}

#[derive(Default)]
struct Carts {
    states: HashMap<u32, CartState>,
    ticks: u64,
}

static CARTS: Mutex<Option<Carts>> = Mutex::new(None);

/// Runs `f` on cart `id`'s state. Don't call back into the game from `f`.
pub fn with_cart<R>(id: u32, f: impl FnOnce(&mut CartState) -> R) -> R {
    let mut guard = CARTS.lock().unwrap_or_else(|e| e.into_inner());
    let carts = guard.get_or_insert_with(Carts::default);
    let now = carts.ticks;
    let state = carts.states.entry(id).or_default();
    state.seen = now;
    f(state)
}

/// Counts one cart tick, now and then forgetting carts not ticked for a while (gone or unloaded).
pub fn cart_ticked() {
    let mut guard = CARTS.lock().unwrap_or_else(|e| e.into_inner());
    let carts = guard.get_or_insert_with(Carts::default);
    carts.ticks += 1;
    if carts.ticks % 65_536 == 0 {
        let now = carts.ticks;
        carts.states.retain(|_, s| now - s.seen < 65_536);
    }
}

/// The new physics speedometer's text for a cart that travelled `distance` blocks last tick,
/// when it is time to show it.
pub fn new_speedometer(id: u32, distance: f64) -> Option<String> {
    with_cart(id, |s| {
        if s.speedometer_refresh < SPEEDOMETER_REFRESH_FREQUENCY {
            s.speedometer_refresh += 1;
            return None;
        }
        s.speedometer_refresh = 0;
        let speed = distance * 20.0;
        Some(if speed < 10.0 {
            format!("| {speed:.1} bps |")
        } else {
            format!("| {} bps |", speed.round() as i64)
        })
    })
}

/// The old physics speedometer's text: the nominal speed, and with `true_speed` the
/// distance the cart covered last tick.
pub fn old_speedometer(nominal: f64, true_speed: Option<f64>) -> String {
    match true_speed {
        None => format!("| {nominal:.2} bps |"),
        Some(t) => format!("| {nominal:.2} bps {t:.2}  |"),
    }
}

fn load(host: &dyn ServerHost) {
    let files = host.config_files();
    let path = ConfigPath::new(CONFIG_FILE).expect("a valid file name");
    let text = match files.read(&path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(mod_api::ConfigFileError::NotFound) => {
            if let Err(e) = files.write(&path, default_config::DEFAULT_CONFIG.as_bytes()) {
                eprintln!("[HighspeedRail] could not write config/{CONFIG_FILE}: {e:?}");
            }
            default_config::DEFAULT_CONFIG.to_owned()
        }
        Err(e) => {
            eprintln!("[HighspeedRail] could not read config/{CONFIG_FILE}: {e:?}; minecarts stay vanilla");
            *CONFIG.write().unwrap_or_else(|e| e.into_inner()) = None;
            return;
        }
    };
    let parsed = match config::parse(&text) {
        Ok(c) => {
            eprintln!("[HighspeedRail] Configuration loaded from config/{CONFIG_FILE}");
            if c.force_new_physics {
                eprintln!("[HighspeedRail] Experimental minecart movement is force-enabled.  This may cause unexpected behavior.");
            }
            Some(Arc::new(c))
        }
        Err(e) => {
            eprintln!("[HighspeedRail] config/{CONFIG_FILE}: {e}; minecarts stay vanilla");
            None
        }
    };
    *CONFIG.write().unwrap_or_else(|e| e.into_inner()) = parsed;
}

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// A world is opening: (re)read the config, and start the carts' state afresh.
    fn server_about_to_start(&self, host: &mut dyn ServerHost, _: &mut ServerAboutToStartEvent) {
        *CARTS.lock().unwrap_or_else(|e| e.into_inner()) = None;
        load(host);
    }
}
