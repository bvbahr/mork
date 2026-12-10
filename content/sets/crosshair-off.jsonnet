// A mod that turns the crosshair off, as a mod states it: one change to the look. ui-test reads it
// compiled and draws no crosshair from it (client/src/ui_test_main.c's test_crosshair).
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'test.jsonnet', {
  'ui.json': { look: { crosshair: { shown: false } } },
})
