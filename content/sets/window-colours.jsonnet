// A mod that gives every part of a UI window a colour of its own, none the base's, as a mod states
// it: changes to the look alone. ui-test reads it compiled, makes it the windows' style and finds
// each colour in its place, the resize edge's where a window's edge is hovered and dragged
// (client/src/ui_test_main.c's test_window_colours).
local overlay = import '../lib/overlay.libsonnet';
local parts = [
  'text',
  'border',
  'separator',
  'title_bar',
  'title_bar_focused',
  'button',
  'button_hovered',
  'button_pressed',
  'resize_grip',
  'resize_grip_hovered',
  'resize_grip_pressed',
  'resize_edge_hovered',
  'resize_edge_pressed',
  'scrollbar',
  'scrollbar_grab',
  'scrollbar_grab_hovered',
  'scrollbar_grab_pressed',
  'toggle',
  'toggle_hovered',
  'toggle_pressed',
  'toggle_mark',
  'keyboard_cursor',
];

overlay.change(import 'test.jsonnet', {
  'ui.json': {
    look: {
      window_colours: {
        [parts[i]]: { colour: [250 - 7 * i, 3 + 11 * i, 128 + 5 * i], opacity_percent: 71 + i }
        for i in std.range(0, std.length(parts) - 1)
      },
      disabled_opacity_percent: 33,
    },
  },
})
