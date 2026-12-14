// The server of client-test's (`harness run client-test`) abrupt ends: a session that ends abruptly is counted lost sooner,
// so the scenario does not wait the base set's while for it.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

export default change(base, {
  'server.json': { idle_timeout_ms: 2000 },
});
