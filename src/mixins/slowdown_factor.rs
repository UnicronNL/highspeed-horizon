fn slowdown_factor(value: f64, game: &Game<'_>, pos: [i32; 3], ridden: bool) -> f64 {
    crate::game::minecarts::hsr_carts::slowdown_factor(game, pos, ridden, value)
}
