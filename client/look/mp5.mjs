// Millimetre-true blueprint of the Heckler & Koch MP5A3 / A5 (9x19, tropical handguard, Navy trigger group, retractable
// stock drawn out), taken off a left and a right profile plate of it. Its scale is that of the sight radius, 340 mm, at
// which the plates give the 660 mm of the real one. All dimensions in millimetres from the gunsmith datums:
//   x = 0   symmetry plane (-x = right / ejection port & push button side, +x = left / cocking handle side)
//   y = 0   barrel bore centerline (+y = up)
//   z = 0   receiver front face, where the handguard meets it (+z = muzzle, -z = buttstock)
import {
  STATIC, add, block, carry, finish, hull, mean, moved, on1, pose, scale, seed, stance, stuff, sub, unit, vertices,
} from './modelling.mjs';
import { ARMS, rightHand, seated, sighted } from './arms.mjs';
import { farmHand, soldier } from './gear.mjs';
import { bluedSteel, brushedSteel, createGun, darkCavity, matteRubber, mattePolymer, segmentToTriangle } from './gunsmith.mjs';

const FINISHES = { steel: bluedSteel, bright: brushedSteel, polymer: mattePolymer, rubber: matteRubber, cavity: darkCavity };
const DEG = Math.PI / 180;

export const MP5_SPEC = {
  name: 'Heckler & Koch MP5A3 9x19 (1:1)',
  // The middle of the fist round the grip: what a hand, a peg or a stand places the gun by.
  gripOriginMm: [0, -95, -165],

  materials: {
    receiver: { kind: 'steel', hex: 0x2b2f35, bevelHex: 0x4a5058, knurlDark: 0x181b1f, shift: 0.012 },
    barrel: { kind: 'steel', hex: 0x30343a, bevelHex: 0x525860, knurlDark: 0x1c1f23, shift: 0.012 },
    recess: { kind: 'steel', hex: 0x1b1e22, bevelHex: 0x2b2f35, shift: 0.012 },
    small: { kind: 'steel', hex: 0x4c525a, bevelHex: 0x646a72, knurlDark: 0x2a2e33, shift: 0.012 },
    rail: { kind: 'steel', hex: 0x4c525a, bevelHex: 0x646a72, shift: 0.010 },
    bolt: { kind: 'bright', hex: 0x646a72, bevelHex: 0x7c828a },
    magazine: { kind: 'steel', hex: 0x424852, bevelHex: 0x5e6672, knurlDark: 0x23272d, shift: 0.010 },
    polymer: { kind: 'polymer', hex: 0x36393e, bevelHex: 0x4e5258, grooveHex: 0x202226, shift: 0.014 },
    relief: { kind: 'polymer', hex: 0x202226, bevelHex: 0x2c2f33, shift: 0.010 },
    mark: { kind: 'bright', hex: 0x7c828a, bevelHex: 0x8c929a },
    rubber: { kind: 'rubber', hex: 0x242628, bevelHex: 0x36393c, grooveHex: 0x141516 },
    cavity: { kind: 'cavity', hex: 0x0c0c0d },
  },

  /** The line of sight, level with the bore: through the middle of the aperture to the tip of the post. */
  sights: { y: 54.4, apertureZ: -168.2, postZ: 171.8 },

  barrel: {
    sides: 10,
    // From inside the handguard, which hides the rest of it, to the thread that the lugs stand behind.
    stations: [{ z: 150, r: 6.5 }, { z: 200.2, r: 6.5 }],
    thread: { from: 200.2, to: 216.6, turns: 3, r: 7.3, depth: 0.8 }, crown: { z: 217.8, r: 6.5 },
    bore: { rInner: 4.5, depth: 24, crownChamfer: 0.9 },
    // Reaches forward past the bottom of the bore, so that its inside has to stay within the barrel's wall, clear of the bore.
    lugCollar: { sides: 8, z: [184.6, 199.0], r: 7.9, rInner: 5.5 },
    // The three lugs, each [z, height over the bore, half its width], run out toward the muzzle.
    lugs: { count: 3, sunk: 6.2, rings: [[185.8, 9.6, 3.2], [196.4, 8.6, 2.2]] },
  },

  frontSight: {
    // Half its outline, [x, y] from the foot, round the barrel and the cocking tube and up to the hood; `edge` cuts its rim.
    tower: {
      z: [167.4, 182.4], edge: 0.9,
      half: [[5.6, -11.9], [10.2, -7.4], [11.2, 0], [9.2, 12.6], [10.8, 21.8], [9.2, 31.8], [5.4, 36.4], [5.0, 44.6]],
    },
    // Closed right round the post, its front edge leaning back up it: [y, z].
    hood: { r: 12.35, rInner: 9.8, sides: 12, rearZ: 167.4, front: [[42.0, 182.4], [66.8, 176.2]] },
    post: { r: 1.15, y0: 46, sides: 6, base: { r: 2.7, y0: 43.4, y1: 47.4, sides: 6 } },
    cap: { sides: 10, stations: [{ z: 181.0, r: 8.7 }, { z: 185.6, r: 8.4 }] },
    pin: { z: 173.5, y: 12.7, r: 2.8, x: [-11.4, 11.4], sides: 6 },
    // On the left side only, from the handguard on.
    eyelet: { x: 12.4, halfWidth: 1.7, outline: [[166.6, 9.0], [172.6, 6.6], [178.0, 6.6], [181.6, 10.2], [181.6, 15.2], [178.0, 18.8], [172.6, 18.8], [166.6, 16.4]], hole: [[172.0, 11.0], [175.3, 9.0], [178.6, 11.0], [178.6, 14.4], [175.3, 16.4], [172.0, 14.4]] },
  },

  cocking: {
    axisY: 25.2,
    // The tube is round, its corners in degrees up from the left but for the two along the edges of its slot. Those of
    // the receiver's rolled spine, which it goes into over the handguard, are given one by one, [x, y] from the foot.
    foot: [-72, -42], crown: [60, 80],
    tube: [
      { z: -1.0, half: [[15.9, 14.0], [15.9, 19.2], [14.8, 23.2], [10.4, 30.9], [7.7, 34.3], [2.8, 37.1]] },
      { z: 26.3, half: [[12.8, 15.0], [14.2, 19.4], [13.9, 23.3], [10.6, 31.0], [7.0, 35.2], [2.6, 37.3]] },
      { z: 40.8, half: [[11.2, 15.4], [12.6, 19.4], [12.4, 23.3], [10.4, 31.0], [6.8, 35.4], [2.4, 37.3]] },
      { z: 47.2, half: [[10.8, 15.6], [12.0, 19.4], [12.0, 23.3], [10.4, 31.0], [6.8, 35.4], [2.4, 37.3]] },
      { z: 51.4, r: 10 }, { z: 118.8, r: 10 }, { z: 137.3, r: 10 }, { z: 143.7, r: 8.3 }, { z: 170, r: 8.3 },
    ],
    // On the left, between the corner `from` and the next; it runs on back into the spine, and there up it, for the
    // handle to be locked open.
    slot: { y: [23.3, 31.0], depth: 4.6, cuts: [{ from: 2, z: [26.3, 118.8] }, { from: 3, z: [26.3, 40.8] }] },
    pin: { z: 12.3, y: 23.1, r: 2.4, x: [-16.4, 16.4], sides: 6 },
    // Folded down on the left: `end` is the middle of its outer face, `droopDeg` how far it hangs.
    knob: { end: [22.4, 28.9, 97.0], droopDeg: 32, r: 8.2, length: 13.5, teeth: 6, tooth: 0.9, edge: 1.0 },
    // Into both edges of the slot.
    arm: { x: [2.0, 12.0], y: [22.4, 31.8], z: [91.0, 103.0] },
  },

  // Sections are half of each, [x, y] from the foot.
  handguard: {
    axisY: -4,
    stations: [
      // Let into the receiver's front, so that no slit shows between them.
      { z: -1.6, half: [[6.0, -17.6], [13.0, -17.2], [18.4, -12.0], [18.4, 7.0], [16.6, 14.0], [11.0, 17.6]] },
      { z: -0.1, half: [[8.0, -32.0], [15.6, -29.4], [21.0, -18.4], [21.0, 8.0], [18.3, 16.8], [14.4, 20.6]] },
      { z: 3.4, half: [[8.0, -33.9], [16.0, -30.8], [21.4, -18.4], [21.4, 8.0], [18.4, 16.8], [14.4, 20.6]] },
      { z: 26.0, half: [[8.5, -31.4], [17.6, -28.0], [23.8, -16.0], [23.8, 8.0], [20.0, 16.2], [11.5, 19.8]] },
      { z: 78.0, half: [[8.5, -25.7], [18.0, -22.0], [24.6, -9.9], [24.6, 8.0], [20.4, 16.2], [11.5, 19.8]] },
      { z: 120.0, half: [[8.0, -21.1], [16.6, -17.6], [22.8, -5.0], [22.8, 8.0], [19.0, 16.2], [11.5, 19.8]] },
      { z: 161.0, half: [[7.0, -16.6], [13.2, -13.0], [17.4, -1.4], [16.6, 8.0], [15.0, 16.0], [11.0, 19.8]] },
      // Up against the front sight, and a little into it.
      { z: 167.6, half: [[5.6, -13.0], [10.8, -10.2], [14.4, -1.4], [14.0, 8.0], [12.6, 14.6], [9.4, 19.8]] },
    ],
    boss: { x: 16.4, halfWidth: 3.0, outline: [[147.9, 16.4], [147.9, 6.0], [151.0, 2.9], [162.6, 2.9], [163.0, 16.4]] },
    pin: { z: 156.3, y: 10.7, r: 3.9, x: [-20.4, 20.4], sides: 8 },
  },

  receiver: {
    // From the foot up the flat flank, out over the channel of the stock's rail and back, then in to the rolled spine.
    // The channel and the port are cut between the corners that `cells` names, counted from the foot.
    half: [[17.4, -19.1], [19.2, -17.4], [19.2, -9.8], [22.6, -8.0], [22.6, -6.5], [22.6, 5.0], [22.6, 6.6], [19.2, 8.4], [19.2, 16.0], [15.8, 19.4], [14.8, 24.6], [9.6, 33.0], [2.9, 37.3]],
    flank: 19.2, z: [-199.0, -70.6, -33.6, -24.0, 0.0],
    channel: { cells: [4], depth: 4.6 }, port: { cells: [7, 8, 9], depth: 8.0, fillet: 4.6 }, sinkY: 3.0,
    carrier: { axisX: -4.6, axisY: 15.6, sides: 10, stations: [{ z: -72, r: 9.4 }, { z: -47.4, r: 9.4 }] },
    boltFace: { axisX: -4.6, axisY: 12.0, sides: 8, stations: [{ z: -49, r: 6.4 }, { z: -41.4, r: 6.4 }, { z: -40.6, r: 5.6 }] },
    // The pads that a claw mount takes hold of, on both shoulders of the spine.
    pads: { x: 15.2, halfWidth: 1.6, y: [17.6, 23.0], run: 2.4, z: [[-21.6, -4.4], [-93.8, -76.4]] },
  },

  rearSight: {
    base: { x: [-11.0, 11.0], y: [30.0, 38.2], z: [-185.9, -152.3] },
    ears: { x: 9.4, halfWidth: 1.9, outline: [[-185.8, 35.0], [-185.8, 42.0], [-183.4, 49.6], [-177.7, 53.0], [-171.0, 53.3], [-166.6, 48.8], [-164.6, 42.0], [-164.6, 35.0]] },
    screw: { z: -178.2, y: 40.4, r: 3.2, x: [-12.2, 12.2], sides: 6 },
    // `top` is the middle of its lid, over which it leans forward by `leanDeg`; `r` is out to its corners. The way of
    // the sights runs through the wall behind and over a slot in the lid, whose floor falls toward the muzzle.
    drum: {
      top: { z: -157.9, y: 54.55 }, leanDeg: 22.4, r: 10.17, high: 7.6, wall: 2.1, edge: 0.9, hole: 2.7,
      slot: { halfWidth: 2.5, floor: [[-168, 51.4], [-148, 50.2]] },
      body: { r: 8.4, sides: 8, from: 7.0, to: 20.5 }, marks: { z: -160.0, y: 50.0, r: 1.7, out: 0.25, sides: 6 },
    },
    aperture: { r: 3.4, rInner: 2.1, thick: 3.6, sides: 8 },
  },

  magwell: {
    // Its front inside the handguard.
    body: { halfWidth: 15.4, bevel: 1.4, outline: [[2.4, -15.0], [2.4, -21.6], [-5.9, -23.8], [-10.4, -29.0], [-11.9, -36.5], [-9.8, -48.0], [-43.4, -60.6], [-56.0, -58.0], [-56.0, -15.0]] },
    lip: { halfWidth: 16.8, outline: [[-9.2, -45.4], [-7.8, -48.2], [-8.6, -50.6], [-43.0, -62.8], [-45.0, -58.6]] },
    seam: { halfWidth: 16.2, outline: [[-15.2, -18.6], [-17.0, -18.6], [-13.6, -48.0], [-11.8, -47.4]] },
    left: { x: 15.6, halfWidth: 0.7, outline: [[-16.8, -30.1], [-34.5, -30.1], [-34.5, -57.0], [-15.0, -50.0]] },
    dimples: [{ z: -21.1, y: -40.9, r: 2.9, x: [15.4, 17.0], sides: 6 }, { z: -29.9, y: -35.8, r: 2.6, x: [15.4, 17.0], sides: 6 }, { z: -29.9, y: -47.8, r: 2.6, x: [15.4, 17.0], sides: 6 }],
    right: { x: -15.6, halfWidth: 0.7, outline: [[-47.0, -22.3], [-19.2, -22.3], [-17.5, -35.6], [-40.0, -45.3]] },
    pin: { z: -22.5, y: -46.4, r: 2.4, x: [-16.8, 13.0], sides: 6 },
  },

  // [z, y] of its spine and its front, step by step from inside the well to the foot, which ends deep enough in the
  // floorplate not to be drawn.
  magazine: {
    spine: [[-47.4, -46.0], [-36.9, -82.0], [-28.6, -112.6], [-17.9, -144.7], [-5.2, -175.9], [8.9, -203.7]],
    front: [[-12.0, -34.0], [-3.4, -80.0], [4.8, -112.0], [16.4, -142.6], [26.9, -163.4], [38.9, -185.6]],
    // Half its section, [share of the way forward, x]: a plain back, then the pressed flutes and the narrower nose.
    side: [[0, 7.6], [0.09, 12.2], [0.49, 12.2], [0.53, 10.8], [0.63, 10.8], [0.67, 12.2], [0.78, 11.4], [1, 7.6]],
    channels: [2, 3, 4],
    // Where the sheet meets itself, up its back.
    seam: { width: 4.4, thick: 2.4, out: 0.3 },
    floorplate: { corner: 2.4, up: 1.3, down: 1.8, over: 0.8, halfWidth: 13.4 },
  },

  trigger: {
    housing: {
      halfWidth: 16.5, bevel: 1.6,
      outline: [[-52.4, -17.0], [-42.6, -60.4], [-48.3, -66.6], [-128.0, -66.6], [-157.0, -64.0], [-180.0, -42.6], [-197.4, -38.8], [-197.4, -17.0]],
    },
    // [z, y, width, thickness] round the bow, from its root behind the magazine to the front strap of the grip.
    guard: {
      width: 15.0, thick: 5.7, bevel: 1.2,
      path: [[-64.0, -58.0, 1.7, 1.6], [-71.6, -67.6, 1.3, 1.34], [-82.0, -93.4, 1, 1.14], [-90.2, -100.9, 1.12, 1], [-118.2, -100.9, 1.12, 1], [-141.0, -88.0, 1.1, 1.3]],
    },
    blade: { width: 8.4, thick: 8.0, path: [[-110.0, -60.0, 1, 1.6], [-111.6, -69.0, 1, 1.4], [-113.0, -78.6, 1, 0.98], [-111.2, -87.4, 1, 0.8], [-105.4, -94.0, 1, 0.5]] },
    // The paddle behind the magazine; `button` works the same catch, its cap out on the right.
    paddle: { width: 14.0, thick: 4.2, path: [[-52.6, -58.0], [-54.0, -65.6], [-59.8, -80.0]] },
    button: { z: -54.3, y: -41.8, sides: 8, collar: { r: 7.2, x: [-17.9, 17.5] }, cap: { r: 5.4, x: [-20.4, -16.0] }, end: { r: 4.8, x: [16.0, 18.3] } },
    screw: { z: -54.7, y: -57.7, r: 4.0, x: [-17.7, 17.7], sides: 6 },
    // One on each side, their ends aft.
    selector: {
      out: 18.3, halfWidth: 1.9,
      outline: [[-126.1, -33.3], [-149.0, -34.8], [-151.0, -38.0], [-138.6, -42.2], [-131.6, -47.8], [-126.1, -49.6], [-119.4, -46.6], [-119.0, -36.4]],
      hub: { z: -126.1, y: -41.4, r: 4.0, out: [16.0, 21.4], sides: 6 },
    },
    // The marks of the selector, stood out from the housing: a field each, and the cartridges along it at `first` + n * `pitch`,
    // each a low roof over its `outline`, [z, y] from its middle.
    marks: {
      from: 16.2, field: 0.5, round: 1.4, outline: [[-4.2, -1.7], [1.0, -1.7], [4.4, 0], [1.0, 1.7], [-4.2, 1.7]],
      strips: [
        { z: [-157.4, -88.4], y: [-28.9, -23.1], first: -96.0, pitch: -11.2, count: 6 },
        { z: [-115.6, -82.2], y: [-41.0, -34.6], first: -89.6, pitch: -10.8, count: 3 },
        { z: [-114.2, -101.6], y: [-51.8, -46.2], first: -107.9, pitch: 0, count: 1 },
        { z: [-128.8, -116.4], y: [-61.8, -56.2], first: -122.6, pitch: 0, count: 1 },
      ],
    },
  },

  // Each ring from its back to its front strap, [z, y]; `round` is the section, [share of the way forward, share of w].
  grip: {
    round: [[0, 0.40], [0.10, 0.80], [0.36, 1.0], [0.74, 0.94], [0.93, 0.72], [1, 0.36]],
    rings: [
      { back: [-186.0, -40.8], front: [-120.0, -46.0], w: 15.4 }, { back: [-174.0, -50.2], front: [-124.0, -62.0], w: 15.6 },
      { back: [-173.6, -63.0], front: [-132.9, -81.5], w: 15.0 }, { back: [-184.6, -82.0], front: [-138.6, -99.8], w: 14.8 },
      { back: [-203.0, -111.4], front: [-154.8, -131.2], w: 16.0 }, { back: [-213.6, -128.2], front: [-162.6, -149.0], w: 15.4 },
      { back: [-214.6, -131.2], front: [-162.3, -154.6], w: 15.9 }, { back: [-211.4, -135.4], front: [-166.6, -159.8], w: 14.0 },
    ],
    leanDeg: 62,
  },

  endcap: {
    // Its foot narrower than the trigger housing, which hides its front.
    half: [[11.4, -37.1], [15.2, -34.4], [16.0, -19.0], [23.8, -15.4], [23.8, 3.8], [20.2, 7.4], [20.2, 16.6], [10.0, 35.0], [3.2, 39.2]],
    // Its back leans, [y, z]; `z` runs on forward from it, the second reach of it in the shade of a pressed groove.
    back: [[-37.1, -226.5], [-33.7, -231.5], [-17.4, -241.7], [13.0, -241.7], [21.5, -237.8], [39.2, -228.6]], z: [-212.8, -209.2, -196.5],
    pin: { z: -208.5, y: -26.7, sides: 8, collar: { r: 6.4, x: [-18.4, 18.4] }, core: { r: 3.8, x: [-19.6, 19.6] } },
    // Behind it, on the line of the stock: a bushing for each rail, the housing of the lock over them, its tab beneath.
    bushing: { x: [15.4, 24.6], y: [-18.6, 7.4], z: [-243.6, -234.0] },
    lock: { halfWidth: 10.0, outline: [[-236.0, 12.0], [-261.2, 12.0], [-267.5, 5.9], [-267.5, -4.0], [-236.0, -4.0]] },
    latch: { halfWidth: 8.6, outline: [[-236.0, -8.0], [-258.0, -8.0], [-262.9, -13.0], [-262.9, -23.1], [-255.0, -23.1], [-252.0, -20.9], [-236.0, -20.9]] },
    loop: { x: 0, wireR: 2.4, path: [[-240.5, -18.0], [-249.6, -36.8], [-245.6, -41.6], [-237.6, -41.6], [-234.0, -37.2]] },
  },

  stock: {
    // Outside the flanks, let into the foot of their channels ahead of the endcap and full height behind it.
    rail: { x: 19.7, halfWidth: 2.1, bevel: 0.6, outline: [[-36.0, 2.9], [-36.0, -7.4], [-226.0, -7.4], [-226.0, -14.7], [-413.0, -14.7], [-413.0, 2.9]] },
    // Folded out along its top.
    flange: { x: [20.0, 22.6], y: [-1.4, 2.6], z: [-416.0, -242.0] },
    // [y, front z, back z, half its width at the front, at the back] from the toe up to the horn.
    pad: {
      rings: [
        [-96.0, -431.6, -437.0, 6.0, 5.0], [-92.0, -428.6, -439.4, 10.2, 8.6], [-43.6, -418.2, -434.8, 15.6, 13.8],
        [-14.0, -408.8, -435.8, 23.2, 17.6], [6.0, -408.8, -436.0, 23.2, 17.6], [19.4, -409.2, -435.4, 20.4, 15.6], [24.7, -425.0, -431.0, 9.0, 7.6],
      ],
      // How far back the rubber starts, as a share, and how much of its width is left where it turns to its back.
      rubber: 0.42, round: 0.84,
    },
    // The ribs across its back, their tips on `line`, [y, z, half their width].
    ribs: { count: 10, depth: 2.6, root: -431.0, line: [[-90.0, -441.6, 8.4], [-86.0, -442.3, 9.2], [-70.0, -439.6, 11.4], [-43.6, -437.0, 13.4], [-14.0, -438.2, 16.8], [6.0, -438.2, 16.8], [19.0, -437.0, 15.2]] },
  },

  /** Where the left hand takes the handguard, from the receiver's front. */
  supportHandZ: 82,
  /** How its girth is met in each stance. The hands, as `seated` of arms.mjs takes them, but for how far off the palms are:
      in `fist` and `off` that is from where a flat palm would lie on the trigger housing and on the foot of the handguard. And
      how the soldier gets the lens over the rails, as `sighted` takes it: the butt is as high as the bore, not far below the eye,
      so that the shoulder comes up to it and the head leans over. */
  grasp: {
    low: {
      right: { fist: [0.0692, -0.0014, 0.0175], curl: [95.9, 31.5], index: [10.1, 10.8, -21.6], thumbPose: [24.9, 37.1, 68.0, 64.8] },
      left: { fingers: [-0.820, 0.046, 0.570], thumb: [0.572, 0.064, 0.818], off: -0.0005, far: 0.0926, curl: [46.3, 64.2], index: [26.8, 69.8], thumbPose: [5.5, 2.6, -37.7, 15.6] },
    },
    aimed: {
      right: { fist: [0.0882, -0.0014, 0.0182], curl: [71.9, 44.6], index: [8.9, 6.2, -20.0], thumbPose: [26.6, 46.9, 46.6, 62.0] },
      left: { fingers: [-0.637, 0.130, 0.760], thumb: [0.768, 0.021, 0.640], shift: [0, 0, -0.012], off: -0.0001, far: 0.0797, curl: [38.7, 54.2], index: [14.4, 45.1], thumbPose: [8.0, 9.5, 43.6, 12.5] },
      eyeRelief: 0.070, spine: [6.8, -6.0, -2.6], clavicle: [0, -2.1, -6.5], neck: [7.3, -8.6, 21.9], head: [-14.5, 8.9, 18.0],
    },
  },
};

/** A section's points from the half of it on the left, [x, y] from its foot up, and the same on the right. */
const both = ({ z, half }) => [...half.map(([x, y]) => [x, y, z]), ...[...half].reverse().map(([x, y]) => [-x, y, z])];

/** `y` read off a line of [x, y] points in either order, level past its ends. */
function along(points, x) {
  const line = [...points].sort((a, b) => a[0] - b[0]), next = line.findIndex(([at]) => at >= x);
  if (next <= 0) return line.at(next)[1];
  const [[x0, y0], [x1, y1]] = [line[next - 1], line[next]];
  return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
}

/** A closed ring from half a section, [share from `back` to `front`, x], each end [z, y]. */
const strapRing = (half, back, front, wide = 1) => {
  const at = ([u, x], s) => [s * x * wide, back[1] + (front[1] - back[1]) * u, back[0] + (front[0] - back[0]) * u];
  return [...half.map((p) => at(p, 1)), ...[...half].reverse().map((p) => at(p, -1))];
};

/** The cells of a ring of `both` that lie between the corners `cells` of its half and the next, on the sides asked for. */
const cellsOf = (cells, corners, { left = true, right = true } = {}) => new Set([...(left ? cells : []), ...(right ? cells.map((k) => 2 * corners - 2 - k) : [])]);

/** The gun by its `spec` alone; `scale` is its size in the hand and `bone` what carries it. */
export function buildMp5({ spec = MP5_SPEC, scale: gunScale = 1.0, bone = STATIC } = {}) {
  const gun = createGun({ name: spec.name, gripOriginMm: spec.gripOriginMm, scale: gunScale, bone });
  const m = Object.fromEntries(Object.entries(spec.materials).map(([key, { kind, hex, ...rest }]) => [key, FINISHES[kind](hex, rest)]));
  const box = ({ x, y, z, bevel = 0 }, mat, options) => gun.boxMm(x, y, z, bevel, mat, options);
  const pin = ({ z, y, r, x: [x0, x1], sides, bevel = 0 }, mat) => gun.cylinderX(z, y, x0, x1, r, sides, mat, { bevel });
  const plate = ({ outline, x = 0, halfWidth, bevel = 0 }, mat, holes = []) => gun.plateX(outline, mat, { x, halfWidth, bevel, holes, holeBevel: holes.length ? bevel : 0 });
  const rod = ({ stations, sides, axisX = 0, axisY = 0 }, mat) => gun.lathe(stations, mat, { sides, axisX, axisY });
  const strip = ({ path, width, thick, bevel = 0 }, mat) => gun.sweepStrip(path, width, thick, mat, { bevel });
  const sides = [-1, 1], { sights } = spec;

  gun.part('barrel', () => {
    const { sides: round, stations, thread, crown, bore, lugCollar, lugs } = spec.barrel;
    const pitch = (thread.to - thread.from) / thread.turns;
    const turns = Array.from({ length: thread.turns }, (_, i) => thread.from + i * pitch)
      .flatMap((z) => [{ z: z + pitch * 0.45, r: thread.r, role: 'bevel' }, { z: z + pitch, r: thread.r - thread.depth, role: 'body' }]);
    gun.lathe([...stations, ...turns, crown], m.barrel, { sides: round, hollowBore: { ...bore, boreMat: m.cavity } });
    rod({ sides: lugCollar.sides, stations: lugCollar.z.map((z) => ({ z, r: lugCollar.r, rInner: lugCollar.rInner })) }, m.small);
    for (let k = 0; k < lugs.count; k++) {
      const a = (90 + k * 360 / lugs.count) * DEG, at = (r, off, z) => [Math.cos(a) * r - Math.sin(a) * off, Math.sin(a) * r + Math.cos(a) * off, z];
      gun.loftRings(lugs.rings.map(([z, r, w]) => [at(lugs.sunk, -w, z), at(r, -w, z), at(r, w, z), at(lugs.sunk, w, z)]), m.small);
    }
  });

  gun.part('front_sight_base', () => {
    const { tower, hood, cap, pin: cross, eyelet } = spec.frontSight, { edge, z: [rear, front], half } = tower;
    const inset = half.map(([x, y], i) => [x - edge, y + (i === 0 ? edge : 0)]);
    gun.loftRings([{ z: rear, half }, { z: front - edge, half }, { z: front, half: inset }].map(both), m.receiver, { roleOf: (i) => (i === 0 ? 'body' : 'bevel') });
    const around = Array.from({ length: hood.sides }, (_, k) => ((k + 0.5) / hood.sides) * 2 * Math.PI).map((a) => {
      const [outer, inner] = [hood.r, hood.rInner].map((r) => [Math.cos(a) * r, sights.y + Math.sin(a) * r]);
      return [[...outer, hood.rearZ], [...outer, along(hood.front, outer[1])], [...inner, along(hood.front, inner[1])], [...inner, hood.rearZ]];
    });
    gun.loftRings(around, m.receiver, { closed: true, roleOf: (_, k) => (k % 2 ? 'bevel' : 'body') });
    rod({ ...cap, axisY: spec.cocking.axisY }, m.small);
    pin(cross, m.small);
    plate(eyelet, m.small, [eyelet.hole]);
  });
  gun.part('front_post', () => {
    const { r, y0, sides: round } = spec.frontSight.post;
    gun.cylinderY(0, sights.postZ, y0, sights.y, r, round, m.small);
  });
  gun.part('front_post_base', () => {
    const { r, y0, y1, sides: round } = spec.frontSight.post.base;
    gun.cylinderY(0, sights.postZ, y0, y1, r, round, m.small);
  });

  gun.part('cocking_tube', () => {
    const { axisY, foot, crown, tube, slot, pin: cross } = spec.cocking;
    const rounded = (r) => [...foot.map((deg) => deg * DEG), ...slot.y.map((y) => Math.asin((y - axisY) / r)), ...crown.map((deg) => deg * DEG)].map((a) => [Math.cos(a) * r, axisY + Math.sin(a) * r]);
    gun.celledTube(tube.map(({ z, r, half = rounded(r) }) => both({ z, half })), m.receiver, {
      axisY, boreMat: m.cavity, pocket: (i, k) => (slot.cuts.some(({ from, z }) => k === from && tube[i].z >= z[0] && tube[i + 1].z <= z[1]) ? slot.depth : 0),
    });
    pin(cross, m.small);
  });

  gun.part('charging_handle', () => {
    const { end, droopDeg, r, length, teeth, tooth, edge } = spec.cocking.knob, a = droopDeg * DEG;
    const out = [Math.cos(a), -Math.sin(a), 0], up = [Math.sin(a), Math.cos(a), 0];
    const ring = (back, less) => Array.from({ length: teeth * 2 }, (_, k) => {
      const turn = (k / teeth) * Math.PI, rad = r - less - (k % 2 ? tooth : 0);
      return add(add(sub(end, scale(out, back)), scale(up, Math.cos(turn) * rad)), [0, 0, Math.sin(turn) * rad]);
    });
    gun.loftRings([ring(length, edge), ring(length - edge, 0), ring(edge, 0), ring(0, edge)], m.small, { roleOf: (i, k) => (i !== 1 ? 'bevel' : k % 2 ? 'knurl' : 'body') });
    box(spec.cocking.arm, m.small);
  });

  gun.part('handguard', () => {
    const { stations, boss, pin: cross } = spec.handguard;
    gun.loftRings(stations.map(both), m.polymer);
    for (const s of sides) plate({ ...boss, x: s * boss.x }, m.polymer);
    pin(cross, m.small);
  });

  gun.part('receiver', () => {
    const { half, z, sinkY, channel, port, carrier, boltFace, pads } = spec.receiver, corners = half.length;
    // The channels run from the endcap to the front of the port, which is cut on the right alone.
    const channels = cellsOf(channel.cells, corners), ports = cellsOf(port.cells, corners, { left: false }), flat = half.map(([x, y]) => [Math.min(x, spec.receiver.flank), y]);
    gun.celledTube(z.map((at, i) => both({ z: at, half: i < 3 ? half : flat })), m.receiver, {
      axisY: sinkY, boreMat: m.cavity, pocket: (i, k) => (i < 2 && channels.has(k) ? channel.depth : i === 1 && ports.has(k) ? port.depth : 0),
    });
    // Each corner of the port filled, as far along it as up the side it is cut in.
    for (const [from, to] of [[port.cells[0], port.cells[0] + 1], [port.cells.at(-1) + 1, port.cells.at(-1)]]) {
      const [low, high] = [half[from], half[to]], up = unit([high[0] - low[0], high[1] - low[1], 0]), sunk = unit([low[0], sinkY - low[1], 0]);
      for (const [end, way] of [[z[1], 1], [z[2], -1]]) {
        const skin = [[-low[0], low[1], end], [-low[0], low[1], end + way * port.fillet], [-(low[0] + up[0] * port.fillet), low[1] + up[1] * port.fillet, end]];
        const deep = add([0, 0, 0], scale([sunk[0], sunk[1], 0], port.depth * 0.9));
        gun.loftRings([skin, skin.map((p) => add(p, deep))], m.receiver, { capMat: m.receiver, roleOf: () => 'bevel' });
      }
    }
    rod(carrier, m.bolt);
    rod(boltFace, m.small);
    for (const s of sides) {
      for (const [from, to] of pads.z) {
        const outline = [[from, pads.y[0]], [to, pads.y[0]], [to - pads.run, pads.y[1]], [from + pads.run, pads.y[1]]];
        plate({ x: s * pads.x, halfWidth: pads.halfWidth, outline }, m.receiver);
      }
    }
  });

  gun.part('rear_sight_base', () => {
    const { base, ears, screw } = spec.rearSight;
    box(base, m.receiver);
    for (const s of sides) plate({ ...ears, x: s * ears.x }, m.receiver);
    pin(screw, m.small);
  });
  gun.part('rear_drum', () => {
    const { top, leanDeg, r, high, wall, edge, hole, slot, body, marks } = spec.rearSight.drum;
    // Of the drum itself: `h` up its axis from the middle of the lid, `d` back from there.
    const [s, c] = [Math.sin(leanDeg * DEG), Math.cos(leanDeg * DEG)];
    const at = (x, h, d) => [x, top.y + c * h + s * d, top.z + s * h - c * d], heightAt = (y, d) => (y - top.y - s * d) / c;
    const flat = r * Math.cos(Math.PI / 8), corner = r * Math.sin(Math.PI / 8), wideAt = (d) => flat + corner - Math.max(Math.abs(d), corner);
    // The wall behind, a closed ring round the hole, which runs level with the bore through its lean.
    const walls = [flat, flat - wall].map((d) => {
      const x = wideAt(d), rim = [[x, edge - high], [x, -edge], [x - edge, 0], [edge - x, 0], [-x, -edge], [-x, edge - high], [edge - x, -high], [x - edge, -high]];
      return rim.map(([across, h], k) => {
        const a = (k - 0.5) * Math.PI / 4, y = sights.y + Math.sin(a) * hole;
        return [at(across, h, d), at(Math.cos(a) * hole, heightAt(y, d), d)];
      });
    });
    gun.loftRings(walls[0].map(([rim, bore], k) => [rim, walls[1][k][0], walls[1][k][1], bore]), m.small, { closed: true, roleOf: (_, k) => (k === 0 ? 'body' : 'bevel'), matOf: (_, k) => (k === 2 ? m.cavity : m.small) });
    gun.loftRings([flat - wall + 0.6, corner, -corner, -flat].map((d) => {
      const x = wideAt(d), n = slot.halfWidth, floor = heightAt(along(slot.floor, top.z - c * d), d);
      return [[-x, -high], [x, -high], [x, -edge], [x - edge, 0], [n, 0], [n, floor], [-n, floor], [-n, 0], [edge - x, 0], [-x, -edge]].map(([across, h]) => at(across, h, d));
    }), m.small, { roleOf: (_, k) => ([2, 8].includes(k) ? 'bevel' : 'body'), matOf: (_, k) => ([4, 5, 6].includes(k) ? m.recess : m.small) });
    gun.spindle([{ t: body.from, r: body.r }, { t: body.to, r: body.r }], m.recess, { from: at(0, 0, 0), dir: [0, -c, -s], sides: body.sides });
    // The sides of the two apertures that wait their turn.
    pin({ ...marks, x: [-flat - marks.out, flat + marks.out] }, m.cavity);
  });
  gun.part('rear_aperture', () => {
    const { r, rInner, thick, sides: round } = spec.rearSight.aperture;
    gun.lathe([-0.5, 0.5].map((s) => ({ z: sights.apertureZ + s * thick, r, rInner })), m.small, { sides: round, axisY: sights.y });
  });

  gun.part('magwell', () => {
    const { body, lip, seam, left, right, dimples, pin: cross } = spec.magwell;
    for (const sheet of [body, lip, seam, left, right]) plate(sheet, m.receiver);
    for (const dimple of dimples) pin(dimple, m.small);
    pin(cross, m.small);
  });

  gun.part('magazine', () => {
    const { side, channels, seam, spine, front, floorplate } = spec.magazine, count = side.length;
    gun.loftRings(spine.map((back, i) => strapRing(side, back, front[i])), m.magazine, { roleOf: (_, k) => (channels.includes(k < count ? k : 2 * count - 2 - k) ? 'knurl' : 'body') });
    const proud = spine.map((p, i) => {
      const [a, b] = [spine[Math.max(i - 1, 0)], spine[Math.min(i + 1, spine.length - 1)]], [, dz, dy] = unit([0, b[0] - a[0], b[1] - a[1]]), off = seam.thick / 2 - seam.out;
      return [p[0] - dy * off, p[1] + dz * off];
    });
    gun.sweepStrip(proud, seam.width, seam.thick, m.magazine);
    const [back, toe] = [spine.at(-1), front.at(-1)], way = unit([toe[0] - back[0], toe[1] - back[1], 0]);
    const lid = (off) => {
      const { over, corner, halfWidth: w } = floorplate, long = Math.hypot(toe[0] - back[0], toe[1] - back[1]);
      const on = (x, u) => [x, back[1] + way[1] * u - way[0] * off, back[0] + way[0] * u + way[1] * off];
      return [on(w, corner - over), on(w, long + over - corner), on(w - corner, long + over), on(corner - w, long + over), on(-w, long + over - corner), on(-w, corner - over), on(corner - w, -over), on(w - corner, -over)];
    };
    gun.loftRings([lid(-floorplate.up), lid(floorplate.down)], m.small);
  });

  gun.part('trigger_housing', () => {
    const { housing, guard, blade, paddle, button, screw, selector, marks } = spec.trigger;
    plate(housing, m.polymer);
    strip(guard, m.polymer);
    strip(blade, m.small);
    strip(paddle, m.small);
    for (const [part, mat] of [[button.collar, m.polymer], [button.cap, m.small], [button.end, m.small]]) pin({ ...button, ...part }, mat);
    pin(screw, m.small);
    for (const s of sides) {
      const { out, halfWidth, bevel, outline, hub } = selector;
      plate({ x: s * out, halfWidth, bevel, outline }, m.small);
      pin({ ...hub, x: hub.out.map((x) => s * x) }, m.small);
      const roof = (z, y) => {
        const eaves = marks.outline.map(([dz, dy]) => [s * marks.from, y + dy, z + dz]), ridge = [s * (housing.halfWidth + marks.field + marks.round), y, z];
        const slopes = eaves.map((p, k) => [p, eaves[(k + 1) % eaves.length], ridge]);
        gun.emitSolid([eaves.reverse(), ...slopes].map((points) => ({ points, mat: m.mark })), m.mark, { inward: s > 0 });
      };
      for (const { z, y, first, pitch, count } of marks.strips) {
        box({ x: [s * marks.from, s * (housing.halfWidth + marks.field)], y, z }, m.relief);
        for (let i = 0; i < count; i++) roof(first + i * pitch, (y[0] + y[1]) / 2);
      }
    }
  });

  gun.part('grip', () => {
    const { round, rings } = spec.grip;
    gun.loftRings(rings.map(({ back, front, w }) => strapRing(round, back, front, w)), m.polymer);
  });

  gun.part('endcap', () => {
    const { half, back, z, pin: cross, bushing, lock, latch, loop } = spec.endcap;
    const rear = both({ z: 0, half }).map(([x, y]) => [x, y, along(back, y)]);
    gun.loftRings([rear, ...z.map((at) => both({ z: at, half }))], m.receiver, { roleOf: (i) => (i === 1 ? 'knurl' : 'body') });
    pin({ ...cross, ...cross.collar }, m.receiver);
    pin({ ...cross, ...cross.core }, m.small);
    for (const s of sides) box({ ...bushing, x: bushing.x.map((x) => s * x) }, m.receiver);
    plate(lock, m.receiver);
    plate(latch, m.small);
    gun.wire(loop.path.map(([at, y]) => [loop.x, y, at]), loop.wireR, m.small, { normal: [1, 0, 0], closed: true });
  });

  gun.part('stock_rails', () => {
    const { rail, flange } = spec.stock;
    for (const s of sides) {
      plate({ ...rail, x: s * rail.x }, m.rail);
      box({ ...flange, x: flange.x.map((x) => s * x) }, m.rail);
    }
  });
  gun.part('buttpad', () => {
    const { pad: { rings, rubber, round }, ribs } = spec.stock;
    // From the middle of its front round the left: the polymer that the rails run into, then the rubber.
    const half = ([y, front, back, wFront, wBack]) => {
      const at = (u) => front + (back - front) * u;
      return [[wFront * 0.72, at(0)], [wFront, at(0.14)], [wFront + (wBack - wFront) * 0.5, at(rubber)], [wBack, at(0.80)], [wBack * round, at(1)]].map(([x, z]) => [x, y, z]);
    };
    const paint = [m.polymer, m.polymer, m.rubber, m.rubber, m.rubber];
    gun.loftRings(rings.map((ring) => { const left = half(ring); return [...left, ...[...left].reverse().map(([x, y, z]) => [-x, y, z])]; }), m.rubber, { matOf: (_, k) => (k === 9 ? m.polymer : paint[k < 5 ? k : 8 - k]) });
    const { count, depth, root, line } = ribs, [low, high] = [line[0][0], line.at(-1)[0]], pitch = (high - low) / count;
    const tip = (y) => [along(line.map(([h, z]) => [h, z]), y), along(line.map(([h, , w]) => [h, w]), y)];
    const teeth = Array.from({ length: count }, (_, i) => low + i * pitch).flatMap((y) => {
      const [[z0, w0], [z1, w1]] = [tip(y), tip(y + pitch / 2)];
      return [[z0 + depth, y, w0], [z1, y + pitch / 2, w1]];
    });
    const [end, wide] = tip(high);
    gun.plateX([[root, low, line[0][2]], ...teeth, [end + depth, high, wide], [root, high, wide]], m.rubber, { halfWidth: wide });
  });

  return gun;
}

// --- The line of sight. ---

/** Looks along the line of sight, from behind the rear aperture to over the front post, at what `finish` leaves of the
    gun. `rayHits` counts the triangles that the line meets, all but those of the post, which it is meant to end on, and
    `corridorHits` those within `corridorMm` of it, all but the two sights' own: `apertureMm` is how far the aperture's
    are, which must leave the corridor open too, and `hoodMm` how far the nearest wall is from the post's tip, as is seen
    round it through the hood. The line runs between the sights as they were laid down, so that what buries one side of a
    sight cannot push the line out of its own way; `lostMm` is how far short of that the triangles left of them fall. */
export function auditMp5Sightline(spec = MP5_SPEC, { corridorMm = 1.5, eyeReliefMm = spec.grasp.aimed.eyeRelief * 1000 } = {}) {
  const from = vertices.length, sights = ['rear_aperture', 'front_post'], laid = [], left = sights.map(() => []), walls = [];
  const inMm = (p) => p.map((v, k) => v * 1000 + spec.gripOriginMm[k]);
  try {
    // Carried, so that a model its caller has yet to finish is neither looked through nor finished here.
    carry(() => {
      const gun = buildMp5({ spec });
      laid.push(...sights.map(gun.facesOf));
      finish({ height: -0.01, reach: 0.02, floor: false });
    }, STATIC);
    const own = laid.map((faces) => new Set(faces.flatMap((points) => points.slice(2).map((p, k) => [points[0], points[k + 1], p].join()))));
    for (let i = from; i < vertices.length; i += 42) {
      const triangle = [0, 14, 28].map((corner) => vertices.slice(i + corner, i + corner + 3)), name = triangle.join();
      (left[own.findIndex((names) => names.has(name))] ?? walls).push(triangle.map(inMm));
    }
  } finally {
    vertices.length = from;
  }

  const span = (points) => [0, 1, 2].map((k) => [Math.min(...points.map((p) => p[k])), Math.max(...points.map((p) => p[k]))]);
  const tipOf = (points) => { const top = Math.max(...points.map((p) => p[1])); return points.filter((p) => p[1] > top - 0.01); };
  const [rear, front] = [(points) => points, tipOf].map((aimedAt, i) => {
    const was = aimedAt(laid[i].flat().map(inMm)), is = aimedAt(left[i].flat());
    // Each corner once: however many faces meet there, the middle of a ring of any number of sides is its axis.
    const at = mean([...new Map(was.map((p) => [p.map((v) => Math.round(v * 1000)).join(), p])).values()]);
    const lost = span(was).map(([lo, hi], k) => { const [low, high] = span(is)[k]; return [low - lo, high - hi]; });
    return { at, halfDepth: (span(was)[2][1] - span(was)[2][0]) / 2, heightMm: at[1] + (lost[1][0] + lost[1][1]) / 2, lostMm: Math.max(...lost.flat().map(Math.abs)) };
  });
  const dir = unit(sub(front.at, rear.at)), eye = sub(rear.at, scale(dir, eyeReliefMm)), end = add(front.at, scale(dir, front.halfDepth));
  const [apart, rim] = [walls, left[0]].map((triangles) => triangles.map((triangle) => segmentToTriangle(eye, end, triangle)));
  const within = (distances, mm) => distances.filter((d) => !(d > mm)).length;
  const found = {
    sightRadiusMm: front.at[2] - rear.at[2], rearHeightMm: rear.heightMm, frontHeightMm: front.heightMm, heightDeltaMm: front.heightMm - rear.heightMm,
    lostMm: Math.max(rear.lostMm, front.lostMm), rayHits: within([...apart, ...rim], 1e-6), corridorHits: within(apart, corridorMm),
    clearanceMm: Math.min(...apart), apertureMm: Math.min(...rim), hoodMm: Math.min(...walls.map((triangle) => segmentToTriangle(front.at, front.at, triangle))),
    apertureTriangles: left[0].length, postTriangles: left[1].length, walls: walls.length,
  };
  const open = found.rayHits === 0 && found.corridorHits === 0 && found.apertureMm >= corridorMm;
  return { ...found, ok: Math.abs(found.heightDeltaMm) < 0.005 && found.lostMm < 0.005 && open };
}

// --- In the hands. ---

/** How thick a refined hand is from the middle of its palm to what it lies on, metres: bare, and in a glove. */
const PALM = { bare: 0.0205, gloved: 0.0245 };
/** How far the fist is turned up from square to the grip, degrees: square to it the trigger finger would run under the guard, and
    the root of the thumb, which has to pass under the endcap to come round the grip, would be level with it. */
const FIST_TURN = 16;
/** The height of the handguard's underside at `z`. */
const guardFootAt = ({ stations }, z) => along(stations.map(({ z: at, half }) => [at, half[0][1]]), z);

/** The gun in the right hand, and in the left if `opts.left` says so, as `seated` of arms.mjs takes it. */
export function holdMp5(opts, { spec = MP5_SPEC, gunScale = 1.0 } = {}) {
  const build = () => buildMp5({ spec, scale: gunScale });
  const [, gy, gz] = spec.gripOriginMm;
  const before = ARMS._mp5;
  ARMS._mp5 = { build, second: scale([0, spec.handguard.axisY - gy, spec.supportHandZ - gz], gunScale / 1000), lean: spec.grip.leanDeg + FIST_TURN };
  try {
    const grip = rightHand('_mp5', opts.fist);
    const { rows } = seated('_mp5', opts);
    return { rows, hold: () => carry(build, on1('hand_r'), grip.by, grip.turn) };
  } finally {
    if (before === undefined) delete ARMS._mp5;
    else ARMS._mp5 = before;
  }
}

/** Two stances for refined hands: low and ready with bare hands, and aimed from the shoulder in gloves. */
export function mp5Holds({ spec = MP5_SPEC, gunScale = 1.0 } = {}) {
  const { handguard, sights, supportHandZ, trigger, grasp: { low, aimed }, gripOriginMm: [, gy, gz] } = spec;
  const size = gunScale / 1000;
  const guardR = (handguard.axisY - guardFootAt(handguard, supportHandZ)) * size;
  // The palm lies on the trigger housing, which is broader than the grip under it.
  const wall = trigger.housing.halfWidth * size;
  return {
    'mp5, low': holdMp5({
      clip: 'Idle_Loop',
      bends: { spine_01: [2, -8, 0], spine_02: [3, -8, 0], neck_01: [0, 8, 0], Head: [0, 10, 0] },
      at: [-0.126, 1.180, 0.250], aim: [22, 20, 0], elbow: [-0.7, -0.1, 0],
      ...low.right, fist: add(low.right.fist, [0, wall + PALM.bare, 0]),
      left: { ...low.left, off: guardR + PALM.bare + low.left.off, elbow: [0.5, -0.7, 0] },
    }, { spec, gunScale }),
    'mp5, aimed': holdMp5({
      ...sighted(aimed, [(sights.y - gy) * size, (sights.apertureZ - gz) * size]), elbow: [-1, -0.35, -0.20],
      ...aimed.right, fist: add(aimed.right.fist, [0, wall + PALM.gloved, 0]),
      left: { ...aimed.left, off: guardR + PALM.gloved + aimed.left.off, elbow: [0.6, -1, 0] },
    }, { spec, gunScale }),
  };
}

// --- On show. ---

/** Where a rest goes under the gun, metres from its grip, under the handguard and under the drawn-out rails, at the shares
    of each that `REST_AT` gives. `half` is how far a rest reaches fore and aft, over which it must clear a belly that slopes. */
function rests({ gripOriginMm: [, gy, gz], handguard, stock: { rail, flange } }, gunScale, half) {
  const size = gunScale / 1000, [rear, front] = [handguard.stations[0].z, handguard.stations.at(-1).z];
  const places = [
    [rear + (front - rear) * REST_AT[0], (z) => guardFootAt(handguard, z), Math.max(...handguard.stations.flatMap(({ half: side }) => side.map(([x]) => x)))],
    [flange.z[0] + (flange.z[1] - flange.z[0]) * REST_AT[1], () => Math.min(...rail.outline.map(([, y]) => y)), Math.max(...flange.x)],
  ];
  return places.map(([z, footAt, wide]) => ({ z: (z - gz) * size, y: (Math.min(...[-1, 1].map((s) => footAt(z + s * half / size))) - gy) * size, wide: wide * size }));
}
/** Clear of the magazine and the trigger guard, and of the loop and the pad. */
const REST_AT = [0.55, 0.45];

/** A stand open all round: the gun level on two forks over a low plinth, its bore `boreY` metres up and its muzzle toward +z. */
export function mp5DisplayStand({ spec = MP5_SPEC, gunScale = 1.0, boreY = 1.30 } = {}) {
  seed('mp5-stand');
  const timber = stuff(0x6b5a45, { shift: 0.08 }), plinth = stuff(0x55493b, { shift: 0.08 }), iron = stuff(0x2f2e2c, { shift: 0.06 });
  const gripY = boreY + spec.gripOriginMm[1] * gunScale / 1000;
  carry(() => buildMp5({ spec, scale: gunScale }), STATIC, [0, gripY, 0]);
  const at = rests(spec, gunScale, 0.010), middle = (at[0].z + at[1].z) / 2, reach = (at[0].z - at[1].z) / 2;
  hull(block([0, 0.045, middle], [0.17, 0.045, reach + 0.16]), STATIC, plinth);
  hull(block([0, 0.110, middle], [0.05, 0.022, reach + 0.05]), STATIC, timber);
  for (const { z, y, wide } of at) {
    const seat = gripY + y, arm = wide + 0.006;
    hull(block([0, (seat - 0.018 + 0.09) / 2, z], [0.014, (seat - 0.018 - 0.09) / 2, 0.014]), STATIC, timber);
    hull(block([0, seat - 0.0105, z], [arm + 0.008, 0.010, 0.010]), STATIC, iron);
    // Low, to leave the gun in view.
    for (const s of [-1, 1]) hull(block([s * (arm + 0.004), seat, z], [0.004, 0.012, 0.008]), STATIC, iron);
  }
  return finish({ height: -0.01, reach: 0.12, dark: 0.48 });
}

/** A board of planks with the gun's right side above and its left side below, and a third standing askew on the bench. */
export function mp5Bench({ spec = MP5_SPEC, gunScale = 1.0 } = {}) {
  seed('mp5-bench');
  const plank = stuff(0x909082, { shift: 0.08, dirt: 0x7c7666, soiled: (at) => (at[1] < 0.72 ? 0.65 : 0) }), post = stuff(0x5a4938, { shift: 0.12 });
  const top = stuff(0x7c684d, { shift: 0.10 }), iron = stuff(0x36302a, { shift: 0.08 });
  const rows = 7, low = 0.62, high = 0.24;
  for (let i = 0; i < rows; i++) hull(moved(block([0, 0, 0], [0.86, high / 2 - 0.004, 0.018]), [0, low + (i + 0.5) * high, -0.022], [0, 0, 0.2 * (i % 2 ? 1 : -1)]), STATIC, plank);
  for (const x of [-0.70, 0, 0.70]) hull(block([x, 1.16, -0.075], [0.045, 1.16, 0.038]), STATIC, post);
  hull(block([0, 0.66, 0.34], [0.90, 0.030, 0.36]), STATIC, top);
  for (const x of [-0.78, 0.78]) for (const z of [0.06, 0.62]) hull(block([x, 0.315, z], [0.038, 0.315, 0.038]), STATIC, post);

  const build = () => buildMp5({ spec, scale: gunScale }), size = gunScale / 1000;
  const at = rests(spec, gunScale, 0.010);
  // The gun's length runs from its butt to its muzzle, uneven about the grip: each is hung by the middle of it.
  const middle = ((Math.min(...spec.stock.ribs.line.map(([, z]) => z)) + spec.barrel.crown.z) / 2 - spec.gripOriginMm[2]) * size;
  // Far enough off the board for what stands out on either side: the knob of the cocking handle, the selectors.
  const { end, r } = spec.cocking.knob, wide = Math.max(...at.map((rest) => rest.wide), (end[0] + r) * size, Math.max(...spec.trigger.selector.hub.out) * size) + 0.018;
  for (const [y, side] of [[2.02, 1], [1.56, -1]]) {
    carry(build, STATIC, [-side * middle, y, wide], [0, side * 90, 0]);
    for (const rest of at) hull(block([-side * middle + side * rest.z, y + rest.y - 0.0095, wide / 2 + 0.008], [0.009, 0.009, wide / 2 + 0.012]), STATIC, iron);
  }
  // Askew on two short forks, its muzzle toward whoever looks.
  const toe = spec.magazine.spine.at(-1)[1] - spec.magazine.floorplate.down;
  const yaw = 62, deck = 0.69, lift = deck + 0.03 - (toe - spec.gripOriginMm[1]) * size;
  const c = Math.cos(yaw * DEG), s = Math.sin(yaw * DEG), foot = [-s * middle, 0.36 - c * middle];
  carry(build, STATIC, [foot[0], lift, foot[1]], [0, yaw, 0]);
  for (const { z, y, wide: half } of at) {
    const seat = lift + y, arm = half + 0.006;
    const stand = (points) => moved(points, [foot[0] + s * z, 0, foot[1] + c * z], [0, yaw, 0]);
    hull(stand(block([0, deck + 0.008, 0], [0.05, 0.010, 0.035])), STATIC, iron);
    hull(stand(block([0, (seat - 0.02 + deck) / 2, 0], [0.009, (seat - 0.02 - deck) / 2, 0.009])), STATIC, iron);
    hull(stand(block([0, seat - 0.014, 0], [arm + 0.008, 0.0135, 0.010])), STATIC, iron);
    for (const side of [-1, 1]) hull(stand(block([side * (arm + 0.004), seat + 0.004, 0], [0.004, 0.016, 0.008])), STATIC, iron);
  }
  return finish({ height: -0.01, reach: 0.16 });
}

function logBlueprint(gun, mesh) {
  const { overall: o, parts } = gun.stats();
  const span = ([a, b]) => `[${a.toFixed(1)}..${b.toFixed(1)}]`;
  console.log(`mp5 blueprint (mm): OAL=${o.length.toFixed(1)} x=${span(o.x)} y=${span(o.y)} z=${span(o.z)} solids=${o.solids} flipped=${o.flippedSolids} `
    + `boundary=${o.boundaryEdges} nonManifold=${o.nonManifoldEdges} zeroVol=${o.zeroVolumeSolids} rawTris=${o.triangles} finalTris=${mesh.count / 3}`);
  for (const [name, p] of Object.entries(parts)) console.log(`  ${name.padEnd(18)} tris=${String(p.triangles).padStart(4)} x=${span(p.x)} y=${span(p.y)} z=${span(p.z)}`);
}

/** Stage `mp5` for `figures.mjs`: the gun alone, its stand, both stances and the bench. */
export function mp5() {
  stance(pose('Idle_Loop', 0));
  const gun = buildMp5();
  const alone = finish({ height: -0.01, reach: 0.10, dark: 0.48, floor: false });
  logBlueprint(gun, alone);
  const holds = mp5Holds(), low = holds['mp5, low'], aimed = holds['mp5, aimed'];
  const models = {
    mp5: alone,
    'mp5 stand': mp5DisplayStand(),
    'mp5 low': farmHand([low.rows], { hold: low.hold, handStyle: 'refined' }),
    'mp5 aimed': soldier([aimed.rows], { hold: aimed.hold, handStyle: 'refined' }),
    'mp5 bench': mp5Bench(),
  };
  const show = [
    [models.mp5, 0, 0, 0, 90, 1.0], [models['mp5 stand'], 0, 1.8, 0, 90, 0], [models['mp5 low'], stance(low.rows), 3.6, 0, 0, 0],
    [models['mp5 aimed'], stance(aimed.rows), 5.4, 0, 0, 0], [models['mp5 bench'], 0, 8.0, 0, 0, 0],
  ];
  return { models, show };
}
