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
  flight: { speed: 8.0, climb_speed: 4.0, acceleration: 20.0 },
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
      // Numbered before the player's kind, so that nothing takes a player to be kind 0; small, slow
      // and flightless, so that nothing takes every actor to have the player's habitus. Its flight is
      // null rather than left out, as the habitus it extends has one.
      crawler: {
        model: 'skelly.bestiary/bogling',
        habitus: habitus {
          walk_speed: 2.0,
          step_height: 0.3,
          radius: 0.4,
          height: 0.8,
          eye_height: 0.6,
          reach: 1.0,
          flight: null,
        },
      },
      hunter: {
        model: 'skelly.bestiary/shambler',
        habitus: habitus {
          walk_speed: 2.0,
          reach: 1.5,
          flight: null,
        },
        sight: { range_m: 12.0, field_of_view_deg: 360.0 },
        hunt: { give_up_s: 2.0 },
      },
      player: { model: 'skelly.bestiary/shambler', habitus: habitus },
    }),
    player: test('player'),
    seen_from_level: 4,
    seen_range_at_threshold: 0.4,
  },
  // A day of its own, at one game second a wall second, so a test sees the sky hold still unless it
  // speeds time up; a night lower than the base set's moon, so nothing takes the night to be its level.
  'time.json': {
    game_time_factor: 1,
    day: {
      start_hour: 12,
      phases: contentPack.keyed(ids.test, {
        day: { at_hour: 12, sky_level: 15, sky_floor: 0, sky_colour: [150, 185, 225], light_colour: [255, 255, 255] },
        night: { at_hour: 0, sky_level: 2, sky_floor: 0, sky_colour: [0, 0, 0], light_colour: [200, 220, 255] },
      }),
    },
  },
  // Items of its own: the one wielded numbered after another, so that nothing takes it to be item 1, and
  // one with no light; a kit holding two point lights of different levels, so that a change of hand shows in the
  // light, and a beam, with its last slot empty.
  'items.json': {
    kinds: contentPack.keyed(ids.test, {
      candle: { light: { shape: 'point', level: 5, colour: [255, 200, 120] } },
      flashlight: { light: { shape: { cone: { half_angle_degrees: 30, range_m: 20 } }, level: 15, colour: [255, 241, 216] } },
      glowstick: { light: { shape: 'point', level: 8, colour: [98, 255, 129] } },
      rope: { light: null },
    }),
    kit_slots: 4,
    spawn_kit: [test('glowstick'), test('candle'), test('flashlight')],
  },
}
