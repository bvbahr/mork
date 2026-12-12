// A mod that turns the crosshair off, as a mod states it: one change to the look. ui-test reads it
// compiled and draws no crosshair from it (client/src/ui_test_main.c's test_crosshair).
import { change } from '../lib/overlay.ts';
import test from './test.content.ts';

export default change(test, {
  'ui.json': { look: { crosshair: { shown: false } } },
});
