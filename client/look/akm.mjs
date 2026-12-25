// Millimetre-true blueprint of the Soviet Izhmash AKM (7.62x39mm, 415 mm barrel, laminated birch furniture,
// 30-round stamped steel ribbed magazine), measured directly off the Armémuseum both-sides orthographic plate
// (OAL 880.0 mm, sight radius 378.0 mm). All dimensions in millimetres from the gunsmith datums:
//   x = 0   symmetry plane (-x = right / ejection port & selector side, +x = left / front sling loop side)
//   y = 0   barrel bore centerline (+y = up)
//   z = 0   receiver front face (+z = muzzle, -z = buttstock)
import {
  STATIC, add, block, carry, cross, finish, hull, mean, moved, on1, pose, scale, seed, stance, stuff, sub, unit, vertices,
} from './modelling.mjs';
import { ARMS, held, rightHand } from './arms.mjs';
import { farmHand, soldier } from './gear.mjs';
import {
  bluedSteel, brushedSteel, createGun, darkCavity, mattePolymer, matteRubber, segmentToTriangle, walnutWood,
} from './gunsmith.mjs';

const FINISHES = {
  steel: bluedSteel,
  bright: brushedSteel,
  wood: walnutWood,
  polymer: mattePolymer,
  rubber: matteRubber,
  cavity: darkCavity,
};

/** Generates a 2D [z, y] oval loop for stamped AKM magazine stabilization dimples. */
function ovalZY(cz, cy, rz, ry, sides = 8) {
  return Array.from({ length: sides }, (_, k) => {
    const a = ((k + 0.5) / sides) * 2 * Math.PI;
    return [cz + Math.cos(a) * rz, cy + Math.sin(a) * ry];
  });
}

/** Generates a chamfered rectangular 2D [z, y] loop for the FSB lightening window. */
function roundedRectZY(z0, z1, y0, y1, c) {
  return [
    [z0 + c, y0], [z1 - c, y0], [z1, y0 + c], [z1, y1 - c],
    [z1 - c, y1], [z0 + c, y1], [z0, y1 - c], [z0, y0 + c],
  ];
}

export const AKM_SPEC = {
  name: 'Soviet Izhmash AKM 7.62x39 (415mm barrel, laminated birch)',
  // Center of the right fist around the Bakelite pistol grip, high enough for the index finger to lie on the trigger.
  gripOriginMm: [0, -76, -218],

  materials: {
    // Deep Soviet black-enamel / blued stamped steel receiver, dust cover, barrel, gas block, FSB, muzzle brake
    receiver: { kind: 'steel', hex: 0x2c2e32, bevelHex: 0x4b4f56, shift: 0.012 },
    cover: { kind: 'steel', hex: 0x292b2e, bevelHex: 0x494d53, shift: 0.012 },
    steel: { kind: 'steel', hex: 0x2a2c30, bevelHex: 0x4a4e55, shift: 0.012 },
    muzzle: { kind: 'steel', hex: 0x24262a, bevelHex: 0x44484f, shift: 0.012 },
    small: { kind: 'steel', hex: 0x212327, bevelHex: 0x3e4249, shift: 0.012 },
    pin: { kind: 'steel', hex: 0x35383e, bevelHex: 0x50555d, shift: 0.012 },
    bolt: { kind: 'steel', hex: 0x40444b, bevelHex: 0x626872, shift: 0.014 },
    trigger: { kind: 'bright', hex: 0x525458, bevelHex: 0x72757a },
    // Dark blue-grey parkerized 30-round stamped steel banana magazine
    magazine: { kind: 'steel', hex: 0x464f57, bevelHex: 0x5c6771, knurlDark: 0x2d3339, shift: 0.012 },
    // Warm shellacked Soviet chestnut-amber laminated birch wood (buttstock & upper/lower handguards)
    wood: { kind: 'wood', hex: 0x8a4218, grainHex: 0x54220a, bevelHex: 0xa45424, grooveHex: 0x3b1808, shift: 0.022 },
    // Checkered reddish-brown Bakelite pistol grip
    bakelite: { kind: 'polymer', hex: 0x763419, bevelHex: 0x904524, grooveHex: 0x4d1e0d, shift: 0.016 },
    checkering: { kind: 'polymer', hex: 0x5c2510, bevelHex: 0x763318, shift: 0.058 },
    cavity: { kind: 'cavity', hex: 0x0b0b0d },
  },

  /** Line of sight, level with the bore: across the top of the rear tangent U-notch shoulders to the front post tip.
      Official Soviet Izhmash AKM sight radius = 378.0 mm (-30.0 mm to +348.0 mm). */
  sights: { y: 43.5, notchZ: -30.0, postZ: 348.0 },

  // 1. Slant muzzle compensator (rear collar + detent waist + 43° oblique slant cut clocked 26° toward right/-x).
  muzzle: {
    sides: 10,
    clockDeg: 26,
    zTip: 390.0,       // exact rifle front tip (OAL = 390.0 - (-490.0) = 880.0 mm)
    slantDropMm: 17.0, // total Z span across outer diameter from up-right cutback to down-left spoon tip
    rInner: 5.4,       // open hollow bore (~10.8 mm ID for 7.62x39mm clearance)
    boreBackZ: 360.0,
    stations: [
      { z: 354.0, r: 9.4 },
      { z: 356.5, r: 9.5, role: 'bevel' },
      { z: 361.0, r: 9.5 },
      { z: 362.0, r: 8.4, role: 'bevel' },
      { z: 363.8, r: 8.4 },
      { z: 364.8, r: 9.2, role: 'bevel' },
    ],
    // Spring-loaded muzzle detent pin emerging from FSB front face above the barrel.
    detent: { z: [353.0, 360.2], y: 9.8, r: 1.9, sides: 6 },
  },

  // 2. Exposed barrel + underbarrel cleaning rod.
  barrel: {
    sides: 10,
    // Segmented at retainer, gas block, and FSB boundaries so `finish` never culls an exposed span.
    stations: [
      { z: 145.0, r: 8.0 },
      { z: 160.0, r: 7.4 },
      { z: 236.0, r: 7.4 },
      { z: 256.0, r: 7.1 },
      { z: 336.0, r: 7.1 },
      { z: 357.0, r: 7.0 },
    ],
    cleaningRod: {
      axisY: -13.8,
      sides: 6,
      stations: [
        { z: 146.0, r: 2.25 },
        { z: 162.0, r: 2.25 },
        { z: 248.0, r: 2.25 },
        { z: 260.0, r: 2.25 },
        { z: 336.0, r: 2.25 },
        { z: 342.0, r: 3.1, role: 'bevel' },
        { z: 349.0, r: 3.1 },
      ],
    },
  },

  // 3. Hooded front sight base (FSB): tapered tower, lightening window, windage drum, twin open-top ears, post.
  frontSight: {
    halfWidth: 6.4,
    bevel: 0.9,
    channelHalf: 4.5,
    outline: [
      [335.5, 6.0],
      [337.0, 14.0],
      { z: 341.0, y: 36.2, sill: true, w: 6.4 },
      { z: 342.2, y: 44.5, floor: 36.2, w: 6.7 },
      { z: 344.2, y: 49.2, floor: 36.2, w: 6.6 },
      { z: 350.8, y: 49.2, floor: 36.2, w: 6.6 },
      { z: 352.6, y: 44.2, floor: 36.2, w: 6.7 },
      { z: 353.0, y: 36.2, sill: true, w: 6.4 },
      [354.2, 12.0],
      [354.2, 6.0],
    ],
    window: roundedRectZY(340.0, 350.5, 13.0, 25.0, 1.8),
    drum: { z: 347.5, y: 31.5, r: 5.2, x: [-9.0, 9.0], sides: 8, bevel: 0.9 },
    post: { r: 1.15, y0: 34.5, sides: 6, base: { r: 2.4, y1: 38.0, sides: 6 } },
    collar: { sides: 10, stations: [{ z: 334.0, r: 10.6 }, { z: 356.0, r: 10.6 }] },
    rodFoot: { x: [-6.4, 6.4], y: [-16.8, -6.0], z: [340.0, 354.0], bevel: 0 },
  },

  // 4. Iconic 45-degree AKM gas block + underbarrel bayonet lug / cleaning-rod guide.
  gasBlock: {
    gasCollar: { axisY: 23.5, sides: 8, stations: [{ z: 214.0, r: 9.5 }, { z: 232.0, r: 9.5 }] },
    barrelCollar: { sides: 10, stations: [{ z: 232.0, r: 10.2 }, { z: 259.0, r: 10.2 }, { z: 261.0, r: 9.0, role: 'bevel' }] },
    bridge: {
      halfWidth: 7.2,
      bevel: 1.0,
      outline: [
        [222.0, 14.5],
        [224.0, 31.5],
        [231.5, 31.5],
        [258.0, 8.5],
        [258.0, 5.0],
        [234.0, 5.0],
        [235.5, 8.0],
      ],
    },
    bayonetRail: { x: [-5.5, 5.5], y: [-13.5, -7.0], z: [234.0, 260.0], bevel: 0 },
    bayonetLug: { x: [-5.8, 5.8], y: [-19.5, -11.5], z: [250.0, 258.0], bevel: 0.7 },
    bayonetT: { x: [-7.0, 7.0], y: [-19.5, -16.8], z: [251.5, 257.5], bevel: 0 },
  },

  // 5. Ribbed exposed steel gas tube + upper & lower laminated birch handguards with AKM palm swells.
  gasTube: {
    axisY: 23.5,
    sides: 8,
    stations: [{ z: 151.0, r: 8.4 }, { z: 218.0, r: 8.4 }],
    sideRib: { x: [7.2, 9.6], y: [20.5, 26.8], z: [161.0, 206.0], bevel: 0 },
    rearFerrule: { axisY: 23.5, sides: 8, stations: [{ z: 40.0, r: 14.2 }, { z: 46.5, r: 14.2 }] },
    frontFerrule: { axisY: 23.5, sides: 8, stations: [{ z: 149.5, r: 14.2 }, { z: 156.0, r: 14.2 }] },
    seamFlange: { x: [-11.5, 11.5], y: [11.5, 17.5], z: [44.0, 152.0], bevel: 0 },
  },

  handguard: {
    // Upper arched laminated birch handguard (z = +45..+151 mm), leaving crisp dark seam above lower handguard.
    upper: {
      stations: [
        { z: 45.0, yBot: 16.4, yTop: 36.4, botW: 16.4, midW: 16.8, topW: 10.2 },
        { z: 54.0, yBot: 16.4, yTop: 37.0, botW: 17.0, midW: 17.4, topW: 10.8 },
        { z: 142.0, yBot: 16.4, yTop: 36.4, botW: 16.8, midW: 17.2, topW: 10.4 },
        { z: 151.0, yBot: 16.4, yTop: 35.6, botW: 15.8, midW: 16.2, topW: 9.8 },
      ],
    },
    // Lower laminated birch handguard with signature AKM sculpted palm swells on both flanks (z = 0..+150 mm).
    lower: {
      stations: [
        { z: -2.0, yTop: 13.5, yMid: -6.0, yBot: -31.5, topW: 15.8, swellW: 16.6, bellyW: 13.2 },
        { z: 12.0, yTop: 13.5, yMid: -7.0, yBot: -34.5, topW: 16.2, swellW: 17.4, bellyW: 13.8 },
        { z: 26.0, yTop: 13.5, yMid: -6.5, yBot: -32.0, topW: 16.5, swellW: 19.2, bellyW: 14.0 },
        { z: 58.0, yTop: 13.5, yMid: -5.5, yBot: -28.5, topW: 16.6, swellW: 20.6, bellyW: 13.8 },
        { z: 102.0, yTop: 13.5, yMid: -5.0, yBot: -27.0, topW: 16.4, swellW: 20.4, bellyW: 13.4 },
        { z: 128.0, yTop: 13.5, yMid: -5.0, yBot: -26.0, topW: 16.2, swellW: 17.8, bellyW: 12.8 },
        { z: 151.0, yTop: 13.5, yMid: -5.0, yBot: -24.8, topW: 15.6, swellW: 16.2, bellyW: 12.2 },
      ],
    },
    // Stamped steel lower handguard retainer cap + left-side (+x) front sling loop.
    retainer: {
      stations: [
        { z: 149.0, yTop: 14.2, yMid: -5.0, yBot: -25.4, topW: 16.6, swellW: 17.0, bellyW: 13.0 },
        { z: 159.5, yTop: 14.0, yMid: -5.0, yBot: -24.0, topW: 14.6, swellW: 15.0, bellyW: 11.4 },
      ],
    },
    slingEar: { x: [12.0, 20.0], y: [-11.0, -1.5], z: [151.0, 158.0], bevel: 0 },
    slingLoop: {
      // Left-side (+x) wire D-loop hanging slightly down and back from the retainer ear.
      path: [
        [17.5, -3.5, 154.5],
        [26.5, -7.8, 156.5],
        [27.5, -16.5, 154.5],
        [24.5, -19.5, 148.0],
        [17.5, -10.0, 153.5],
      ],
      normal: [0.35, -0.25, 0.90],
      wireR: 1.55,
    },
  },

  // 6. Rear sight block (RSB) + graduated tangent leaf sight + open U-notch (`rear_notch`).
  rearSight: {
    base: {
      halfWidth: 15.8,
      bevel: 1.0,
      outline: [
        [-22.0, 10.5], [42.0, 10.5], [42.0, 34.0], [34.0, 38.2], [-22.0, 38.2],
      ],
    },
    // Twin left & right protective hinge ears flanking the tangent leaf (|x| >= 7.5 mm, wide clear of sightline!).
    earX: 10.0,
    earHalfWidth: 2.5,
    earOutline: [
      [-22.0, 33.0], [41.5, 33.0], [41.5, 39.0], [37.0, 44.5], [27.0, 45.2], [20.0, 43.0], [10.0, 44.8], [-2.0, 41.0], [-22.0, 39.5],
    ],
    // Right-side (-x) gas-tube locking lever on the RSB flank.
    gasLever: {
      x: -14.8,
      halfWidth: 1.5,
      bevel: 0.4,
      outline: [[15.0, 29.0], [27.0, 36.0], [30.0, 33.0], [18.0, 25.0]],
    },
    // Tangent leaf blade sitting cleanly 2.3 mm below `sights.y = 43.5 mm` so it never enters the sightline corridor.
    leaf: { x: [-6.0, 6.0], y: [37.5, 41.2], z: [-29.0, 28.0], bevel: 0 },
    slider: { x: [-8.2, 8.2], y: [37.2, 41.5], z: [-23.0, -13.0], bevel: 0.5 },
    sliderButtons: { z: -18.0, y: 39.3, r: 2.1, x: [-10.2, 10.2], sides: 6, bevel: 0 },
    // Open-top U-notch saddle (`rear_notch` part): top of shoulders at EXACT `sights.y = 43.5 mm`!
    notch: {
      halfWidth: 6.2,
      channelHalf: 1.65,
      bevel: 0.35,
      thick: 3.0,
      yBase: 37.5,
      yFloor: 41.5,
    },
    // Subtle outer lip shoulders flanking the rear leaf bar (outside `|x| >= 5.8 mm`, low profile flush with bar).
    rearTabs: { x: [5.8, 7.2], y: [41.0, 44.2], z: [-31.5, -28.5], bevel: 0 },
  },

  // 7. Stamped AKM receiver + ribbed top dust cover + right-side bolt carrier, charging handle, and selector lever.
  receiver: {
    coreHalfWidth: 14.3,
    skinX: 15.2,
    skinHalfWidth: 1.1,
    skinBevel: 0.4,
    dimpleHoleBevel: 0.5,
    outline: [
      [-250.0, -32.5], [0.0, -29.5], [0.0, 12.5], [-250.0, 12.5],
    ],
    // Oval magazine stabilization dimples stamped inward on BOTH sides (-x and +x).
    dimple: ovalZY(-80.0, -10.5, 10.5, 4.7, 8),
    dimpleBack: { x: [13.0, 14.3], y: [-16.5, -4.5], z: [-92.0, -68.0] },
    // Trunnion & FCG axis rivets (calibrated directly to Armémuseum right & left plates; 35 mm hammer-to-trigger spacing).
    rivets: [
      { z: -12.0, y: 4.5, r: 2.5, sides: 6 },
      { z: -28.0, y: 4.5, r: 2.5, sides: 6 },
      { z: -57.0, y: -12.0, r: 2.4, sides: 6 },
      { z: -114.0, y: -7.0, r: 2.0, sides: 6 },
      { z: -116.0, y: -16.0, r: 2.4, sides: 6 },
      { z: -132.0, y: -15.5, r: 2.8, sides: 6 },
      { z: -167.0, y: -18.0, r: 2.8, sides: 6 },
      { z: -214.0, y: -8.0, r: 2.5, sides: 6 },
      { z: -238.0, y: 4.5, r: 2.6, sides: 6 },
    ],
    rivetProtrude: 1.2,
  },

  dustCover: {
    // Symmetric cross-section half-profile [x, y] from base up over 2 horizontal reinforcing ribs to domed crown.
    halfSection: [
      [15.8, 11.0],
      [15.8, 15.0],
      [16.6, 16.4], // lower horizontal stamped rib
      [15.4, 18.0],
      [15.2, 23.0],
      [15.6, 24.8], // upper horizontal stamped rib
      [14.0, 26.8],
      [10.8, 32.0],
      [5.8, 34.5],
    ],
    // Right (-x) cutout profile across the ejection port span: lower wall steps inward so bolt carrier sits in a true 3D slot!
    portCutX: 9.8,
    portCutMaxY: 24.5,
    stations: [
      { z: -246.5, yScale: 0.28, wScale: 0.94, portOpen: false },
      { z: -238.0, yScale: 0.64, wScale: 0.98, portOpen: false },
      { z: -222.0, yScale: 1.00, wScale: 1.00, portOpen: false },
      { z: -102.0, yScale: 1.00, wScale: 1.00, portOpen: false },
      { z: -98.0, yScale: 1.00, wScale: 1.00, portOpen: true },
      { z: -24.0, yScale: 1.00, wScale: 1.00, portOpen: true },
      { z: -20.0, yScale: 0.94, wScale: 0.96, portOpen: true },
    ],
    releaseButton: { x: [-5.0, 5.0], y: [14.5, 21.5], z: [-251.5, -240.0], bevel: 0.9 },
  },

  // Right-side (-x) ONLY: bolt carrier, sculpted hooked charging handle, and long stamped AKM safety/selector lever.
  rightControls: {
    boltCarrier: { x: [-16.2, -9.5], y: [13.0, 23.5], z: [-99.0, -21.5], bevel: 1.1 },
    // Sculpted hooked charging handle lofted along -x from the bolt carrier out to x = -36.8 mm (z = -31.6..-22.3 mm).
    chargingHandle: {
      rings: [
        { x: -13.5, cy: 18.0, cz: -26.5, ry: 4.0, rz: 4.2 },
        { x: -20.5, cy: 17.8, cz: -26.7, ry: 3.3, rz: 4.0 },
        { x: -28.5, cy: 19.6, cz: -27.0, ry: 3.3, rz: 4.2 },
        { x: -34.8, cy: 22.8, cz: -27.3, ry: 3.5, rz: 4.3 },
        { x: -36.8, cy: 24.4, cz: -27.5, ry: 2.3, rz: 3.0 },
      ],
      sides: 6,
    },
    selector: {
      pivot: { z: -196.0, y: -2.0, r: 7.6, x: [-19.0, -14.5], sides: 8, bevel: 0.8 },
      rivet: { z: -196.0, y: -2.0, r: 3.4, x: [-20.2, -18.0], sides: 6, bevel: 0 },
      // Long stamped lever arm running from rear pivot up-forward to the ejection port lower lip.
      arm: {
        x: -17.6,
        halfWidth: 1.4,
        bevel: 0.4,
        outline: [
          [-200.0, -7.5], [-192.0, -7.5], [-92.0, 9.5], [-92.0, 15.5], [-104.0, 16.0], [-200.0, 3.5],
        ],
      },
      // Raised stamped spine rib along the selector lever + bent-out finger tab at front tip.
      armRib: {
        x: -19.0,
        halfWidth: 0.8,
        bevel: 0.3,
        outline: [
          [-188.0, -3.5], [-106.0, 9.8], [-106.0, 12.6], [-188.0, -0.7],
        ],
      },
      fingerTab: { x: [-23.6, -16.8], y: [9.5, 16.0], z: [-105.0, -91.5], bevel: 0.7 },
    },
  },

  // 8. Trigger guard, curved trigger, magazine catch housing, and protruding paddle magazine release lever.
  triggerGroup: {
    guard: {
      width: 13.5,
      thick: 2.8,
      bevel: 0.4,
      path: [
        [-188.0, -29.0], [-184.5, -56.5], [-178.0, -63.0], [-140.0, -63.0], [-134.5, -57.0], [-134.0, -29.0],
      ],
    },
    trigger: {
      width: 6.8,
      thick: 3.2,
      bevel: 0.4,
      path: [
        [-168.0, -29.0, 1.0, 1.2], [-171.0, -38.5, 1.0, 1.05], [-170.0, -47.0, 1.0, 0.95],
        [-165.0, -53.0, 1.0, 0.85], [-158.0, -56.5, 0.9, 0.7],
      ],
    },
    magCatchCore: { x: [-8.5, 8.5], y: [-51.0, -29.0], z: [-134.0, -113.0], bevel: 0 },
    magCatchEar: { x: [8.0, 10.6], y: [-58.5, -29.5], z: [-134.0, -115.0], bevel: 0.5 },
    magCatchPin: { z: -124.0, y: -48.0, r: 2.2, x: [-11.5, 11.5], sides: 6 },
    // Iconic AKM paddle magazine release lever protruding beneath the catch housing behind the mag spine.
    paddle: {
      halfWidth: 4.5,
      bevel: 0.5,
      outline: [
        [-125.0, -44.0], [-116.5, -44.0], [-118.0, -58.5], [-122.0, -67.5], [-124.0, -67.0], [-123.5, -57.0],
      ],
    },
  },

  // 9. 30-round stamped steel ribbed 7.62x39mm banana magazine (true constant-radius arc fit to photo).
  magazine: {
    arcCenter: [114.3, -5.6], // [z, y] center of curvature in gunsmith mm
    rBack: 223.0,
    rFront: 162.5,            // chord = 60.5 mm (7.62x39mm cartridge length 56.0 mm + steel walls)
    anglesDeg: [4.0, 12.5, 21.0, 29.5, 38.0, 46.5, 56.5],
    // Half cross-section [u from rear spine (0) to front wall (1), halfWidth x]:
    // raised rear weld seam + 3 iconic longitudinal stamped side reinforcing ribs per flank!
    side: [
      [0.00, 4.4], [0.05, 11.6],
      [0.16, 12.2], [0.22, 13.4], [0.28, 11.5], // rear stamped side rib
      [0.42, 11.5], [0.48, 13.4], [0.54, 11.5], // center stamped side rib
      [0.68, 11.5], [0.74, 13.4], [0.80, 11.8], // front stamped side rib
      [0.95, 11.8], [1.00, 9.2],
    ],
    ribFaces: [2, 3, 5, 6, 8, 9],
    floorplate: {
      angleTopDeg: 55.8,
      angleBotDeg: 58.0,
      overhangBack: 3.5,
      overhangFront: 3.5,
      halfWidth: 14.4,
      corner: 2.2,
    },
    rearLug: { x: [-9.0, 9.0], y: [-37.0, -27.0], z: [-115.0, -106.0], bevel: 0.6 },
  },

  // 10. Checkered reddish-brown Bakelite AKM pistol grip + stamped steel top ferrule collar.
  grip: {
    ferrule: { x: [-15.4, 15.4], y: [-35.0, -29.0], z: [-238.5, -187.5], bevel: 0.8 },
    round: [[0, 0.42], [0.16, 0.88], [0.48, 1.0], [0.82, 0.86], [1, 0.42]],
    rings: [
      { back: [-236.0, -32.0], front: [-188.0, -32.0], w: 14.2 },
      { back: [-238.5, -42.0], front: [-185.5, -42.0], w: 15.0 },
      { back: [-235.0, -52.0], front: [-190.0, -52.0], w: 14.4 },
      { back: [-234.0, -60.0], front: [-197.0, -64.0], w: 13.8 },
      { back: [-242.5, -86.0], front: [-204.5, -90.0], w: 14.5 },
      { back: [-250.5, -112.0], front: [-212.5, -116.0], w: 14.8 },
      { back: [-252.0, -123.5], front: [-214.0, -128.0], w: 14.0 },
      { back: [-243.0, -131.5], front: [-216.5, -133.0], w: 11.0 },
    ],
    checkered: [3, 5],
    leanDeg: 70, // steeper Soviet AKM pistol grip angle (~16-20 deg from vertical)
  },

  // 11. Laminated birch AKM fixed buttstock (measured Armémuseum comb & wrist dip + steel buttplate + bottom rear swivel).
  stock: {
    stations: [
      { z: -246.0, yTop: 10.5, yBot: -33.5, topW: 12.2, upperW: 15.6, lowerW: 15.4, botW: 12.2 },
      { z: -260.0, yTop: 8.5, yBot: -37.5, topW: 11.6, upperW: 15.2, lowerW: 14.8, botW: 11.8 },
      { z: -290.0, yTop: 1.0, yBot: -46.5, topW: 11.2, upperW: 14.8, lowerW: 14.4, botW: 11.4 },
      { z: -318.0, yTop: -4.5, yBot: -54.5, topW: 11.2, upperW: 15.2, lowerW: 14.8, botW: 11.6 },
      { z: -345.0, yTop: 0.2, yBot: -61.0, topW: 12.0, upperW: 16.4, lowerW: 16.0, botW: 12.4 },
      { z: -410.0, yTop: 0.7, yBot: -78.0, topW: 13.0, upperW: 18.0, lowerW: 17.6, botW: 13.4 },
      { z: -481.5, yTop: 1.0, yBot: -93.5, zBotShift: -3.5, topW: 13.6, upperW: 19.2, lowerW: 18.8, botW: 14.2 },
    ],
    buttplate: [
      { z: -480.0, yTop: 1.3, yBot: -93.8, zBotShift: -3.5, topW: 13.8, upperW: 19.5, lowerW: 19.1, botW: 14.4 },
      { z: -484.5, yTop: 1.0, yBot: -94.0, zBotShift: -4.5, topW: 13.8, upperW: 19.6, lowerW: 19.2, botW: 14.4 },
      // Rearmost tip hits z = -485.0 + (-5.0) = -490.0 mm (exact OAL = 880.0 mm!)
      { z: -485.0, yTop: -1.5, yBot: -91.5, zBotShift: -5.0, topW: 11.4, upperW: 16.8, lowerW: 16.4, botW: 12.0 },
    ],
    trapdoor: { halfWidth: 8.2, y: [-58.0, -24.0], z: [-488.0, -483.0], tiltDeg: 3.0 },
    // Bottom-mounted AKM rear sling swivel near the toe of the buttstock.
    swivel: {
      mount: { x: [-5.8, 5.8], y: [-86.5, -76.5], z: [-440.0, -418.0], bevel: 0 },
      pivot: [-430.0, -85.0],
      dir: [-12.0, -16.0],
      loop: [[5.5, 0], [12.8, 8.5], [7.2, 17.5]],
      wireR: 1.55,
    },
  },

  /** Where the support hand cradles the lower palm-swell birch handguard (z from receiver front face). */
  supportHandZ: 78,
};

/** Computes the [z, y] rear & front points on the AKM banana magazine's constant-radius circular arc. */
function magArcRing(mag, deg, { backOff = 0, frontOff = 0 } = {}) {
  const th = (deg * Math.PI) / 180;
  const [zc, yc] = mag.arcCenter;
  const rb = mag.rBack + backOff, rf = mag.rFront - frontOff;
  return {
    back: [zc - rb * Math.cos(th), yc - rb * Math.sin(th)],
    front: [zc - rf * Math.cos(th), yc - rf * Math.sin(th)],
  };
}

/** A chamfered 8-vertex rectangular ring between `back` and `front` [z, y] endpoints, `w` half-wide. */
function wellRing({ back: [zr, yr], front: [zf, yf], w }, corner) {
  const c = Math.min(corner, w * 0.45);
  const at = (x, u) => [x, yr + (yf - yr) * u, zr + (zf - zr) * u];
  const len = Math.hypot(zf - zr, yf - yr) || 1;
  const cu = Math.min(c / len, 0.2);
  return [
    at(w, cu), at(w, 1 - cu), at(w - c, 1), at(c - w, 1),
    at(-w, 1 - cu), at(-w, cu), at(c - w, 0), at(w - c, 0),
  ];
}

/** Sling wire loop points from `pivot` [z, y] along `dir` [dz, dy]. */
function slingLoop([z, y], dir, loop) {
  const long = Math.hypot(...dir);
  const at = ([out, down], s) => [s * out, y + (dir[1] / long) * down, z + (dir[0] / long) * down];
  return {
    path: [...loop.map((p) => at(p, 1)), ...[...loop].reverse().map((p) => at(p, -1))],
    normal: cross([1, 0, 0], [0, dir[1], dir[0]]),
  };
}

/** Builds a watertight closed-manifold hollow slant muzzle compensator (zero open edges). */
function emitSlantBrake(gun, muz, mat, cavityMat) {
  const N = muz.sides;
  const off = N % 4 === 0 ? 0.5 : 0;
  const angles = Array.from({ length: N }, (_, k) => ((k + off) / N) * 2 * Math.PI);
  const clockRad = (muz.clockDeg * Math.PI) / 180;
  // Unit XY normal pointing up-and-right (+y, -x) where the slant opens!
  const nx = -Math.sin(clockRad), ny = Math.cos(clockRad);
  const rOut = muz.stations.at(-1).r;
  // Normalize projection across discrete polygon vertices so the spoon tip hits exact `muz.zTip`!
  const projs = angles.map((a) => nx * Math.cos(a) + ny * Math.sin(a));
  const pMin = Math.min(...projs), pMax = Math.max(...projs);
  const slope = muz.slantDropMm / ((pMax - pMin) * rOut);
  const zMid = muz.zTip + slope * rOut * pMin;
  const zPlane = (x, y) => zMid - slope * (nx * x + ny * y);

  // Place a pre-slant cylindrical ring cleanly behind the shortest cutback vertex (C4-safe!).
  const zMinCut = Math.min(...angles.map((a) => zPlane(Math.cos(a) * rOut, Math.sin(a) * rOut)));
  const preSlantZ = Math.max(muz.stations.at(-1).z + 1.5, zMinCut - 2.0);
  const cylStations = [...muz.stations, { z: preSlantZ, r: rOut, role: 'body' }];

  const ringOf = (z, r) => angles.map((a) => [Math.cos(a) * r, Math.sin(a) * r, z]);
  const outerRings = cylStations.map((s) => ringOf(s.z, s.r));
  const outerSlant = angles.map((a) => {
    const x = Math.cos(a) * rOut, y = Math.sin(a) * rOut;
    return [x, y, zPlane(x, y)];
  });
  outerRings.push(outerSlant);

  const innerSlant = angles.map((a) => {
    const x = Math.cos(a) * muz.rInner, y = Math.sin(a) * muz.rInner;
    return [x, y, zPlane(x, y)];
  });
  const innerBack = ringOf(muz.boreBackZ, muz.rInner);
  const faces = [];

  // 1. Outer revolved cylinder wall + slant ramp.
  for (let i = 0; i + 1 < outerRings.length; i++) {
    const role = cylStations[i + 1]?.role ?? 'body';
    for (let k = 0; k < N; k++) {
      const next = (k + 1) % N;
      faces.push({ points: [outerRings[i][k], outerRings[i][next], outerRings[i + 1][next], outerRings[i + 1][k]], role, mat });
    }
  }
  // 2. Oblique planar slant rim bridging outerSlant to innerSlant.
  for (let k = 0; k < N; k++) {
    const next = (k + 1) % N;
    faces.push({ points: [outerSlant[k], outerSlant[next], innerSlant[next], innerSlant[k]], role: 'bevel', mat });
  }
  // 3. Inner hollow bore wall (inward-facing toward bore axis).
  for (let k = 0; k < N; k++) {
    const next = (k + 1) % N;
    faces.push({ points: [innerSlant[k], innerSlant[next], innerBack[next], innerBack[k]], role: 'cavity', mat: cavityMat });
  }
  // 4. Inner bore rear cap.
  const cBack = [0, 0, muz.boreBackZ];
  for (let k = 0; k < N; k++) {
    const next = (k + 1) % N;
    faces.push({ points: [innerBack[k], innerBack[next], cBack], role: 'cavity', mat: cavityMat });
  }
  // 5. Rear solid cap closing outerRings[0].
  const cRear = [0, 0, cylStations[0].z];
  for (let k = 0; k < N; k++) {
    const next = (k + 1) % N;
    faces.push({ points: [cRear, outerRings[0][next], outerRings[0][k]], role: 'end', mat });
  }

  gun.emitSolid(faces, mat, { refCenter: [0, 0, 0.5 * (cylStations[0].z + muz.zTip)] });
}

/** 10-vertex rounded wooden lower-handguard / retainer ring with sculpted palm swells. */
function lowerGuardRing({ z, yTop, yMid, yBot, topW, swellW, bellyW }) {
  const yHi = yTop - 3.5;
  const yLo = yBot + (yMid - yBot) * 0.42;
  const crestB = bellyW * 0.62;
  return [
    [topW * 0.85, yTop, z], [topW, yHi, z], [swellW, yMid, z], [bellyW, yLo, z], [crestB, yBot, z],
    [-crestB, yBot, z], [-bellyW, yLo, z], [-swellW, yMid, z], [-topW, yHi, z], [-topW * 0.85, yTop, z],
  ];
}

/** 8-vertex arched laminated birch upper-handguard ring. */
function upperGuardRing({ z, yBot, yTop, botW, midW, topW }) {
  const yMid = yBot + (yTop - yBot) * 0.45;
  const ySh = yBot + (yTop - yBot) * 0.84;
  return [
    [topW * 0.55, yTop, z], [topW, ySh, z], [midW, yMid, z], [botW, yBot, z],
    [-botW, yBot, z], [-midW, yMid, z], [-topW, ySh, z], [-topW * 0.55, yTop, z],
  ];
}

/** Builds the Soviet Izhmash AKM purely from `spec` at `scale` on `bone`. */
export function buildAkm({ spec = AKM_SPEC, scale: gunScale = 1.0, bone = STATIC } = {}) {
  const gun = createGun({ name: spec.name, gripOriginMm: spec.gripOriginMm, scale: gunScale, bone });
  const m = Object.fromEntries(Object.entries(spec.materials).map(([key, { kind, hex, ...rest }]) => [key, FINISHES[kind](hex, rest)]));
  const box = ({ x, y, z, bevel = 0 }, mat, opts) => gun.boxMm(x, y, z, bevel, mat, opts);
  const pin = ({ z, y, r, x: [x0, x1], sides, bevel = 0 }, mat) => gun.cylinderX(z, y, x0, x1, r, sides, mat, { bevel });
  const { sights } = spec;

  gun.part('barrel', () => {
    gun.lathe(spec.barrel.stations, m.steel, { sides: spec.barrel.sides });
    const rod = spec.barrel.cleaningRod;
    gun.lathe(rod.stations, m.small, { sides: rod.sides, axisY: rod.axisY });
  });

  gun.part('muzzle_brake', () => {
    emitSlantBrake(gun, spec.muzzle, m.muzzle, m.cavity);
    const { z, y, r, sides } = spec.muzzle.detent;
    gun.lathe(z.map((at) => [at, r]), m.pin, { sides, axisY: y });
  });

  gun.part('front_sight_base', () => {
    const fs = spec.frontSight;
    gun.plateX(fs.outline, m.steel, { halfWidth: fs.halfWidth, bevel: fs.bevel, channelHalf: fs.channelHalf, holes: [fs.window] });
    pin(fs.drum, m.small);
    gun.lathe(fs.collar.stations, m.steel, { sides: fs.collar.sides });
    box(fs.rodFoot, m.steel);
  });
  gun.part('front_post', () => {
    const { r, y0, sides } = spec.frontSight.post;
    gun.cylinderY(0, sights.postZ, y0, sights.y, r, sides, m.small);
  });
  gun.part('front_post_base', () => {
    const { y0, base } = spec.frontSight.post;
    gun.cylinderY(0, sights.postZ, y0, base.y1, base.r, base.sides, m.small);
  });

  gun.part('gas_block', () => {
    const gb = spec.gasBlock;
    gun.lathe(gb.gasCollar.stations, m.steel, { sides: gb.gasCollar.sides, axisY: gb.gasCollar.axisY });
    gun.lathe(gb.barrelCollar.stations, m.steel, { sides: gb.barrelCollar.sides });
    gun.plateX(gb.bridge.outline, m.steel, { halfWidth: gb.bridge.halfWidth, bevel: gb.bridge.bevel });
    box(gb.bayonetRail, m.steel);
    box(gb.bayonetLug, m.small);
    box(gb.bayonetT, m.small);
  });

  gun.part('gas_tube', () => {
    const gt = spec.gasTube;
    gun.lathe(gt.stations, m.steel, { sides: gt.sides, axisY: gt.axisY });
    for (const s of [-1, 1]) {
      box({ x: [s * gt.sideRib.x[0], s * gt.sideRib.x[1]], y: gt.sideRib.y, z: gt.sideRib.z, bevel: gt.sideRib.bevel }, m.steel);
    }
    gun.lathe(gt.rearFerrule.stations, m.small, { sides: gt.rearFerrule.sides, axisY: gt.rearFerrule.axisY });
    gun.lathe(gt.frontFerrule.stations, m.small, { sides: gt.frontFerrule.sides, axisY: gt.frontFerrule.axisY });
    box(gt.seamFlange, m.small);
  });

  gun.part('handguard_upper', () => {
    gun.loftRings(spec.handguard.upper.stations.map(upperGuardRing), m.wood, {
      roleOf: (_i, k) => (k === 0 || k === 7 ? 'bevel' : 'body'),
    });
  });

  gun.part('handguard_lower', () => {
    const hg = spec.handguard;
    gun.loftRings(hg.lower.stations.map(lowerGuardRing), m.wood, {
      roleOf: (_i, k) => (k === 1 || k === 7 ? 'bevel' : 'body'),
    });
    gun.loftRings(hg.retainer.stations.map(lowerGuardRing), m.small);
    box(hg.slingEar, m.small);
    gun.wire(hg.slingLoop.path, hg.slingLoop.wireR, m.small, { normal: hg.slingLoop.normal, closed: true });
  });

  gun.part('rear_sight', () => {
    const rs = spec.rearSight;
    gun.plateX(rs.base.outline, m.steel, { halfWidth: rs.base.halfWidth, bevel: rs.base.bevel });
    for (const s of [-1, 1]) {
      gun.plateX(rs.earOutline, m.steel, { x: s * rs.earX, halfWidth: rs.earHalfWidth, bevel: 0.5 });
      box({ x: [s * rs.rearTabs.x[0], s * rs.rearTabs.x[1]], y: rs.rearTabs.y, z: rs.rearTabs.z, bevel: rs.rearTabs.bevel }, m.small);
    }
    gun.plateX(rs.gasLever.outline, m.small, { x: rs.gasLever.x, halfWidth: rs.gasLever.halfWidth, bevel: rs.gasLever.bevel });
    box(rs.leaf, m.small);
    box(rs.slider, m.small);
    pin(rs.sliderButtons, m.pin);
  });
  gun.part('rear_notch', () => {
    const n = spec.rearSight.notch;
    const z0 = sights.notchZ - n.thick / 2, z1 = sights.notchZ + n.thick / 2;
    const outline = [
      [z0, n.yBase], [z1, n.yBase],
      { z: z1, y: n.yFloor, sill: true },
      { z: z1, y: sights.y, floor: n.yFloor },
      { z: z0, y: sights.y, floor: n.yFloor },
      { z: z0, y: n.yFloor, sill: true },
    ];
    gun.plateX(outline, m.small, { halfWidth: n.halfWidth, bevel: n.bevel, channelHalf: n.channelHalf });
  });

  gun.part('receiver', () => {
    const rec = spec.receiver;
    gun.plateX(rec.outline, m.receiver, { halfWidth: rec.coreHalfWidth, bevel: 0 });
    for (const s of [-1, 1]) {
      // Stamped outer receiver side skins with true 3D recessed beveled oval mag stabilization dimples on both flanks.
      gun.plateX(rec.outline, m.receiver, {
        x: s * rec.skinX, halfWidth: rec.skinHalfWidth, bevel: rec.skinBevel,
        holeBevel: rec.dimpleHoleBevel, holes: [rec.dimple],
      });
      box({
        x: [s * rec.dimpleBack.x[0], s * rec.dimpleBack.x[1]],
        y: rec.dimpleBack.y,
        z: rec.dimpleBack.z,
      }, m.small);
    }
    const outerX = rec.skinX + rec.skinHalfWidth;
    for (const rv of rec.rivets) {
      pin({ ...rv, x: [-(outerX + rec.rivetProtrude), outerX + rec.rivetProtrude], bevel: 0 }, m.pin);
    }
  });

  gun.part('dust_cover', () => {
    const dc = spec.dustCover;
    const yBase = dc.halfSection[0][1];
    const rings = dc.stations.map(({ z, yScale, wScale, portOpen }) => {
      const left = dc.halfSection.map(([x, y]) => [x * wScale, yBase + (y - yBase) * yScale, z]);
      const right = [...dc.halfSection].reverse().map(([x, y]) => {
        const yy = yBase + (y - yBase) * yScale;
        const xx = portOpen && yy <= dc.portCutMaxY ? Math.min(x * wScale, dc.portCutX) : x * wScale;
        return [-xx, yy, z];
      });
      return [...left, ...right];
    });
    const ribSides = new Set([1, 2, 4, 5, 11, 12, 14, 15]);
    gun.loftRings(rings, m.cover, { roleOf: (_i, k) => (ribSides.has(k) ? 'bevel' : 'body') });
    box(dc.releaseButton, m.small);
  });

  gun.part('bolt_and_selector', () => {
    const rc = spec.rightControls;
    box(rc.boltCarrier, m.bolt);
    const ch = rc.chargingHandle;
    const chRings = ch.rings.map(({ x, cy, cz, ry, rz }) => Array.from({ length: ch.sides }, (_, k) => {
      const a = ((k + 0.5) / ch.sides) * 2 * Math.PI;
      return [x, cy + Math.sin(a) * ry, cz + Math.cos(a) * rz];
    }));
    gun.loftRings(chRings, m.bolt);

    const sel = rc.selector;
    pin(sel.pivot, m.small);
    pin(sel.rivet, m.pin);
    gun.plateX(sel.arm.outline, m.steel, { x: sel.arm.x, halfWidth: sel.arm.halfWidth, bevel: sel.arm.bevel });
    gun.plateX(sel.armRib.outline, m.small, { x: sel.armRib.x, halfWidth: sel.armRib.halfWidth, bevel: sel.armRib.bevel });
    box(sel.fingerTab, m.small);
  });

  gun.part('trigger_group', () => {
    const tg = spec.triggerGroup;
    gun.sweepStrip(tg.guard.path, tg.guard.width, tg.guard.thick, m.steel, { bevel: tg.guard.bevel });
    gun.sweepStrip(tg.trigger.path, tg.trigger.width, tg.trigger.thick, m.trigger, { bevel: tg.trigger.bevel });
    box(tg.magCatchCore, m.steel);
    for (const s of [-1, 1]) {
      box({ x: [s * tg.magCatchEar.x[0], s * tg.magCatchEar.x[1]], y: tg.magCatchEar.y, z: tg.magCatchEar.z, bevel: tg.magCatchEar.bevel }, m.steel);
    }
    pin(tg.magCatchPin, m.pin);
    gun.plateX(tg.paddle.outline, m.small, { halfWidth: tg.paddle.halfWidth, bevel: tg.paddle.bevel });
  });

  gun.part('magazine', () => {
    const mag = spec.magazine, count = mag.side.length;
    const magRings = mag.anglesDeg.map((deg) => {
      const { back, front } = magArcRing(mag, deg);
      const at = ([u, x], s) => [s * x, back[1] + (front[1] - back[1]) * u, back[0] + (front[0] - back[0]) * u];
      return [...mag.side.map((p) => at(p, 1)), ...[...mag.side].reverse().map((p) => at(p, -1))];
    });
    gun.loftRings(magRings, m.magazine, {
      roleOf: (_i, k) => {
        const idx = k < count ? k : 2 * count - 2 - k;
        return mag.ribFaces.includes(idx) ? 'bevel' : 'body';
      },
    });
    const fp = mag.floorplate;
    const fpRings = [fp.angleTopDeg, fp.angleBotDeg].map((deg) => {
      const { back, front } = magArcRing(mag, deg, { backOff: fp.overhangBack, frontOff: fp.overhangFront });
      return wellRing({ back, front, w: fp.halfWidth }, fp.corner);
    });
    gun.loftRings(fpRings, m.small);
    box(mag.rearLug, m.small);
  });

  gun.part('grip', () => {
    const g = spec.grip, count = g.round.length;
    box(g.ferrule, m.small);
    const [first, last] = g.checkered;
    gun.loftRings(g.rings.map(({ back, front, w }) => {
      const at = ([u, share], s) => [s * share * w, back[1] + (front[1] - back[1]) * u, back[0] + (front[0] - back[0]) * u];
      return [...g.round.map((p) => at(p, 1)), ...[...g.round].reverse().map((p) => at(p, -1))];
    }), m.bakelite, {
      matOf: (i, k) => (i >= first && i <= last && [1, 2, count + 1, count + 2].includes(k) ? m.checkering : m.bakelite),
    });
  });

  gun.part('stock', () => {
    const st = spec.stock;
    gun.sculptedStock(st.stations, m.wood);
    if (st.swivel) {
      box(st.swivel.mount, m.small);
      const { path, normal } = slingLoop(st.swivel.pivot, st.swivel.dir, st.swivel.loop);
      gun.wire(path, st.swivel.wireR, m.small, { normal, closed: true });
    }
  });

  gun.part('buttplate', () => {
    const { buttplate, trapdoor: { halfWidth, y, z, tiltDeg } } = spec.stock;
    gun.sculptedStock(buttplate, m.small);
    gun.boxMm([-halfWidth, halfWidth], y, z, 0.5, m.steel, { rot: [tiltDeg, 0, 0], pivot: [0, (y[0] + y[1]) / 2, z[0]] });
  });

  return gun;
}

// --- Continuous Sightline Audit ---

/** Aimed eye relief behind the rear tangent U-notch (mm and metres); shared by `auditAkmSightline` and `akmHolds`. */
const AKM_EYE_RELIEF_MM = 235, AKM_EYE_RELIEF = AKM_EYE_RELIEF_MM / 1000;

/** Audits the line of sight along the AKM tangent rear U-notch to the front sight post tip after `finish` culling.
    Both `rear_notch` shoulders and `front_post` tip must sit flush at `sights.y` with zero ray/corridor hits and
    a crisp open U-notch (`notchMm` reports the nearest distance from the sightline to the U-notch walls/floor). */
export function auditAkmSightline(spec = AKM_SPEC, { corridorMm = 1.5, eyeReliefMm = AKM_EYE_RELIEF_MM } = {}) {
  const from = vertices.length, sights = ['rear_notch', 'front_post'], laid = [], left = sights.map(() => []), walls = [];
  const inMm = (p) => p.map((v, k) => v * 1000 + spec.gripOriginMm[k]);
  try {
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
  const [rear, front] = [0, 1].map((i) => {
    const was = topOf(laid[i].flat().map(inMm)), is = topOf(left[i].flat());
    const unique = [...new Map(was.map((p) => [p.map((v) => Math.round(v * 1000)).join(), p])).values()];
    const at = mean(unique);
    const lost = span(was).map(([lo, hi], k) => { const [low, high] = span(is)[k]; return [low - lo, high - hi]; });
    return {
      at,
      halfDepth: (span(was)[2][1] - span(was)[2][0]) / 2,
      heightMm: at[1] + (lost[1][0] + lost[1][1]) / 2,
      lostMm: Math.max(...lost.flat().map(Math.abs)),
    };
  });
  const dir = unit(sub(front.at, rear.at)), eye = sub(rear.at, scale(dir, eyeReliefMm)), end = add(front.at, scale(dir, front.halfDepth));
  const [apart, notchRim] = [walls, left[0]].map((tris) => tris.map((tri) => segmentToTriangle(eye, end, tri)));
  const within = (distances, mm) => distances.filter((d) => !(d > mm)).length;
  const found = {
    eyeReliefMm,
    sightRadiusMm: front.at[2] - rear.at[2],
    rearHeightMm: rear.heightMm,
    frontHeightMm: front.heightMm,
    heightDeltaMm: front.heightMm - rear.heightMm,
    lostMm: Math.max(rear.lostMm, front.lostMm),
    rayHits: within([...apart, ...notchRim], 1e-6),
    corridorHits: within(apart, corridorMm),
    clearanceMm: Math.min(...apart),
    notchMm: Math.min(...notchRim),
    notchTriangles: left[0].length,
    postTriangles: left[1].length,
    walls: walls.length,
  };
  return {
    ...found,
    ok: Math.abs(found.heightDeltaMm) < 0.005
      && found.lostMm < 0.005
      && found.rayHits === 0
      && found.corridorHits === 0
      && found.notchMm > 1.2,
  };
}

// --- In the Hands ---

const PALM = { bare: 0.022, gloved: 0.026 };
const FIST_HALF = 0.020;
// Soldier right eye in the aimed stance; AKM tangent rear sight sits forward over the trunnion (`AKM_EYE_RELIEF_MM` mm).
const AIMED_EYE = [-0.123, 1.579, 0.237];

/** Half-width of the Bakelite pistol grip at height `y` (gunsmith mm). */
function gripHalfAt({ rings }, y) {
  const mid = rings.map(({ back, front }) => (back[1] + front[1]) / 2);
  const below = mid.findIndex((at) => at <= y);
  if (below <= 0) return rings.at(below).w;
  const share = (mid[below - 1] - y) / (mid[below - 1] - mid[below]);
  return rings[below - 1].w + (rings[below].w - rings[below - 1].w) * share;
}

/** Interpolates lower handguard bottom height & palm-swell half-width at `z` (gunsmith mm). */
function lowerGuardAt(spec, z) {
  const st = spec.handguard.lower.stations;
  const i = st.findIndex((s, k) => k > 0 && z >= st[k - 1].z && z <= s.z);
  if (i < 0) return z < st[0].z ? st[0] : st.at(-1);
  const a = st[i - 1], b = st[i], t = (z - a.z) / Math.max(b.z - a.z, 1e-6);
  const lerp = (u, v) => u + (v - u) * t;
  return {
    yTop: lerp(a.yTop, b.yTop),
    yMid: lerp(a.yMid, b.yMid),
    yBot: lerp(a.yBot, b.yBot),
    swellW: lerp(a.swellW, b.swellW),
  };
}

/** Places the AKM in the right hand, and in the left if `opts.left` is set, as `arms.mjs#held` expects. */
export function holdAkm(opts, { spec = AKM_SPEC, gunScale = 1.0 } = {}) {
  const build = () => buildAkm({ spec, scale: gunScale });
  const [, gy, gz] = spec.gripOriginMm;
  const lg = lowerGuardAt(spec, spec.supportHandZ);
  const supportCenterY = 0.5 * (lg.yTop + lg.yBot);
  const before = ARMS._akm;
  ARMS._akm = {
    build,
    second: scale([0, supportCenterY - gy, spec.supportHandZ - gz], gunScale / 1000),
    lean: spec.grip.leanDeg,
  };
  try {
    const grip = rightHand('_akm', opts.fist);
    const { rows } = held('_akm', opts);
    return { rows, hold: () => carry(build, on1('hand_r'), grip.by, grip.turn) };
  } finally {
    if (before === undefined) delete ARMS._akm;
    else ARMS._akm = before;
  }
}

/** Two stances for refined hands: low-ready Farm Hand (bare hands cradling lower birch palm swell) and aimed Soldier (gloved). */
export function akmHolds({ spec = AKM_SPEC, gunScale = 1.0 } = {}) {
  const { grip, sights, gripOriginMm: [, gy, gz] } = spec;
  const size = gunScale / 1000;
  const gripHalf = Math.max(...[-1, 1].map((s) => gripHalfAt(grip, gy + s * FIST_HALF / size))) * size;
  const lg = lowerGuardAt(spec, spec.supportHandZ);
  const guardHalfH = 0.5 * (lg.yTop - lg.yBot) * size;
  const guardHalfW = lg.swellW * size;
  const guardR = Math.max(guardHalfH, guardHalfW);
  const fist = (palm) => [0.084, gripHalf + palm, 0];
  return {
    'akm, low': holdAkm({
      clip: 'Idle_Loop',
      bends: { spine_01: [2, -8, 0], spine_02: [3, -8, 0], neck_01: [0, 8, 0], Head: [0, 10, 0] },
      at: [-0.122, 1.178, 0.265], aim: [22, 17, 0], elbow: [-0.7, -0.1, 0],
      fist: fist(PALM.bare), index: [4, 2, -48],
      left: { fingers: [-0.855, 0, 0.518], thumb: [0.518, -0.050, 0.854], off: guardR + PALM.bare, far: 0.086, curl: [56, 34], index: [42, 26], elbow: [0.5, -0.7, 0] },
    }, { spec, gunScale }),
    'akm, aimed': holdAkm({
      clip: 'Idle_Loop',
      bends: { spine_01: [2, -14, 0], spine_02: [4, -14, 0], spine_03: [4, -12, 0], neck_01: [6, 14, 0], Head: [4, 22, -10] },
      // Line of sight passes straight from the soldier's right eye across the tangent U-notch onto the front post.
      at: [AIMED_EYE[0], AIMED_EYE[1] - (sights.y - gy) * size, AIMED_EYE[2] + AKM_EYE_RELIEF - (sights.notchZ - gz) * size],
      aim: [0, 0, 0], elbow: [-1, -0.35, -0.20],
      fist: fist(PALM.gloved), index: [4, 2, -48],
      left: { fingers: [-0.644, 0.090, 0.760], thumb: [0.756, -0.082, 0.650], off: guardR + PALM.gloved + 0.002, far: 0.095, curl: [22, 38], index: [12, 12], elbow: [0.6, -1, 0] },
    }, { spec, gunScale }),
  };
}

// --- Display Stand & Bench ---

/** Lowest underside y (mm) of the AKM at longitudinal coordinate `z` (on the lower handguard or laminated buttstock). */
function underside(spec, z) {
  const lgSt = spec.handguard.lower.stations;
  if (z >= lgSt[0].z && z <= lgSt.at(-1).z) return lowerGuardAt(spec, z).yBot;
  const st = spec.stock.stations;
  const i = st.findIndex((s, k) => k > 0 && z <= st[k - 1].z && z >= s.z);
  if (i < 0) throw new Error(`akm: nothing to rest on at z ${z}`);
  const [a, b] = [st[i - 1], st[i]];
  const lowZ = (s) => s.z + (s.zBotShift ?? 0);
  const t = Math.min(Math.max((z - lowZ(a)) / (lowZ(b) - lowZ(a)), 0), 1);
  return a.yBot + (b.yBot - a.yBot) * t;
}

/** Cradle rest positions [front on lower handguard, rear on buttstock] in metres relative to `gripOriginMm`. */
function rests(spec, gunScale, [onGuard, onStock], half) {
  const { gripOriginMm: [, gy, gz], handguard: { lower }, stock: { stations } } = spec;
  const size = gunScale / 1000;
  const zG0 = lower.stations[0].z + 18, zG1 = lower.stations.at(-1).z - 12;
  const zS0 = stations[0].z - 15, zS1 = stations.at(-1).z + 55;
  return [zG0 + (zG1 - zG0) * onGuard, zS0 + (zS1 - zS0) * onStock].map((z) => ({
    z: (z - gz) * size,
    y: (Math.min(...[-1, 1].map((s) => underside(spec, z + s * half / size))) - 0.6 - gy) * size,
  }));
}

/** Max half-width (metres) of the lower handguard palm swell and buttstock for cradle fork clearance. */
const restHalf = (spec, gunScale) => [
  Math.max(...spec.handguard.lower.stations.map(({ swellW }) => swellW)),
  Math.max(...spec.stock.stations.map(({ upperW }) => upperW)),
].map((w) => (w * gunScale) / 1000);

/** Max lateral projection (metres) on either side (right charging handle or left front sling loop) for wall mounting. */
function wallClearance(spec, gunScale) {
  const rightMax = Math.max(...spec.rightControls.chargingHandle.rings.map(({ x }) => Math.abs(x)));
  const leftMax = Math.max(...spec.handguard.slingLoop.path.map(([x]) => Math.abs(x))) + spec.handguard.slingLoop.wireR;
  return Math.max(rightMax, leftMax, ...spec.handguard.lower.stations.map(({ swellW }) => swellW)) * gunScale / 1000 + 0.018;
}

/** Lowest Y point (mm) of the banana magazine floorplate for benchtop stand height clearance. */
function magLowestY(spec) {
  const fp = spec.magazine.floorplate;
  const { back, front } = magArcRing(spec.magazine, fp.angleBotDeg, { backOff: fp.overhangBack, frontOff: fp.overhangFront });
  return Math.min(back[1], front[1]);
}

/** Freestanding 360° plinth & fork stand holding the AKM level with bore at `boreY` metres and muzzle toward +z. */
export function akmDisplayStand({ spec = AKM_SPEC, gunScale = 1.0, boreY = 1.30 } = {}) {
  seed('akm-stand');
  const timber = stuff(0x6b5a45, { shift: 0.08 }), plinth = stuff(0x55493b, { shift: 0.08 }), iron = stuff(0x2f2e2c, { shift: 0.06 });
  const gripY = boreY + (spec.gripOriginMm[1] * gunScale) / 1000;
  carry(() => buildAkm({ spec, scale: gunScale }), STATIC, [0, gripY, 0]);
  const at = rests(spec, gunScale, [0.58, 0.45], 0.013), half = restHalf(spec, gunScale);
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

/** Gunsmith display board (right side above, left side below) and benchtop angled stand. */
export function akmBench({ spec = AKM_SPEC, gunScale = 1.0 } = {}) {
  seed('akm-bench');
  const plank = stuff(0x909082, { shift: 0.08, dirt: 0x7c7666, soiled: (at) => (at[1] < 0.72 ? 0.65 : 0) }), post = stuff(0x5a4938, { shift: 0.12 });
  const top = stuff(0x7c684d, { shift: 0.10 }), iron = stuff(0x36302a, { shift: 0.08 });
  const rows = 7, low = 0.62, high = 0.24;
  for (let i = 0; i < rows; i++) hull(moved(block([0, 0, 0], [0.86, high / 2 - 0.004, 0.018]), [0, low + (i + 0.5) * high, -0.022], [0, 0, 0.2 * (i % 2 ? 1 : -1)]), STATIC, plank);
  for (const x of [-0.70, 0, 0.70]) hull(block([x, 1.16, -0.075], [0.045, 1.16, 0.038]), STATIC, post);
  hull(block([0, 0.66, 0.34], [0.90, 0.030, 0.36]), STATIC, top);
  for (const x of [-0.78, 0.78]) for (const z of [0.06, 0.62]) hull(block([x, 0.315, z], [0.038, 0.315, 0.038]), STATIC, post);

  const build = () => buildAkm({ spec, scale: gunScale });
  const at = rests(spec, gunScale, [0.58, 0.45], 0.010), half = restHalf(spec, gunScale);
  const buttZ = spec.stock.buttplate.at(-1).z + (spec.stock.buttplate.at(-1).zBotShift ?? 0);
  const middle = (((buttZ + spec.muzzle.zTip) / 2 - spec.gripOriginMm[2]) * gunScale) / 1000;
  const wide = wallClearance(spec, gunScale);
  for (const [y, side] of [[2.02, 1], [1.56, -1]]) {
    carry(build, STATIC, [-side * middle, y, wide], [0, side * 90, 0]);
    for (const rest of at) hull(block([-side * middle + side * rest.z, y + rest.y - 0.009, wide / 2 + 0.008], [0.009, 0.009, wide / 2 + 0.012]), STATIC, iron);
  }
  const yaw = 62, deck = 0.69;
  const lift = deck + 0.08 - ((magLowestY(spec) - spec.gripOriginMm[1]) * gunScale) / 1000;
  const c = Math.cos((yaw * Math.PI) / 180), s = Math.sin((yaw * Math.PI) / 180), foot = [-s * middle, 0.36 - c * middle];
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

function logBlueprint(tag, gun, mesh) {
  const { overall: o, parts } = gun.stats();
  const span = ([a, b]) => `[${a.toFixed(1)}..${b.toFixed(1)}]`;
  console.log(`${tag} blueprint (mm): OAL=${o.length.toFixed(1)} x=${span(o.x)} y=${span(o.y)} z=${span(o.z)} solids=${o.solids} flipped=${o.flippedSolids} `
    + `boundary=${o.boundaryEdges} nonManifold=${o.nonManifoldEdges} zeroVol=${o.zeroVolumeSolids} rawTris=${o.triangles} finalTris=${mesh.count / 3}`);
  for (const [name, p] of Object.entries(parts)) console.log(`  ${name.padEnd(18)} tris=${String(p.triangles).padStart(4)} x=${span(p.x)} y=${span(p.y)} z=${span(p.z)}`);
}

/** Stage `akm` for `figures.mjs`: the rifle alone, its stand, both stances, and the display bench. */
export function akm() {
  stance(pose('Idle_Loop', 0));
  const spec = AKM_SPEC;
  const gun = buildAkm({ spec });
  const alone = finish({ height: -0.01, reach: 0.10, dark: 0.48, floor: false });
  logBlueprint('akm', gun, alone);
  const holds = akmHolds({ spec }), low = holds['akm, low'], aimed = holds['akm, aimed'];
  const models = {
    akm: alone,
    'akm stand': akmDisplayStand({ spec }),
    'akm low': farmHand([low.rows], { hold: low.hold, handStyle: 'refined' }),
    'akm aimed': soldier([aimed.rows], { hold: aimed.hold, handStyle: 'refined' }),
    'akm bench': akmBench({ spec }),
  };
  const show = [
    [models.akm, 0, 0, 0, 90, 1.0],
    [models['akm stand'], 0, 1.8, 0, 90, 0],
    [models['akm low'], stance(low.rows), 3.6, 0, 0, 0],
    [models['akm aimed'], stance(aimed.rows), 5.4, 0, 0, 0],
    [models['akm bench'], 0, 8.0, 0, 0, 0],
  ];
  return { models, show };
}
