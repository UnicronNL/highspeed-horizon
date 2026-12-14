# High-Speed Rail for Horizon

A port of [pcal43's High-Speed Rail](https://github.com/pcal43/highspeed-rail) (MIT) to
[Horizon](https://github.com/horizon-rust/horizon), as a native mod.

Everything the Java mod does is here:

- per-block minecart top speed, for both the old and the new (`minecart_improvements`) physics;
  above the gamerule's limit of 1000 if you want
- per-block acceleration (powered-rail boost), braking (unpowered powered rail) and slowdown
  factors (new physics)
- no derailing on curves with the old physics: carts drop to vanilla speed before a curve
- force-enable the new physics in any world
- speedometer in the action bar while riding
- ice boat nerf (boats on ice move as on land)

## Config

`config/highspeed-rail.json5` in the game folder, the same file and format as the Java mod's, so
an existing one carries over. It is written with the Java mod's defaults the first time a world
opens (rails on gravel: 40 bps old physics, 200 bps new physics), and read again each time a
world opens.

## Building

```sh
horizon-launcher native-build . --instance <instance> --trust-native-code
```

The mod is pinned to one Horizon build (`[native] horizon` in `horizon-mod.toml`), because it
changes the game's own minecart and boat functions with `[[native.mixin]]` rows. To move to a
newer Horizon, run `cargo horizon-mod update`, rebuild, and reread the target functions in
`crates/horizon-client/src/game/entities/minecarts.rs` and `boats/mod.rs`: the
`MODIFY_CONSTANT` rows pick constants by position (`require`/`ordinal`), and a change elsewhere in
a target's body is not reported.

## Layout

- `horizon-mod.toml`: the mixin rows, each naming the Java method it stands for
- `src/lib.rs`: config loading and per-cart state
- `src/config.rs`, `src/json5.rs`: the config file
- `src/support/carts.rs`: game-side logic, compiled inside the game's `minecarts` module
- `src/mixins/`: one small helper per mixin row

## Differences from the Java mod

- The speedometer works where the game itself runs the carts: single player, and the host of a
  LAN world. It measures the distance the cart covered each tick, so it reads the true speed in
  both physics models.
- The config is loaded when a world opens, not at game start.
- Playing on a remote server changes nothing; carts follow the server. On a Java server, install
  the Java mod there instead. Horizon clients get the fast carts from it.
