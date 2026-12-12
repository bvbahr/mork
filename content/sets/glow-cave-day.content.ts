// Carried light in a cave by day (scripts/glow.sh glow-cave-day), the evidence for how fog fades a lit place no
// sky light reaches (D-UHPLHWSKSBGO7K5L): glow-cave.content.ts's carrier walked into its tunnel in a world started at
// noon, with fog from 2 m to 14 m, so that the walls its glowstick lights, a few metres round it, lie in the fog.
// Its last stretch, where fog turns to the sky's colour whatever the sky light, is pinned to the fog's last 5 %
// (13.4 m on): the base set's half would start it at 8 m, short of the lit walls, and haze them to the sky, so the
// set would no longer show the darkening it is evidence for.
// The first viewpoint looks down the tunnel from its mouth by the pit, 9 m short of the carrier, and holds until
// the carrier has stopped (L-FH5GKM55Y3M6E3HQ); 'behind' is glow-cave's; 'open' looks across the open basin
// short of the pit along -z, ground under the open sky in the same fog. In voxels, as the base set's terrain seed
// and worldgen lay them: the tunnel runs along x -311 to -309 from z 364 to 391, the pit is open to the sky over z
// 356 to 369, and the basin's floor lies near y -40 over x -326 to -310, z 316 to 340.
import { change } from '../lib/overlay.ts';
import glowCave from './glow-cave.content.ts';

export default change(glowCave, {
  'time.json': { day: { start_hour: 12 } },
  'view.json': {
    fog: { start_m: 2, end_m: 14, to_sky: 0.05 },
    camera: {
      viewpoints: [
        { name: 'tunnel', eye_m: [-155.25, -16.8, 182.0], target_m: [-155.25, -17.0, 190.7], hold_ms: 8000 },
        { name: 'behind', eye_m: [-155.25, -16.5, 187.75], target_m: [-155.25, -17.0, 190.7], hold_ms: 1000 },
        { name: 'open', eye_m: [-150.0, -9.0, 158.0], target_m: [-160.0, -19.5, 164.0], hold_ms: 1000 },
      ],
    },
  },
});
