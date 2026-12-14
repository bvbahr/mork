// The server of client-test's (`harness run client-test`) full server: one seat on the test set, so a
// second player is declined while the first plays; the first then ends abruptly, which the short idle
// timeout counts lost soon.
import { change } from '../lib/overlay.ts';
import testShortIdle from './test-short-idle.content.ts';

export default change(testShortIdle, {
  'server.json': { capacity: { players: 1 } },
});
