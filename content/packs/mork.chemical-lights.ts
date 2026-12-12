// Lights that burn without a power source (DESIGN part 2 of slice/night), named after
// skelly.chemical-lights: items whose light is a value of the item, so a mod adds another as one entry.
export default {
  items: {
    // skelly's glowstick: a point light at its carrier's eye.
    glowstick: { light: { shape: 'point', level: 8, colour: [98, 255, 129] } },
  },
};
