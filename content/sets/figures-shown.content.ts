// The base set with the debug text's figures shown in a scripted run, as play shows them: one side of
// the frame run's rounds that judge what showing them costs (`harness run frame 600 figures-shown`),
// figures-off the other.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

export default change(base, {
  'client.json': { debug_text: { scripted_start: 'state-and-figures' } },
});
