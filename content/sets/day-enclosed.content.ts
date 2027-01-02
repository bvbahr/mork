// Unlit evidence by day (`harness run sky-day-enclosed`): day.content.ts's noon world seen steeply down over the dark
// floor of `places.tunnel` where sky light is 0 out to about 10 m and fog starts at `4 / 24` of the 15 m view
// distance (the walls and roof are lost from the view; B-QYI6DDNBG4CLUAAI). Level 0 draws black, fog or none;
// night-enclosed.content.ts is the same at midnight.
import { change } from '../lib/overlay.ts';
import day from './day.content.ts';
import enclosed from './enclosed.ts';

export default change(day, enclosed);
