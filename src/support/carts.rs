// Compiled inside the game's `minecarts` module (`[[native.module]]` "carts"): `super` is that
// module, so the game's private cart and world items are in reach. The mixin helpers call these.
use super::{Game, Minecart, Shape};
use horizon_core::geometry::Vec3;
use std::sync::Arc;

/// The id of the block under `pos` (`getPerBlockConfig` reads `blockPos.below()`).
fn block_below(game: &Game<'_>, pos: [i32; 3]) -> Arc<str> {
    let state = game.world.block(pos[0], pos[1] - 1, pos[2]);
    game.res.facts().get(state).name.clone()
}

/// The settings for the rail at `pos`, by the block it is built on; None leaves vanilla's values.
fn with_block<R>(
    game: &Game<'_>,
    pos: [i32; 3],
    f: impl FnOnce(&highspeed::PerBlock) -> R,
) -> Option<R> {
    let config = highspeed::config()?;
    let block = block_below(game, pos);
    config.per_block(&block).map(f)
}

// ---------------------------------------------------------------------------------------------
// New physics (`NewMinecartBehavior`)

/// `getMaxSpeed`, in blocks per tick.
pub fn new_max_speed(game: &Game<'_>, c: &Minecart, vanilla: f64) -> f64 {
    let pos = game.rail_block(c.position);
    with_block(game, pos, |b| {
        f64::from(b.max_speed.unwrap_or(20)) * if c.in_water { 0.5 } else { 1.0 } / 20.0
    })
    .unwrap_or(vanilla)
}

/// The `ridden` natural_slowdown gets: false on a configured block, so it takes the factor
/// `slowdown_factor` gives instead of its own 0.997.
pub fn slowdown_ridden(game: &Game<'_>, pos: [i32; 3], ridden: bool) -> bool {
    with_block(game, pos, |_| false).unwrap_or(ridden)
}

/// `getSlowdownFactor` on a configured block, for the cart on the rail at `pos`.
pub fn slowdown_factor(game: &Game<'_>, pos: [i32; 3], ridden: bool, vanilla: f64) -> f64 {
    with_block(game, pos, |b| {
        if ridden {
            b.slowdown_factor_occupied.unwrap_or(0.997)
        } else {
            b.slowdown_factor_empty.unwrap_or(0.975)
        }
    })
    .unwrap_or(vanilla)
}

/// Which of `calculateBoostTrackSpeed`'s and `calculateHaltTrackSpeed`'s constants.
#[derive(Clone, Copy)]
pub enum TrackConstant {
    BoostSlowThreshold,
    BoostFactor,
    BoostSlowFactor,
    HaltThreshold,
    HaltFactor,
}

/// A boost or halt constant for the powered rail at `pos`.
pub fn track_constant(game: &Game<'_>, pos: [i32; 3], which: TrackConstant, vanilla: f64) -> f64 {
    with_block(game, pos, |b| {
        match which {
            TrackConstant::BoostSlowThreshold => b.boost_slow_threshold,
            TrackConstant::BoostFactor => b.boost_factor,
            TrackConstant::BoostSlowFactor => b.boost_slow_factor,
            TrackConstant::HaltThreshold => b.halt_threshold,
            TrackConstant::HaltFactor => b.halt_factor,
        }
        .unwrap_or(vanilla)
    })
    .unwrap_or(vanilla)
}

// ---------------------------------------------------------------------------------------------
// Old physics (`OldMinecartBehavior`)

fn sign(v: f64) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

/// `OldMinecartBehaviorMixin.getModifiedMaxSpeed`: the top speed for the block the cart is in,
/// worked out again only when it enters another block. Vanilla's ahead of a curve or off rails,
/// so the cart doesn't derail.
pub fn old_max_speed(game: &Game<'_>, c: &Minecart) -> f64 {
    let current = [
        c.position.x.floor() as i32,
        c.position.y.floor() as i32,
        c.position.z.floor() as i32,
    ];
    if let Some(speed) =
        highspeed::with_cart(c.id, |s| (s.last_pos == Some(current)).then_some(s.current_max_speed))
    {
        return speed;
    }
    // Look at the *next* block the cart is going to hit.
    let next = [
        current[0] + sign(c.velocity.x),
        current[1],
        current[2] + sign(c.velocity.z),
    ];
    let speed = match game.rail(Some(c.id), next[0], next[1], next[2]) {
        Some(rail)
            if matches!(
                rail.shape,
                Shape::NorthEast | Shape::NorthWest | Shape::SouthEast | Shape::SouthWest
            ) =>
        {
            highspeed::VANILLA_MAX_SPEED
        }
        Some(_) => with_block(game, current, |b| b.old_max_speed)
            .flatten()
            .map_or(highspeed::VANILLA_MAX_SPEED, |bps| f64::from(bps) / 20.0),
        None => highspeed::VANILLA_MAX_SPEED,
    };
    highspeed::with_cart(c.id, |s| {
        s.last_pos = Some(current);
        s.current_max_speed = speed;
    });
    speed
}

/// `OldMinecartBehavior.getMaxSpeed`.
pub fn old_behaviour_max_speed(game: &Game<'_>, c: &Minecart, vanilla: f64) -> f64 {
    if highspeed::config().is_none() {
        return vanilla;
    }
    let speed = old_max_speed(game, c);
    if speed != highspeed::VANILLA_MAX_SPEED {
        speed
    } else {
        vanilla
    }
}

/// The `2.0` in `moveAlongTrack`'s `Math.min(2.0, horizontal speed)`.
pub fn old_speed_clamp(game: &Game<'_>, c: &Minecart, vanilla: f64) -> f64 {
    if highspeed::config().is_none() {
        return vanilla;
    }
    let speed = old_max_speed(game, c);
    if speed == highspeed::VANILLA_MAX_SPEED {
        vanilla
    } else {
        speed * highspeed::SQRT_TWO
    }
}

// ---------------------------------------------------------------------------------------------
// Each tick

/// The start of `AbstractMinecart.tick`: the speedometer, then (old physics) `clampVelocity`.
pub fn tick_head(game: &mut Game<'_>, c: &mut Minecart) {
    let Some(config) = highspeed::config() else {
        return;
    };
    highspeed::cart_ticked();
    let here = [c.position.x, c.position.y, c.position.z];
    let travelled = highspeed::with_cart(c.id, |s| {
        let from = s.last_position.replace(here)?;
        Some(Vec3::new(here[0] - from[0], 0.0, here[2] - from[2]).length())
    })
    .unwrap_or(0.0);
    let new_physics = game.minecart_improvements();
    let ridden_here = game.riding == Some(c.id);

    if new_physics {
        if config.speedometer && ridden_here {
            if let Some(text) = highspeed::new_speedometer(c.id, travelled) {
                game.send_overlay_message(horizon_client::text::Text::literal(text));
            }
        }
        return;
    }

    let max = old_max_speed(game, c);
    if config.speedometer && ridden_here {
        let v = c.velocity;
        let nominal = Vec3::new(v.x.clamp(-max, max), 0.0, v.z.clamp(-max, max))
            .horizontal_distance()
            * 20.0;
        let true_speed = config.true_speedometer.then_some(travelled * 20.0);
        game.send_overlay_message(horizon_client::text::Text::literal(
            highspeed::old_speedometer(nominal, true_speed),
        ));
    }
    // clampVelocity: entering a slower block takes the cart down to its speed at once.
    let last = highspeed::with_cart(c.id, |s| s.last_max_speed);
    if max != last {
        let smaller = max.min(last);
        let v = c.velocity;
        c.velocity = Vec3::new(v.x.clamp(-smaller, smaller), 0.0, v.z.clamp(-smaller, smaller));
    }
    highspeed::with_cart(c.id, |s| s.last_max_speed = s.current_max_speed);
}
