// The base set's content packs, in load order, as the content files they compile to.
import { ids } from '../packs.ts';
import type { BuildingsContent } from '../lib/buildings.ts';
import { keyed, merged } from '../lib/pack.ts';
import siteGeneration from './mork.deadvox.site-generation.ts';
import dayCycle from './mork.day-cycle.ts';
import naturalWorld from './mork.natural-world.ts';
import buildingBlocks from './mork.building-blocks.ts';
import manufacturedBlocks from './mork.manufactured-blocks.ts';
import structures from './mork.structures.ts';
import body from './mork.body.ts';
import bestiary from './mork.bestiary.ts';
import chemicalLights from './mork.chemical-lights.ts';
import lightSources from './mork.light-sources.ts';

const contentPacks = [
  [ids.naturalWorld, naturalWorld],
  [ids.buildingBlocks, buildingBlocks],
  [ids.manufacturedBlocks, manufacturedBlocks],
  [ids.structures, structures],
  [ids.deadvoxSiteGeneration, siteGeneration],
  [ids.body, body],
  [ids.bestiary, bestiary],
  [ids.chemicalLights, chemicalLights],
  [ids.lightSources, lightSources],
] as const;

export default {
  'dolls.json': { kinds: merged(contentPacks, 'dolls') },
  'blocks.json': merged(contentPacks, 'blocks'),
  'worldgen.json': siteGeneration.worldgen,
  'actors.json': {
    kinds: merged(contentPacks, 'actors'),
    player: `${ids.body}:player`,
    seen_from_level: 4,
    seen_range_at_threshold: 0.4,
  },
  'time.json': {
    // Game seconds a wall second (D-ACRGUUGY43XFEXGW): a game day in three real hours, a value of the game.
    game_time_factor: 8,
    day: { ...dayCycle.day, phases: keyed(ids.dayCycle, dayCycle.day.phases) },
  },
  'items.json': {
    kinds: merged(contentPacks, 'items'),
    // The game's choices: how many slots a kit has, and what a new character carries and wields.
    kit_slots: 4,
    spawn_kit: [`${ids.chemicalLights}:glowstick`, `${ids.lightSources}:flashlight`],
  },
  // Minimal valid building set until Commit 4 lands the five mork.deadvox plans.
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
    plans: {
      'mork.deadvox:hut': {
        width: 8,
        depth: 8,
        storey_height: 6,
        allow_mirror: true,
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
              outer: `${ids.buildingBlocks}:wood`,
              sill: `${ids.buildingBlocks}:wood`,
              slab: `${ids.naturalWorld}:stone`,
              foundation: `${ids.naturalWorld}:stone`,
              roof: `${ids.buildingBlocks}:wood`,
              gable: `${ids.buildingBlocks}:wood`,
              window: `${ids.structures}:glass`,
              door: `${ids.buildingBlocks}:wood`,
            },
          },
        },
      },
    },
  } satisfies BuildingsContent,
};
