local ids = import '../packs.libsonnet';
local natural(name) = ids.naturalWorld + ':' + name;
local building(name) = ids.buildingBlocks + ':' + name;
local manufactured(name) = ids.manufacturedBlocks + ':' + name;
local structures(name) = ids.structures + ':' + name;

{
  worldgen: {
    roles: {
      surface: natural('grass'),
      subsoil: natural('dirt'),
      rock: natural('stone'),
      slab: manufactured('concrete'),
      window: structures('glass'),
      lamp: structures('lamp'),
      walls: [building('brick'), manufactured('concrete')],
    },
    shape: { overhang: 32, cave_skin: 8, subsoil_depth: 3, plot_margin: 8, storey: 8, foundation: 6, door_height: 4 },
  },
}
