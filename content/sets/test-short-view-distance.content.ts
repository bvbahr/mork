// A short view distance on the test set, for the client's session scenarios (`harness run client-test`),
// which are about how a session starts and ends and must not wait for the full view distance to fill.
import { change } from '../lib/overlay.ts';
import test from './test.content.ts';
import { narrowedView } from '../lib/view_distance.ts';

const view = narrowedView(test['client.json'].world.view_distance, { horizontal_m: 16, vertical_m: 16 });

export default change(test, { 'client.json': { world: { view_distance: view } } });
