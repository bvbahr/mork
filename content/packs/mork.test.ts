// What tests of mechanisms run on (D-AMIDXHPWYNKEHYTE): a world and actors of their own, so that
// tuning the base set moves no pinned test, and public CI has content should the base set's content
// packs stay private. It depends on no other content pack.
import { ids } from '../packs.ts';
import type { Block } from '../lib/blocks.ts';
import type { BuildingsContent } from '../lib/buildings.ts';
import { keyed } from '../lib/pack.ts';
import { walkSlope } from '../lib/slope.ts';

const test = (name: string) => `${ids.test}:${name}`;
const block = (
  colour: number[],
  toughness: Block['toughness'],
  { opaque = true, emission = 0, solid = true, shape = 'cube' as Block['shape'] } = {},
): Block => ({
  opaque,
  emission,
  solid,
  shape,
  colour,
  ramp_length: 0,
  slopes_from: 'any',
  toughness,
  finish: null,
});
const tough = (threshold: number, durability: number) => ({ threshold, durability });


const habitus = {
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
  flight: { speed: 8.0, climb_speed: 4.0, acceleration: 20.0 } as {
    speed: number;
    climb_speed: number;
    acceleration: number;
  } | null,
  // No faster than its flight: `highest_speed` sizes the contested-place margins of the tests that
  // place a build beside another player, which a faster part would grow past the reach.
  fly_through: { speed: 8.0, climb_speed: 4.0, acceleration: 20.0 } as {
    speed: number;
    climb_speed: number;
    acceleration: number;
  } | null,
};

// The girth, walk, sight and stuck values of the base set's zombie, for the kinds a course runs with: they differ only
// in which of routes, spacing and hearing they have. They stand as high as the shambler they are drawn as, 0.32 m over
// the base set's zombie, for the courses are laid for a body of four voxels. A memory of five seconds ends a course soon.
const pursuer = {
  habitus: {
    ...habitus,
    walk_speed: 3.0,
    ground_acceleration: 30.0,
    air_acceleration: 4.0,
    jump_speed: 6.0,
    radius: 0.35,
    reach: 1.5,
    flight: null,
    fly_through: null,
  },
  sight: { range_m: 12.0, field_of_view_deg: 120.0 },
  hunt: { give_up_s: 5.0, arrive_m: 0.25, stuck_m: 0.15, stuck_s: 0.5 },
};

const navigation = {
  drop_limit_m: 1.5,
  walk_cost: 10,
  diagonal_cost: 14,
  rise_cost: 6,
  drop_cost: 2,
  squeeze_cells: 2,
};
const spacing = {
  separation_m: 0.5,
  separation_weight: 4.0,
  separation_candidates: 24,
  door_reach_m: 1.0,
  door_again_m: 2.0,
};
const hearing = { range_scale: 1.0 };

export default {
  // This content pack's actors are mobs, so no dolls.json entry is permitted.
  'dolls.json': { kinds: {} as Record<string, unknown> },
  'blocks.json': keyed(ids.test, {
    stone: block([128, 128, 128], tough(20, 240)),
    dirt: block([120, 90, 60], tough(1, 40)),
    brick: block([150, 70, 55], tough(12, 80)),
    wood: block([196, 156, 108], tough(9, 80)),
    glass: block([180, 210, 225], tough(0, 20), { opaque: false }),
    lamp: block([255, 240, 200], tough(0, 10), { opaque: false, emission: 14 }),
    // Neither stops light nor an actor, and nothing damages it.
    mist: block([230, 230, 230], null, { opaque: false, solid: false }),
    // Climbed; the four facings are its own blocks.
    ladder: block([150, 110, 60], tough(1, 40), { opaque: false, solid: false, shape: 'ladder' }),
  }),
  'worldgen.json': {
    roles: {
      surface: test('dirt'),
      subsoil: test('dirt'),
      rock: test('stone'),
      slab: test('stone'),
      ladder: test('ladder'),
      window: test('glass'),
      lamp: test('lamp'),
      walls: [test('brick'), test('stone')],
    },
    shape: {
      overhang: 32,
      cave_skin: 8,
      subsoil_depth: 3,
      plot_margin: 8,
      storey: 8,
      foundation: 6,
      door_height: 4,
      roof_wall_rise: 2,
    },
    // Asked only where a test turns faceted ground on over this set.
    walk_slope_sq: walkSlope(50),
  },
  'actors.json': {
    kinds: keyed(ids.test, {
      // Numbered before the player's kind, so that nothing takes a player to be kind 0; small, slow
      // and flightless, so that nothing takes every actor to have the player's habitus. Its flight and
      // its fly-through are null rather than left out, as the habitus it extends has them.
      crawler: {
        model: 'skelly.bestiary/bogling',
        habitus: {
          ...habitus,
          walk_speed: 2.0,
          step_height: 0.3,
          radius: 0.4,
          height: 0.8,
          eye_height: 0.6,
          reach: 1.0,
          flight: null,
          fly_through: null,
        },
      },
      hunter: {
        model: 'skelly.bestiary/shambler',
        habitus: {
          ...habitus,
          walk_speed: 2.0,
          reach: 1.5,
          flight: null,
          fly_through: null,
        },
        sight: { range_m: 12.0, field_of_view_deg: 360.0 },
        hunt: { give_up_s: 2.0, arrive_m: 0.25, stuck_m: 0.15, stuck_s: 0.5 },
      },
      // The navigator with no hearing, the control of the courses that hear.
      deaf_navigator: { model: 'skelly.bestiary/shambler', ...pursuer, spacing, navigation },
      // The navigator that is not pushed by its pack, the control of the pack's separation. It hears nothing, so
      // that the one navigator that hears stays the scenarios' only one.
      unseparated_navigator: {
        model: 'skelly.bestiary/shambler',
        ...pursuer,
        spacing: { ...spacing, separation_weight: 0 },
        navigation,
      },
      navigator: { model: 'skelly.bestiary/shambler', ...pursuer, spacing, navigation, hearing },
      steerer: { model: 'skelly.bestiary/shambler', ...pursuer, hearing },
      // The steerer's pack, kept apart. It hears nothing, so that the steerer stays the scenarios' only hunter that
      // walks straight.
      spaced_steerer: { model: 'skelly.bestiary/shambler', ...pursuer, spacing },
      // The one kind that climbs, so that the pursuers, which spread the shared habitus, have no part.
      player: {
        model: 'skelly.bestiary/shambler',
        habitus: { ...habitus, climbing: { speed: 1.5, climb_speed: 2.0, acceleration: 20.0, reach: 0.5 } },
        noise: { step_min_speed_m_per_s: 2.0, step_radius_m: 6.0, land_radius_m: 10.0, build_radius_m: 14.0 },
      },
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
      phases: keyed(ids.test, {
        day: {
          at_hour: 12,
          sky_level: 15,
          sky_floor: 0,
          sky_colour: [150, 185, 225],
          light_colour: [255, 255, 255],
        },
        night: {
          at_hour: 0,
          sky_level: 2,
          sky_floor: 0,
          sky_colour: [0, 0, 0],
          light_colour: [200, 220, 255],
        },
      }),
    },
  },
  // Items of its own: the one wielded numbered after another, so that nothing takes it to be item 1, and
  // one with no light; a kit holding two point lights of different levels, so that a change of hand shows in the
  // light, and a beam, with its last slot empty.
  'items.json': {
    kinds: keyed(ids.test, {
      candle: { light: { shape: 'point', level: 5, colour: [255, 200, 120] } },
      flashlight: { light: { shape: { cone: { half_angle_degrees: 30, range_m: 20 } }, level: 15, colour: [255, 241, 216] } },
      glowstick: { light: { shape: 'point', level: 8, colour: [98, 255, 129] } },
      rope: { light: null },
    }),
    kit_slots: 4,
    spawn_kit: [test('glowstick'), test('candle'), test('flashlight')],
  },
  'buildings.json': {
    capacities: {
      plans: 16,
      storeys: 64,
      layouts: 32,
      looks: 32,
      letters_per_plan: 48,
      max_footprint: 32,
      max_storeys: 8,
      max_doors: 32,
      max_variants_per_plan: 256,
      max_placed_buildings: 4096,
    },
    plans: keyed(ids.test, {
      hut: {
        width: 8,
        depth: 8,
        storey_height: 6,
        allow_mirror: true,
        front: 'pz',
        slab: { depth: 1, role: 'slab' },
        foundation: { max_depth: 8, role: 'foundation' },
        stretches: {},
        letters: {
          '#': { column: { bands: [{ from: 0, to: 6, role: 'outer' }] } },
          '.': { column: { bands: [] } },
          'w': {
            column: {
              bands: [
                { from: 0, to: 2, role: 'sill' },
                { from: 2, to: 4, role: 'window' },
                { from: 4, to: 6, role: 'outer' },
              ],
            },
          },
          'D': {
            door: {
              height: 4,
              open_toward: 'nz',
              hinge_toward: 'px',
              role: 'door',
              above: [{ from: 4, to: 6, role: 'outer' }],
            },
          },
        },
        storeys: {
          ground: {
            rows: [
              '########',
              '#......#',
              '#......w',
              '#......w',
              '#......#',
              '#......#',
              '#......#',
              '##DD####',
            ],
          },
        },
        layouts: {
          single: {
            weight: 1,
            storeys: ['ground'],
            roof: {
              pitched: {
                ridge_along: 'x',
                rise: 1,
                run: 1,
                overhang: 1,
                roof_role: 'roof',
                gable_role: 'gable',
                eave_role: 'outer',
                accessible: false,
                loft_windows: {},
              },
            },
          },
        },
        looks: {
          timber: {
            weight: 1,
            blocks: {
              outer: test('wood'),
              sill: test('wood'),
              slab: test('stone'),
              foundation: test('stone'),
              roof: test('wood'),
              gable: test('wood'),
              window: test('glass'),
              door: test('wood'),
            },
          },
        },
      },
    }),
  } satisfies BuildingsContent,
};
