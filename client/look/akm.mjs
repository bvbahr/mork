// Millimetre-true blueprint of the Soviet Izhmash AKM (7.62x39, slant brake, laminated birch, Bakelite grip), taken off
// a right and left profile photograph of the real rifle. All dimensions in millimetres from the gunsmith datums:
//   x = 0   symmetry plane (-x = right / ejection port & selector side, +x = left / front sling loop side)
//   y = 0   barrel bore centerline (+y = up)
//   z = 0   receiver front face (+z = muzzle, -z = buttstock)
import {
  STATIC, add, block, carry, cross, dot, finish, hull, mean, moved, on1, pose, scale, seed, stance, stuff, sub, unit, vertices,
} from './modelling.mjs';
import { ARMS, rightHand, seated, sighted } from './arms.mjs';
import { farmHand, soldier } from './gear.mjs';
import { bluedSteel, brushedSteel, createGun, darkCavity, mattePolymer, segmentToTriangle, walnutWood } from './gunsmith.mjs';

const FINISHES = { steel: bluedSteel, bright: brushedSteel, wood: walnutWood, polymer: mattePolymer, cavity: darkCavity };
const DEG = Math.PI / 180;

export const AKM_SPEC = {
  name: 'Izhmash AKM 7.62x39 (1:1)',
  // The middle of the fist round the grip: what a hand, a peg or a stand places the rifle by.
  gripOriginMm: [0, -84, -222],

  materials: {
    receiver: { kind: 'steel', hex: 0x45484d, bevelHex: 0x62666c, shift: 0.010 },
    cover: { kind: 'steel', hex: 0x3f403d, bevelHex: 0x585a55, shift: 0.012 },
    steel: { kind: 'steel', hex: 0x4a4d51, bevelHex: 0x6a6e73, knurlDark: 0x202326, shift: 0.012 },
    barrel: { kind: 'steel', hex: 0x3b3d40, bevelHex: 0x5a5d61, shift: 0.012 },
    small: { kind: 'steel', hex: 0x2b2d30, bevelHex: 0x484b4f, shift: 0.012 },
    pin: { kind: 'steel', hex: 0x5a5c5e, bevelHex: 0x7c7f82, shift: 0.012 },
    bare: { kind: 'bright', hex: 0x74767a, bevelHex: 0x92959a },
    magazine: { kind: 'steel', hex: 0x5f6a75, bevelHex: 0x7d8993, knurlDark: 0x363e47, shift: 0.010 },
    wood: { kind: 'wood', hex: 0xb05b1a, grainHex: 0x823d15, bevelHex: 0xbe7434, grooveHex: 0x4a1d0d, shift: 0.030 },
    bakelite: { kind: 'polymer', hex: 0x8e4720, bevelHex: 0xa85c2c, grooveHex: 0x5a2010, shift: 0.020 },
    checkering: { kind: 'polymer', hex: 0x945020, bevelHex: 0x985422, grooveHex: 0x8a4a1e, shift: 0.020 },
    cavity: { kind: 'cavity', hex: 0x0c0c0d },
  },

  /** The line of sight, level with the bore: from the rear edge of the notch, flush with its shoulders, to the post's tip. */
  sights: { y: 48.2, notchZ: -29, postZ: 349 },

  muzzle: {
    collar: { sides: 10, stations: [{ z: 355.4, r: 10.6 }, { z: 359.4, r: 10.6 }] },
    // [height over the cut's low side, z]: a cut turned to the right, so that its lip stands low on the left.
    brake: {
      sides: 12, cutTurnDeg: 28, cut: [[8.0, 374.5], [4.6, 376.2], [-4.6, 390.5], [-8.0, 390.5]],
      outer: [[358.8, 7.4], [362.6, 7.4], [363.8, 8.0]], frontR: 8.0, bore: { z: 366.0, r: 4.4, frontR: 6.2 },
    },
  },

  barrel: {
    sides: 10,
    // From inside the handguard, which hides the rest of it.
    stations: [{ z: 120, r: 8.4 }, { z: 169.4, r: 8.4 }, { z: 170.4, r: 7.1 }, { z: 357, r: 7.1 }],
    rod: { y: -12.9, r: 1.7, z: [146, 351], sides: 5 },
  },

  frontSight: {
    collar: { sides: 10, z: [333.4, 355.6], r: 9.3 },
    tower: {
      halfWidth: 7.6, bevel: 1.0, outline: [[333.4, 5.0, 8.2], [339.0, 38.4], [354.4, 38.4], [355.6, 5.0, 8.2]],
      window: [[339.8, 16.4], [341.8, 13.6], [350.2, 13.6], [352.2, 16.4], [351.8, 21.4], [349.4, 24.0], [342.8, 24.0], [340.4, 21.4]],
    },
    // A ring about the post, open over it: `gapDeg` to each side of straight up.
    ears: { y: 42.2, r: 9.0, rInner: 6.5, gapDeg: 34.7, sectors: 7, rear: [[33.0, 340.0], [49.6, 343.4]], front: [[33.0, 353.9], [46.0, 353.6], [49.6, 351.8]] },
    drum: { z: 348.0, y: 33.2, r: 4.7, x: [-8.9, 8.9], sides: 8 },
    post: { r: 1.1, y0: 40, sides: 6, base: { r: 3.0, y0: 37, y1: 42.0, sides: 6 } },
    foot: { halfWidth: 5.4, outline: [[338.0, -5.0], [343.4, -13.2], [345.8, -14.6], [353.8, -14.6], [355.8, -12.4], [355.8, -5.0]] },
  },

  gas: {
    axisY: 24.4,
    tube: {
      flutes: { count: 6, depth: 1.5 },
      stations: [{ z: 41, r: 9.4 }, { z: 162.6, r: 8.7 }, { z: 166.4, r: 8.7, fluted: true }, { z: 201, r: 8.7, fluted: true }, { z: 205, r: 8.0 }, { z: 213, r: 7.6 }],
    },
    collar: { sides: 10, z: [236.4, 262.6], r: 9.0 },
    // The socket of the gas tube, its front cut off down the 45 degree slope of the block: [y, z].
    socket: { sides: 10, r: 8.3, rearZ: 211, front: [[32.7, 235.4], [16.1, 245.4]], lip: { z: [210.2, 213.4], r: 8.9 } },
    riser: { halfWidth: 6.2, bevel: 0.9, outline: [[221, 20], [226, 16.2], [231.6, 13.4], [236.8, 6], [262.2, 6], [262.2, 9.4], [255.6, 10.6], [250, 13.0], [245.4, 17.4], [241.4, 23.4], [236, 24.4]] },
    ledge: { x: [-5.6, 5.6], y: [-11.0, -5.0], z: [236.6, 252.4] },
    lug: { x: [-5.2, 5.2], y: [-17.4, -5.0], z: [253.8, 262.4], bevel: 1.0 },
  },

  // Sections are half of each, [x, y] from the top, where the two handguards meet, or from their foot.
  handguard: {
    axisY: -5,
    lower: [
      // Let into the receiver's front, so that no slit shows between them.
      { z: -1.2, half: [[15.4, 11.6], [18.6, 6.0], [18.6, -14.0], [15.0, -24.6], [6.5, -28.6]] },
      { z: 14, half: [[15.4, 11.8], [19.4, 6.0], [19.4, -16.0], [15.4, -26.6], [6.5, -33.6]] },
      { z: 27, half: [[15.4, 11.8], [19.6, 6.0], [19.6, -15.0], [15.2, -25.0], [6.5, -31.6]] },
      { z: 44, half: [[15.4, 11.6], [20.0, 4.6], [20.0, -14.0], [15.2, -21.4], [6.5, -26.2]] },
      { z: 56, half: [[15.4, 11.4], [25.2, 1.6], [25.2, -11.6], [15.6, -20.6], [6.5, -25.5]] },
      { z: 109, half: [[15.4, 11.2], [25.0, 1.6], [25.0, -11.0], [15.4, -19.6], [6.5, -24.0]] },
      { z: 121, half: [[15.4, 11.0], [19.8, 4.4], [19.8, -12.6], [15.0, -19.2], [6.5, -23.5]] },
      { z: 151.2, half: [[15.4, 10.8], [19.4, 4.2], [19.4, -12.0], [14.6, -18.2], [6.5, -22.2]] },
    ],
    upper: [
      { z: 52.0, half: [[18.4, 14.6], [19.8, 20.6], [17.6, 29.6], [11.4, 36.6], [4.0, 39.6]] },
      { z: 151.4, half: [[18.0, 14.6], [19.2, 20.2], [17.0, 28.6], [11.0, 35.2], [4.0, 38.0]] },
    ],
    rearFerrule: [
      { z: 47.0, half: [[18.2, 14.0], [19.4, 20.4], [17.4, 29.2], [11.2, 36.2], [4.0, 39.2]] },
      { z: 52.8, half: [[18.8, 14.0], [20.3, 20.4], [18.0, 29.9], [11.7, 37.1], [4.1, 40.1]] },
    ],
    frontFerrule: [
      { z: 150.8, half: [[18.5, 13.0], [19.8, 20.2], [17.5, 29.0], [11.4, 35.8], [4.1, 38.6]] },
      { z: 157.8, half: [[17.9, 13.0], [19.1, 20.2], [16.9, 28.6], [11.0, 35.0], [4.0, 37.6]] },
    ],
    retainer: [
      { z: 150.6, half: [[16.0, 12.4], [20.0, 4.6], [20.0, -12.4], [15.1, -18.8], [6.8, -22.8]] },
      { z: 158.8, half: [[15.4, 12.4], [19.3, 4.4], [19.3, -12.0], [14.6, -18.0], [6.6, -21.4]] },
    ],
    seam: { x: [-14.6, 14.6], y: [9.0, 16.4], z: [42.0, 151.6] },
    // On the left side only.
    sling: { lug: { x: [18.4, 22.6], y: [-11.4, -5.6], z: [152.2, 157.6] }, x: 21.4, wireR: 1.5, loop: [[151.6, -9.0], [158.2, -9.0], [163.4, -21.0], [160.4, -30.4], [151.4, -30.4], [147.4, -21.0]] },
  },

  rearSight: {
    block: {
      halfWidth: 12.4, bevel: 1.1, channelHalf: 6.6,
      outline: [
        [-19.5, 9.0], [-19.5, 36.4], [4.0, 38.2, 11.8], { z: 17.4, y: 39.2, sill: true, w: 10.6 }, { z: 19.8, y: 45.6, floor: 39.2, w: 10.2 }, { z: 23.4, y: 47.3, floor: 39.2, w: 10.2 },
        { z: 27.0, y: 45.6, floor: 39.2, w: 10.2 }, [30.4, 43.6, 10.6], [34.4, 45.6, 10.6], [38.8, 45.2, 10.6], [42.6, 41.4, 11.4], [42.6, 9.0],
      ],
    },
    trunnion: { halfWidth: 14.4, bevel: 0.8, outline: [[-18.8, 1.0], [0.6, 1.0], [0.6, 15.6], [-18.8, 20.0]] },
    // The lever that locks the gas tube, on the right, its pin through to the left.
    lock: { pin: { z: 37.2, y: 37.6, r: 4.6, x: [-14.8, 13.4], sides: 8 }, lever: { x: -13.4, halfWidth: 1.2, outline: [[29.8, 37.4], [33.6, 30.6], [37.0, 32.0], [41.6, 36.0], [36.0, 42.0]] } },
    leaf: {
      halfWidth: 5.8, bevel: 0,
      // The rim but for the range marks, cut across its top.
      outline: [[-26.4, 45.0], [-26.4, 41.2], [10.0, 41.0], [24.0, 40.6], [26.2, 43.0], [24.6, 45.4], [13.6, 45.8], [12.0, 45.0]],
      marks: { first: 7.6, pitch: -4.0, count: 6, width: 1.7, depth: 1.3 },
      pin: { z: 23.4, y: 43.4, r: 2.2, x: [-10.9, 10.9], sides: 6 },
    },
    notch: { halfWidth: 1.5, depth: 2.5, floorHalf: 0.8, blade: { halfWidth: 6.4, foot: 40.2, thick: 3.6, corner: 1.2 } },
    slider: { bridge: { x: [-8.6, 8.6], y: [40.0, 46.0], z: [-22.8, -17.2] }, knob: { z: -20.0, y: 44.4, r: 4.0, x: [7.0, 11.2], sides: 8 } },
  },

  receiver: {
    // Its depth grows toward the butt. The core lies `skin` under the flanks, whose dimples are cut through to it.
    halfWidth: 16.25, skin: 1.1, corner: 3.4,
    front: { z: 0, yTop: 5.6, yBot: -27.6 }, rear: { z: -254.6, yTop: 2.4, yBot: -38.6 },
    dimple: [[-89.4, -18.0], [-87.2, -21.4], [-83.6, -22.6], [-74.6, -22.6], [-71.0, -21.4], [-68.8, -18.0], [-71.0, -14.6], [-74.6, -13.4], [-83.6, -13.4], [-87.2, -14.6]],
    rivets: [
      { z: -9.5, y: 10.0, r: 3.3, x: [-15.4, 15.4], sides: 8 }, { z: -9.5, y: -1.7, r: 2.9, x: [-17.3, 17.3], sides: 6 }, { z: -26.8, y: -1.7, r: 2.9, x: [-17.3, 17.3], sides: 6 },
      { z: -57.2, y: -18.0, r: 2.8, x: [-17.3, 17.3], sides: 6 }, { z: -214.5, y: -14.4, r: 2.8, x: [-17.3, 17.3], sides: 6 }, { z: -238.6, y: -1.8, r: 2.8, x: [-17.3, 17.3], sides: 6 },
      // The axis pins of the hammer, the trigger and the safety sear, and the end of the selector's own.
      { z: -115.6, y: -15.6, r: 2.6, x: [-17.1, 17.1], sides: 6 }, { z: -133.0, y: -22.6, r: 3.0, x: [-16.9, 17.1], sides: 6 }, { z: -172.0, y: -29.0, r: 3.0, x: [-16.9, 17.1], sides: 6 },
      { z: -194.0, y: -7.6, r: 2.6, x: [12.0, 17.0], sides: 6 },
    ],
    carrier: { x: [-13.0, 4.0], y: [1.0, 14.6], z: [-94.6, -18.0] },
    slot: { x: [-11.4, 4.0], y: [1.0, 24.6], z: [-96.4, -18.2] },
    // Each station out along the handle, to a hook that turns up: its ends along the bore and its heights.
    chargingHandle: [{ x: -10.0, z: [-27.0, -19.8], y: [5.4, 12.6] }, { x: -21.0, z: [-26.4, -20.2], y: [6.0, 12.4] }, { x: -29.0, z: [-27.4, -19.6], y: [6.2, 17.6] }, { x: -35.0, z: [-26.6, -20.4], y: [9.0, 22.0] }],
  },

  cover: {
    // Each section from its left foot over the top, then from its right one: the port cuts the right side short.
    sections: [
      { z: -18.4, left: [[13.9, 1.0], [14.2, 13.0], [12.4, 23.0], [7.6, 30.8], [2.6, 33.8]], right: [[11.8, 22.6], [12.8, 23.4], [12.4, 25.4], [7.6, 30.8], [2.6, 33.8]] },
      { z: -88.0, left: [[13.9, 1.0], [14.2, 13.0], [12.4, 23.0], [7.6, 30.8], [2.6, 33.8]], right: [[11.8, 22.6], [12.8, 23.4], [12.4, 25.4], [7.6, 30.8], [2.6, 33.8]] },
      { z: -96.0, left: [[13.9, 1.0], [14.2, 13.0], [12.4, 23.0], [7.6, 30.8], [2.6, 33.8]], right: [[13.9, 1.0], [14.2, 13.0], [12.4, 23.0], [7.6, 30.8], [2.6, 33.8]] },
      { z: -225.0, left: [[13.9, 0.0], [14.2, 13.0], [12.4, 23.0], [7.6, 31.0], [2.6, 34.0]], right: [[13.9, 0.0], [14.2, 13.0], [12.4, 23.0], [7.6, 31.0], [2.6, 34.0]] },
      { z: -238.0, left: [[13.9, 0.0], [14.0, 10.0], [11.8, 17.4], [7.2, 21.8], [2.6, 23.4]], right: [[13.9, 0.0], [14.0, 10.0], [11.8, 17.4], [7.2, 21.8], [2.6, 23.4]] },
      { z: -249.4, left: [[13.4, 0.0], [13.4, 3.4], [11.0, 4.8], [7.0, 5.6], [2.6, 6.0]], right: [[13.4, 0.0], [13.4, 3.4], [11.0, 4.8], [7.0, 5.6], [2.6, 6.0]] },
    ],
    // Pressed out along it: `out` from the plane through `at`, which faces `faceDeg` up from its side.
    ribs: [
      { side: 1, at: [14.1, 11.4], faceDeg: 0, half: 1.6, out: 1.3, z: [-233.0, -77.0] }, { side: -1, at: [14.1, 11.4], faceDeg: 0, half: 1.6, out: 1.3, z: [-233.0, -179.0] },
      { side: 1, at: [10.0, 27.0], faceDeg: 31.5, half: 1.6, out: 1.3, z: [-221.0, -24.0] }, { side: -1, at: [10.0, 27.0], faceDeg: 31.5, half: 1.6, out: 1.3, z: [-221.0, -101.0] },
    ],
    // The end of the recoil spring's guide rod, out through the rear slope.
    button: { halfWidth: 5.0, outline: [[-234.0, 7.0], [-250.0, 7.0], [-250.4, 12.6], [-246.0, 18.8], [-240.6, 20.8], [-234.0, 20.8]] },
  },

  // On the right side only.
  selector: {
    hub: { z: -194.0, y: -7.6, r: 5.4, x: [-19.8, -14.0], sides: 8 },
    lever: {
      x: -17.2, halfWidth: 1.0,
      outline: [[-202.6, -7.6], [-200.6, -13.8], [-195.6, -16.8], [-190.0, -15.6], [-160.0, -9.2], [-94.6, 4.6], [-93.0, 6.4], [-93.0, 11.4], [-98.0, 12.6], [-164.6, 12.6], [-172.8, 3.4], [-186.0, 2.6], [-198.6, -0.4]],
    },
    rib: { x: -18.4, halfWidth: 0.7, outline: [[-191.0, -15.2], [-113.0, 1.4], [-113.0, 3.4], [-191.0, -13.0]] },
    // Bent out at the front of it, for the finger.
    tab: { x: -20.2, halfWidth: 2.8, outline: [[-110.6, 2.6], [-98.0, 5.2], [-98.0, 9.8], [-110.6, 9.8]] },
  },

  trigger: {
    base: { halfWidth: 9.0, outline: [[-186.0, -33.6], [-186.0, -37.6], [-108.6, -34.4], [-108.6, -30.4]] },
    // [z, y] round the bow, from the magazine catch back to the grip.
    guard: { width: 15.0, thick: 2.0, path: [[-130.6, -33.0], [-130.8, -58.6], [-135.0, -63.6], [-143.0, -65.2], [-173.0, -65.6], [-180.4, -61.8], [-183.4, -54.4], [-183.6, -35.0]] },
    // [z, y, width, thickness] down its curve.
    blade: { width: 7.0, thick: 3.4, path: [[-163.6, -33.0, 1, 1.2], [-167.8, -39.0, 1, 1.1], [-169.0, -45.0, 1, 1], [-167.2, -50.6, 1, 0.9], [-163.0, -55.0, 1, 0.8], [-157.4, -57.6, 1, 0.6]] },
    // The two ears that shield the magazine catch, and the catch between them, its paddle down behind the magazine.
    ears: { x: 7.4, halfWidth: 1.3, outline: [[-131.0, -32.0], [-112.4, -31.0], [-112.4, -51.6], [-115.8, -56.6], [-120.6, -58.2], [-131.0, -58.2]] },
    catch: {
      pin: { z: -121.0, y: -48.6, r: 2.0, x: [-9.6, 9.6], sides: 6 }, nose: { x: [-5.4, 5.4], y: [-41.6, -31.0], z: [-116.0, -104.6] },
      paddle: { width: 11.2, thick: 3.2, path: [[-115.4, -34.0, 1, 1.2], [-119.2, -47.0, 1, 1.2], [-119.4, -58.0, 1, 1], [-121.2, -69.6, 1, 0.7]] },
    },
  },

  // Two circles, [z, y] centres, about which the spine and the front run, each from inside the well to the toe.
  magazine: {
    spine: { centre: [139.3, 10.2], r: 248.8, fromDeg: 4.0, toDeg: 56.0 }, front: { centre: [121.0, 2.1], r: 172.2, fromDeg: 4.0, toDeg: 58.6 },
    steps: 6, plainFrom: 0.865,
    // Half its section, [share of the way forward, x]: pressed ribs, then the step to the narrower front.
    side: [[0, 10.4], [0.04, 12.8], [0.15, 12.8], [0.185, 11.2], [0.27, 12.8], [0.31, 12.8], [0.345, 11.2], [0.43, 12.8], [0.47, 12.8], [0.505, 11.2], [0.59, 12.8], [0.72, 12.8], [0.75, 10.8], [1, 9.8]],
    channels: [2, 3, 5, 6, 8, 9, 11],
    // The seam down the spine stands proud of it.
    seam: { width: 6.0, thick: 3.0, out: 0.2, fromDeg: 8.4 },
    // Pressed across the foot, [share down the toe's last step, from, to]: shares of the way forward.
    crossRibs: [{ down: 0.12, from: 0.16, to: 0.70 }, { down: 0.60, from: 0.16, to: 0.70 }], crossRib: { half: 1.0, out: 0.9 },
    floorplate: { corner: 2.4, up: 1.4, down: 1.8, over: 0.9, halfWidth: 13.4 },
  },

  // Each ring from its back to its front strap, [z, y]; `round` is the section, [share of the way forward, share of w].
  grip: {
    ferrule: { corner: 3.2, rings: [{ y: [-34.0, -32.0], z: [-240.8, -185.0], w: 14.2 }, { y: [-41.6, -39.6], z: [-240.8, -185.0], w: 14.2 }] },
    round: [[0, 0.44], [0.13, 0.86], [0.42, 1.0], [0.80, 0.90], [1, 0.46]],
    rings: [
      { back: [-238.4, -41.0], front: [-186.0, -39.0], w: 13.2 }, { back: [-239.2, -44.6], front: [-184.8, -42.8], w: 14.6 },
      { back: [-235.6, -50.6], front: [-184.9, -53.6], w: 14.4 }, { back: [-234.6, -57.0], front: [-196.0, -61.6], w: 13.8 },
      { back: [-236.8, -66.4], front: [-198.8, -70.0], w: 13.8 }, { back: [-252.4, -112.0], front: [-214.8, -116.6], w: 14.4 },
      { back: [-254.2, -119.4], front: [-214.2, -124.0], w: 15.2 }, { back: [-249.2, -127.8], front: [-213.6, -131.2], w: 14.6 },
      { back: [-242.6, -131.4], front: [-218.4, -135.2], w: 12.2 },
    ],
    // The ring that the checkered panel runs down from, and into how many rows; null for a smooth grip.
    checkered: { from: 4, rows: 5 }, leanDeg: 70,
  },

  stock: {
    stations: [
      { z: -253.4, yTop: 5.0, yBot: -40.8, topW: 9.6, upperW: 15.6, lowerW: 14.6, botW: 9.6 },
      { z: -284.0, yTop: 0.4, yBot: -46.4, topW: 9.4, upperW: 15.8, lowerW: 14.8, botW: 9.8 },
      { z: -303.0, yTop: -5.8, yBot: -50.8, topW: 9.2, upperW: 16.0, lowerW: 15.0, botW: 10.0 },
      { z: -318.0, yTop: -8.2, yBot: -54.4, topW: 9.2, upperW: 16.2, lowerW: 15.4, botW: 10.2 },
      { z: -331.0, yTop: -6.6, yBot: -57.8, topW: 9.4, upperW: 16.4, lowerW: 15.8, botW: 10.4 },
      { z: -343.0, yTop: -3.4, yBot: -61.0, topW: 9.6, upperW: 16.8, lowerW: 16.2, botW: 10.8 },
      { z: -479.8, yTop: -3.0, yBot: -97.8, zBotShift: -4.8, topW: 11.4, upperW: 19.6, lowerW: 19.0, botW: 14.0 },
    ],
    buttplate: [
      { z: -479.2, yTop: -2.8, yBot: -98.0, zBotShift: -4.8, topW: 11.8, upperW: 20.0, lowerW: 19.4, botW: 14.4 },
      { z: -483.0, yTop: -3.4, yBot: -98.0, zBotShift: -5.0, topW: 11.8, upperW: 20.0, lowerW: 19.4, botW: 14.4 },
      { z: -484.5, yTop: -6.4, yBot: -95.6, zBotShift: -5.0, topW: 10.4, upperW: 18.2, lowerW: 17.6, botW: 12.8 },
    ],
    // An oval in the plate, a little proud of it.
    trapdoor: { y: -49.0, halfHeight: 18.0, halfWidth: 9.0, sides: 10, proud: 0.7, sunk: 1.4 },
    swivel: { mount: { x: [-5.6, 5.6], y: [-87.6, -82.6], z: [-448.0, -418.0] }, tiltDeg: 14.3, pivot: [-434.0, -86.4], dir: [-3.0, -10.0], loop: [[6.4, 0], [13.6, 6.4], [9.4, 14.4]], wireR: 1.6 },
  },

  /** Where the left hand takes the handguard, from the receiver's front. */
  supportHandZ: 62,
  /** How its girth is met in each stance. The hands, as `seated` of arms.mjs takes them, but for how far off the palms are:
      in `fist` and `off` that is from where a flat palm would lie on the broadest of the grip and on the foot of the handguard.
      And how the soldier gets the lens over the comb, `eyeRelief` metres behind the notch: the mask is wider than the sights
      are high over the stock, so the head leans over it, and the chest turns to bring the shoulder behind the butt. */
  grasp: {
    low: {
      right: { fist: [0.0870, -0.0032, 0.0226], curl: [94.7, 39.6], index: [11.4, 5.9, -16.5], thumbPose: [18.3, 26.7, 85.5, 55.1] },
      left: { fingers: [-0.700, 0.187, 0.689], thumb: [0.693, -0.058, 0.719], off: 0.0014, far: 0.0874, curl: [37.2, 70.7], index: [15.1, 64.2], thumbPose: [5.8, 2.1, -41.8, 15.0] },
    },
    aimed: {
      right: { fist: [0.0765, -0.0030, 0.0219], curl: [100.8, 24.1], index: [11.4, 8.9, -14.7], thumbPose: [14.1, 39.0, 86.5, 61.0] },
      left: { fingers: [-0.645, 0.132, 0.752], thumb: [0.759, -0.004, 0.652], off: 0.0010, far: 0.0886, curl: [29.8, 44.6], index: [7.4, 29.4], thumbPose: [4.5, 0.7, -54.0, 15.3] },
      eyeRelief: 0.258, spine: [4.9, -7.3, 2.4], neck: [12.2, 0, 20], head: [-12.7, 10.3, 8.6],
    },
  },
};

/** The C4 AKM (D-JRN5GJ7WUTY6N7QR): every length and station along the bore as in `AKM_SPEC`, all across it a fifth
    larger, in fewer and bolder facets. Its lower parts hang by as much as the receiver is deeper, so that the hand finds
    the grip and the trigger where it does on the 1:1. */
export const AKM_STYLIZED_SPEC = {
  name: 'Izhmash AKM 7.62x39 (C4 Stylized)',
  gripOriginMm: [0, -91, -222],

  materials: {
    receiver: { kind: 'steel', hex: 0x494c52, bevelHex: 0x6c7077, shift: 0.032 },
    cover: { kind: 'steel', hex: 0x42433f, bevelHex: 0x62645e, shift: 0.032 },
    steel: { kind: 'steel', hex: 0x4d5055, bevelHex: 0x73777c, knurlDark: 0x202326, shift: 0.034 },
    barrel: { kind: 'steel', hex: 0x3b3d40, bevelHex: 0x5f6266, shift: 0.032 },
    small: { kind: 'steel', hex: 0x2b2d30, bevelHex: 0x4c4f53, shift: 0.030 },
    pin: { kind: 'steel', hex: 0x606264, bevelHex: 0x868a8d, shift: 0.028 },
    bare: { kind: 'bright', hex: 0x7a7c80, bevelHex: 0x9a9da2, shift: 0.026 },
    magazine: { kind: 'steel', hex: 0x606b77, bevelHex: 0x84919c, knurlDark: 0x343c45, shift: 0.034 },
    wood: { kind: 'wood', hex: 0xb55e1c, grainHex: 0x8a4217, bevelHex: 0xc67d3a, grooveHex: 0x4a1d0d, shift: 0.046 },
    bakelite: { kind: 'polymer', hex: 0x934a21, bevelHex: 0xad602f, grooveHex: 0x5a2010, shift: 0.036 },
    cavity: { kind: 'cavity', hex: 0x0c0c0d },
  },

  sights: { y: 57.0, notchZ: -29, postZ: 349 },

  muzzle: {
    collar: { sides: 8, stations: [{ z: 355.4, r: 12.8 }, { z: 359.4, r: 12.8 }] },
    brake: {
      sides: 10, cutTurnDeg: 28, cut: [[9.8, 374.5], [5.6, 376.2], [-5.6, 390.5], [-9.8, 390.5]],
      outer: [[358.8, 9.0], [362.6, 9.0], [363.8, 9.8]], frontR: 9.8, bore: { z: 366.0, r: 5.4, frontR: 7.4 },
    },
  },

  barrel: {
    sides: 8,
    stations: [{ z: 120, r: 10.2 }, { z: 169.4, r: 10.2 }, { z: 170.4, r: 8.7 }, { z: 357, r: 8.7 }],
    rod: { y: -15.8, r: 2.5, z: [146, 351], sides: 5 },
  },

  frontSight: {
    collar: { sides: 8, z: [333.4, 355.6], r: 11.4 },
    tower: {
      halfWidth: 9.0, bevel: 1.3, outline: [[333.4, 6.0, 9.8], [339.0, 45.6], [354.4, 45.6], [355.6, 6.0, 9.8]],
      window: [[340.2, 18.6], [342.4, 16.0], [349.8, 16.0], [352.0, 18.6], [351.2, 27.6], [341.0, 27.6]],
    },
    ears: { y: 50.0, r: 11.4, rInner: 7.8, gapDeg: 36, sectors: 6, rear: [[39.0, 340.0], [59.3, 343.4]], front: [[39.0, 353.9], [55.0, 353.6], [59.3, 351.8]] },
    drum: { z: 348.0, y: 39.2, r: 5.8, x: [-10.8, 10.8], sides: 6 },
    post: { r: 2.1, y0: 47, sides: 6, base: { r: 4.2, y0: 43.8, y1: 49.6, sides: 6 } },
    foot: { halfWidth: 6.6, outline: [[338.0, -6.0], [343.4, -15.8], [345.8, -17.8], [353.8, -17.8], [355.8, -15.0], [355.8, -6.0]] },
  },

  gas: {
    axisY: 28.8,
    tube: {
      flutes: { count: 6, depth: 1.9 },
      stations: [{ z: 41, r: 11.4 }, { z: 162.6, r: 10.6 }, { z: 166.4, r: 10.6, fluted: true }, { z: 201, r: 10.6, fluted: true }, { z: 205, r: 9.8 }, { z: 213, r: 9.2 }],
    },
    collar: { sides: 8, z: [236.4, 262.6], r: 11.0 },
    socket: { sides: 8, r: 10.2, rearZ: 211, front: [[39.0, 235.4], [18.6, 245.4]], lip: { z: [210.2, 213.4], r: 10.9 } },
    riser: { halfWidth: 7.6, bevel: 1.1, outline: [[221, 23.6], [226, 19.2], [231.6, 15.8], [236.8, 7.2], [262.2, 7.2], [262.2, 11.6], [255.6, 13.0], [245.4, 20.6], [241.4, 27.6], [236, 28.8]] },
    ledge: { x: [-6.8, 6.8], y: [-13.4, -6.0], z: [236.6, 252.4] },
    lug: { x: [-6.4, 6.4], y: [-20.8, -6.0], z: [253.8, 262.4], bevel: 1.2 },
  },

  handguard: {
    axisY: -6,
    lower: [
      { z: -1.2, half: [[18.2, 13.6], [22.2, 7.0], [22.2, -16.6], [18.0, -29.2], [7.8, -34.0]] },
      { z: 14, half: [[18.2, 13.9], [23.2, 7.0], [23.2, -19.0], [18.4, -31.6], [7.8, -39.6]] },
      { z: 44, half: [[18.2, 13.6], [23.9, 5.4], [23.9, -16.6], [18.2, -25.6], [7.8, -31.2]] },
      { z: 56, half: [[18.2, 13.4], [30.2, 1.8], [30.2, -13.8], [18.6, -24.4], [7.8, -30.2]] },
      { z: 109, half: [[18.2, 13.2], [29.8, 1.8], [29.8, -13.0], [18.4, -23.2], [7.8, -28.4]] },
      { z: 121, half: [[18.2, 13.0], [23.7, 5.2], [23.7, -15.0], [17.9, -22.7], [7.8, -27.8]] },
      { z: 151.2, half: [[18.2, 12.8], [23.2, 5.0], [23.2, -14.2], [17.4, -21.6], [7.8, -26.3]] },
    ],
    upper: [
      { z: 52.0, half: [[21.8, 17.2], [23.4, 24.4], [20.8, 34.9], [13.4, 43.2], [4.8, 46.8]] },
      { z: 151.4, half: [[21.2, 17.2], [22.7, 23.8], [20.1, 33.8], [13.0, 41.6], [4.8, 44.9]] },
    ],
    rearFerrule: [
      { z: 47.0, half: [[21.6, 16.6], [23.0, 24.2], [20.6, 34.6], [13.2, 42.8], [4.8, 46.4]] },
      { z: 52.8, half: [[22.5, 16.6], [24.3, 24.2], [21.6, 35.5], [14.0, 44.1], [5.0, 47.8]] },
    ],
    frontFerrule: [
      { z: 150.8, half: [[22.0, 15.4], [23.7, 23.9], [20.9, 34.4], [13.6, 42.5], [4.9, 45.9]] },
      { z: 157.8, half: [[21.2, 15.4], [22.6, 23.9], [20.0, 33.8], [13.0, 41.4], [4.8, 44.5]] },
    ],
    retainer: [
      { z: 150.6, half: [[19.0, 14.6], [24.1, 5.4], [24.1, -14.8], [18.0, -22.5], [8.2, -27.2]] },
      { z: 158.8, half: [[18.2, 14.6], [23.0, 5.2], [23.0, -14.2], [17.3, -21.3], [7.9, -25.3]] },
    ],
    seam: { x: [-17.4, 17.4], y: [10.6, 19.4], z: [42.0, 151.6] },
    sling: { lug: { x: [22.0, 27.2], y: [-13.6, -6.6], z: [152.0, 157.8] }, x: 25.6, wireR: 2.2, loop: [[151.6, -10.6], [158.2, -10.6], [163.4, -24.8], [160.4, -35.8], [151.4, -35.8], [147.4, -24.8]] },
  },

  rearSight: {
    block: {
      halfWidth: 14.8, bevel: 1.3, channelHalf: 8.0,
      outline: [
        [-19.5, 10.6], [-19.5, 43.0], [4.0, 45.1, 14.1], { z: 17.4, y: 46.3, sill: true, w: 12.6 }, { z: 19.8, y: 53.8, floor: 46.3, w: 12.2 }, { z: 23.4, y: 55.8, floor: 46.3, w: 12.2 },
        { z: 27.0, y: 53.8, floor: 46.3, w: 12.2 }, [30.4, 51.4, 12.6], [34.4, 53.8, 12.6], [38.8, 53.4, 12.6], [42.6, 48.9, 13.6], [42.6, 10.6],
      ],
    },
    trunnion: { halfWidth: 17.2, bevel: 1.0, outline: [[-18.8, 1.2], [0.6, 1.2], [0.6, 18.4], [-18.8, 23.6]] },
    lock: { pin: { z: 37.2, y: 44.4, r: 5.6, x: [-17.8, 16.0], sides: 6 }, lever: { x: -16.0, halfWidth: 1.7, outline: [[29.4, 44.2], [33.4, 35.6], [37.4, 37.4], [42.2, 42.4], [36.0, 50.0]] } },
    leaf: {
      halfWidth: 6.9, bevel: 0,
      outline: [[-26.4, 53.2], [-26.4, 48.6], [10.0, 48.4], [24.0, 47.9], [26.2, 50.8], [24.6, 53.6], [13.6, 54.1], [12.0, 53.2]],
      marks: { first: 6.6, pitch: -6.2, count: 4, width: 2.6, depth: 1.7 },
      pin: { z: 23.4, y: 51.2, r: 2.8, x: [-13.0, 13.0], sides: 6 },
    },
    notch: { halfWidth: 2.6, depth: 4.0, floorHalf: 1.4, blade: { halfWidth: 7.8, foot: 47.6, thick: 4.4, corner: 1.6 } },
    slider: { bridge: { x: [-10.2, 10.2], y: [47.4, 54.2], z: [-23.0, -16.8] }, knob: { z: -20.0, y: 52.2, r: 4.9, x: [8.4, 13.4], sides: 6 } },
  },

  receiver: {
    halfWidth: 19.4, skin: 1.4, corner: 4.0,
    front: { z: 0, yTop: 6.6, yBot: -32.4 }, rear: { z: -254.6, yTop: 2.8, yBot: -45.4 },
    dimple: [[-89.6, -23.6], [-86.2, -27.0], [-72.0, -27.0], [-68.6, -23.6], [-68.6, -18.8], [-72.0, -15.4], [-86.2, -15.4], [-89.6, -18.8]],
    rivets: [
      { z: -9.5, y: 11.8, r: 4.0, x: [-18.4, 18.4], sides: 6 }, { z: -9.5, y: -2.4, r: 3.5, x: [-20.7, 20.7], sides: 6 }, { z: -27.6, y: -2.4, r: 3.5, x: [-20.7, 20.7], sides: 6 },
      { z: -214.5, y: -17.0, r: 3.5, x: [-20.7, 20.7], sides: 6 }, { z: -238.6, y: -2.4, r: 3.5, x: [-20.7, 20.7], sides: 6 },
      { z: -115.6, y: -18.4, r: 3.2, x: [-20.4, 20.4], sides: 6 }, { z: -133.0, y: -26.6, r: 3.6, x: [-20.4, 20.4], sides: 6 },
      { z: -194.0, y: -9.0, r: 3.2, x: [14.3, 20.4], sides: 6 },
    ],
    carrier: { x: [-15.5, 4.8], y: [1.2, 17.2], z: [-94.6, -18.0] },
    slot: { x: [-13.6, 4.8], y: [1.2, 29.0], z: [-96.4, -18.2] },
    chargingHandle: [{ x: -12.0, z: [-27.8, -19.0], y: [6.4, 15.0] }, { x: -25.0, z: [-27.0, -19.8], y: [7.0, 14.8] }, { x: -34.6, z: [-28.2, -18.6], y: [7.2, 20.8] }, { x: -41.8, z: [-27.2, -19.6], y: [10.6, 26.0] }],
  },

  cover: {
    sections: [
      { z: -18.4, left: [[16.6, 1.2], [16.9, 15.4], [14.8, 27.2], [9.1, 36.4], [3.2, 40.0]], right: [[14.0, 26.7], [15.3, 27.6], [14.8, 30.0], [9.1, 36.4], [3.2, 40.0]] },
      { z: -88.0, left: [[16.6, 1.2], [16.9, 15.4], [14.8, 27.2], [9.1, 36.4], [3.2, 40.0]], right: [[14.0, 26.7], [15.3, 27.6], [14.8, 30.0], [9.1, 36.4], [3.2, 40.0]] },
      { z: -96.0, left: [[16.6, 1.2], [16.9, 15.4], [14.8, 27.2], [9.1, 36.4], [3.2, 40.0]], right: [[16.6, 1.2], [16.9, 15.4], [14.8, 27.2], [9.1, 36.4], [3.2, 40.0]] },
      { z: -225.0, left: [[16.6, 0.0], [16.9, 15.4], [14.8, 27.2], [9.1, 36.6], [3.2, 40.2]], right: [[16.6, 0.0], [16.9, 15.4], [14.8, 27.2], [9.1, 36.6], [3.2, 40.2]] },
      { z: -238.0, left: [[16.6, 0.0], [16.7, 11.8], [14.0, 20.6], [8.6, 25.8], [3.2, 27.6]], right: [[16.6, 0.0], [16.7, 11.8], [14.0, 20.6], [8.6, 25.8], [3.2, 27.6]] },
      { z: -249.4, left: [[16.0, 0.0], [16.0, 4.0], [13.1, 5.7], [8.4, 6.6], [3.2, 7.1]], right: [[16.0, 0.0], [16.0, 4.0], [13.1, 5.7], [8.4, 6.6], [3.2, 7.1]] },
    ],
    ribs: [
      { side: 1, at: [16.8, 13.5], faceDeg: 0, half: 2.3, out: 1.9, z: [-233.0, -77.0] }, { side: -1, at: [16.8, 13.5], faceDeg: 0, half: 2.3, out: 1.9, z: [-233.0, -179.0] },
      { side: 1, at: [11.9, 31.9], faceDeg: 31.8, half: 2.3, out: 1.9, z: [-221.0, -24.0] }, { side: -1, at: [11.9, 31.9], faceDeg: 31.8, half: 2.3, out: 1.9, z: [-221.0, -101.0] },
    ],
    button: { halfWidth: 6.2, outline: [[-234.0, 8.2], [-250.0, 8.2], [-250.4, 14.9], [-246.0, 22.2], [-240.6, 24.6], [-234.0, 24.6]] },
  },

  selector: {
    hub: { z: -194.0, y: -9.0, r: 6.6, x: [-23.8, -16.8], sides: 6 },
    lever: {
      x: -20.6, halfWidth: 1.4,
      outline: [[-202.6, -9.0], [-200.6, -16.3], [-195.6, -19.8], [-190.0, -18.4], [-160.0, -10.9], [-94.6, 5.4], [-93.0, 7.6], [-93.0, 13.4], [-98.0, 14.9], [-164.6, 14.9], [-172.8, 4.0], [-186.0, 3.1], [-198.6, -0.5]],
    },
    rib: { x: -22.1, halfWidth: 1.0, outline: [[-191.0, -18.0], [-113.0, 1.5], [-113.0, 4.6], [-191.0, -14.9]] },
    tab: { x: -24.2, halfWidth: 3.4, outline: [[-110.6, 3.1], [-98.0, 6.1], [-98.0, 11.6], [-110.6, 11.6]] },
  },

  trigger: {
    base: { halfWidth: 10.8, outline: [[-186.0, -39.6], [-186.0, -44.4], [-108.6, -40.6], [-108.6, -35.8]] },
    guard: { width: 18.0, thick: 2.8, path: [[-130.6, -39.0], [-130.8, -66.6], [-135.4, -72.4], [-143.0, -74.4], [-173.0, -74.8], [-180.4, -70.6], [-183.4, -62.6], [-183.6, -41.4]] },
    blade: { width: 8.8, thick: 4.6, path: [[-163.6, -39.4, 1, 1.2], [-168.4, -47.6, 1, 1.05], [-168.6, -56.0, 1, 0.95], [-164.0, -62.4, 1, 0.8], [-157.4, -65.6, 1, 0.6]] },
    ears: { x: 8.9, halfWidth: 1.6, outline: [[-131.0, -37.6], [-112.4, -36.6], [-112.4, -59.0], [-115.8, -64.6], [-120.6, -66.4], [-131.0, -66.4]] },
    catch: {
      pin: { z: -121.0, y: -55.6, r: 2.6, x: [-11.5, 11.5], sides: 6 }, nose: { x: [-6.4, 6.4], y: [-47.6, -36.6], z: [-116.0, -104.6] },
      paddle: { width: 13.4, thick: 4.0, path: [[-115.4, -39.8, 1, 1.2], [-119.2, -53.6, 1, 1.2], [-119.4, -65.6, 1, 1], [-121.2, -78.4, 1, 0.7]] },
    },
  },

  magazine: {
    spine: { centre: [139.3, 4.4], r: 248.8, fromDeg: 4.0, toDeg: 56.0 }, front: { centre: [121.0, -3.7], r: 172.2, fromDeg: 4.0, toDeg: 58.6 },
    steps: 5, plainFrom: 0.865,
    side: [[0, 12.4], [0.05, 15.4], [0.20, 15.4], [0.26, 12.8], [0.34, 15.4], [0.46, 15.4], [0.52, 12.8], [0.60, 15.4], [0.72, 15.4], [0.76, 12.8], [1, 11.6]],
    channels: [2, 3, 5, 6, 8],
    seam: { width: 7.4, thick: 3.6, out: 0.3, fromDeg: 8.4 },
    crossRibs: [{ down: 0.12, from: 0.16, to: 0.70 }, { down: 0.60, from: 0.16, to: 0.70 }], crossRib: { half: 1.5, out: 1.4 },
    floorplate: { corner: 3.0, up: 1.7, down: 2.3, over: 1.2, halfWidth: 16.2 },
  },

  grip: {
    ferrule: { corner: 3.8, rings: [{ y: [-40.8, -38.6], z: [-240.8, -185.0], w: 16.8 }, { y: [-48.8, -46.6], z: [-240.8, -185.0], w: 16.8 }] },
    round: [[0, 0.44], [0.13, 0.86], [0.42, 1.0], [0.80, 0.90], [1, 0.46]],
    rings: [
      { back: [-238.4, -48.0], front: [-186.0, -46.0], w: 15.6 }, { back: [-239.2, -51.8], front: [-184.8, -50.0], w: 17.2 },
      { back: [-235.6, -57.8], front: [-184.9, -60.8], w: 17.0 }, { back: [-234.6, -64.4], front: [-196.0, -69.0], w: 16.2 },
      { back: [-236.8, -73.6], front: [-198.8, -77.2], w: 16.0 }, { back: [-252.4, -120.0], front: [-214.8, -124.6], w: 16.8 },
      { back: [-254.2, -127.6], front: [-214.2, -132.2], w: 17.8 }, { back: [-249.2, -136.2], front: [-213.6, -139.6], w: 17.0 },
      { back: [-242.6, -140.0], front: [-218.4, -143.8], w: 14.2 },
    ],
    // Smooth: at this breadth the pattern would be a chessboard.
    checkered: null, leanDeg: 70,
  },

  stock: {
    stations: [
      { z: -253.4, yTop: 5.6, yBot: -47.8, topW: 11.4, upperW: 18.6, lowerW: 17.4, botW: 11.4 },
      { z: -284.0, yTop: 0.8, yBot: -53.8, topW: 11.2, upperW: 18.8, lowerW: 17.6, botW: 11.6 },
      { z: -318.0, yTop: -8.2, yBot: -62.4, topW: 11.0, upperW: 19.2, lowerW: 18.2, botW: 12.0 },
      { z: -343.0, yTop: -3.4, yBot: -69.2, topW: 11.4, upperW: 19.8, lowerW: 19.2, botW: 12.8 },
      { z: -479.8, yTop: -3.0, yBot: -108.0, zBotShift: -4.8, topW: 13.4, upperW: 22.8, lowerW: 22.2, botW: 16.4 },
    ],
    buttplate: [
      { z: -479.2, yTop: -2.7, yBot: -108.3, zBotShift: -4.8, topW: 13.9, upperW: 23.4, lowerW: 22.8, botW: 17.0 },
      { z: -483.0, yTop: -3.4, yBot: -108.3, zBotShift: -5.0, topW: 13.9, upperW: 23.4, lowerW: 22.8, botW: 17.0 },
      { z: -484.5, yTop: -6.8, yBot: -105.4, zBotShift: -5.0, topW: 12.2, upperW: 21.2, lowerW: 20.6, botW: 15.0 },
    ],
    trapdoor: { y: -54.0, halfHeight: 20.0, halfWidth: 10.8, sides: 8, proud: 0.9, sunk: 1.6 },
    swivel: { mount: { x: [-6.8, 6.8], y: [-97.4, -91.6], z: [-449.0, -417.0] }, tiltDeg: 15.4, pivot: [-434.0, -96.0], dir: [-3.0, -10.0], loop: [[7.6, 0], [16.2, 7.6], [11.2, 17.0]], wireR: 2.2 },
  },

  supportHandZ: 62,
  grasp: {
    low: {
      right: { fist: [0.0864, -0.0039, 0.0222], curl: [94.1, 30.3], index: [11.9, 0.3, -19.5], thumbPose: [17.7, 30.4, 88.5, 53.5] },
      left: { fingers: [-0.728, 0.196, 0.657], thumb: [0.667, -0.021, 0.745], off: 0.0014, far: 0.0942, curl: [28.2, 56.7], index: [11.7, 45.4], thumbPose: [6.3, 5.5, -43.3, 14.0] },
    },
    // Its sights stand higher over the stock, so the head need not lean as far.
    aimed: {
      right: { fist: [0.0755, -0.0036, 0.0220], curl: [102.3, 13.4], index: [12.7, -0.1, -22.7], thumbPose: [13.4, 49.3, 84.2, 67.7] },
      left: { fingers: [-0.688, 0.202, 0.697], thumb: [0.710, -0.013, 0.704], off: 0.0005, far: 0.1035, curl: [15.9, 33.0], index: [1.7, 26.5], thumbPose: [11.2, 8.1, -49.5, 14.1] },
      eyeRelief: 0.259, spine: [4.4, -7.4, -1.8], neck: [16.6, -8.9, 23.3], head: [-19.9, 12.5, 6.4],
    },
  },
};

/** A section's points from the half of it on the left and that on the right, each [x, y] from its foot up. */
const section = ({ z, left, right }) => [...left.map(([x, y]) => [x, y, z]), ...[...right].reverse().map(([x, y]) => [-x, y, z])];
const both = ({ z, half }) => section({ z, left: half, right: half });

/** `y` read off a line of [x, y] points in either order, level past its ends. */
function along(points, x) {
  const line = [...points].sort((a, b) => a[0] - b[0]), next = line.findIndex(([at]) => at >= x);
  if (next <= 0) return line.at(next)[1];
  const [[x0, y0], [x1, y1]] = [line[next - 1], line[next]];
  return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
}

/** A box's ring at the rear and front heights `y` and ends `z`, `w` to each side, its `corner`s cut. */
const boxRing = ({ y: [yr, yf], z: [zr, zf], w }, corner) => {
  const at = (x, z) => [x, yr + (yf - yr) * (z - zr) / (zf - zr), z];
  return [at(w, zr + corner), at(w, zf - corner), at(w - corner, zf), at(corner - w, zf), at(-w, zf - corner), at(-w, zr + corner), at(corner - w, zr), at(w - corner, zr)];
};

/** A closed ring from half a section, [share from `back` to `front`, x], each end [z, y]. */
const strapRing = (half, back, front, wide = 1) => {
  const at = ([u, x], s) => [s * x * wide, back[1] + (front[1] - back[1]) * u, back[0] + (front[0] - back[0]) * u];
  return [...half.map((p) => at(p, 1)), ...[...half].reverse().map((p) => at(p, -1))];
};

/** The magazine's spine and front at the share `t` of its curve, [z, y]. */
function magazineAt({ spine, front }, t) {
  return [spine, front].map(({ centre, r, fromDeg, toDeg }) => {
    const a = (fromDeg + (toDeg - fromDeg) * t) * DEG;
    return [centre[0] - Math.cos(a) * r, centre[1] - Math.sin(a) * r];
  });
}

/** The rifle by its `spec` alone; `scale` is its size in the hand and `bone` what carries it. */
export function buildAkm({ spec = AKM_SPEC, scale: gunScale = 1.0, bone = STATIC } = {}) {
  const gun = createGun({ name: spec.name, gripOriginMm: spec.gripOriginMm, scale: gunScale, bone });
  const m = Object.fromEntries(Object.entries(spec.materials).map(([key, { kind, hex, ...rest }]) => [key, FINISHES[kind](hex, rest)]));
  const box = ({ x, y, z, bevel = 0 }, mat, options) => gun.boxMm(x, y, z, bevel, mat, options);
  const pin = ({ z, y, r, x: [x0, x1], sides, bevel = 0 }, mat) => gun.cylinderX(z, y, x0, x1, r, sides, mat, { bevel });
  const plate = ({ outline, x = 0, halfWidth, bevel = 0, channelHalf = 0 }, mat, holes = []) => gun.plateX(outline, mat, { x, halfWidth, bevel, channelHalf, holes });
  const { sights } = spec;

  gun.part('barrel', () => {
    const { sides, stations, rod } = spec.barrel;
    gun.lathe(stations, m.barrel, { sides });
    gun.lathe(rod.z.map((z) => [z, rod.r]), m.bare, { sides: rod.sides, axisY: rod.y });
  });

  gun.part('muzzle_brake', () => {
    const { collar, brake: { sides, cutTurnDeg, cut, outer, frontR, bore } } = spec.muzzle;
    gun.lathe(collar.stations, m.small, { sides: collar.sides });
    // The corners lie even about the cut's own up, so that two of them share its lip.
    const turn = cutTurnDeg * DEG;
    const ring = (r, zAt) => Array.from({ length: sides }, (_, k) => {
      const a = ((k + 0.5) / sides) * 2 * Math.PI, over = Math.cos(a) * r, aside = Math.sin(a) * r;
      return [-over * Math.sin(turn) + aside * Math.cos(turn), over * Math.cos(turn) + aside * Math.sin(turn), zAt(over)];
    }).reverse();
    const slant = (over) => along(cut, over);
    gun.celledTube([...outer.map(([z, r]) => ring(r, () => z)), ring(frontR, slant)], m.barrel, {
      inner: [ring(bore.r, () => bore.z), ring(bore.frontR, slant)], boreMat: m.cavity, frontRole: 'bevel',
    });
  });

  gun.part('front_sight_base', () => {
    const { collar, tower, ears, drum, foot } = spec.frontSight;
    gun.lathe(collar.z.map((z) => [z, collar.r]), m.steel, { sides: collar.sides });
    plate(tower, m.steel, [tower.window]);
    const from = 90 - ears.gapDeg, sweep = (360 - 2 * ears.gapDeg) / ears.sectors;
    const arc = (r) => Array.from({ length: ears.sectors + 1 }, (_, k) => [Math.cos((from - k * sweep) * DEG) * r, ears.y + Math.sin((from - k * sweep) * DEG) * r]);
    const hoop = [...arc(ears.r), ...arc(ears.rInner).reverse()];
    gun.loftRings([ears.rear, ears.front].map((edge) => hoop.map(([x, y]) => [x, y, along(edge, y)])), m.steel);
    pin(drum, m.pin);
    plate(foot, m.steel);
  });
  gun.part('front_post', () => {
    const { r, y0, sides } = spec.frontSight.post;
    gun.cylinderY(0, sights.postZ, y0, sights.y, r, sides, m.small);
  });
  gun.part('front_post_base', () => {
    const { r, y0, y1, sides } = spec.frontSight.post.base;
    gun.cylinderY(0, sights.postZ, y0, y1, r, sides, m.small);
  });

  gun.part('gas_system', () => {
    const { axisY, tube, collar, socket, riser, ledge, lug } = spec.gas;
    gun.lathe(tube.stations, m.steel, { axisY, flutes: tube.flutes });
    gun.lathe(collar.z.map((z) => [z, collar.r]), m.steel, { sides: collar.sides });
    const round = Array.from({ length: socket.sides }, (_, k) => ((k + 0.5) / socket.sides) * 2 * Math.PI).map((a) => [Math.cos(a) * socket.r, axisY + Math.sin(a) * socket.r]);
    gun.loftRings([round.map(([x, y]) => [x, y, socket.rearZ]), round.map(([x, y]) => [x, y, along(socket.front, y)])], m.steel);
    gun.lathe(socket.lip.z.map((z) => [z, socket.lip.r]), m.steel, { sides: socket.sides, axisY });
    plate(riser, m.steel);
    box(ledge, m.steel);
    box(lug, m.steel);
  });

  gun.part('handguard', () => {
    const { lower, upper, rearFerrule, frontFerrule, retainer, seam, sling } = spec.handguard;
    gun.loftRings(lower.map(both), m.wood);
    gun.loftRings(upper.map(both), m.wood);
    for (const sheet of [rearFerrule, frontFerrule, retainer]) gun.loftRings(sheet.map(both), m.steel);
    box(seam, m.cavity);
    box(sling.lug, m.steel);
    gun.wire(sling.loop.map(([z, y]) => [sling.x, y, z]), sling.wireR, m.bare, { normal: [1, 0, 0], closed: true });
  });

  gun.part('rear_sight_block', () => {
    const { block: base, trunnion, lock } = spec.rearSight;
    plate(base, m.receiver);
    plate(trunnion, m.receiver);
    pin(lock.pin, m.pin);
    plate(lock.lever, m.steel);
  });
  gun.part('rear_leaf', () => {
    const { leaf: { outline, marks, pin: hinge, ...leaf }, slider } = spec.rearSight;
    const top = outline[0][1], cuts = Array.from({ length: marks.count }, (_, i) => marks.first + i * marks.pitch)
      .flatMap((z) => [[z, top], [z, top - marks.depth], [z - marks.width, top - marks.depth], [z - marks.width, top]]);
    plate({ ...leaf, outline: [...outline, ...cuts] }, m.small);
    pin(hinge, m.pin);
    box(slider.bridge, m.small);
    for (const s of [-1, 1]) pin({ ...slider.knob, x: slider.knob.x.map((x) => s * x) }, m.steel);
  });
  gun.part('rear_notch', () => {
    const { halfWidth, depth, floorHalf, blade } = spec.rearSight.notch, { y, notchZ } = sights;
    const half = [[floorHalf, y - depth], [halfWidth, y - depth * 0.62], [halfWidth, y], [blade.halfWidth - blade.corner, y], [blade.halfWidth, y - blade.corner], [blade.halfWidth, blade.foot]];
    gun.loftRings([notchZ, notchZ + blade.thick].map((z) => both({ z, half })), m.small);
  });

  gun.part('receiver', () => {
    const { halfWidth, skin, corner, front, rear, dimple, rivets, carrier, slot, chargingHandle } = spec.receiver;
    // Sunk a little behind the edges of its flanks, whose faces it would otherwise flicker against.
    const core = halfWidth - skin, sunk = 0.3;
    gun.loftRings([{ ...front, z: front.z - sunk }, { ...rear, z: rear.z + sunk }].map(({ z, yTop, yBot }) => both({ z, half: [[core, yTop - sunk], [core, yBot + corner], [core - corner, yBot]] })), m.small);
    const flank = [[front.z, front.yBot + corner - 0.4], [front.z, front.yTop], [rear.z, rear.yTop], [rear.z, rear.yBot + corner - 0.4]];
    for (const s of [-1, 1]) plate({ outline: flank, x: s * (halfWidth - skin / 2 - 0.1), halfWidth: skin / 2 + 0.1 }, m.receiver, [dimple]);
    for (const rivet of rivets) pin(rivet, m.pin);
    box(slot, m.cavity);
    box(carrier, m.steel);
    gun.loftRings(chargingHandle.map(({ x, z: [z0, z1], y: [y0, y1] }) => {
      const cut = (z1 - z0) * 0.25;
      return [[x, y0, z0 + cut], [x, y0, z1 - cut], [x, y0 + cut, z1], [x, y1 - cut, z1], [x, y1, z1 - cut], [x, y1, z0 + cut], [x, y1 - cut, z0], [x, y0 + cut, z0]];
    }), m.bare);
  });

  gun.part('dust_cover', () => {
    const { sections, ribs, button } = spec.cover;
    gun.loftRings(sections.map(section), m.cover);
    for (const { side, at: [x, y], faceDeg, half, out, z } of ribs) {
      gun.boxMm([side * x - out, side * x + out], [y - half, y + half], z, 0, m.steel, { rot: [0, 0, side * faceDeg], pivot: [side * x, y, z[0]] });
    }
    plate(button, m.small);
  });

  gun.part('selector', () => {
    const { hub, lever, rib, tab } = spec.selector;
    plate(lever, m.pin);
    pin(hub, m.bare);
    plate(rib, m.bare);
    plate(tab, m.bare);
  });

  gun.part('trigger_group', () => {
    const { base, guard, blade, ears, catch: { pin: axis, nose, paddle } } = spec.trigger;
    plate(base, m.steel);
    gun.sweepStrip(guard.path, guard.width, guard.thick, m.steel);
    gun.sweepStrip(blade.path, blade.width, blade.thick, m.small);
    for (const s of [-1, 1]) plate({ ...ears, x: s * ears.x }, m.receiver);
    pin(axis, m.pin);
    box(nose, m.small);
    gun.sweepStrip(paddle.path, paddle.width, paddle.thick, m.small);
  });

  gun.part('magazine', () => {
    const { side, channels, steps, plainFrom, seam, spine, front, crossRibs, crossRib, floorplate } = spec.magazine, count = side.length;
    const plain = Math.max(...side.slice(0, channels.at(-1)).map(([, x]) => x));
    const at = [...Array.from({ length: steps }, (_, i) => plainFrom * i / (steps - 1)), 1];
    // The ribs run out over the last step, to the plain foot.
    const ringAt = (t) => strapRing(t < 1 ? side : side.map(([u, x], i) => [u, i > 0 && i < channels.at(-1) ? plain : x]), ...magazineAt(spec.magazine, t));
    gun.loftRings(at.map(ringAt), m.magazine, { roleOf: (i, k) => (i < steps - 1 && channels.includes(k < count ? k : 2 * count - 2 - k) ? 'knurl' : 'body') });
    const seamAt = (t) => { const a = (seam.fromDeg + (spine.toDeg - seam.fromDeg) * t) * DEG, r = spine.r + seam.out; return [spine.centre[0] - Math.cos(a) * r, spine.centre[1] - Math.sin(a) * r]; };
    gun.sweepStrip(Array.from({ length: steps }, (_, i) => seamAt(i / (steps - 1))), seam.width, seam.thick, m.magazine);
    for (const { down, from, to } of crossRibs) {
      const t = plainFrom + (1 - plainFrom) * down, [back, toe] = magazineAt(spec.magazine, t);
      const way = unit([toe[0] - back[0], toe[1] - back[1], 0]), long = Math.hypot(toe[0] - back[0], toe[1] - back[1]);
      const corner = (u, off) => [back[0] + way[0] * long * u - way[1] * off, back[1] + way[1] * long * u + way[0] * off];
      const outline = [corner(from, -crossRib.half), corner(to, -crossRib.half), corner(to, crossRib.half), corner(from, crossRib.half)];
      for (const s of [-1, 1]) plate({ outline, x: s * plain, halfWidth: crossRib.out }, m.magazine);
    }
    const [back, toe] = magazineAt(spec.magazine, 1), way = unit([toe[0] - back[0], toe[1] - back[1], 0]);
    const lid = (off, over) => boxRing({
      z: [back[0] - way[0] * over + way[1] * off, toe[0] + way[0] * over + way[1] * off], y: [back[1] - way[1] * over - way[0] * off, toe[1] + way[1] * over - way[0] * off], w: floorplate.halfWidth,
    }, floorplate.corner);
    gun.loftRings([lid(-floorplate.up, floorplate.over), lid(floorplate.down, floorplate.over)], m.steel);
  });

  gun.part('grip', () => {
    const { ferrule, round, rings, checkered } = spec.grip, count = round.length;
    gun.loftRings(ferrule.rings.map((ring) => boxRing(ring, ferrule.corner)), m.steel);
    if (!checkered) {
      gun.loftRings(rings.map(({ back, front, w }) => strapRing(round, back, front, w)), m.bakelite);
      return;
    }
    const between = (a, b, t) => a.map((v, k) => v + (b[k] - v) * t), [top, foot] = rings.slice(checkered.from);
    const rows = Array.from({ length: checkered.rows - 1 }, (_, i) => (i + 1) / checkered.rows)
      .map((t) => ({ back: between(top.back, foot.back, t), front: between(top.front, foot.front, t), w: top.w + (foot.w - top.w) * t }));
    const all = [...rings.slice(0, checkered.from + 1), ...rows, ...rings.slice(checkered.from + 1)];
    const panel = (i, k) => i >= checkered.from && i < checkered.from + checkered.rows && [1, 2, count + 1, count + 2].includes(k);
    gun.loftRings(all.map(({ back, front, w }) => strapRing(round, back, front, w)), m.bakelite, {
      matOf: (i, k) => (panel(i, k) ? m.checkering : m.bakelite), roleOf: (i, k) => (panel(i, k) ? ['bevel', 'groove'][(i + k) % 2] : 'body'),
    });
  });

  gun.part('stock', () => {
    const { stations, swivel: { mount, tiltDeg, pivot: [z, y], dir, loop, wireR } } = spec.stock;
    gun.sculptedStock(stations, m.wood);
    box(mount, m.small, { rot: [-tiltDeg, 0, 0] });
    const down = scale([0, dir[1], dir[0]], 1 / Math.hypot(...dir));
    const half = (s) => loop.map(([out, by]) => add([s * out, y, z], scale(down, by)));
    gun.wire([...half(1), ...half(-1).reverse()], wireR, m.bare, { normal: cross([1, 0, 0], down), closed: true });
  });
  gun.part('buttplate', () => {
    const { buttplate, trapdoor: { y, halfHeight, halfWidth, sides, proud, sunk } } = spec.stock, face = buttplate.at(-1);
    gun.sculptedStock(buttplate, m.steel);
    const faceZ = (at) => face.z + (face.zBotShift ?? 0) * (face.yTop - at) / (face.yTop - face.yBot);
    const oval = (off) => Array.from({ length: sides }, (_, k) => ((k + 0.5) / sides) * 2 * Math.PI).map((a) => [Math.cos(a) * halfWidth, y + Math.sin(a) * halfHeight, faceZ(y + Math.sin(a) * halfHeight) + off]);
    gun.loftRings([oval(sunk), oval(-proud)], m.small);
  });

  return gun;
}

// --- The line of sight. ---

/** Looks along the line of sight, from behind the rear notch to over the front post, at what `finish` leaves of the
    rifle. `rayHits` counts the triangles that the line meets, all but those of the post, which it is meant to end on, and
    `corridorHits` those within `corridorMm` of it, all but the two sights' own: `notchMm` is how far the cheeks and the
    floor of the notch are. The line runs flush with the shoulders of the notch as they were laid down, so that what
    buries one of them cannot push the line out of its own way; `lostMm` is how far short of that the triangles left fall. */
export function auditAkmSightline(spec = AKM_SPEC, { corridorMm = 1.5, eyeReliefMm = Math.round(spec.grasp.aimed.eyeRelief * 1000) } = {}) {
  const from = vertices.length, sights = ['rear_notch', 'front_post'], laid = [], left = sights.map(() => []), walls = [];
  const inMm = (p) => p.map((v, k) => v * 1000 + spec.gripOriginMm[k]);
  try {
    // Carried, so that a model its caller has yet to finish is neither looked through nor finished here.
    carry(() => {
      const gun = buildAkm({ spec });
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
  const topOf = (points) => { const top = Math.max(...points.map((p) => p[1])); return points.filter((p) => p[1] > top - 0.01); };
  const [rear, front] = laid.map((faces, i) => {
    const was = topOf(faces.flat().map(inMm)), is = topOf(left[i].flat());
    // Each corner once: however many faces meet there, the middle of a ring of any number of sides is its axis.
    const at = mean([...new Map(was.map((p) => [p.map((v) => Math.round(v * 1000)).join(), p])).values()]);
    const lost = span(was).map(([lo, hi], k) => { const [low, high] = span(is)[k]; return [low - lo, high - hi]; });
    return { at, reach: span(was)[2], heightMm: at[1] + (lost[1][0] + lost[1][1]) / 2, lostMm: Math.max(...lost.flat().map(Math.abs)) };
  });
  // The eye lays the post against the near edge of the notch.
  rear.at[2] = rear.reach[0];
  const dir = unit(sub(front.at, rear.at)), eye = sub(rear.at, scale(dir, eyeReliefMm)), end = add(front.at, scale(dir, (front.reach[1] - front.reach[0]) / 2));
  const [apart, rim] = [walls, left[0]].map((triangles) => triangles.map((triangle) => segmentToTriangle(eye, end, triangle)));
  const within = (distances, mm) => distances.filter((d) => !(d > mm)).length;
  const found = {
    sightRadiusMm: front.at[2] - rear.at[2], rearHeightMm: rear.heightMm, frontHeightMm: front.heightMm, heightDeltaMm: front.heightMm - rear.heightMm,
    lostMm: Math.max(rear.lostMm, front.lostMm), rayHits: within([...apart, ...rim], 1e-6), corridorHits: within(apart, corridorMm),
    clearanceMm: Math.min(...apart), notchMm: Math.min(...rim),
    notchTriangles: left[0].length, postTriangles: left[1].length, walls: walls.length,
  };
  return { ...found, ok: Math.abs(found.heightDeltaMm) < 0.005 && found.lostMm < 0.005 && found.rayHits === 0 && found.corridorHits === 0 };
}

// --- In the hands. ---

/** How thick a refined hand is from the middle of its palm to what it holds, metres: bare, and in a glove. */
const PALM = { bare: 0.021, gloved: 0.025 };
/** How far the fist reaches along the grip to each side of its middle, metres. */
const FIST_HALF = 0.020;
/** How far the fist is turned up from square to the grip, degrees: square to it the root of the thumb would be level with the
    stock, which the thumb has to pass under to come round the grip. */
const FIST_TURN = 14;
/** Half the breadth of the grip at the height `y`, both in the rifle's own millimetres. */
const gripHalfAt = ({ rings }, y) => along(rings.map(({ back, front, w }) => [(back[1] + front[1]) / 2, w]), y);
/** The height of the lower handguard's underside at `z`. */
const guardFootAt = ({ lower }, z) => along(lower.map(({ z: at, half }) => [at, Math.min(...half.map(([, y]) => y))]), z);

/** How far before the grip the left arm reaches in both stances, metres: a rifle made larger does not make the arm longer. */
const REACH = 0.308;
/** Where along the rifle the left hand takes it, in its own millimetres. */
const supportAt = ({ supportHandZ, gripOriginMm: [, , gz] }, gunScale) => Math.min(supportHandZ, gz + REACH * 1000 / gunScale);

/** The rifle in the right hand, and in the left if `opts.left` says so, as `seated` of arms.mjs takes it. */
export function holdAkm(opts, { spec = AKM_SPEC, gunScale = 1.0 } = {}) {
  const build = () => buildAkm({ spec, scale: gunScale });
  const [, gy, gz] = spec.gripOriginMm;
  const before = ARMS._akm;
  ARMS._akm = { build, second: scale([0, spec.handguard.axisY - gy, supportAt(spec, gunScale) - gz], gunScale / 1000), lean: spec.grip.leanDeg + FIST_TURN };
  try {
    const grip = rightHand('_akm', opts.fist);
    const { rows } = seated('_akm', opts);
    return { rows, hold: () => carry(build, on1('hand_r'), grip.by, grip.turn) };
  } finally {
    if (before === undefined) delete ARMS._akm;
    else ARMS._akm = before;
  }
}

/** Two stances for refined hands: low and ready with bare hands, and aimed from the shoulder in gloves. */
export function akmHolds({ spec = AKM_SPEC, gunScale = 1.0 } = {}) {
  const { grip, handguard, receiver, sights, grasp: { low, aimed }, gripOriginMm: [, gy, gz] } = spec;
  const size = gunScale / 1000;
  // The palm lies on the grip and on the receiver's wall over it, whichever is broader.
  const palmAt = Math.max(receiver.halfWidth, ...[-1, 1].map((s) => gripHalfAt(grip, gy + s * FIST_HALF / size))) * size;
  const guardR = (handguard.axisY - guardFootAt(handguard, supportAt(spec, gunScale))) * size;
  return {
    'akm, low': holdAkm({
      clip: 'Idle_Loop',
      bends: { spine_01: [2, -8, 0], spine_02: [3, -8, 0], neck_01: [0, 8, 0], Head: [0, 10, 0] },
      // The stock inside the forearm, along the ribs.
      at: [-0.126, 1.180, 0.250], aim: [22, 20, 0], elbow: [-0.7, -0.1, 0],
      ...low.right, fist: add(low.right.fist, [0, palmAt + PALM.bare, 0]),
      left: { ...low.left, off: guardR + PALM.bare + low.left.off, elbow: [0.5, -0.7, 0] },
    }, { spec, gunScale }),
    'akm, aimed': holdAkm({
      ...sighted(aimed, [(sights.y - gy) * size, (sights.notchZ - gz) * size]), elbow: [-1, -0.35, -0.20],
      ...aimed.right, fist: add(aimed.right.fist, [0, palmAt + PALM.gloved, 0]),
      left: { ...aimed.left, off: guardR + PALM.gloved + aimed.left.off, elbow: [0.6, -1, 0] },
    }, { spec, gunScale }),
  };
}

// --- On show. ---

/** The height of the rifle's underside at `z`, both in its own millimetres, under the stock or the handguard. */
function underside({ handguard, stock: { stations } }, z) {
  if (z >= handguard.lower[0].z && z <= handguard.lower.at(-1).z) return guardFootAt(handguard, z);
  const low = stations.map((s) => [s.z + (s.zBotShift ?? 0), s.yBot]);
  if (z > low[0][0] || z < low.at(-1)[0]) throw new Error(`akm: nothing to rest on at z ${z}`);
  return along(low, z);
}

/** Where a rest goes under the rifle, metres from its grip: along the handguard and under the stock, as shares of each.
    `half` is how far a rest reaches fore and aft, over which it must clear a belly that slopes. */
function rests(spec, gunScale, [onGuard, onStock], half) {
  const { gripOriginMm: [, gy, gz], handguard: { lower }, stock: { stations } } = spec;
  const size = gunScale / 1000;
  return [lower[0].z + (lower.at(-1).z - lower[0].z) * onGuard, stations[0].z + (stations.at(-1).z - stations[0].z) * onStock]
    .map((z) => ({ z: (z - gz) * size, y: (Math.min(...[-1, 1].map((s) => underside(spec, z + s * half / size))) - gy) * size }));
}

/** The width of what a rest holds, metres to each side: the handguard's and the stock's. */
const restHalf = (spec, gunScale) => [Math.max(...spec.handguard.lower.flatMap(({ half }) => half.map(([x]) => x))), Math.max(...spec.stock.stations.map(({ upperW }) => upperW))].map((w) => w * gunScale / 1000);

/** Along the handguard and the stock, clear of the magazine, the front sling loop and the grip. */
const REST_AT = [0.62, 0.42];

/** A stand open all round: the rifle level on two forks over a low plinth, its bore `boreY` metres up and its muzzle toward +z. */
export function akmDisplayStand({ spec = AKM_SPEC, gunScale = 1.0, boreY = 1.30 } = {}) {
  seed('akm-stand');
  const timber = stuff(0x6b5a45, { shift: 0.08 }), plinth = stuff(0x55493b, { shift: 0.08 }), iron = stuff(0x2f2e2c, { shift: 0.06 });
  const gripY = boreY + spec.gripOriginMm[1] * gunScale / 1000;
  carry(() => buildAkm({ spec, scale: gunScale }), STATIC, [0, gripY, 0]);
  const at = rests(spec, gunScale, REST_AT, 0.010), half = restHalf(spec, gunScale);
  const middle = (at[0].z + at[1].z) / 2, reach = (at[0].z - at[1].z) / 2;
  hull(block([0, 0.045, middle], [0.17, 0.045, reach + 0.16]), STATIC, plinth);
  hull(block([0, 0.110, middle], [0.05, 0.022, reach + 0.05]), STATIC, timber);
  at.forEach(({ z, y }, i) => {
    const seat = gripY + y, arm = half[i] + 0.006;
    hull(block([0, (seat - 0.018 + 0.09) / 2, z], [0.014, (seat - 0.018 - 0.09) / 2, 0.014]), STATIC, timber);
    hull(block([0, seat - 0.0105, z], [arm + 0.008, 0.010, 0.010]), STATIC, iron);
    // Low, to leave the wood in view.
    for (const s of [-1, 1]) hull(block([s * (arm + 0.004), seat, z], [0.004, 0.012, 0.008]), STATIC, iron);
  });
  return finish({ height: -0.01, reach: 0.12, dark: 0.48 });
}

/** A board of planks with a rifle on it for each of `hung`, [spec, height of its grip, the way its muzzle points along +x],
    all as far off the board, and one of `spec` standing askew on the bench before it. */
function bench(name, hung, spec, gunScale) {
  seed(name);
  const plank = stuff(0x909082, { shift: 0.08, dirt: 0x7c7666, soiled: (at) => (at[1] < 0.72 ? 0.65 : 0) }), post = stuff(0x5a4938, { shift: 0.12 });
  const top = stuff(0x7c684d, { shift: 0.10 }), iron = stuff(0x36302a, { shift: 0.08 });
  const rows = 7, low = 0.62, high = 0.24;
  for (let i = 0; i < rows; i++) hull(moved(block([0, 0, 0], [0.86, high / 2 - 0.004, 0.018]), [0, low + (i + 0.5) * high, -0.022], [0, 0, 0.2 * (i % 2 ? 1 : -1)]), STATIC, plank);
  for (const x of [-0.70, 0, 0.70]) hull(block([x, 1.16, -0.075], [0.045, 1.16, 0.038]), STATIC, post);
  hull(block([0, 0.66, 0.34], [0.90, 0.030, 0.36]), STATIC, top);
  for (const x of [-0.78, 0.78]) for (const z of [0.06, 0.62]) hull(block([x, 0.315, z], [0.038, 0.315, 0.038]), STATIC, post);

  const build = (of) => () => buildAkm({ spec: of, scale: gunScale });
  // The rifle's length runs from its butt to its muzzle, uneven about the grip: each is hung by the middle of it.
  const middleOf = ({ stock, muzzle: { brake }, gripOriginMm }) => {
    const butt = stock.buttplate.at(-1), tip = Math.max(...brake.cut.map(([, z]) => z));
    return ((butt.z + (butt.zBotShift ?? 0) + tip) / 2 - gripOriginMm[2]) * gunScale / 1000;
  };
  // Far enough off the board for what stands out on either side: the charging handle, the front sling loop.
  const standsOut = (of) => Math.max(...restHalf(of, gunScale), ...[...of.receiver.chargingHandle.map(({ x }) => -x), of.handguard.sling.x + of.handguard.sling.wireR].map((x) => x * gunScale / 1000));
  const wide = Math.max(...hung.map(([of]) => standsOut(of))) + 0.018;
  for (const [of, y, side] of hung) {
    const by = -side * middleOf(of);
    carry(build(of), STATIC, [by, y, wide], [0, side * 90, 0]);
    for (const rest of rests(of, gunScale, REST_AT, 0.010)) hull(block([by + side * rest.z, y + rest.y - 0.009, wide / 2 + 0.008], [0.009, 0.009, wide / 2 + 0.012]), STATIC, iron);
  }
  // Askew on two short forks, its muzzle toward whoever looks.
  const at = rests(spec, gunScale, REST_AT, 0.010), half = restHalf(spec, gunScale), middle = middleOf(spec);
  const toe = Math.min(...magazineAt(spec.magazine, 1).map(([, y]) => y)) - spec.magazine.floorplate.down;
  const yaw = 62, deck = 0.69, lift = deck + 0.10 - (toe - spec.gripOriginMm[1]) * gunScale / 1000;
  const c = Math.cos(yaw * DEG), s = Math.sin(yaw * DEG), foot = [-s * middle, 0.36 - c * middle];
  carry(build(spec), STATIC, [foot[0], lift, foot[1]], [0, yaw, 0]);
  at.forEach(({ z, y }, i) => {
    const seat = lift + y, arm = half[i] + 0.006;
    const stand = (points) => moved(points, [foot[0] + s * z, 0, foot[1] + c * z], [0, yaw, 0]);
    hull(stand(block([0, deck + 0.008, 0], [0.05, 0.010, 0.035])), STATIC, iron);
    hull(stand(block([0, (seat - 0.02 + deck) / 2, 0], [0.009, (seat - 0.02 - deck) / 2, 0.009])), STATIC, iron);
    hull(stand(block([0, seat - 0.014, 0], [arm + 0.008, 0.0135, 0.010])), STATIC, iron);
    for (const side of [-1, 1]) hull(stand(block([side * (arm + 0.004), seat + 0.004, 0], [0.004, 0.016, 0.008])), STATIC, iron);
  });
  return finish({ height: -0.01, reach: 0.16 });
}

/** The rifle's right side above, its left side below, and a third askew on the bench. */
export function akmBench({ spec = AKM_SPEC, gunScale = 1.0 } = {}) {
  return bench('akm-bench', [[spec, 2.02, 1], [spec, 1.56, -1]], spec, gunScale);
}

/** The 1:1 rifle right over the C4 one, muzzle over muzzle and butt over butt, and a C4 one askew on the bench. */
export function akmCompareBench({ gunScale = 1.0 } = {}) {
  return bench('akm-compare-bench', [[AKM_SPEC, 1.98, 1], [AKM_STYLIZED_SPEC, 1.52, 1]], AKM_STYLIZED_SPEC, gunScale);
}

function logBlueprint(tag, gun, mesh) {
  const { overall: o, parts } = gun.stats();
  const span = ([a, b]) => `[${a.toFixed(1)}..${b.toFixed(1)}]`;
  console.log(`${tag} blueprint (mm): OAL=${o.length.toFixed(1)} x=${span(o.x)} y=${span(o.y)} z=${span(o.z)} solids=${o.solids} flipped=${o.flippedSolids} `
    + `boundary=${o.boundaryEdges} nonManifold=${o.nonManifoldEdges} zeroVol=${o.zeroVolumeSolids} rawTris=${o.triangles} finalTris=${mesh.count / 3}`);
  for (const [name, p] of Object.entries(parts)) console.log(`  ${name.padEnd(18)} tris=${String(p.triangles).padStart(4)} x=${span(p.x)} y=${span(p.y)} z=${span(p.z)}`);
}

/** Stage `akm` (or `akm:c4`) for `figures.mjs`: the rifle alone, its stand, both stances and the bench. */
export function akm(variant) {
  stance(pose('Idle_Loop', 0));
  const c4 = variant === 'c4', spec = c4 ? AKM_STYLIZED_SPEC : AKM_SPEC, tag = c4 ? 'akm-c4' : 'akm';
  const gun = buildAkm({ spec });
  const alone = finish({ height: -0.01, reach: 0.10, dark: 0.48, floor: false });
  logBlueprint(tag, gun, alone);
  const holds = akmHolds({ spec }), low = holds['akm, low'], aimed = holds['akm, aimed'];
  const models = {
    [tag]: alone,
    [`${tag} stand`]: akmDisplayStand({ spec }),
    [`${tag} low`]: farmHand([low.rows], { hold: low.hold, handStyle: 'refined' }),
    [`${tag} aimed`]: soldier([aimed.rows], { hold: aimed.hold, handStyle: 'refined' }),
    [`${tag} bench`]: c4 ? akmCompareBench() : akmBench({ spec }),
  };
  const show = [
    [models[tag], 0, 0, 0, 90, 1.0], [models[`${tag} stand`], 0, 1.8, 0, 90, 0], [models[`${tag} low`], stance(low.rows), 3.6, 0, 0, 0],
    [models[`${tag} aimed`], stance(aimed.rows), 5.4, 0, 0, 0], [models[`${tag} bench`], 0, 8.0, 0, 0, 0],
  ];
  return { models, show };
}
