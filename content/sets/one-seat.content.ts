// The server of client-test's (`harness run client-test`) full server: one seat, so a second player is declined while the
// first plays; the first then ends abruptly, which the scenario set counts lost soon.
import { change } from '../lib/overlay.ts';
import scenario from './scenario.content.ts';

export default change(scenario, {
  'server.json': { capacity: { players: 1 } },
});
