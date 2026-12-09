// A short view distance, for the runs that must not wait for the base set's to fill: the window
// smoke and play runs (window-smoke.sh, window-play.sh), whose software renderer draws a few frames
// a second, and the client's session scenarios (client-test.sh), which are about how a session
// starts and ends.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'base.jsonnet', {
  'client.json': { world: { view_distance: { horizontal_m: 16, vertical_m: 16 } } },
})
