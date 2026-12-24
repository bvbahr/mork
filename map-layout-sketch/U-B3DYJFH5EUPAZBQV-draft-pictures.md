# How the sheet's pictures were drawn

Build the sketch with `cargo build --release`; the 2 km variant needs `--features wide` in a target folder of its own.
Arguments of `map2`: seed, options, x, z, metres a pixel, pixels, buildings in a hundred plots (-1 none drawn), steep marked, path.

- apart-500m, -1km, -2km: `5 sq512|plain|sq2048 0 0 8 1000 -1 0`
- houses-none, -few, -now: `5 plain -700 1000 2 1000 0|8|50 0`
- rough-tenth, -third, -half: `5 rough10|plain|rough50 0 0 16 1000 -1 0`
- steep-dig16, -dig8, -round: `5 plain|cut8|detour 4500 -1500 8 1000 -1 0`
- asphalt-towns, -villages: `5 plain|villages 0 0 8 1000 -1 0`
- refuge-yes, -no: `5 plain|soft 2000 -7500 1 700 -1 1`
- town-close: `5 plain -628 634 1 800 0 0`
- kind-farm, -hills, -gullies, -crags, -mount: `5 plain X Z 1 400 -1 1` at -1250 -5250, -7500 -7500, -250 -7500,
  -4750 -7500, 2000 -7500; the cut is `section 5 plain X-200 Z 400`
- kind-passage: `5 plain -3700 1920 1 1000 -1 1`; the cut is `section 5 plain -4200 1920 1000`
- eye views, `eye SEED X Z TURN FAR PATH`: road `5 -582 990 -90 184`, gullies `5 -250 -7500 30 184`, mountains
  `5 2000 -7500 30 184`, hillside `5 -3440 1540 170 184`

After the owner's answers, in the shelf's `second/`; 101 in a hundred plots stands for the new lone buildings:

- span-before-now: `map2 5 plain|new 0 0 8 1000 -1 0`
- tunnel-above-before-now: `map2 9 span|new 5900 5480 1 1000 -1 0`
- tunnel-mouth: `eye3 9 new 5957 5519 1.7 181 2 150 PATH`, at the tunnel's east mouth
- tunnel-along: `along 9 new 3 PATH`, 3 being the tunnel's number in `tunnels 9 new 8`
  (these three drawn anew in the fifth round: the tunnel shown before is no longer allowed. The other two are unchanged)
- lone-buildings: `map2 5 new -700 1000 2 1000 101 0`

Labels, scale bars and the JPEG at quality 75 to 80 were added with PIL.
