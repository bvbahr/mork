// The server of client-test's (`harness run client-test`) abrupt ends: a session that ends abruptly
// is counted lost sooner on the test set, so the scenario does not wait the full idle timeout for it.
import { change } from '../lib/overlay.ts';
import test from './test.content.ts';

export default change(test, {
  'server.json': { idle_timeout_ms: 2000 },
});
