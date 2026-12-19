import { ids } from '../packs.ts';

const natural = (name: string) => `${ids.naturalWorld}:${name}`;
const building = (name: string) => `${ids.buildingBlocks}:${name}`;
const manufactured = (name: string) => `${ids.manufacturedBlocks}:${name}`;
const structures = (name: string) => `${ids.structures}:${name}`;

export default {
  worldgen: {
    roles: {
      surface: natural('grass'),
      subsoil: natural('dirt'),
      rock: natural('stone'),
      slab: manufactured('concrete'),
      ladder: structures('ladder'),
      window: structures('glass'),
      lamp: structures('lamp'),
      walls: [building('brick'), manufactured('concrete')],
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
  },
};
