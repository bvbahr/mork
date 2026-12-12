// The day and night of the sky (DESIGN part 1 of slice/night), named after skelly.day-cycle
// (D-BAKQADQCDHI5VPAG): when a new world starts, and the phases the sky goes through, between which
// every value goes linearly. The night is lit by the moon's level and its hue, and wherever the
// moon's light reaches at all, under an overhang or deep in a cave's mouth, by at least the sky's
// floor: moonlight is not unlit, so only a place no sky light reaches is pitch black without a light
// (the owner's night-tune answer). The night's floor is half the open moon's level, the owner's pick
// of the night-floor shots: sheltered places read as moonlit, still well below open ground. By day no
// sky light that reaches a place is below level 1, so the day's floor of 1 changes nothing.
// Light colours are of full value, their brightest channel 255, so the hue changes and the level
// stays the sky_level's.
const night = { sky_level: 4, sky_floor: 2, sky_colour: [10, 13, 18], light_colour: [190, 213, 255] };
const day = { sky_level: 15, sky_floor: 1, sky_colour: [150, 185, 225], light_colour: [255, 255, 255] };

export default {
  day: {
    // Dusk, so that a new world shows night falling within its first quarter hour at 8×.
    start_hour: 19,
    phases: {
      dawn: { ...night, at_hour: 5 },
      day: { ...day, at_hour: 7 },
      dusk: { ...day, at_hour: 18 },
      night: { ...night, at_hour: 20.5 },
    },
  },
};
