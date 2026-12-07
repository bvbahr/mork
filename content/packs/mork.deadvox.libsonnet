// The product: the packs it is made of, in load order, as the peer-shared files they compile to.
local ids = import '../packs.libsonnet';
local pack = import '../lib/pack.libsonnet';

local body = import 'mork.body.libsonnet';
local packs = [
  [ids.naturalWorld, import 'mork.natural-world.libsonnet'],
  [ids.buildingBlocks, import 'mork.building-blocks.libsonnet'],
  [ids.manufacturedBlocks, import 'mork.manufactured-blocks.libsonnet'],
  [ids.structures, import 'mork.structures.libsonnet'],
  [ids.deadvoxSiteGeneration, import 'mork.deadvox.site-generation.libsonnet'],
  [ids.body, body],
  [ids.bestiary, import 'mork.bestiary.libsonnet'],
];

{
  'blocks.json': pack.merged(packs, 'blocks'),
  'worldgen.json': (import 'mork.deadvox.site-generation.libsonnet').worldgen,
  'actors.json': {
    // The skelly-assets pack the kinds' models are unpacked from.
    pack: 'skelly.bestiary',
    kinds: pack.merged(packs, 'actors'),
    player: ids.body + ':player',
  },
  'movement.json': body.movement,
}
