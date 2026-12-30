// The yard of trial-slate-house.content.ts's loft house, seen from a player's eyes, with the ground along its walls in
// every picture (`harness run yard-light` by day, `yard-light-night` by night).
import { change } from '../lib/overlay.ts';
import house from './trial-slate-house.content.ts';

// The house's west and south walls, the corner between them, the yard's height and a player's eyes over it, in metres.
const WEST_M = -405;
const SOUTH_M = 276;
const YARD_M = 6.4;
const EYE_M = YARD_M + 1.6;

export default change(house, {
  'client.json': {
    visit: { centre: [WEST_M, YARD_M, SOUTH_M].map((metres) => Math.floor(metres / 8)) },
    world: { actors: 0 },
    window: { width: 1280, height: 720 },
  },
  'server.json': { players: { spawn_x: 2 * WEST_M - 40, spawn_z: 2 * SOUTH_M } },
  'view.json': {
    render: { width: 1280, height: 720 },
    camera: {
      travel_ms: 500,
      viewpoints: [
        { name: 'along', eye_m: [WEST_M - 1.5, EYE_M, SOUTH_M + 1], target_m: [WEST_M, YARD_M, SOUTH_M - 1.5], hold_ms: 1000 },
        { name: 'corner', eye_m: [WEST_M - 3, EYE_M, SOUTH_M + 3], target_m: [WEST_M + 1, YARD_M, SOUTH_M - 1], hold_ms: 500 },
        { name: 'foot', eye_m: [WEST_M - 2, EYE_M, SOUTH_M - 6], target_m: [WEST_M, YARD_M, SOUTH_M - 7], hold_ms: 500 },
      ],
    },
  },
});
