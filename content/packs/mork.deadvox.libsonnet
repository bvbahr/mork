// The base set's content packs, in load order, as the content files they compile to.
local ids = import '../packs.libsonnet';
local contentPack = import '../lib/pack.libsonnet';

local siteGeneration = import 'mork.deadvox.site-generation.libsonnet';
local contentPacks = [
  [ids.naturalWorld, import 'mork.natural-world.libsonnet'],
  [ids.buildingBlocks, import 'mork.building-blocks.libsonnet'],
  [ids.manufacturedBlocks, import 'mork.manufactured-blocks.libsonnet'],
  [ids.structures, import 'mork.structures.libsonnet'],
  [ids.deadvoxSiteGeneration, siteGeneration],
  [ids.body, import 'mork.body.libsonnet'],
  [ids.bestiary, import 'mork.bestiary.libsonnet'],
];

{
  'figures.json': { kinds: contentPack.merged(contentPacks, 'figures') },
  'blocks.json': contentPack.merged(contentPacks, 'blocks'),
  'worldgen.json': siteGeneration.worldgen,
  'actors.json': {
    kinds: contentPack.merged(contentPacks, 'actors'),
    player: ids.body + ':player',
  },
}
