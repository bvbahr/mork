// A mod that gives the crosshair another shape and colours, as a mod states it: changes to the look
// alone. ui-test reads it compiled and draws its crosshair from it (client/src/ui_test_main.c's
// test_crosshair).
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'test.jsonnet', {
  'ui.json': { look: { crosshair: { glyph: '[+]', aimed: [255, 64, 0], unaimed: [0, 200, 255] } } },
})
