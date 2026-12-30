// The look of the HUD and the UI's windows, the whole of it (D-3UEHKHOBQGEXZVHF): ui.json's `look`,
// whose fields core/src/content/ui.rs's UiLookContent says. Colours are sRGB; an opacity is a
// percentage. The windows' colours are Dear ImGui's dark style, the base look as it was.
const opaque = (colour: number[]) => ({ colour, opacity_percent: 100 });
const blue = [66, 150, 250];
const edge = { colour: [110, 110, 128], opacity_percent: 50 };

export default {
  text_px: 18,
  backing_colour: [15, 15, 15],
  window_backing_opacity_percent: 94,
  line_backing_opacity_percent: 75,
  first_window_px: 20,
  window_cascade_px: 40,
  error_margin_px: 12,
  error_wrap_px: 640,
  error_colour: [255, 89, 89],
  space_px: 8,
  line_colour: [255, 255, 255],
  visit_complete_colour: [110, 230, 110],
  visit_failed_colour: [240, 90, 90],
  crosshair: {
    shown: true,
    glyph: '+',
    aimed: [255, 255, 255],
    unaimed: [150, 150, 150],
    block_mark: {
      shown: true,
      outline: { colour: [0, 0, 0], opacity_percent: 70 },
      outline_px: 2,
      side: { colour: [0, 0, 0], opacity_percent: 10 },
    },
    // On a tree or rock (the owner, D-W534LTJ5CJ2BDDWG): a thin pale line, no tint.
    plant_mark: { shown: true, line_colour: [224, 214, 186], line_px: 2 },
  },
  // The cracks of a damaged block, over every block alike, by stage; a struck rock's are of the same look.
  cracks: {
    colour: [8, 6, 5],
    stages: [
      { opacity_percent: 80, width_mm: 14, density_percent: 8 },
      { opacity_percent: 88, width_mm: 20, density_percent: 45 },
      { opacity_percent: 95, width_mm: 30, density_percent: 100 },
    ],
  },
  window_colours: {
    text: opaque([255, 255, 255]),
    border: edge,
    separator: edge,
    title_bar: opaque([10, 10, 10]),
    title_bar_focused: opaque([41, 74, 122]),
    button: { colour: blue, opacity_percent: 40 },
    button_hovered: opaque(blue),
    button_pressed: opaque([15, 135, 250]),
    resize_grip: { colour: blue, opacity_percent: 20 },
    resize_grip_hovered: { colour: blue, opacity_percent: 67 },
    resize_grip_pressed: { colour: blue, opacity_percent: 95 },
    resize_edge_hovered: { colour: [26, 102, 191], opacity_percent: 78 },
    resize_edge_pressed: opaque([26, 102, 191]),
    scrollbar: { colour: [5, 5, 5], opacity_percent: 53 },
    scrollbar_grab: opaque([79, 79, 79]),
    scrollbar_grab_hovered: opaque([105, 105, 105]),
    scrollbar_grab_pressed: opaque([130, 130, 130]),
    toggle: { colour: [41, 74, 122], opacity_percent: 54 },
    toggle_hovered: { colour: blue, opacity_percent: 40 },
    toggle_pressed: { colour: blue, opacity_percent: 67 },
    toggle_mark: opaque(blue),
    keyboard_cursor: opaque(blue),
  },
  disabled_opacity_percent: 60,
};
