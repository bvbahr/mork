// A mod that gives the crosshair another shape and colours, as a mod states it: changes to the look
// alone. ui-test reads it compiled and draws its crosshair from it (client/src/ui_test_main.c's
// test_crosshair).
import { change } from '../lib/overlay.ts';
import test from './test.content.ts';

export default change(test, {
  'ui.json': { look: { crosshair: { glyph: '[+]', aimed: [255, 64, 0], unaimed: [0, 200, 255] } } },
});
