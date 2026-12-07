// The product: the packs it is made of, in load order, as the peer-shared files they compile to.
local ids = import '../packs.libsonnet';
local pack = import '../lib/pack.libsonnet';

local packs = [
  [ids.naturalWorld, import 'mork.natural-world.libsonnet'],
  [ids.manufacturedBlocks, import 'mork.manufactured-blocks.libsonnet'],
  [ids.structures, import 'mork.structures.libsonnet'],
  [ids.deadvoxWorldgen, import 'mork.deadvox.worldgen.libsonnet'],
];

{
  'blocks.json': pack.merged(packs, 'blocks'),
  'worldgen.json': (import 'mork.deadvox.worldgen.libsonnet').worldgen,
}
