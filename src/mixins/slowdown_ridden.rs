fn slowdown_ridden(value: bool, game: &Game<'_>, pos: [i32; 3]) -> bool {
    crate::game::minecarts::hsr_carts::slowdown_ridden(game, pos, value)
}
