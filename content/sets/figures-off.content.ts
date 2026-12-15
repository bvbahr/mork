// The base set with the debug text's state lines alone in a scripted run, the figures off, whatever
// the base set's level: the other side of figures-shown's rounds (`harness run frame 600 figures-off`).
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

export default change(base, {
  'client.json': { debug_text: { scripted_start: 'state' } },
});
