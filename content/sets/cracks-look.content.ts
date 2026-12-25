// `harness run cracks-look`: cracks-look.ts by day.
import { change } from '../lib/overlay.ts';
import look from './cracks-look.ts';

export default change(look, { 'time.json': { day: { start_hour: 12 } } });
