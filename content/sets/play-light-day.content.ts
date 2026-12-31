// The place of play-light.content.ts from noon on: three quarters of an hour of daylight at the game's own 8x, then its
// evening and its night.
import { change } from '../lib/overlay.ts';
import night from './play-light.content.ts';

export default change(night, { 'time.json': { day: { start_hour: 12 } } });
