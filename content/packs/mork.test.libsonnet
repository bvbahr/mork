// What tests of mechanisms run on (D-4YGMDV6C6WHJW46H): a world of its own, so that tuning the
// shipped content moves no pinned test, and public CI has content when the product's stays private.
// It depends on no other pack.
local ids = import '../packs.libsonnet';
local pack = import '../lib/pack.libsonnet';
local test(name) = ids.test + ':' + name;
local block(colour, opaque=true, emission=0, solid=true) =
  { opaque: opaque, emission: emission, solid: solid, colour: colour };

{
  'blocks.json': pack.keyed(ids.test, {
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
    shape: { overhang: 32, cave_skin: 8, subsoil_depth: 3, plot_margin: 8, storey: 8, foundation: 6 },
  },
}
