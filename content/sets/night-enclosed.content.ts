// Unlit evidence by night (`harness run sky-night-enclosed`): day-enclosed.content.ts's tunnel floor in
// night.content.ts's midnight world (the tunnel's walls and roof are lost from the view; B-QYI6DDNBG4CLUAAI).
import { change } from '../lib/overlay.ts';
import night from './night.content.ts';
import enclosed from './enclosed.ts';

export default change(night, enclosed);
