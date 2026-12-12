// Lights that are worn out of a carrier's eye along its look (DESIGN part 4 of slice/night), named after
// skelly's flashlight: items whose light is a cone, a value of the item, so a mod adds another as one entry.
export default {
  items: {
    // skelly's flashlight: a beam of 30 degrees to either side and 20 m, falling from level 15 to 0.
    flashlight: {
      light: { shape: { cone: { half_angle_degrees: 30, range_m: 20 } }, level: 15, colour: [255, 241, 216] },
    },
  },
};
