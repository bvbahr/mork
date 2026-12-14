// Unlit evidence by day (`harness run sky-day-enclosed`): day.content.ts's noon world seen from inside a tunnel
// that no light reaches, every voxel of the view's air at level 0 of both channels, its walls up to
// 15.75 m off; the fog starts at 4 m, so the far walls lie deep in it. Level 0 draws black, fog or
// none; night-enclosed.content.ts is the same at midnight.
import { change } from '../lib/overlay.ts';
import day from './day.content.ts';
import enclosed from './enclosed.ts';

export default change(day, enclosed);
