// Millimetre-true blueprint of the USGI Colt M16A2 (5.56x45, 20" barrel, fixed A2 stock), taken off a right and left
// profile photograph of the real rifle. All dimensions in millimetres from the gunsmith datums:
//   x = 0   symmetry plane (-x = right / ejection port side, +x = left / bolt catch & selector side)
//   y = 0   barrel bore centerline (+y = up)
//   z = 0   receiver front face (+z = muzzle, -z = buttstock)
import {
  STATIC, add, block, carry, cross, finish, hull, mean, moved, on1, pose, scale, seed, stance, stuff, sub, unit, vertices,
} from './modelling.mjs';
import { ARMS, rightHand, seated, sighted } from './arms.mjs';
import { farmHand, soldier } from './gear.mjs';
import { bluedSteel, brushedSteel, createGun, darkCavity, mattePolymer, matteRubber, segmentToTriangle } from './gunsmith.mjs';

const FINISHES = { steel: bluedSteel, bright: brushedSteel, polymer: mattePolymer, rubber: matteRubber, cavity: darkCavity };

export const M16A2_SPEC = {
  name: 'Colt M16A2 5.56x45 (20" barrel, A2 stock)',
  // The middle of the fist round the grip, high enough for its index finger to lie along the trigger: what a hand, a
  // peg or a stand places the rifle by.
  gripOriginMm: [0, -80, -168],

  materials: {
    receiver: { kind: 'steel', hex: 0x62656a, bevelHex: 0x7d8186, shift: 0.010 },
    steel: { kind: 'steel', hex: 0x3f4143, bevelHex: 0x585b5e, shift: 0.012 },
    muzzle: { kind: 'steel', hex: 0x2b2c2e, bevelHex: 0x4a4c4f, shift: 0.012 },
    small: { kind: 'steel', hex: 0x26272a, bevelHex: 0x45484c, shift: 0.012 },
    pin: { kind: 'steel', hex: 0x4c4b48, bevelHex: 0x74726c, shift: 0.012 },
    cover: { kind: 'steel', hex: 0x35342b, bevelHex: 0x4b4a3e, shift: 0.010 },
    trigger: { kind: 'bright', hex: 0x5c5953, bevelHex: 0x7a776f },
    bare: { kind: 'bright', hex: 0x77736a, bevelHex: 0x8d887d },
    deflector: { kind: 'steel', hex: 0x3b3c3a, bevelHex: 0x53544f, shift: 0.012 },
    handguard: { kind: 'polymer', hex: 0x232427, bevelHex: 0x34363a, grooveHex: 0x08080a, shift: 0.010 },
    furniture: { kind: 'polymer', hex: 0x1d1e20, bevelHex: 0x34363a, shift: 0.010 },
    checkering: { kind: 'polymer', hex: 0x2b2c2d, shift: 0.05 },
    butt: { kind: 'rubber', hex: 0x18191a, bevelHex: 0x2b2c2e },
    magazine: { kind: 'steel', hex: 0x5a6672, bevelHex: 0x79858f, knurlDark: 0x2d343c, shift: 0.010 },
    cavity: { kind: 'cavity', hex: 0x0b0b0c },
  },

  /** The line of sight, level with the bore: through the aperture, over the post. */
  sights: { y: 62, apertureZ: -145, postZ: 357 },

  muzzle: {
    // Crush washer, wrench flats, a groove, then the birdcage, its rim the rifle's front end.
    washer: { sides: 10, stations: [{ z: 488.6, r: 10.7 }, { z: 491.8, r: 10.7 }] },
    slots: { count: 5, spacingDeg: 36, widthDeg: 17, segment: 4 },
    lowerSectors: 3,
    outer: [[491.6, 11.0], [499.2, 11.3], [501.4, 9.4], [503.6, 11.3], [511.0, 11.3], [533.2, 11.3], [537.0, 10.3]],
    bore: [[511.0, 6.6], [533.2, 6.6], [537.0, 7.4]],
    crown: { sides: 6, stations: [{ z: 510.0, r: 6.0 }, { z: 514.0, r: 5.4 }], hollowBore: { rInner: 2.8, depth: 3.0, crownChamfer: 0 } },
  },

  barrel: {
    sides: 10,
    // From inside the handguard, which hides the rest of it.
    stations: [{ z: 300, r: 9.4 }, { z: 346, r: 9.4 }, { z: 489, r: 9.5 }],
    // Only what bridges the handguard's cap and the front sight base: `finish` takes a longer one for buried.
    gasTube: { y: 15.4, r: 2.3, z: [314, 325], sides: 5 },
  },

  frontSight: {
    halfWidth: 6.2, bevel: 1.1, channelHalf: 4.3,
    // Rear leg up to the protective ears, whose channel holds the post, and down the front leg.
    outline: [
      [323.0, 6], [322.8, 22.6], { z: 345.6, y: 52.4, sill: true, w: 6.6 }, { z: 349.6, y: 59.8, floor: 52.4, w: 7.8 },
      { z: 354.6, y: 65.0, floor: 52.4, w: 8.2 }, { z: 360.2, y: 65.0, floor: 52.4, w: 8.2 }, { z: 363.8, y: 59.6, floor: 52.4, w: 7.8 },
 { z: 364.7, y: 52.4, sill: true, w: 6.6 }, [368.8, 11], [368.8, 6], [358.4, 6], [357.6, 10.4], [334.4, 10.4], [333.6, 6],
    ],
    window: [[330.0, 18.6], [361.4, 18.6], [359.9, 45.8], [347.0, 45.8]],
    post: { r: 1.25, y0: 52, sides: 6, base: { r: 3.4, y1: 55.2, sides: 6 } },
    collars: [
      { z: [322.2, 334.0], r: 11.9, foot: { x: 5.4, y: [-21.6, -8.0] } },
      { z: [358.0, 370.4], r: 11.9, foot: { x: 5.4, y: [-13.0, -8.0] } },
    ],
    collarSides: 10,
    lug: { halfWidth: 5.6, bevel: 0, outline: [[360.4, -10.0], [373.0, -10.0], [380.2, -12.6], [379.6, -16.8], [371.6, -20.4], [370.4, -24.0], [361.0, -23.6]] },
    swivel: { rivet: { z: 328.2, y: -18.0, r: 3.4, x: [-7.0, 7.0], sides: 6 }, dir: [-12.5, -25.0], loop: [[7.0, 0], [15.4, 13.0], [9.0, 27.0]], wireR: 1.65 },
  },

  handguard: {
    axisY: -0.6,
    // Its front stops short of the front sight base, so that the cap and the gas tube show between the two.
    rear: { z: 24.2, r: 29.7 }, front: { z: 314.0, r: 27.7 },
    lip: { z: 2.6, r: 3.0 },
    // Ribs that each fall off to a groove, which runs out at the smooth band along each side where the halves meet.
    grooves: { first: 39.6, pitch: 17.4, count: 16, width: 3.0, depth: 0.8 },
    // Each half's facets, up from one band and down to the other: those next to a band are `runDeg`, the rest share what is left.
    bandHalfDeg: 6, runDeg: 22, sectorsPerHalf: 5,
    vents: { first: 1, every: 4, depth: 6.0 },
    slipRing: { sides: 10, stations: [{ z: 0.4, r: 21.4 }, { z: 4.4, r: 26.2 }, { z: 17.6, r: 24.4 }, { z: 25.0, r: 22.0 }] },
    cap: { sides: 10, stations: [{ z: 312.0, r: 23.4 }, { z: 316.6, r: 23.4 }] },
  },

  upper: {
    // Half of the bolt tube's section, [x, y] from its crown to the seam, and where each end cuts it off.
    section: [[5.0, 17.4], [11.4, 13.4], [14.5, 6.0], [14.7, -2.6], [12.7, -8.8], [12.5, -16.6]],
    // Laps the lower's rise to the buffer ring, so that no light comes through where the two meet.
    rearZ: [-187.4, -187.4, -187.2, -183.6, -176.0, -167.0],
    frontZ: [-0.6, -0.4, 0, 0, 0, 0],
    seamLug: { x: [8.0, 13.6], y: [7.0, 18.4], z: [-49.6, -24.4] },
    handle: {
      halfWidth: 8.6, bevel: 1.3, holeBevel: 0, channelHalf: 5.0,
      outline: [
        [-186.0, 13.0], [-0.8, 13.0], [-0.8, 43.6], [-3.0, 49.0], [-7.4, 53.0], [-15.4, 55.7],
        { z: -34.0, y: 57.2, floor: 54.4 }, { z: -121.0, y: 64.0, floor: 54.0 }, { z: -134.6, y: 65.0, floor: 54.0 }, { z: -134.6, y: 54.0, sill: true },
        [-134.6, 45.0], [-167.0, 44.4], [-176.6, 24.6], [-185.0, 21.0],
      ],
      arch: [[-118.6, 46.2], [-13.6, 48.2], [-8.2, 44.6], [-6.0, 38.0], [-7.6, 30.4], [-13.6, 24.6], [-122.8, 24.2], [-127.4, 27.4], [-128.2, 32.2]],
      drumWindow: [[-163.0, 31.4], [-136.4, 31.4], [-136.4, 40.6], [-163.0, 40.6]],
    },
    // The raised block before the sight base on each side of the handle.
    cheeks: { x: 8.9, halfWidth: 1.4, bevel: 0, outline:[[-134.6, 45.2], [-128.0, 45.6], [-123.6, 51.6], [-121.4, 59.0], [-121.6, 64.0], [-134.6, 65.0]] },
    rearSight: {
      halfWidth: 9.9, bevel: 1.0, channelHalf: 6.0,
      outline: [
        [-162.4, 44.0], [-134.9, 44.0], { z: -134.9, y: 53.6, sill: true }, { z: -134.9, y: 64.6, floor: 53.6 }, { z: -139.4, y: 66.0, floor: 53.6 },
        { z: -151.6, y: 66.0, floor: 53.6 }, { z: -162.4, y: 56.6, floor: 53.6 }, { z: -162.4, y: 53.6, sill: true },
      ],
      aperture: { r: 5.3, rInner: 2.5, thick: 2.4, sides: 10, stem: { halfWidth: 2.6, y0: 53.0, thick: 1.6 } },
      drum: { z: -149.7, y: [32.0, 40.0], r: 11.7, sides: 8 },
      knob: { z: -150.0, y: 55.0, r: 8.0, sides: 8, x: [-20.4, -9.0], bevel: 1.3, hub: { r: 3.4, x: -21.6, sides: 6 } },
      screw: { z: -150.0, y: 55.0, r: 3.6, x: [9.0, 11.4], sides: 6 },
    },
    chargingHandle: {
      bar: { x: [-15.0, 15.0], y: [15.6, 22.6], z: [-190.0, -181.0] },
      wings: [
        { x: -18.0, halfWidth: 6.0, bevel: 0, outline: [[-191.4, 16.0], [-181.6, 15.4], [-179.6, 19.0], [-180.4, 26.4], [-183.4, 28.4], [-190.6, 27.6]] },
        { x: 19.4, halfWidth: 7.4, bevel: 0, outline: [[-191.4, 16.0], [-181.6, 15.4], [-175.4, 17.4], [-175.4, 21.0], [-180.4, 26.4], [-183.4, 28.4], [-190.6, 27.6]] },
      ],
    },
    forwardAssist: {
      from: [-10.6, 4.4, -126], dir: [-9.0, -1.0, -54.0], sides: 8,
      housing: [{ t: 0, r: 2.4 }, { t: 13, r: 6.2 }, { t: 54, r: 9.7 }],
      button: [{ t: 52, r: 7.2 }, { t: 58, r: 9.7 }, { t: 66, r: 9.7 }, { t: 68, r: 8.0 }],
    },
    // The brass deflector's facets: [z, y] of its foot in the receiver and of its crest.
    deflector: {
      foot: { x: -11.0, at: [[-120.0, 1.0], [-95.6, -5.0], [-92.0, 6.0], [-92.6, 19.4], [-117.0, 21.6]] },
      crest: { x: -24.4, at: [[-110.0, 7.0], [-98.6, 3.4], [-96.4, 9.0], [-97.0, 16.4], [-109.4, 17.6]] },
    },
    port: {
      frame: { x: [-15.8, -10.0], y: [-10.0, 14.6], z: [-93.4, -9.4] },
      cover: { x: [-16.9, -14.6], y: [-7.4, 11.8], z: [-90.6, -12.6] },
      panels: [{ z: [-88.0, -61.6] }, { z: [-45.0, -15.2] }], panelX: [-17.8, -15.6], panelY: [-3.0, 9.4],
      latch: { x: [-19.6, -15.6], y: [0.4, 10.6], z: [-58.4, -48.2] },
      hinge: { x: -16.6, y: -8.8, z: [-95.6, -3.6], r: 1.7, sides: 5 },
    },
  },

  lower: {
    halfWidth: 12.3, bevel: 0,
    outline: [
      [0.8, -16.0], [-164.6, -16.0], [-174.0, -8.4], [-183.6, 0], [-186.4, 9.0], [-198.0, 9.0], [-198.0, -38.2], [-186.0, -41.6],
      [-175.2, -51.4], [-13.0, -51.4], [-13.0, -30.0], [-2.0, -25.8], [0.8, -22.6],
    ],
    bufferRing: { y: -1.6, sides: 10, stations: [{ z: -200.6, r: 16.5 }, { z: -187.0, r: 16.0 }] },
    // Down the magwell: the heights and ends of each ring at its rear and front, to the flared lip.
    magwell: {
      corner: 2.2,
      rings: [
        { y: [-20.4, -20.4], z: [-91.6, -3.0], w: 13.7 }, { y: [-39.0, -31.0], z: [-91.4, -11.8], w: 13.7 }, { y: [-53.0, -47.0], z: [-79.6, -12.0], w: 13.7 },
        { y: [-76.0, -62.4], z: [-79.2, -12.2], w: 13.7 }, { y: [-77.4, -64.0], z: [-82.0, -8.6], w: 15.6 }, { y: [-81.4, -71.0], z: [-81.6, -9.0], w: 15.2 },
      ],
    },
    // The right side: the raised fence round the magazine release, its rail forward to the pivot pin, its rib down the well.
    fence: {
      x: -14.6, halfWidth: 2.0, bevel: 1.3,
      outline: [[-91.6, -18.0], [-2.6, -18.0], [-1.4, -21.6], [-4.0, -25.8], [-64.6, -26.4], [-65.4, -53.0], [-68.6, -61.0], [-72.4, -51.4], [-91.6, -50.4]],
      pocket: [[-88.8, -27.4], [-78.0, -27.4], [-78.0, -42.8], [-88.8, -42.8]],
    },
    magRelease: { x: [-16.4, -12.6], y: [-40.0, -30.2], z: [-87.2, -79.6] },
    // The left side: the magazine catch in its round recess, the panel behind it, the bolt catch and the selector.
    catchPanel: { x: [12.6, 14.5], y: [-70.4, -17.4], z: [-68.0, -50.0] },
    magCatch: { disc: { z: -58.4, y: -36.6, r: 7.2, x: [13.0, 15.1], sides: 8 }, bar: { x: [13.0, 16.6], y: [-39.2, -34.2], z: [-88.4, -53.0] } },
    boltCatch: {
      paddle: { x: [13.0, 18.8], y: [-15.4, -2.6], z: [-89.4, -78.4] }, block: { x: [11.0, 17.6], y: [-27.0, -17.4], z: [-91.2, -76.8] },
      tail: { x: [11.0, 15.2], y: [-33.6, -25.0], z: [-86.4, -81.6] },
    },
    selector: {
      z: -148.0, y: -34.8, sides: 8, hub: { r: 6.2, x: [11.0, 14.6] }, right: { r: 4.8, x: [-13.8, -11.0] },
      lever: { x: 15.4, halfWidth: 1.5, bevel: 0, outline: [[-151.4, -33.0], [-150.8, -52.4], [-148.0, -55.0], [-145.2, -52.4], [-144.6, -33.0], [-148.0, -30.2]] },
    },
    pins: [
      { z: -168.2, y: -23.8, r: 4.8, x: [-14.4, 13.6], sides: 8 }, { z: -4.8, y: -21.6, r: 3.8, x: [-17.8, 14.6], sides: 8 },
      { z: -97.6, y: -31.8, r: 2.2, x: [-12.9, 12.9], sides: 6 }, { z: -118.8, y: -40.2, r: 2.2, x: [-12.9, 12.9], sides: 6 },
    ],
    guard: {
      halfWidth: 8.0, bevel: 0,
      outline: [[-138.8, -49.6], [-78.6, -49.6], [-78.6, -82.0, 7.0], [-82.0, -84.0, 7.0], [-138.8, -84.0, 7.0]],
      bow: [[-126.8, -52.4], [-92.0, -52.4], [-86.0, -55.6], [-82.8, -63.0], [-83.6, -72.4], [-88.6, -80.2], [-125.6, -80.4], [-130.8, -75.6], [-132.8, -66.0], [-131.0, -57.0]],
      hinge: { z: -83.0, y: -79.4, r: 3.8, x: [-8.8, 8.8], sides: 6 },
    },
    // [z, y, width, thickness] down its curve.
    trigger: { width: 7.0, thick: 4.2, bevel: 0, path: [[-112.6, -48.0, 1, 1.25], [-117.8, -56.6, 1, 1.15], [-119.8, -65.2, 1, 1.0], [-119.0, -72.8, 1, 0.85], [-115.8, -79.0, 1, 0.65]] },
  },

  // Each ring from its back to its front strap, [z, y]; `round` is the section, [share of the way forward, share of w].
  grip: {
    round: [[0, 0.44], [0.15, 0.88], [0.45, 1.0], [0.80, 0.86], [1, 0.42]],
    rings: [
      { back: [-174.8, -49.0], front: [-138.9, -49.0], w: 11.4 }, { back: [-176.4, -62.0], front: [-138.9, -81.4], w: 12.4 },
      { back: [-187.4, -79.4], front: [-151.8, -92.4], w: 13.4 }, { back: [-196.6, -92.8], front: [-146.6, -105.8], w: 14.0 },
      { back: [-199.8, -97.4], front: [-153.6, -110.4], w: 14.2 }, { back: [-220.4, -127.0], front: [-171.6, -141.4], w: 14.2 },
      { back: [-227.4, -137.0], front: [-170.6, -147.6], w: 15.4 }, { back: [-225.6, -140.2], front: [-177.6, -151.4], w: 14.2 },
    ],
    checkered: [2, 4], leanDeg: 55,
  },

  // Each ring from its rear to its front face; `side` is half the pressed sheet's section, [share forward, x].
  magazine: {
    side: [[0, 7.0], [0.05, 10.8], [0.27, 10.8], [0.30, 9.0], [0.33, 10.8], [0.64, 10.8], [0.665, 8.8], [0.755, 8.8], [0.78, 10.8], [1, 10.0]],
    channels: [2, 3, 5, 6, 7],
    rings: [
      { back: [-78.0, -74.0], front: [-14.5, -62.0] }, { back: [-75.2, -114.0], front: [-12.0, -103.0] },
      { back: [-68.4, -149.0], front: [-5.2, -136.0] }, { back: [-57.8, -183.0], front: [4.8, -167.8] },
    ],
    floorplate: { corner: 2.0, rings: [{ back: [-59.6, -181.6], front: [6.6, -165.6], w: 12.2 }, { back: [-58.0, -187.4], front: [7.2, -171.6], w: 11.8 }] },
  },

  stock: {
    stations: [
      { z: -197.4, yTop: 13.8, yBot: -38.0, topW: 11.4, upperW: 16.4, lowerW: 13.6, botW: 10.6 },
      { z: -258.0, yTop: 13.7, yBot: -53.4, topW: 11.6, upperW: 16.8, lowerW: 14.6, botW: 11.4 },
      { z: -320.0, yTop: 13.6, yBot: -74.6, topW: 11.8, upperW: 17.0, lowerW: 15.6, botW: 12.0 },
      { z: -457.0, yTop: 13.3, yBot: -116.0, zBotShift: 5.0, topW: 12.4, upperW: 17.6, lowerW: 17.0, botW: 13.4 },
    ],
    buttplate: [
      { z: -456.8, yTop: 12.9, yBot: -115.4, zBotShift: 5.0, topW: 12.0, upperW: 17.1, lowerW: 16.6, botW: 13.0 },
      { z: -464.8, yTop: 13.4, yBot: -116.8, zBotShift: 6.2, topW: 12.8, upperW: 18.0, lowerW: 17.4, botW: 13.8 },
      { z: -469.0, yTop: 7.4, yBot: -113.6, zBotShift: 7.0, topW: 10.4, upperW: 15.4, lowerW: 15.0, botW: 11.6 },
    ],
    // Tilted as the plate's face is, and a little proud of it.
    trapdoor: { halfWidth: 9.4, y: [-82.0, -34.0], z: [-466.2, -460.0], tiltDeg: -3.3 },
    swivel: { mount: { x: [-5.6, 5.6], y: [-112.0, -102.0], z: [-432.0, -418.0] }, pivot: [-427.0, -110.6], dir: [-13.0, -17.0], loop: [[6.0, 0], [15.2, 9.6], [8.4, 20.6]], wireR: 1.65 },
  },

  /** Where the left hand takes the handguard, from the receiver's front. */
  supportHandZ: 150,
  /** How its girth is met in each stance. The hands, as `seated` of arms.mjs takes them, but for how far off the palms are:
      in `fist` and `off` that is from where a flat palm would lie on the broadest of the grip and on the foot of the handguard.
      And how the soldier gets the lens over the stock, as `sighted` takes it: the chest turned, since square to the
      butt it would have the neck in its way, and the head turned back and over. */
  grasp: {
    low: {
      right: { fist: [0.0653, -0.0016, 0.0220], curl: [58.3, 60.4], index: [2.4, 2.9, -19.1], thumbPose: [23.9, 29.9, 67.9, 63.0] },
      left: { fingers: [-0.653, -0.107, 0.750], thumb: [0.748, 0.063, 0.660], off: -0.0003, far: 0.0920, curl: [34.6, 20.9], index: [19.1, 14.6], thumbPose: [19.9, 15.7, 48.0, 10.6] },
    },
    aimed: {
      right: { fist: [0.0700, -0.0014, 0.0221], curl: [56.9, 48.9], index: [0.7, 7.4, -16.2], thumbPose: [20.1, 37.6, 95.9, 58.8] },
      left: { fingers: [-0.604, 0.028, 0.797], thumb: [0.796, 0.077, 0.600], off: -0.0003, far: 0.0898, curl: [25.4, 16.6], index: [5.3, 7.9], thumbPose: [0.9, -4.6, -59.1, 11.4] },
      eyeRelief: 0.081, spine: [8.5, -12.2, 0], clavicle: [0, -0.9, 0], neck: [-2.8, 4.9, 19.5], head: [-15.3, 15.0, 6.2],
    },
  },
};

/** Parametrically authored C4 stylized Colt M16A2 (D-JRN5GJ7WUTY6N7QR): exact 1.0x longitudinal length (1006 mm OAL,
    502 mm sight radius), coherently widened transverse cross-sections (~1.26x width, ~1.20x vertical around bore),
    and simplified low-poly facet/rib frequency matched to mork's refined-hand dolls. */
export const M16A2_STYLIZED_SPEC = {
  name: 'Colt M16A2 5.56x45 (C4 Stylized)',
  gripOriginMm: [0, -95, -168],

  materials: {
    receiver: { kind: 'steel', hex: 0x62656a, bevelHex: 0x7d8186, shift: 0.036 },
    steel: { kind: 'steel', hex: 0x3f4143, bevelHex: 0x585b5e, shift: 0.036 },
    muzzle: { kind: 'steel', hex: 0x2b2c2e, bevelHex: 0x4a4c4f, shift: 0.034 },
    small: { kind: 'steel', hex: 0x26272a, bevelHex: 0x45484c, shift: 0.032 },
    pin: { kind: 'steel', hex: 0x4c4b48, bevelHex: 0x74726c, shift: 0.030 },
    cover: { kind: 'steel', hex: 0x35342b, bevelHex: 0x4b4a3e, shift: 0.032 },
    trigger: { kind: 'bright', hex: 0x5c5953, bevelHex: 0x7a776f, shift: 0.030 },
    bare: { kind: 'bright', hex: 0x77736a, bevelHex: 0x8d887d, shift: 0.030 },
    deflector: { kind: 'steel', hex: 0x3b3c3a, bevelHex: 0x53544f, shift: 0.034 },
    handguard: { kind: 'polymer', hex: 0x2a2c30, bevelHex: 0x3b3e44, grooveHex: 0x0a0b0d, shift: 0.040 },
    furniture: { kind: 'polymer', hex: 0x232528, bevelHex: 0x383b40, shift: 0.040 },
    checkering: { kind: 'polymer', hex: 0x2b2c2d, shift: 0.055 },
    butt: { kind: 'rubber', hex: 0x18191a, bevelHex: 0x2b2c2e, shift: 0.030 },
    magazine: { kind: 'steel', hex: 0x5a6672, bevelHex: 0x79858f, knurlDark: 0x2d343c, shift: 0.038 },
    cavity: { kind: 'cavity', hex: 0x0b0b0c },
  },

  sights: { y: 74.4, apertureZ: -145, postZ: 357 },

  muzzle: {
    washer: { sides: 8, stations: [{ z: 488.6, r: 13.5 }, { z: 491.8, r: 13.5 }] },
    slots: { count: 5, spacingDeg: 36, widthDeg: 18, segment: 3 },
    lowerSectors: 2,
    outer: [[491.6, 13.4], [501.4, 13.4], [503.6, 14.2], [511.0, 14.2], [533.2, 14.2], [537.0, 13.0]],
    bore: [[511.0, 8.4], [533.2, 8.4], [537.0, 9.2]],
    crown: null,
  },

  barrel: {
    sides: 8,
    stations: [{ z: 300, r: 12.1 }, { z: 346, r: 12.1 }, { z: 489, r: 12.2 }],
    gasTube: { y: 18.6, r: 3.0, z: [314, 325], sides: 5 },
  },

  frontSight: {
    halfWidth: 7.8, bevel: 1.4, channelHalf: 5.4,
    outline: [
      [323.0, 7.2], [322.8, 27.1], { z: 345.6, y: 62.9, sill: true, w: 8.3 }, { z: 349.6, y: 71.8, floor: 62.9, w: 9.8 },
      { z: 354.6, y: 78.0, floor: 62.9, w: 10.3 }, { z: 360.2, y: 78.0, floor: 62.9, w: 10.3 }, { z: 363.8, y: 71.5, floor: 62.9, w: 9.8 },
      { z: 364.7, y: 62.9, sill: true, w: 8.3 }, [368.8, 13.2], [368.8, 7.2], [358.4, 7.2], [357.6, 12.5], [334.4, 12.5], [333.6, 7.2],
    ],
    window: [[330.0, 22.3], [361.4, 22.3], [359.9, 55.0], [347.0, 55.0]],
    post: { r: 1.65, y0: 62.4, sides: 6, base: { r: 4.2, y1: 66.2, sides: 6 } },
    collars: [
      { z: [322.2, 334.0], r: 15.2, foot: { x: 6.8, y: [-26.0, -9.6] } },
      { z: [358.0, 370.4], r: 15.2, foot: { x: 6.8, y: [-15.6, -9.6] } },
    ],
    collarSides: 8,
    lug: { halfWidth: 7.0, bevel: 0, outline: [[360.4, -12.0], [373.0, -12.0], [380.2, -15.1], [379.6, -20.2], [371.6, -24.5], [370.4, -28.8], [361.0, -28.3]] },
    swivel: null,
  },

  handguard: {
    axisY: -0.7,
    rear: { z: 24.2, r: 36.5 }, front: { z: 314.0, r: 34.0 },
    lip: { z: 3.0, r: 4.0 },
    grooves: { first: 47.0, pitch: 29.8, count: 9, width: 5.4, depth: 2.0 },
    bandHalfDeg: 8, runDeg: 58, sectorsPerHalf: 3,
    vents: { first: 1, every: 2, depth: 7.0 },
    slipRing: { sides: 8, stations: [{ z: 0.4, r: 27.2 }, { z: 4.4, r: 33.2 }, { z: 17.6, r: 31.0 }, { z: 25.0, r: 28.0 }] },
    cap: { sides: 8, stations: [{ z: 312.0, r: 29.8 }, { z: 316.6, r: 29.8 }] },
  },

  upper: {
    section: [[6.3, 20.9], [14.4, 16.1], [18.3, 7.2], [18.5, -3.1], [16.0, -10.6], [15.8, -19.9]],
    rearZ: [-187.4, -187.4, -187.2, -183.6, -176.0, -167.0],
    frontZ: [-0.6, -0.4, 0, 0, 0, 0],
    seamLug: { x: [10.1, 17.1], y: [8.4, 22.1], z: [-49.6, -24.4] },
    handle: {
      halfWidth: 10.8, bevel: 1.6, holeBevel: 0, channelHalf: 6.3,
      outline: [
        [-186.0, 15.6], [-0.8, 15.6], [-0.8, 52.3], [-3.0, 58.8], [-7.4, 63.6], [-15.4, 66.8],
        { z: -34.0, y: 68.6, floor: 65.3 }, { z: -121.0, y: 76.8, floor: 64.8 }, { z: -134.6, y: 78.0, floor: 64.8 }, { z: -134.6, y: 64.8, sill: true },
        [-134.6, 54.0], [-167.0, 53.3], [-176.6, 29.5], [-185.0, 25.2],
      ],
      arch: [[-118.6, 55.4], [-13.6, 57.8], [-8.2, 53.5], [-6.0, 45.6], [-7.6, 36.5], [-13.6, 29.5], [-122.8, 29.0], [-127.4, 32.9], [-128.2, 38.6]],
      drumWindow: [[-163.0, 37.7], [-136.4, 37.7], [-136.4, 48.7], [-163.0, 48.7]],
    },
    cheeks: { x: 11.2, halfWidth: 1.8, bevel: 0, outline: [[-134.6, 54.2], [-128.0, 54.7], [-123.6, 61.9], [-121.4, 70.8], [-121.6, 76.8], [-134.6, 78.0]] },
    rearSight: {
      halfWidth: 12.5, bevel: 1.3, channelHalf: 7.6,
      outline: [
        [-162.4, 52.8], [-134.9, 52.8], { z: -134.9, y: 64.3, sill: true }, { z: -134.9, y: 77.5, floor: 64.3 }, { z: -139.4, y: 79.2, floor: 64.3 },
        { z: -151.6, y: 79.2, floor: 64.3 }, { z: -162.4, y: 67.9, floor: 64.3 }, { z: -162.4, y: 64.3, sill: true },
      ],
      aperture: { r: 6.4, rInner: 3.1, thick: 2.8, sides: 8, stem: { halfWidth: 3.2, y0: 63.6, thick: 2.0 } },
      drum: { z: -149.7, y: [37.2, 49.2], r: 14.5, sides: 6 },
      knob: { z: -150.0, y: 66.0, r: 9.8, sides: 6, x: [-25.6, -11.3], bevel: 1.5, hub: null },
      screw: null,
    },
    chargingHandle: {
      bar: { x: [-18.9, 18.9], y: [18.7, 27.1], z: [-190.0, -181.0] },
      wings: [
        { x: -22.7, halfWidth: 7.6, bevel: 0, outline: [[-191.4, 19.2], [-181.6, 18.5], [-179.6, 22.8], [-180.4, 31.7], [-183.4, 34.1], [-190.6, 33.1]] },
        { x: 24.4, halfWidth: 9.3, bevel: 0, outline: [[-191.4, 19.2], [-181.6, 18.5], [-175.4, 20.9], [-175.4, 25.2], [-180.4, 31.7], [-183.4, 34.1], [-190.6, 33.1]] },
      ],
    },
    forwardAssist: {
      from: [-13.4, 5.3, -126], dir: [-11.3, -1.2, -54.0], sides: 6,
      housing: [{ t: 0, r: 3.0 }, { t: 13, r: 7.7 }, { t: 54, r: 12.0 }],
      button: [{ t: 52, r: 9.0 }, { t: 58, r: 12.0 }, { t: 66, r: 12.0 }, { t: 68, r: 10.0 }],
    },
    deflector: {
      foot: { x: -13.9, at: [[-120.0, 1.2], [-95.6, -6.0], [-92.0, 7.2], [-92.6, 23.3], [-117.0, 25.9]] },
      crest: { x: -30.7, at: [[-110.0, 8.4], [-98.6, 4.1], [-96.4, 10.8], [-97.0, 19.7], [-109.4, 21.1]] },
    },
    port: {
      frame: { x: [-19.9, -12.6], y: [-12.0, 17.5], z: [-93.4, -9.4] },
      cover: { x: [-21.3, -18.4], y: [-8.9, 14.2], z: [-90.6, -12.6] },
      panels: [{ z: [-88.0, -61.6] }, { z: [-45.0, -15.2] }], panelX: [-22.4, -19.7], panelY: [-3.6, 11.3],
      latch: { x: [-24.7, -19.7], y: [0.5, 12.7], z: [-58.4, -48.2] },
      hinge: { x: -20.9, y: -10.6, z: [-95.6, -3.6], r: 2.2, sides: 4 },
    },
  },

  lower: {
    halfWidth: 15.5, bevel: 0,
    outline: [
      [0.8, -19.2], [-164.6, -19.2], [-174.0, -10.1], [-183.6, 0], [-186.4, 10.8], [-198.0, 10.8], [-198.0, -45.8], [-186.0, -49.9],
      [-175.2, -61.7], [-13.0, -61.7], [-13.0, -36.0], [-2.0, -31.0], [0.8, -27.1],
    ],
    bufferRing: { y: -1.9, sides: 8, stations: [{ z: -200.6, r: 21.0 }, { z: -187.0, r: 20.4 }] },
    magwell: {
      corner: 2.8,
      rings: [
        { y: [-24.5, -24.5], z: [-91.6, -3.0], w: 17.3 }, { y: [-46.8, -37.2], z: [-91.4, -11.8], w: 17.3 }, { y: [-63.6, -56.4], z: [-79.6, -12.0], w: 17.3 },
        { y: [-91.2, -74.9], z: [-79.2, -12.2], w: 17.3 }, { y: [-92.9, -76.8], z: [-82.0, -8.6], w: 19.7 }, { y: [-97.7, -85.2], z: [-81.6, -9.0], w: 19.2 },
      ],
    },
    fence: {
      x: -18.4, halfWidth: 2.5, bevel: 1.6,
      outline: [[-91.6, -21.6], [-2.6, -21.6], [-1.4, -25.9], [-4.0, -31.0], [-64.6, -31.7], [-65.4, -63.6], [-68.6, -73.2], [-72.4, -61.7], [-91.6, -60.5]],
      pocket: [[-88.8, -32.9], [-78.0, -32.9], [-78.0, -51.4], [-88.8, -51.4]],
    },
    magRelease: { x: [-20.7, -15.9], y: [-48.0, -36.2], z: [-87.2, -79.6] },
    catchPanel: { x: [15.9, 18.3], y: [-84.5, -20.9], z: [-68.0, -50.0] },
    magCatch: { disc: { z: -58.4, y: -43.9, r: 8.8, x: [16.4, 19.0], sides: 6 }, bar: { x: [16.4, 20.9], y: [-47.0, -41.0], z: [-88.4, -53.0] } },
    boltCatch: {
      paddle: { x: [16.4, 23.7], y: [-18.5, -3.1], z: [-89.4, -78.4] }, block: { x: [13.9, 22.2], y: [-32.4, -20.9], z: [-91.2, -76.8] },
      tail: { x: [13.9, 19.2], y: [-40.3, -30.0], z: [-86.4, -81.6] },
    },
    selector: {
      z: -148.0, y: -41.8, sides: 6, hub: { r: 7.6, x: [13.9, 18.4] }, right: { r: 5.8, x: [-17.4, -13.9] },
      lever: { x: 19.4, halfWidth: 1.9, bevel: 0, outline: [[-151.4, -39.6], [-150.8, -62.9], [-148.0, -66.0], [-145.2, -62.9], [-144.6, -39.6], [-148.0, -36.2]] },
    },
    pins: [
      { z: -168.2, y: -28.6, r: 5.8, x: [-18.1, 17.1], sides: 6 }, { z: -4.8, y: -25.9, r: 4.8, x: [-22.4, 18.4], sides: 6 },
    ],
    guard: {
      halfWidth: 10.1, bevel: 0,
      outline: [[-138.8, -59.5], [-78.6, -59.5], [-78.6, -98.4, 8.8], [-82.0, -100.8, 8.8], [-138.8, -100.8, 8.8]],
      bow: [[-126.8, -62.9], [-92.0, -62.9], [-84.2, -68.4], [-83.6, -86.9], [-88.6, -96.2], [-125.6, -96.5], [-132.4, -88.0], [-131.6, -68.4]],
      hinge: { z: -83.0, y: -95.3, r: 4.6, x: [-11.1, 11.1], sides: 6 },
    },
    trigger: { width: 8.8, thick: 5.0, bevel: 0, path: [[-112.6, -57.6, 1, 1.25], [-118.4, -69.5, 1, 1.10], [-119.6, -82.0, 1, 0.92], [-115.8, -94.0, 1, 0.70]] },
  },

  grip: {
    round: [[0, 0.44], [0.15, 0.88], [0.45, 1.0], [0.80, 0.86], [1, 0.42]],
    rings: [
      { back: [-174.8, -58.8], front: [-138.9, -58.8], w: 14.5 }, { back: [-176.4, -73.4], front: [-138.9, -97.6], w: 15.7 },
      { back: [-187.4, -93.0], front: [-151.8, -107.6], w: 16.9 }, { back: [-196.6, -108.0], front: [-146.0, -122.4], w: 17.6 },
      { back: [-199.8, -113.2], front: [-153.6, -127.6], w: 17.9 }, { back: [-220.4, -146.4], front: [-171.6, -162.4], w: 17.9 },
      { back: [-227.4, -157.6], front: [-170.6, -169.4], w: 19.2 }, { back: [-225.6, -161.2], front: [-177.6, -173.6], w: 17.8 },
    ],
    checkered: [2, 4], leanDeg: 55,
  },

  magazine: {
    side: [[0, 8.8], [0.05, 13.6], [0.26, 13.6], [0.30, 10.8], [0.34, 13.6], [0.62, 13.6], [0.65, 10.6], [0.75, 10.6], [0.78, 13.6], [1, 12.6]],
    channels: [2, 3, 5, 6, 7],
    rings: [
      { back: [-78.0, -88.8], front: [-14.5, -74.4] }, { back: [-75.2, -130.0], front: [-12.0, -116.5] },
      { back: [-68.4, -166.5], front: [-5.2, -151.5] }, { back: [-57.8, -202.0], front: [4.8, -185.0] },
    ],
    floorplate: { corner: 2.5, rings: [{ back: [-59.6, -200.4], front: [6.6, -182.6], w: 15.4 }, { back: [-58.0, -207.2], front: [7.2, -189.6], w: 14.9 }] },
  },

  stock: {
    stations: [
      { z: -197.4, yTop: 16.6, yBot: -45.6, topW: 14.4, upperW: 20.8, lowerW: 17.2, botW: 13.4 },
      { z: -258.0, yTop: 16.4, yBot: -63.0, topW: 14.6, upperW: 21.2, lowerW: 18.4, botW: 14.4 },
      { z: -320.0, yTop: 16.2, yBot: -87.0, topW: 14.9, upperW: 21.5, lowerW: 19.6, botW: 15.1 },
      { z: -457.0, yTop: 16.0, yBot: -134.0, zBotShift: 5.0, topW: 15.6, upperW: 22.2, lowerW: 21.4, botW: 16.9 },
    ],
    buttplate: [
      { z: -456.8, yTop: 15.5, yBot: -133.4, zBotShift: 5.0, topW: 15.1, upperW: 21.6, lowerW: 20.9, botW: 16.4 },
      { z: -464.8, yTop: 16.1, yBot: -135.0, zBotShift: 6.2, topW: 16.1, upperW: 22.7, lowerW: 21.9, botW: 17.4 },
      { z: -469.0, yTop: 9.0, yBot: -131.2, zBotShift: 7.0, topW: 13.1, upperW: 19.4, lowerW: 18.9, botW: 14.6 },
    ],
    trapdoor: { halfWidth: 11.8, y: [-95.0, -39.0], z: [-466.2, -460.0], tiltDeg: -3.3 },
    swivel: null,
  },

  supportHandZ: 150,
  grasp: {
    low: {
      right: { fist: [0.0806, -0.0016, 0.0206], curl: [80.2, 53.4], index: [1.4, 6.3, -17.8], thumbPose: [21.8, 35.3, 66.0, 59.3] },
      left: { fingers: [-0.657, -0.058, 0.751], thumb: [0.754, -0.048, 0.656], off: 0.0001, far: 0.0945, curl: [36.3, 22.0], index: [24.8, 7.8], thumbPose: [16.9, 20.2, 44.9, 11.5] },
    },
    aimed: {
      right: { fist: [0.0799, -0.0014, 0.0216], curl: [78.0, 51.1], index: [1.1, 5.5, -13.4], thumbPose: [18.1, 44.4, 87.6, 60.8] },
      left: { fingers: [-0.687, -0.058, 0.724], thumb: [0.711, 0.153, 0.687], off: -0.0003, far: 0.0888, curl: [32.5, 11.4], index: [12.4, 8.8], thumbPose: [3.7, 17.4, 39.4, 14.9] },
      eyeRelief: 0.084, spine: [9.4, -12.6, -1.1], clavicle: [0, -4.0, 0], neck: [-11.4, 10.2, 22.9], head: [-10.9, 12.6, 2.7],
    },
  },
};

/** The points of a sling loop: `loop` is half of it, [out to the side, down `dir`] from its `pivot` [z, y]. */
function slingLoop([z, y], dir, loop) {
  const long = Math.hypot(...dir), at = ([out, down], s) => [s * out, y + dir[1] / long * down, z + dir[0] / long * down];
  return { path: [...loop.map((p) => at(p, 1)), ...[...loop].reverse().map((p) => at(p, -1))], normal: cross([1, 0, 0], [0, dir[1], dir[0]]) };
}

/** A box's ring at the rear and front heights `y` and ends `z`, `w` to each side, its `corner`s cut. */
const wellRing = ({ y: [yr, yf], z: [zr, zf], w }, corner) => {
  const at = (x, z) => [x, yr + (yf - yr) * (z - zr) / (zf - zr), z];
  return [at(w, zr + corner), at(w, zf - corner), at(w - corner, zf), at(corner - w, zf), at(-w, zf - corner), at(-w, zr + corner), at(corner - w, zr), at(w - corner, zr)];
};

/** Where the corners of a handguard half are, degrees up from its side. */
const guardAngles = ({ bandHalfDeg, runDeg, sectorsPerHalf }) => {
  const from = bandHalfDeg + runDeg, step = (180 - 2 * from) / (sectorsPerHalf - 2);
  return [bandHalfDeg, ...Array.from({ length: sectorsPerHalf - 1 }, (_, i) => from + i * step), 180 - bandHalfDeg];
};

/** The rifle by its `spec` alone; `scale` is its size in the hand and `bone` what carries it. */
export function buildM16A2({ spec = M16A2_SPEC, scale: gunScale = 1.0, bone = STATIC } = {}) {
  const gun = createGun({ name: spec.name, gripOriginMm: spec.gripOriginMm, scale: gunScale, bone });
  const m = Object.fromEntries(Object.entries(spec.materials).map(([key, { kind, hex, ...rest }]) => [key, FINISHES[kind](hex, rest)]));
  const box = ({ x, y, z, bevel = 0 }, mat, options) => gun.boxMm(x, y, z, bevel, mat, options);
  const pin = ({ z, y, r, x: [x0, x1], sides, bevel = 0 }, mat) => gun.cylinderX(z, y, x0, x1, r, sides, mat, { bevel });
  const { sights } = spec;

  gun.part('barrel', () => {
    const { sides, stations, gasTube: gas } = spec.barrel;
    gun.lathe(stations, m.steel, { sides });
    gun.lathe(gas.z.map((z) => [z, gas.r]), m.bare, { sides: gas.sides, axisY: gas.y });
  });

  gun.part('flash_hider', () => {
    const { washer, slots, lowerSectors, outer, bore, crown } = spec.muzzle;
    gun.lathe(washer.stations, m.bare, { sides: washer.sides });
    // The edges of the slots over the top, then what is left below them in even sectors: the closed bottom.
    const edges = Array.from({ length: slots.count }, (_, i) => 90 + (i - (slots.count - 1) / 2) * slots.spacingDeg).flatMap((at) => [at - slots.widthDeg / 2, at + slots.widthDeg / 2]);
    const rest = 360 - (edges.at(-1) - edges[0]);
    const angles = [...edges, ...Array.from({ length: lowerSectors - 1 }, (_, i) => edges.at(-1) + rest * (i + 1) / lowerSectors)].map((a) => a * Math.PI / 180);
    const ring = ([z, r]) => angles.map((a) => [Math.cos(a) * r, Math.sin(a) * r, z]);
    gun.celledTube(outer.map(ring), m.muzzle, {
      inner: bore.map(ring), boreMat: m.cavity, frontRole: 'bevel',
      open: (i, k) => i === slots.segment && k % 2 === 0 && k < slots.count * 2,
      roleOf: (i) => (Math.abs(outer[i][1] - outer[i + 1][1]) > 0.5 ? 'bevel' : 'body'),
    });
    if (crown) gun.lathe(crown.stations, m.steel, { sides: crown.sides, hollowBore: { ...crown.hollowBore, boreMat: m.cavity } });
  });

  gun.part('front_sight_base', () => {
    const { halfWidth, bevel, channelHalf, outline, window: hole, collars, collarSides, lug, swivel } = spec.frontSight;
    gun.plateX(outline, m.steel, { halfWidth, bevel, channelHalf, holes: [hole] });
    for (const { z, r, foot } of collars) {
      gun.lathe(z.map((at) => [at, r]), m.steel, { sides: collarSides });
      gun.boxMm([-foot.x, foot.x], foot.y, [z[0] + bevel, z[1] - bevel], 0, m.steel);
    }
    gun.plateX(lug.outline, m.steel, { halfWidth: lug.halfWidth, bevel: lug.bevel });
    if (swivel) {
      const { rivet, dir, loop, wireR } = swivel, { path, normal } = slingLoop([rivet.z, rivet.y], dir, loop);
      pin(rivet, m.pin);
      gun.wire(path, wireR, m.small, { normal, closed: true });
    }
  });
  gun.part('front_post', () => {
    const { r, y0, sides } = spec.frontSight.post;
    gun.cylinderY(0, sights.postZ, y0, sights.y, r, sides, m.small);
  });
  gun.part('front_post_base', () => {
    const { y0, base } = spec.frontSight.post;
    gun.cylinderY(0, sights.postZ, y0, base.y1, base.r, base.sides, m.small);
  });

  gun.part('handguard', () => {
    const { axisY, rear, front, lip, grooves, sectorsPerHalf, vents, slipRing, cap } = spec.handguard;
    const angles = [0, 180].flatMap((from) => guardAngles(spec.handguard).map((a) => (from + a) * Math.PI / 180));
    const atBand = (k) => k % (sectorsPerHalf + 1) === 0 || k % (sectorsPerHalf + 1) === sectorsPerHalf;
    const radius = (z) => rear.r + (front.r - rear.r) * (z - rear.z) / (front.z - rear.z);
    // A ring at `z`, `less` than the full radius, but at the bands whole and at `bandZ`, where a groove's two meet.
    const ring = (z, less = 0, bandZ = undefined) => angles.map((a, k) => {
      const [at, r] = bandZ !== undefined && atBand(k) ? [bandZ, radius(bandZ)] : [z, radius(z) - less];
      return [Math.cos(a) * r, axisY + Math.sin(a) * r, at];
    });
    const rings = [ring(rear.z, lip.r), ring(rear.z + lip.z)], ribs = [], cuts = new Set();
    for (let g = 0; g < grooves.count; g++) {
      const at = grooves.first + g * grooves.pitch;
      cuts.add(rings.length);
      rings.push(ring(at, grooves.depth, at), ring(at + grooves.width, 0, at));
      if (g + 1 < grooves.count) ribs.push(rings.length - 1);
    }
    rings.push(ring(front.z - lip.z), ring(front.z, lip.r));
    const vented = new Set(ribs.filter((_, g) => g >= vents.first && (g - vents.first) % vents.every === 0));
    // The one facet along the top and the bottom of an odd number, the two beside it of an even one.
    const atCrown = (k) => Math.abs(k % (sectorsPerHalf + 1) - (sectorsPerHalf - 1) / 2) < 1;
    gun.celledTube(rings, m.handguard, {
      axisY, boreMat: m.cavity,
      pocket: (i, k) => (vented.has(i) && atCrown(k) ? vents.depth : 0),
      roleOf: (i) => (cuts.has(i) ? 'groove' : 'body'),
    });
    gun.lathe(slipRing.stations, m.steel, { sides: slipRing.sides });
    gun.lathe(cap.stations, m.steel, { sides: cap.sides });
  });

  gun.part('upper', () => {
    const { section, rearZ, frontZ, seamLug, handle, cheeks, deflector } = spec.upper;
    const cut = (zs) => [...section.map(([x, y], i) => [x, y, zs[i]]), ...section.map(([x, y], i) => [-x, y, zs[i]]).reverse()];
    gun.loftRings([cut(rearZ), cut(frontZ)], m.receiver);
    box(seamLug, m.receiver);
    gun.plateX(handle.outline, m.receiver, { halfWidth: handle.halfWidth, bevel: handle.bevel, holeBevel: handle.holeBevel, channelHalf: handle.channelHalf, holes: [handle.arch, handle.drumWindow] });
    for (const s of [-1, 1]) gun.plateX(cheeks.outline, m.receiver, { x: s * cheeks.x, halfWidth: cheeks.halfWidth, bevel: cheeks.bevel });
    gun.loftRings([deflector.foot, deflector.crest].map(({ x, at }) => at.map(([z, y]) => [x, y, z])), m.deflector);
  });
  gun.part('ejection_port', () => {
    const { frame, cover, panels, panelX, panelY, latch, hinge } = spec.upper.port;
    box(frame, m.receiver);
    box(cover, m.cover);
    for (const { z } of panels) box({ x: panelX, y: panelY, z }, m.cover);
    box(latch, m.pin);
    gun.lathe(hinge.z.map((z) => [z, hinge.r]), m.small, { sides: hinge.sides, axisX: hinge.x, axisY: hinge.y });
  });
  gun.part('forward_assist', () => {
    const { from, dir, sides, housing, button } = spec.upper.forwardAssist;
    gun.spindle(housing, m.receiver, { from, dir, sides });
    gun.spindle(button, m.small, { from, dir, sides });
  });
  gun.part('charging_handle', () => {
    const { bar, wings } = spec.upper.chargingHandle;
    box(bar, m.small);
    for (const { x, halfWidth, bevel, outline } of wings) gun.plateX(outline, m.small, { x, halfWidth, bevel });
  });

  gun.part('rear_sight', () => {
    const { halfWidth, bevel, channelHalf, outline, drum, knob, screw } = spec.upper.rearSight;
    gun.plateX(outline, m.steel, { halfWidth, bevel, channelHalf });
    gun.cylinderY(0, drum.z, ...drum.y, drum.r, drum.sides, m.small);
    pin(knob, m.small);
    if (knob.hub) pin({ ...knob, ...knob.hub, x: [knob.hub.x, knob.x[1]], bevel: 0 }, m.pin);
    if (screw) pin(screw, m.pin);
  });
  gun.part('rear_aperture', () => {
    const { r, rInner, thick, sides } = spec.upper.rearSight.aperture;
    gun.lathe([sights.apertureZ - thick / 2, sights.apertureZ + thick / 2].map((z) => ({ z, r, rInner })), m.small, { sides, axisY: sights.y });
  });
  gun.part('rear_aperture_stem', () => {
    const { r, rInner, stem } = spec.upper.rearSight.aperture;
    gun.boxMm([-stem.halfWidth, stem.halfWidth], [stem.y0, sights.y - (r + rInner) / 2], [sights.apertureZ - stem.thick / 2, sights.apertureZ + stem.thick / 2], 0, m.small);
  });

  gun.part('lower', () => {
    const { halfWidth, bevel, outline, bufferRing, magwell, fence, guard, pins } = spec.lower;
    gun.plateX(outline, m.receiver, { halfWidth, bevel });
    gun.lathe(bufferRing.stations, m.receiver, { sides: bufferRing.sides, axisY: bufferRing.y });
    gun.loftRings(magwell.rings.map((ring) => wellRing(ring, magwell.corner)), m.receiver);
    gun.plateX(fence.outline, m.receiver, { x: fence.x, halfWidth: fence.halfWidth, bevel: fence.bevel, holes: [fence.pocket] });
    gun.plateX(guard.outline, m.receiver, { halfWidth: guard.halfWidth, bevel: guard.bevel, holes: [guard.bow] });
    pin(guard.hinge, m.receiver);
    for (const p of pins) pin(p, m.pin);
  });
  gun.part('controls', () => {
    const { magRelease, catchPanel, magCatch, boltCatch, selector, trigger } = spec.lower;
    box(magRelease, m.small);
    box(catchPanel, m.receiver);
    pin(magCatch.disc, m.steel);
    box(magCatch.bar, m.small);
    for (const piece of [boltCatch.paddle, boltCatch.block, boltCatch.tail]) box(piece, m.steel);
    pin({ ...selector, ...selector.hub }, m.steel);
    pin({ ...selector, ...selector.right }, m.pin);
    const { x, halfWidth, bevel, outline } = selector.lever;
    gun.plateX(outline, m.small, { x, halfWidth, bevel });
    gun.sweepStrip(trigger.path, trigger.width, trigger.thick, m.trigger, { bevel: trigger.bevel });
  });

  gun.part('grip', () => {
    const { round, rings, checkered: [first, last] } = spec.grip;
    const count = round.length;
    gun.loftRings(rings.map(({ back, front, w }) => {
      const at = ([u, share], s) => [s * share * w, back[1] + (front[1] - back[1]) * u, back[0] + (front[0] - back[0]) * u];
      return [...round.map((p) => at(p, 1)), ...[...round].reverse().map((p) => at(p, -1))];
    }), m.furniture, {
      matOf: (i, k) => (i >= first && i <= last && [1, 2, count + 1, count + 2].includes(k) ? m.checkering : m.furniture),
    });
  });

  gun.part('magazine', () => {
    const { side, channels, rings, floorplate } = spec.magazine, count = side.length;
    gun.loftRings(rings.map(({ back, front }) => {
      const at = ([u, x], s) => [s * x, back[1] + (front[1] - back[1]) * u, back[0] + (front[0] - back[0]) * u];
      return [...side.map((p) => at(p, 1)), ...[...side].reverse().map((p) => at(p, -1))];
    }), m.magazine, { roleOf: (i, k) => (channels.includes(k < count ? k : 2 * count - 2 - k) ? 'knurl' : 'body') });
    gun.loftRings(floorplate.rings.map(({ back, front, w }) => wellRing({ y: [back[1], front[1]], z: [back[0], front[0]], w }, floorplate.corner)), m.magazine);
  });

  gun.part('stock', () => {
    const { stations, swivel } = spec.stock;
    gun.sculptedStock(stations, m.furniture);
    if (swivel) {
      box(swivel.mount, m.small);
      const { path, normal } = slingLoop(swivel.pivot, swivel.dir, swivel.loop);
      gun.wire(path, swivel.wireR, m.small, { normal, closed: true });
    }
  });
  gun.part('buttplate', () => {
    const { buttplate, trapdoor: { halfWidth, y, z, tiltDeg } } = spec.stock;
    gun.sculptedStock(buttplate, m.butt);
    gun.boxMm([-halfWidth, halfWidth], y, z, 0, m.small, { rot: [tiltDeg, 0, 0], pivot: [0, (y[0] + y[1]) / 2, z[0]] });
  });

  return gun;
}

// --- The line of sight. ---

/** Looks along the line of sight, from behind the rear aperture to over the front post, at what `finish` leaves of the
    rifle. `rayHits` counts the triangles that the line meets, all but those of the post's blade, which it is meant to end
    on, and `corridorHits` those within `corridorMm` of it, all but the two sights' own: `apertureMm` is how far the
    aperture's are. The line runs between the sights as they were laid down, so that what buries one side of a sight
    cannot push the line out of its own way; `lostMm` is how far short of that the triangles left of them fall. */
export function auditM16A2Sightline(spec = M16A2_SPEC, { corridorMm = 1.5, eyeReliefMm = 80 } = {}) {
  const from = vertices.length, sights = ['rear_aperture', 'front_post'], laid = [], left = sights.map(() => []), walls = [];
  const inMm = (p) => p.map((v, k) => v * 1000 + spec.gripOriginMm[k]);
  try {
    // Carried, so that a model its caller has yet to finish is neither looked through nor finished here.
    carry(() => {
      const gun = buildM16A2({ spec });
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
    clearanceMm: Math.min(...apart), apertureMm: Math.min(...rim),
    apertureTriangles: left[0].length, postTriangles: left[1].length, walls: walls.length,
  };
  return { ...found, ok: Math.abs(found.heightDeltaMm) < 0.005 && found.lostMm < 0.005 && found.rayHits === 0 && found.corridorHits === 0 };
}

// --- In the hands. ---

/** How thick a refined hand is from the middle of its palm to what it holds, metres: bare, and in a glove. */
const PALM = { bare: 0.021, gloved: 0.025 };
/** How far the fist reaches along the grip to each side of its middle, metres. */
const FIST_HALF = 0.020;
/** How far the fist is turned up from square to the grip, degrees: the grip leans so far that square to it the trigger finger
    would point under the guard, at the magazine, and the root of the thumb, which has to pass under the stock to come round
    the grip, would be level with it. */
const FIST_TURN = 28;

/** Half the breadth of the grip at the height `y`, both in the rifle's own millimetres. */
function gripHalfAt({ rings }, y) {
  const mid = rings.map(({ back, front }) => (back[1] + front[1]) / 2);
  const below = mid.findIndex((at) => at <= y);
  if (below <= 0) return rings.at(below).w;
  const share = (mid[below - 1] - y) / (mid[below - 1] - mid[below]);
  return rings[below - 1].w + (rings[below].w - rings[below - 1].w) * share;
}

/** The rifle in the right hand, and in the left if `opts.left` says so, as `seated` of arms.mjs takes it. */
export function holdM16A2(opts, { spec = M16A2_SPEC, gunScale = 1.0 } = {}) {
  const build = () => buildM16A2({ spec, scale: gunScale });
  const [, gy, gz] = spec.gripOriginMm;
  const before = ARMS._m16a2;
  ARMS._m16a2 = { build, second: scale([0, spec.handguard.axisY - gy, spec.supportHandZ - gz], gunScale / 1000), lean: spec.grip.leanDeg + FIST_TURN };
  try {
    const grip = rightHand('_m16a2', opts.fist);
    const { rows } = seated('_m16a2', opts);
    return { rows, hold: () => carry(build, on1('hand_r'), grip.by, grip.turn) };
  } finally {
    if (before === undefined) delete ARMS._m16a2;
    else ARMS._m16a2 = before;
  }
}

/** Two stances for refined hands: low and ready with bare hands, and aimed from the shoulder in gloves. */
export function m16a2Holds({ spec = M16A2_SPEC, gunScale = 1.0 } = {}) {
  const { grip, handguard, lower, sights, grasp: { low, aimed }, gripOriginMm: [, gy, gz] } = spec;
  const size = gunScale / 1000;
  // The palm lies on the grip and on the receiver's wall over it, whichever is broader; the broader magazine well is for the
  // trigger finger alone to clear.
  const palmAt = Math.max(lower.halfWidth, ...[-1, 1].map((s) => gripHalfAt(grip, gy + s * FIST_HALF / size))) * size;
  const along = (spec.supportHandZ - handguard.rear.z) / (handguard.front.z - handguard.rear.z);
  const guardR = (handguard.rear.r + (handguard.front.r - handguard.rear.r) * along) * size;
  return {
    'm16a2, low': holdM16A2({
      clip: 'Idle_Loop',
      bends: { spine_01: [2, -8, 0], spine_02: [3, -8, 0], neck_01: [0, 8, 0], Head: [0, 10, 0] },
      // The stock inside the forearm, along the ribs.
      at: [-0.126, 1.180, 0.250], aim: [22, 20, 0], elbow: [-0.7, -0.1, 0],
      ...low.right, fist: add(low.right.fist, [0, palmAt + PALM.bare, 0]),
      left: { ...low.left, off: guardR + PALM.bare + low.left.off, elbow: [0.5, -0.7, 0] },
    }, { spec, gunScale }),
    'm16a2, aimed': holdM16A2({
      ...sighted(aimed, [(sights.y - gy) * size, (sights.apertureZ - gz) * size]), elbow: [-1, -0.35, -0.20],
      ...aimed.right, fist: add(aimed.right.fist, [0, palmAt + PALM.gloved, 0]),
      left: { ...aimed.left, off: guardR + PALM.gloved + aimed.left.off, elbow: [0.6, -1, 0] },
    }, { spec, gunScale }),
  };
}

// --- On show. ---

/** The height of the rifle's underside at `z`, both in its own millimetres, under the stock or the handguard. */
function underside(spec, z) {
  const { handguard, stock: { stations } } = spec, { rear, front, axisY } = handguard;
  if (z >= rear.z && z <= front.z) {
    const high = Math.max(...guardAngles(handguard).map((a) => Math.sin(a * Math.PI / 180)));
    return axisY - (rear.r + (front.r - rear.r) * (z - rear.z) / (front.z - rear.z)) * high;
  }
  const i = stations.findIndex((s, k) => k > 0 && z <= stations[k - 1].z && z >= s.z);
  if (i < 0) throw new Error(`m16a2: nothing to rest on at z ${z}`);
  const [a, b] = [stations[i - 1], stations[i]], low = (s) => s.z + (s.zBotShift ?? 0);
  return a.yBot + (b.yBot - a.yBot) * Math.min(Math.max((z - low(a)) / (low(b) - low(a)), 0), 1);
}

/** Where a rest goes under the rifle, metres from its grip: along the handguard and under the stock, as shares of each.
    `half` is how far a rest reaches fore and aft, over which it must clear a belly that slopes. */
function rests(spec, gunScale, [onGuard, onStock], half) {
  const { gripOriginMm: [, gy, gz], handguard: { rear, front }, stock: { stations } } = spec;
  const size = gunScale / 1000;
  return [rear.z + (front.z - rear.z) * onGuard, stations[0].z + (stations.at(-1).z - stations[0].z) * onStock]
    .map((z) => ({ z: (z - gz) * size, y: (Math.min(...[-1, 1].map((s) => underside(spec, z + s * half / size))) - gy) * size }));
}

/** The width of what a rest holds, metres to each side: the handguard's and the stock's. */
const restHalf = (spec, gunScale) => [spec.handguard.rear.r, Math.max(...spec.stock.stations.map(({ upperW }) => upperW))].map((w) => w * gunScale / 1000);

/** A stand open all round: the rifle level on two forks over a low plinth, its bore `boreY` metres up and its muzzle toward +z. */
export function m16a2DisplayStand({ spec = M16A2_SPEC, gunScale = 1.0, boreY = 1.30 } = {}) {
  seed('m16a2-stand');
  const timber = stuff(0x6b5a45, { shift: 0.08 }), plinth = stuff(0x55493b, { shift: 0.08 }), iron = stuff(0x2f2e2c, { shift: 0.06 });
  const gripY = boreY + spec.gripOriginMm[1] * gunScale / 1000;
  carry(() => buildM16A2({ spec, scale: gunScale }), STATIC, [0, gripY, 0]);
  const at = rests(spec, gunScale, [0.62, 0.42], 0.013), half = restHalf(spec, gunScale);
  const middle = (at[0].z + at[1].z) / 2, reach = (at[0].z - at[1].z) / 2;
  hull(block([0, 0.045, middle], [0.17, 0.045, reach + 0.16]), STATIC, plinth);
  hull(block([0, 0.110, middle], [0.05, 0.022, reach + 0.05]), STATIC, timber);
  at.forEach(({ z, y }, i) => {
    const seat = gripY + y, arm = half[i] + 0.006;
    hull(block([0, (seat - 0.03 + 0.09) / 2, z], [0.020, (seat - 0.03 - 0.09) / 2, 0.020]), STATIC, timber);
    hull(block([0, seat - 0.018, z], [arm + 0.008, 0.0175, 0.013]), STATIC, iron);
    for (const s of [-1, 1]) hull(block([s * (arm + 0.004), seat + 0.004, z], [0.004, 0.016, 0.010]), STATIC, iron);
  });
  return finish({ height: -0.01, reach: 0.12, dark: 0.48 });
}

/** A board of planks with the rifle's right side above and its left side below, and a third standing askew on the bench. */
export function m16a2Bench({ spec = M16A2_SPEC, gunScale = 1.0 } = {}) {
  seed('m16a2-bench');
  const plank = stuff(0x909082, { shift: 0.08, dirt: 0x7c7666, soiled: (at) => (at[1] < 0.72 ? 0.65 : 0) }), post = stuff(0x5a4938, { shift: 0.12 });
  const top = stuff(0x7c684d, { shift: 0.10 }), iron = stuff(0x36302a, { shift: 0.08 });
  const rows = 7, low = 0.62, high = 0.24;
  for (let i = 0; i < rows; i++) hull(moved(block([0, 0, 0], [0.86, high / 2 - 0.004, 0.018]), [0, low + (i + 0.5) * high, -0.022], [0, 0, 0.2 * (i % 2 ? 1 : -1)]), STATIC, plank);
  for (const x of [-0.70, 0, 0.70]) hull(block([x, 1.16, -0.075], [0.045, 1.16, 0.038]), STATIC, post);
  hull(block([0, 0.66, 0.34], [0.90, 0.030, 0.36]), STATIC, top);
  for (const x of [-0.78, 0.78]) for (const z of [0.06, 0.62]) hull(block([x, 0.315, z], [0.038, 0.315, 0.038]), STATIC, post);

  const build = () => buildM16A2({ spec, scale: gunScale });
  const at = rests(spec, gunScale, [0.62, 0.42], 0.010), half = restHalf(spec, gunScale);
  // The rifle's length runs from its butt to its muzzle, uneven about the grip: each is hung by the middle of it.
  const [gz, butt, muzzle] = [spec.gripOriginMm[2], spec.stock.buttplate.at(-1).z, spec.muzzle.outer.at(-1)[0]];
  const middle = ((butt + muzzle) / 2 - gz) * gunScale / 1000;
  const wide = Math.max(...half, ...spec.upper.chargingHandle.wings.map(({ x, halfWidth }) => (Math.abs(x) + halfWidth) * gunScale / 1000)) + 0.018;
  for (const [y, side] of [[2.02, 1], [1.56, -1]]) {
    carry(build, STATIC, [-side * middle, y, wide], [0, side * 90, 0]);
    for (const rest of at) hull(block([-side * middle + side * rest.z, y + rest.y - 0.009, wide / 2 + 0.008], [0.009, 0.009, wide / 2 + 0.012]), STATIC, iron);
  }
  // Askew on two short forks, its muzzle toward whoever looks.
  const yaw = 62, deck = 0.69, lift = deck + 0.10 - Math.min(...spec.magazine.floorplate.rings.map(({ back }) => (back[1] - spec.gripOriginMm[1]) * gunScale / 1000));
  const c = Math.cos(yaw * Math.PI / 180), s = Math.sin(yaw * Math.PI / 180), foot = [-s * middle, 0.36 - c * middle];
  carry(build, STATIC, [foot[0], lift, foot[1]], [0, yaw, 0]);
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

/** A comparison board showing 1:1 `M16A2_SPEC` above C4 `M16A2_STYLIZED_SPEC` aligned at exact 1.0x length, plus an angled C4 rifle on the benchtop. */
export function m16a2CompareBench({ gunScale = 1.0 } = {}) {
  seed('m16a2-compare-bench');
  const plank = stuff(0x909082, { shift: 0.08, dirt: 0x7c7666, soiled: (at) => (at[1] < 0.72 ? 0.65 : 0) }), post = stuff(0x5a4938, { shift: 0.12 });
  const top = stuff(0x7c684d, { shift: 0.10 }), iron = stuff(0x36302a, { shift: 0.08 });
  const rows = 7, low = 0.62, high = 0.24;
  for (let i = 0; i < rows; i++) hull(moved(block([0, 0, 0], [0.86, high / 2 - 0.004, 0.018]), [0, low + (i + 0.5) * high, -0.022], [0, 0, 0.2 * (i % 2 ? 1 : -1)]), STATIC, plank);
  for (const x of [-0.70, 0, 0.70]) hull(block([x, 1.16, -0.075], [0.045, 1.16, 0.038]), STATIC, post);
  hull(block([0, 0.66, 0.34], [0.90, 0.030, 0.36]), STATIC, top);
  for (const x of [-0.78, 0.78]) for (const z of [0.06, 0.62]) hull(block([x, 0.315, z], [0.038, 0.315, 0.038]), STATIC, post);

  const wallWidth = (spec) => Math.max(...restHalf(spec, gunScale), ...spec.upper.chargingHandle.wings.map(({ x, halfWidth }) => (Math.abs(x) + halfWidth) * gunScale / 1000)) + 0.018;
  const wide = Math.max(wallWidth(M16A2_SPEC), wallWidth(M16A2_STYLIZED_SPEC));
  const middleOf = (spec) => ((spec.stock.buttplate.at(-1).z + spec.muzzle.outer.at(-1)[0]) / 2 - spec.gripOriginMm[2]) * gunScale / 1000;

  // Stack 1:1 (top) directly over C4 (bottom), both right-side facing (+z) in the same depth plane so exact 1.0x length matches visually.
  for (const [spec, y] of [[M16A2_SPEC, 1.96], [M16A2_STYLIZED_SPEC, 1.48]]) {
    const mid = middleOf(spec);
    carry(() => buildM16A2({ spec, scale: gunScale }), STATIC, [-mid, y, wide], [0, 90, 0]);
    for (const rest of rests(spec, gunScale, [0.62, 0.42], 0.010)) {
      hull(block([-mid + rest.z, y + rest.y - 0.009, wide / 2 + 0.008], [0.009, 0.009, wide / 2 + 0.012]), STATIC, iron);
    }
  }

  // Angled C4 rifle on two short forks on the benchtop, muzzle turned toward the viewer.
  const spec = M16A2_STYLIZED_SPEC;
  const at = rests(spec, gunScale, [0.62, 0.42], 0.010), half = restHalf(spec, gunScale), middle = middleOf(spec);
  const yaw = 62, deck = 0.69, lift = deck + 0.10 - Math.min(...spec.magazine.floorplate.rings.map(({ back }) => (back[1] - spec.gripOriginMm[1]) * gunScale / 1000));
  const c = Math.cos(yaw * Math.PI / 180), s = Math.sin(yaw * Math.PI / 180), foot = [-s * middle, 0.36 - c * middle];
  carry(() => buildM16A2({ spec, scale: gunScale }), STATIC, [foot[0], lift, foot[1]], [0, yaw, 0]);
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

function logBlueprint(tag, gun, mesh) {
  const { overall: o, parts } = gun.stats();
  const span = ([a, b]) => `[${a.toFixed(1)}..${b.toFixed(1)}]`;
  console.log(`${tag} blueprint (mm): OAL=${o.length.toFixed(1)} x=${span(o.x)} y=${span(o.y)} z=${span(o.z)} solids=${o.solids} flipped=${o.flippedSolids} `
    + `boundary=${o.boundaryEdges} nonManifold=${o.nonManifoldEdges} zeroVol=${o.zeroVolumeSolids} rawTris=${o.triangles} finalTris=${mesh.count / 3}`);
  for (const [name, p] of Object.entries(parts)) console.log(`  ${name.padEnd(18)} tris=${String(p.triangles).padStart(4)} x=${span(p.x)} y=${span(p.y)} z=${span(p.z)}`);
}

/** Stage `m16a2` (or `m16a2:c4`) for `figures.mjs`: the rifle alone, its stand, both stances and the bench. */
export function m16a2(variant) {
  stance(pose('Idle_Loop', 0));
  const c4 = variant === 'c4';
  const spec = c4 ? M16A2_STYLIZED_SPEC : M16A2_SPEC;
  const tag = c4 ? 'm16a2-c4' : 'm16a2';
  const gun = buildM16A2({ spec });
  const alone = finish({ height: -0.01, reach: 0.10, dark: 0.48, floor: false });
  logBlueprint(tag, gun, alone);
  const holds = m16a2Holds({ spec }), low = holds['m16a2, low'], aimed = holds['m16a2, aimed'];
  const models = {
    [tag]: alone,
    [`${tag} stand`]: m16a2DisplayStand({ spec }),
    [`${tag} low`]: farmHand([low.rows], { hold: low.hold, handStyle: 'refined' }),
    [`${tag} aimed`]: soldier([aimed.rows], { hold: aimed.hold, handStyle: 'refined' }),
    [`${tag} bench`]: c4 ? m16a2CompareBench() : m16a2Bench({ spec }),
  };
  const show = [
    [models[tag], 0, 0, 0, 90, 1.0], [models[`${tag} stand`], 0, 1.8, 0, 90, 0], [models[`${tag} low`], stance(low.rows), 3.6, 0, 0, 0],
    [models[`${tag} aimed`], stance(aimed.rows), 5.4, 0, 0, 0], [models[`${tag} bench`], 0, 8.0, 0, 0, 0],
  ];
  return { models, show };
}
