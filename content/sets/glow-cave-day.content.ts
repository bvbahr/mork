// Carried light in a cave by day (`harness run glow-cave-day`), the evidence for how fog fades a lit place no
// sky light reaches (D-UHPLHWSKSBGO7K5L): glow-cave.content.ts's carrier walked into its tunnel in a world started at
// noon, with a view distance of 14 m and fog from 2 m of it, so that the walls its glowstick lights, a few metres round it, lie in the fog's
// last stretch (the base set's fog.to_sky) and still stay dark to the fog's end.
// The first viewpoint looks down the tunnel from its mouth by the pit, 9 m short of the carrier, and holds until
// the carrier has stopped (L-FH5GKM55Y3M6E3HQ); 'behind' is glow-cave's; 'open' looks across the open basin
// short of the pit along -z, ground under the open sky in the same fog. In voxels, as the base set's terrain seed
// and worldgen lay them: the tunnel runs along x -311 to -309 from z 364 to 391, the pit is open to the sky over z
// 356 to 369, and the basin's floor lies near y -40 over x -326 to -310, z 316 to 340.
import { change } from '../lib/overlay.ts';
import { fogFrom, narrowedView } from '../lib/view_distance.ts';
import glowCave from './glow-cave.content.ts';

const view = narrowedView(glowCave['client.json'].world.view_distance, { horizontal_m: 14, vertical_m: 14 });

export default change(glowCave, {
  'time.json': { day: { start_hour: 12 } },
  'client.json': { world: { view_distance: { ...view, ...fogFrom(2 / 14) } } },
  'view.json': {
    camera: {
      viewpoints: [
        { name: 'tunnel', eye_m: [-155.25, -16.8, 182.0], target_m: [-155.25, -17.0, 190.7], hold_ms: 8000 },
        { name: 'behind', eye_m: [-155.25, -16.5, 187.75], target_m: [-155.25, -17.0, 190.7], hold_ms: 1000 },
        { name: 'open', eye_m: [-150.0, -9.0, 158.0], target_m: [-160.0, -19.5, 164.0], hold_ms: 1000 },
      ],
    },
  },
});
