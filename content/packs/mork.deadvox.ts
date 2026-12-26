// The base set's content packs, in load order, as the content files they compile to.
import { ids } from '../packs.ts';
import { keyed, merged } from '../lib/pack.ts';
import buildings from './mork.deadvox.buildings.ts';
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
  'buildings.json': buildings,
};
