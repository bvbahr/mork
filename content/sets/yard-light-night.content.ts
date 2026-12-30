// The yard at midnight, under the never-darker check (`harness run yard-light-night`).
import { change } from '../lib/overlay.ts';
import yard from './yard.ts';

export default change(yard, { 'time.json': { day: { start_hour: 0 } } });
