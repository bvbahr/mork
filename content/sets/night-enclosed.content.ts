// Unlit evidence by night (`harness run sky-night-enclosed`): day-enclosed.content.ts's tunnel in night.content.ts's
// midnight world.
import { change } from '../lib/overlay.ts';
import night from './night.content.ts';
import enclosed from './enclosed.ts';

export default change(night, enclosed);
