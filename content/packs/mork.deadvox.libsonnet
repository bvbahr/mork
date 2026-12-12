// The base set's content packs, in load order, as the content files they compile to.
local ids = import '../packs.libsonnet';
local contentPack = import '../lib/pack.libsonnet';

local siteGeneration = import 'mork.deadvox.site-generation.libsonnet';
local dayCycle = import 'mork.day-cycle.libsonnet';
local contentPacks = [
  [ids.naturalWorld, import 'mork.natural-world.libsonnet'],
  [ids.buildingBlocks, import 'mork.building-blocks.libsonnet'],
  [ids.manufacturedBlocks, import 'mork.manufactured-blocks.libsonnet'],
  [ids.structures, import 'mork.structures.libsonnet'],
  [ids.deadvoxSiteGeneration, siteGeneration],
  [ids.body, import 'mork.body.libsonnet'],
  [ids.bestiary, import 'mork.bestiary.libsonnet'],
  [ids.chemicalLights, import 'mork.chemical-lights.libsonnet'],
  [ids.lightSources, import 'mork.light-sources.libsonnet'],
];

{
  'dolls.json': { kinds: contentPack.merged(contentPacks, 'dolls') },
  'blocks.json': contentPack.merged(contentPacks, 'blocks'),
  'worldgen.json': siteGeneration.worldgen,
  'actors.json': {
    kinds: contentPack.merged(contentPacks, 'actors'),
    player: ids.body + ':player',
    seen_from_level: 4,
    seen_range_at_threshold: 0.4,
  },
  'time.json': {
    // Game seconds a wall second (D-ACRGUUGY43XFEXGW): a game day in three real hours, a value of the game.
    game_time_factor: 8,
    day: dayCycle.day { phases: contentPack.keyed(ids.dayCycle, dayCycle.day.phases) },
  },
  'items.json': {
    kinds: contentPack.merged(contentPacks, 'items'),
    // The game's choices: how many slots a kit has, and what a new character carries and wields.
    kit_slots: 5,
    spawn_kit: [ids.chemicalLights + ':glowstick', ids.lightSources + ':flashlight'],
  },
}
