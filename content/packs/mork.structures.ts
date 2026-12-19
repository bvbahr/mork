export default {
  blocks: {
    // A window pane.
    glass: { opaque: false, emission: 0, solid: true, shape: 'cube', colour: [180, 210, 225] },
    // A ceiling lamp.
    lamp: { opaque: false, emission: 14, solid: true, shape: 'cube', colour: [255, 240, 200] },
    // A rung ladder on a wall, one block of the four facings.
    ladder: { opaque: false, emission: 0, solid: false, shape: 'ladder', colour: [150, 110, 60] },
  },
};
