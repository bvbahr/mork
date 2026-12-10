// The day and night of the sky (DESIGN part 1 of slice/night), named after skelly.day-cycle
// (D-BAKQADQCDHI5VPAG): when a new world starts, and the phases the sky goes through, between which
// every value goes linearly. The night is black but for the moon's level and its hue
// (D-DN5S2O3ILYK6OQWP); light colours are of full value, their brightest channel 255, so the hue
// changes and the level stays the sky_level's.
local night = { sky_level: 4, sky_colour: [10, 13, 18], light_colour: [190, 213, 255] };
local day = { sky_level: 15, sky_colour: [150, 185, 225], light_colour: [255, 255, 255] };

{
  day: {
    // Dusk, so that a new world shows night falling within its first quarter hour at 8×.
    start_hour: 19,
    phases: {
      dawn: night { at_hour: 5 },
      day: day { at_hour: 7 },
      dusk: day { at_hour: 18 },
      night: night { at_hour: 20.5 },
    },
  },
}
