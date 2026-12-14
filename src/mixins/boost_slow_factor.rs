fn boost_slow_factor(value: f64, game: &Game<'_>, pos: [i32; 3]) -> f64 {
    crate::game::minecarts::hsr_carts::track_constant(game, pos, crate::game::minecarts::hsr_carts::TrackConstant::BoostSlowFactor, value)
}
