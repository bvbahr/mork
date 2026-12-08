// The product: the packs it is made of, in load order, as the content files they compile to.
local ids = import '../packs.libsonnet';
local pack = import '../lib/pack.libsonnet';

local siteGeneration = import 'mork.deadvox.site-generation.libsonnet';
local packs = [
  [ids.naturalWorld, import 'mork.natural-world.libsonnet'],
  [ids.buildingBlocks, import 'mork.building-blocks.libsonnet'],
  [ids.manufacturedBlocks, import 'mork.manufactured-blocks.libsonnet'],
  [ids.structures, import 'mork.structures.libsonnet'],
  [ids.deadvoxSiteGeneration, siteGeneration],
  [ids.body, import 'mork.body.libsonnet'],
  [ids.bestiary, import 'mork.bestiary.libsonnet'],
];

{
  'figures.json': { kinds: pack.merged(packs, 'figures') },
  'blocks.json': pack.merged(packs, 'blocks'),
  'worldgen.json': siteGeneration.worldgen,
  'actors.json': {
    kinds: pack.merged(packs, 'actors'),
    player: ids.body + ':player',
  },
}
