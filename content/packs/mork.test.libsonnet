// What tests of mechanisms run on (D-4YGMDV6C6WHJW46H): a world and actors of their own, so that
// tuning the base set moves no pinned test, and public CI has content should the base set's content
// packs stay private. It depends on no other content pack.
local ids = import '../packs.libsonnet';
local contentPack = import '../lib/pack.libsonnet';
local test(name) = ids.test + ':' + name;
local block(colour, opaque=true, emission=0, solid=true) =
  { opaque: opaque, emission: emission, solid: solid, colour: colour };
local habitus = {
  walk_speed: 5.0,
  ground_acceleration: 40.0,
  air_acceleration: 8.0,
  gravity: 24.0,
  jump_speed: 8.0,
  terminal_speed: 50.0,
  step_height: 0.6,
  radius: 0.3,
  height: 1.8,
  eye_height: 1.6,
  reach: 5.0,
};

{
  // This content pack's actors are mobs, so no dolls.json entry is permitted.
  'dolls.json': { kinds: {} },
  'blocks.json': contentPack.keyed(ids.test, {
    stone: block([128, 128, 128]),
    dirt: block([120, 90, 60]),
    brick: block([150, 70, 55]),
    glass: block([180, 210, 225], opaque=false),
    lamp: block([255, 240, 200], opaque=false, emission=14),
    // Neither stops light nor an actor.
    mist: block([230, 230, 230], opaque=false, solid=false),
  }),
  'worldgen.json': {
    roles: {
      surface: test('dirt'),
      subsoil: test('dirt'),
      rock: test('stone'),
      slab: test('stone'),
      window: test('glass'),
      lamp: test('lamp'),
      walls: [test('brick'), test('stone')],
    },
    shape: { overhang: 32, cave_skin: 8, subsoil_depth: 3, plot_margin: 8, storey: 8, foundation: 6, door_height: 4 },
  },
  'actors.json': {
    kinds: contentPack.keyed(ids.test, {
      // Numbered before the player's kind, so that nothing takes a player to be kind 0; small and
      // slow, so that nothing takes every actor to have the player's habitus.
      crawler: {
        model: 'skelly.bestiary/bogling',
        habitus: habitus { walk_speed: 2.0, step_height: 0.3, radius: 0.4, height: 0.8, eye_height: 0.6, reach: 1.0 },
      },
      player: { model: 'skelly.bestiary/shambler', habitus: habitus },
    }),
    player: test('player'),
  },
}
