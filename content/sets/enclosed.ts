// The change day-enclosed.content.ts and night-enclosed.content.ts make: one viewpoint down a tunnel of the base
// world (terrain seed 1618033988749) whose view, 70 by 40 degrees about its axis, crosses only air of
// light level 0 to walls up to 15.75 m off, as a probe of the lit world found it; and fog from 4 m to
// 24 m, so that walls both before the fog and deep in it are in the shot.
export default {
  'view.json': {
    fog: { start_m: 4, end_m: 24 },
    camera: {
      viewpoints: [
        { name: 'enclosed', eye_m: [-24.25, -31.25, 14.25], target_m: [-40, -31.25, 14], hold_ms: 1500 },
      ],
    },
  },
};
