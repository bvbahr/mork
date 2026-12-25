// Millimetre-true blueprint for the Remington 870 (12-Gauge, 18.5" Police Magnum / Wingmaster Classic Walnut)
// plus a compact data-driven Police Tactical (+2 Mag Extension) variant reusing the exact same builder.
// All dimensions in millimetres relative to gunsmith datums:
//   x = 0   symmetry plane (-x = right / ejection port side, +x = left / action bar lock side)
//   y = 0   barrel bore centerline (+y = up)
//   z = 0   receiver front face (+z = muzzle, -z = buttstock)
import {
  STATIC, add, block, carry, finish, hull, moved, on1, pose, scale, seed, stance, stuff,
} from './modelling.mjs';
import { ARMS, held, rightHand, seated, sighted } from './arms.mjs';
import { farmHand, soldier } from './gear.mjs';
import {
  createGun, bluedSteel, brushedSteel, walnutWood, mattePolymer, matteRubber, brassBead,
  darkCavity, spacerIvory, safetyRed,
} from './gunsmith.mjs';

export const REM870_SPEC = {
  name: 'Remington 870 12ga (18.5" Police Magnum / Wingmaster Walnut)',
  gripOriginMm: [0, -58, -206],
  // Left-hand forend grip center in gun-local metres (relative to gripOriginMm, before gunScale).
  leftHandLocalM: [0, 0.020, 0.342],
  gripLeanDeg: 54,
  /** How its girth is met in each stance by refined hands, as `seated` of arms.mjs takes them, but for how far off the palms are:
      in `fist` and `off` that is from the receiver's wall and from the foot of the forend. And how the soldier of refined hands
      gets the lens over the comb, as `sighted` takes it, the rear end of the receiver's flat top for a rear sight: chest turned
      and shoulder drawn forward to come up behind the butt, and the head turned back and over. */
  grasp: {
    low: {
      right: { fist: [0.0661, 0.0201, -0.0003], curl: [85.1, 42.7], index: [22.7, 19.6, -23.4], thumbPose: [16.1, 39.3, 86.9, 61.9] },
      left: { fingers: [-0.699, 0.153, 0.698], thumb: [0.712, 0.064, 0.699], off: 0.0286, far: 0.0769, curl: [61.8, 7.5], index: [24.8, 12.7], thumbPose: [9.4, 12.5, 35.7, 10.4] },
    },
    aimed: {
      right: { fist: [0.0764, 0.0239, 0.0010], curl: [69.1, 42.8], index: [18.6, 16.1, -22.4], thumbPose: [18.7, 47.7, 66.1, 60.1] },
      left: { fingers: [-0.489, 0.143, 0.860], thumb: [0.871, 0.023, 0.491], off: 0.0316, far: 0.0684, curl: [30.7, 24.1], index: [3.1, 12.9], thumbPose: [8.5, 12.7, 26.1, 12.1] },
      eyeRelief: 0.143, spine: [3.7, -12.7, 1.4], clavicle: [0, 18.0, -5.8], neck: [0.4, 4.7, 18.5], head: [-7.7, 22.4, 7.5],
    },
  },

  materials: {
    blued: { hex: 0x363d46, bevelHex: 0x58626e, knurlDark: 0x22272e },
    triggerHousing: { hex: 0x2c3138, bevelHex: 0x4c545e },
    bolt: { hex: 0x9ca4ac, bevelHex: 0xc2c8ce },
    carrier: { hex: 0xb0b6bc, bevelHex: 0xd4d8dc },
    actionBar: { hex: 0x90979e, bevelHex: 0xbcc2c8 },
    pin: { hex: 0x848c96, bevelHex: 0xb0b8c2 },
    furniture: { kind: 'walnut', hex: 0x764526, grainHex: 0x482814, bevelHex: 0x8f5935, grooveHex: 0x331b0e },
    rubber: { hex: 0x242322, bevelHex: 0x353432, grooveHex: 0x151414 },
    spacer: { hex: 0xbcb6a8 },
    brass: { hex: 0xe2ba50 },
    sightDot: { hex: 0xebeae4 },
    cavity: { hex: 0x0f1012 },
    safetyRed: { hex: 0xb8221d },
  },

  barrel: {
    axisY: 0,
    sides: 10,
    stations: [
      { z: -6, r: 14.15 },                 // tenon seated into receiver ring through chamber (mean OD 27.6 mm)
      { z: 52, r: 14.15 },                 // end of chamber straight
      { z: 106, r: 11.58 },                // conical forcing-cone taper (mean OD 22.6 mm)
      { z: 464, r: 11.28 },                // sleek straight-tapered barrel (mean OD 22.0 mm)
      { z: 466, r: 10.55, role: 'bevel' }, // outer muzzle crown chamfer (18.5" from breechface)
    ],
    hollowBore: { rInner: 9.3, depth: 36, crownChamfer: 0.8 }, // 18.5 mm true 12ga bore
  },

  frontSight: {
    // Low swept brazed steel ramp + gleaming brass bead seated directly on ramp crest
    rampOutlineZY: [
      [445, 9.2],
      [462, 9.2],
      [462, 14.8],
      [455, 14.8],
      [445, 11.2],
    ],
    rampHalfWidth: 2.8,
    bead: { z: 458.5, y: 16.9, r: 2.35 },
  },

  rearSight: null,

  magTube: {
    axisY: -27.0,
    sides: 10,
    stations: [
      { z: -6, r: 13.02 },   // mean OD 25.4 mm, exact 3.9 mm daylight gap beneath tapered barrel
      { z: 304, r: 13.02 },
    ],
  },

  guideRing: {
    // Brazed steel lug stem + annular barrel guide ring wrapping the mag tube
    stemOutlineZY: [
      [280, -9.8],
      [296, -9.8],
      [296, -15.2],
      [280, -15.2],
    ],
    stemHalfWidth: 5.2,
    ringAxisY: -27.0,
    ringSides: 10,
    ringStations: [
      { z: 279, r: 16.1, rInner: 11.8 }, // mean OD 31.4 mm
      { z: 297, r: 16.1, rInner: 11.8 },
    ],
  },

  magCap: {
    // Cylindrical knurled Remington 870 cap with tight 3 mm front chamfer, flat front face & compact swivel stud
    axisY: -27.0,
    flutes: { count: 7, depth: 1.2 },
    stations: [
      { z: 297, r: 15.6 },
      { z: 300, r: 16.0, fluted: true },
      { z: 322, r: 16.0, fluted: true },
      { z: 325, r: 13.6, role: 'bevel' },
    ],
    frontSwivel: { zBase: 324, zTip: 331.5, y: -27.0, rBase: 3.8, rTip: 3.0, pinOffset: 2.2, pinHalfSpan: 4.0, pinR: 1.35 },
  },

  magClamp: null,

  receiver: {
    // Milled steel receiver (z = -182..0 mm, width 35.6 mm, height 58.7 mm, +2.7 mm step above chamber)
    stations: [
      // Smooth 5-station Remington 870 rear arch keeping near-full width into the horseshoe stock mating slant
      { zTop: -182, zBot: -180.0, yTop: -5.5, yBot: -11.5, halfWidth: 17.0, straight: false },
      { zTop: -177, zBot: -173.0, yTop: 3.8, yBot: -26.5, halfWidth: 17.4, straight: false },
      { zTop: -170, zBot: -168.5, yTop: 10.8, yBot: -42.0, halfWidth: 17.6, straight: false },
      { zTop: -162, zBot: -162.0, yTop: 14.8, yBot: -42.5, halfWidth: 17.8, straight: false },
      // Flat top sighting plane (z = -153 .. 0)
      { z: -153, yTop: 16.2, yBot: -42.5, halfWidth: 17.8 },
      { z: -106, yTop: 16.2, yBot: -42.5, halfWidth: 17.8 },   // ejection + loading port rear
      { z: -101.5, yTop: 16.2, yBot: -42.5, halfWidth: 17.8 }, // ejection port rear chamfer
      { z: -34.5, yTop: 16.2, yBot: -42.5, halfWidth: 17.8 },  // ejection port front chamfer
      { z: -30, yTop: 16.2, yBot: -42.5, halfWidth: 17.8 },    // ejection port front
      { z: -18, yTop: 16.2, yBot: -42.5, halfWidth: 17.8 },    // loading port front
      { z: 0, yTop: 16.2, yBot: -42.5, halfWidth: 17.8 },      // receiver front face
    ],
    ejectionPort: {
      zStart: -106, zEnd: -30,   // 76 mm (3.0" Magnum port)
      yBot: -13.0, yTop: 9.0,    // 22 mm height
      chamfer: 4.5,
      depth: 5.2,
      bevelIn: 1.6,
      inset: 0.8,
    },
    loadingPort: {
      zStart: -106, zEnd: -18,   // 88 mm length
      halfWidth: 11.5,           // 23 mm width
      depth: 10.5,
      bevelIn: 1.8,
      inset: 1.0,
    },
  },

  action: {
    // Closed chromed/brushed breech bolt recessed cleanly inside the right ejection port (1.8 mm hairline breech seam)
    bolt: { x: [-15.4, -11.4], y: [-11.4, 7.4], z: [-104.5, -31.8], bevel: 0.7 },
    // Machined blued extractor claw seated on upper-front edge of bolt
    extractor: { x: [-16.0, -13.2], y: [1.6, 5.4], z: [-40.0, -32.2], bevel: 0 },
    // Angled bright steel shell carrier/lifter inside bottom loading port
    carrierPath: [[-101, -39.2], [-24, -35.6]],
    carrierWidth: 18.2,
    carrierThick: 2.8,
    // Twin trigger plate pins (exact 36.0 mm center-to-center spacing, proud on both flanks)
    rearPin: { z: -150, y: -31.0, r: 2.75, x0: -19.0, x1: 19.0 },
    frontPin: { z: -114, y: -31.0, r: 2.35, x0: -19.0, x1: 19.0 },
    // Ejector rivet on left (+x) receiver wall only
    ejectorRivet: { z: -62, y: -3.0, r: 2.1, x0: 14.0, x1: 18.9 },
  },

  triggerGroup: {
    housing: { x: [-11.8, 11.8], y: [-46.2, -39.5], z: [-170, -104], bevel: 0 },
    // Cast triangular rear shoulder connecting the guard bow up to the housing & wrist (holds cross-bolt safety)
    safetyShoulderOutlineZY: [
      [-156.0, -43.5],
      [-177.5, -45.5],
      [-168.5, -57.5],
      [-159.0, -64.5],
    ],
    // Iconic swept Remington 870 teardrop trigger guard bow seating cleanly into the walnut wrist
    guardPath: [
      [-105.5, -43.0],
      [-107.5, -56.0],
      [-116.0, -68.0],
      [-129.0, -74.0],
      [-145.0, -73.6],
      [-159.0, -66.5],
      [-169.0, -56.5],
      [-178.5, -46.0],
    ],
    guardWidth: 11.4,
    guardThick: 4.5,
    // Curved trigger blade (front contact face at z ~ -150.5 mm -> exact ~357 mm / 14.0" LOP to pad center -507.5)
    triggerPath: [
      [-147.0, -43.0],
      [-151.8, -53.0],
      [-153.0, -61.0],
      [-148.5, -67.5],
    ],
    triggerWidth: 5.8,
    triggerThick: 4.0,
    // Triangular Remington 870 action bar lock protruding forward-left (+x)
    actionBarLockOutlineZY: [
      [-109, -43.0],
      [-98.5, -45.5],
      [-101.5, -57.5],
      [-109.5, -53.5],
    ],
    actionBarLockX: [6.4, 12.6],
    // Cross-bolt safety piercing the solid rear guard shoulder (~2.0 mm proud on both flanks)
    safety: { z: -164.0, y: -53.5, r: 3.1, x0: -7.7, x1: 7.7 },
    safetyBand: { z: -164.0, y: -53.5, r: 3.26, x0: 6.0, x1: 7.3 },
  },

  forend: {
    axisY: -27.0,
    innerR: 13.4,
    outerFacets: 7,
    innerFacets: 4,
    zStart: 58,
    zEnd: 252, // 194 mm length
    outerR: 24.8,
    topY: -12.6,
    endOuterR: 20.2,
    endTopY: -16.5,
    // 9 real 3D carved circumferential corncob grooves (3.0 mm deep)
    grooveCount: 9,
    grooveFirstZ: 82,
    groovePitch: 17.5,
    grooveHalfWidth: 3.5,
    grooveDepth: 3.0,
    tubeNut: { axisY: -27.0, z0: 250, z1: 257, r0: 15.2, r1: 14.5 },
    // Dual twin steel action bars visible along both flanks of the exposed magazine tube
    actionBars: { xInner: 12.0, xOuter: 15.0, y: [-30.9, -23.1], z: [-4, 66], bevel: 0 },
  },

  stock: {
    // Sculpted American walnut buttstock with smooth convex cheeks, flush full-width receiver joint,
    // sweeping Remington 870 pistol grip (gentle ~22 deg oval cap & shallow concave throat),
    // 1.50" drop at comb, and 2.50" drop at heel.
    stations: [
      { z: -177, zBotShift: 10.5, yTop: -1.0,  yBot: -42.5,  topW: 11.4, midW: 17.2, upperW: 16.9, lowerW: 17.2, botW: 14.2 },
      { z: -187, zBotShift: 8.0,  yTop: -10.0, yBot: -48.0,  topW: 11.0, midW: 16.9, upperW: 16.6, lowerW: 17.0, botW: 14.4 },
      { z: -205, zBotShift: 2.0,  yTop: -23.5, yBot: -71.5,  topW: 9.8,  midW: 16.3, upperW: 15.8, lowerW: 16.3, botW: 15.0, bellyFrac: 0.70 },
      { z: -224, zBotShift: 0.0,  yTop: -24.5, yBot: -101.0, topW: 9.6,  midW: 16.6, upperW: 15.6, lowerW: 16.6, botW: 16.2, bellyFrac: 0.78 },
      { z: -254, zBotShift: -3.0, yTop: -22.2, yBot: -89.5,  topW: 9.4,  midW: 16.8, upperW: 15.8, lowerW: 16.4, botW: 15.4, bellyFrac: 0.76 },
      { z: -274, zBotShift: 0.0,  yTop: -22.0, yBot: -91.5,  topW: 9.4,  midW: 17.4, upperW: 16.4, lowerW: 16.6, botW: 13.8, bellyFrac: 0.62 },
      { z: -484, zBotShift: 8.0,  yTop: -47.2, yBot: -172.0, topW: 11.2, midW: 21.0, upperW: 19.6, lowerW: 20.4, botW: 15.2, bellyFrac: 0.58 },
    ],
    // Single watertight Wingmaster spacer + contoured matte-black rubber recoil pad (pad center -508 -> 14.0" LOP)
    padAssembly: [
      { z: -484.0, zBotShift: 8, yTop: -47.2, yBot: -172.0, topW: 11.2, midW: 21.0, upperW: 19.6, lowerW: 20.4, botW: 15.2, matKey: 'spacer' },
      { z: -486.6, zBotShift: 8, yTop: -47.4, yBot: -172.2, topW: 11.2, midW: 21.1, upperW: 19.7, lowerW: 20.5, botW: 15.3, matKey: 'spacer' },
      { z: -498.5, zBotShift: 8, yTop: -48.3, yBot: -172.0, topW: 10.2, midW: 19.4, upperW: 18.2, lowerW: 18.8, botW: 14.2, matKey: 'rubber', role: 'groove' },
      { z: -508.5, zBotShift: 8, yTop: -48.8, yBot: -171.8, topW: 10.5, midW: 20.3, upperW: 19.0, lowerW: 19.7, botW: 14.6, matKey: 'rubber', role: 'bevel' },
      { z: -512.0, zBotShift: 8, yTop: -52.0, yBot: -168.5, topW: 8.6,  midW: 17.4, upperW: 16.2, lowerW: 16.8, botW: 12.6, matKey: 'rubber', role: 'bevel' },
    ],
    // Flush-fitted longer angled oval pistol grip cap + spacer (~29 mm long, ~19 deg classic Wingmaster slope)
    gripCap: {
      center: [0, -94.6, -240.5],
      tangentZY: [-0.9443, 0.3291],
      normalZY: [-0.3291, -0.9443],
      halfLen: 14.2,
      halfWidth: 12.6,
      spacerThick: 1.8,
      capThick: 3.0,
    },
    rearSwivel: { z: -418, yAttach: -148.5, postLen: 10.0, embedDepth: 2.0, postR: 3.0, pinDrop: 7.5, pinHalfSpan: 4.3, pinR: 1.4 },
  },
};

/** Compact data-driven Police Tactical (+2 Mag Extension) variant overriding only material & hardware specs. */
export const REM870_TACTICAL_SPEC = {
  ...REM870_SPEC,
  name: 'Remington 870 Police Tactical 12ga (18.5" +2 Mag Extension)',
  materials: {
    ...REM870_SPEC.materials,
    blued: { hex: 0x343a42, bevelHex: 0x545d68, knurlDark: 0x20242a },
    triggerHousing: { hex: 0x2b3037, bevelHex: 0x48505a },
    bolt: { hex: 0x585f68, bevelHex: 0x7c848e },
    carrier: { hex: 0x787f88, bevelHex: 0x9aa2ac },
    actionBar: { hex: 0x484e56, bevelHex: 0x6a727c },
    pin: { hex: 0x525860, bevelHex: 0x747c86 },
    furniture: { kind: 'polymer', hex: 0x1e2024, bevelHex: 0x30343b, grooveHex: 0x121316 },
    spacer: { hex: 0x1e2024 },
  },
  frontSight: {
    // Low-profile tactical pedestal with protective steel wings & high-visibility front blade post
    rampOutlineZY: [
      [438, 9.2],
      [460, 9.2],
      [460, 15.6],
      [444, 15.6],
      [438, 12.2],
    ],
    rampHalfWidth: 4.0,
    wings: {
      outlineZY: [
        [442, 14.5],
        [459, 14.5],
        [457, 22.8],
        [447, 22.8],
      ],
      xInner: 3.4,
      xOuter: 5.2,
    },
    post: {
      x: [-1.1, 1.1], y: [14.8, 22.2], z: [449.0, 456.0],
      dot: { x: [-1.2, 1.2], y: [18.5, 21.5], z: [448.0, 449.8] },
    },
  },
  rearSight: {
    // Compact receiver-top ghost-ring aperture flanked by protective steel ears
    base: { x: [-8.6, 8.6], y: [15.2, 18.4], z: [-152, -126], bevel: 0.5 },
    ears: {
      outlineZY: [
        [-151, 17.8],
        [-128, 17.8],
        [-136, 25.4],
        [-147, 25.4],
      ],
      xInner: 6.2,
      xOuter: 8.6,
    },
    ring: { z0: -145.5, z1: -139.5, axisY: 21.8, rOuter: 4.4, rInner: 2.6, sides: 8 },
  },
  magCap: {
    // +2 magazine extension tube (coupler nut -> long smooth extension to z = 448 mm)
    axisY: -27.0,
    flutes: { count: 7, depth: 1.1 },
    stations: [
      { z: 297, r: 15.6 },
      { z: 300, r: 16.2, fluted: true },
      { z: 318, r: 16.2, fluted: true },
      { z: 321, r: 12.88 },
      { z: 444, r: 12.88, role: 'body' },
      { z: 448, r: 11.2, role: 'bevel' },
    ],
    frontSwivel: null,
  },
  magClamp: {
    // Bolted steel barrel-to-extension clamp at z = 390..408 mm
    z0: 390, z1: 408,
    barrelAxisY: 0, barrelROuter: 14.0, barrelRInner: 10.2,
    tubeAxisY: -27.0, tubeROuter: 15.6, tubeRInner: 11.4,
    bridge: { x: [-13.2, 13.2], y: [-16.2, -9.8], z: [391, 407], bevel: 0.8 },
    bolt: { z: 399, y: -13.0, x0: -15.4, x1: 15.4, r: 3.0 },
  },
  forend: {
    ...REM870_SPEC.forend,
    zStart: 64,
    zEnd: 244, // sleeker 180 mm synthetic tactical ribbed forend
    outerR: 23.8,
    topY: -12.8,
    endOuterR: 19.6,
    endTopY: -16.5,
    grooveCount: 11,
    grooveFirstZ: 82,
    groovePitch: 14.2,
    grooveHalfWidth: 2.4,
    grooveDepth: 2.4,
    tubeNut: { axisY: -27.0, z0: 242, z1: 249, r0: 15.2, r1: 14.5 },
  },
};

/** Parametrically authored stylized-authentic Remington 870: 1:1 longitudinal length (978 mm OAL),
    coherently ~1.25x enlarged transverse cross-sections, and macro detail frequency matched to the dolls. */
export const REM870_STYLIZED_SPEC = {
  name: 'Remington 870 12ga (Stylized-Authentic Walnut)',
  gripOriginMm: [0, -70, -206],
  leftHandLocalM: [0, 0.024, 0.344],
  gripLeanDeg: 54,
  grasp: {
    low: {
      right: { fist: [0.0857, 0.0194, 0.0042], curl: [85.4, 42.7], index: [12.6, 18.6, -34.0], thumbPose: [13.0, 41.4, 77.4, 55.0] },
      left: { fingers: [-0.724, -0.090, 0.683], thumb: [0.644, 0.266, 0.717], off: 0.0284, far: 0.0767, curl: [59.7, 21.1], index: [31.9, 15.4], thumbPose: [-10.4, 1.4, -62.1, 16.7] },
    },
    aimed: {
      right: { fist: [0.0911, 0.0235, 0.0045], curl: [38.2, 53.2], index: [14.7, 14.3, -26.7], thumbPose: [11.4, 48.2, 74.4, 57.4] },
      left: { fingers: [-0.432, 0.369, 0.823], thumb: [0.785, -0.295, 0.545], off: 0.0313, far: 0.0820, curl: [13.3, 12.2], index: [-1.8, 9.6], thumbPose: [2.4, -3.7, -67.4, 14.7] },
      eyeRelief: 0.132, spine: [6.0, -13.2, 1.0], clavicle: [0, 18.0, -5.6], neck: [-0.3, 1.6, 14.3], head: [-15.5, 21.6, 3.0],
    },
  },

  materials: {
    ...REM870_SPEC.materials,
    blued: { ...REM870_SPEC.materials.blued, shift: 0.04 },
    furniture: { ...REM870_SPEC.materials.furniture, shift: 0.04 },
  },

  barrel: {
    axisY: 0,
    sides: 8,
    stations: [
      { z: -6, r: 18.0 },                  // tenon & chamber (8-gon compensated, mean OD ~34.6 mm)
      { z: 52, r: 18.0 },                  // end of chamber straight
      { z: 106, r: 14.9 },                 // conical forcing-cone taper
      { z: 464, r: 14.5 },                 // straight-tapered barrel (mean OD ~27.9 mm)
      { z: 466, r: 13.5, role: 'bevel' },  // outer muzzle crown chamfer
    ],
    hollowBore: { rInner: 11.4, depth: 36, crownChamfer: 1.0 },
  },

  frontSight: {
    rampOutlineZY: [
      [442, 11.5],
      [462, 11.5],
      [462, 19.0],
      [454, 19.0],
      [442, 14.2],
    ],
    rampHalfWidth: 3.8,
    bead: { z: 458.0, y: 21.8, r: 3.5 },
  },

  rearSight: null,

  magTube: {
    axisY: -35.0,
    sides: 8,
    stations: [
      { z: -6, r: 16.6 },                  // mean OD ~31.9 mm, crisp daylight gap beneath barrel
      { z: 304, r: 16.6 },
    ],
  },

  guideRing: {
    stemOutlineZY: [
      [280, -12.2],
      [296, -12.2],
      [296, -19.5],
      [280, -19.5],
    ],
    stemHalfWidth: 6.5,
    ringAxisY: -35.0,
    ringSides: 8,
    ringStations: [
      { z: 279, r: 20.5, rInner: 15.0 },
      { z: 297, r: 20.5, rInner: 15.0 },
    ],
  },

  magCap: {
    axisY: -35.0,
    flutes: { count: 6, depth: 1.6 },
    stations: [
      { z: 297, r: 19.8 },
      { z: 300, r: 20.4, fluted: true },
      { z: 322, r: 20.4, fluted: true },
      { z: 325, r: 17.4, role: 'bevel' },
    ],
    frontSwivel: null,
  },

  magClamp: null,

  receiver: {
    // Milled steel receiver (z = -182..0 mm, width 44.4 mm, height 73.8 mm, +2.6 mm step over chamber)
    stations: [
      { zTop: -182, zBot: -180.0, yTop: -6.8, yBot: -14.4, halfWidth: 21.2, straight: false },
      { zTop: -177, zBot: -173.0, yTop: 4.8,  yBot: -33.2, halfWidth: 21.7, straight: false },
      { zTop: -170, zBot: -168.5, yTop: 13.6, yBot: -52.5, halfWidth: 22.0, straight: false },
      { zTop: -162, zBot: -162.0, yTop: 18.8, yBot: -53.2, halfWidth: 22.2, straight: false },
      { z: -153,  yTop: 20.6, yBot: -53.2, halfWidth: 22.2 },
      { z: -108,  yTop: 20.6, yBot: -53.2, halfWidth: 22.2 },  // ejection + loading port rear
      { z: -102.5, yTop: 20.6, yBot: -53.2, halfWidth: 22.2 }, // ejection port rear chamfer
      { z: -33.5, yTop: 20.6, yBot: -53.2, halfWidth: 22.2 },  // ejection port front chamfer
      { z: -28,   yTop: 20.6, yBot: -53.2, halfWidth: 22.2 },  // ejection port front
      { z: -18,   yTop: 20.6, yBot: -53.2, halfWidth: 22.2 },  // loading port front
      { z: 0,     yTop: 20.6, yBot: -53.2, halfWidth: 22.2 },  // receiver front face
    ],
    ejectionPort: {
      zStart: -108, zEnd: -28,
      yBot: -16.5, yTop: 11.5,
      chamfer: 5.5,
      depth: 6.8,
      bevelIn: 2.0,
      inset: 1.0,
    },
    loadingPort: {
      zStart: -108, zEnd: -18,
      halfWidth: 14.4,
      depth: 13.0,
      bevelIn: 2.2,
      inset: 1.2,
    },
  },

  action: {
    bolt: { x: [-19.4, -14.2], y: [-14.4, 9.4], z: [-106.2, -30.2], bevel: 0.9 },
    extractor: { x: [-20.0, -16.6], y: [2.0, 7.0], z: [-40.5, -30.6], bevel: 0 },
    carrierPath: [[-103, -49.0], [-24, -44.6]],
    carrierWidth: 22.6,
    carrierThick: 3.4,
    rearPin: { z: -150, y: -38.8, r: 3.5, x0: -23.6, x1: 23.6 },
    frontPin: { z: -114, y: -38.8, r: 3.0, x0: -23.6, x1: 23.6 },
    ejectorRivet: null,
  },

  triggerGroup: {
    housing: { x: [-14.8, 14.8], y: [-57.8, -49.5], z: [-170, -104], bevel: 0 },
    safetyShoulderOutlineZY: [
      [-155.5, -54.0],
      [-178.0, -56.0],
      [-168.5, -71.5],
      [-158.5, -80.0],
    ],
    guardPath: [
      [-105.5, -53.5],
      [-108.0, -70.0],
      [-117.0, -84.5],
      [-131.0, -91.5],
      [-147.0, -91.0],
      [-160.0, -82.0],
      [-169.5, -70.0],
      [-178.5, -56.5],
    ],
    guardWidth: 14.2,
    guardThick: 5.6,
    triggerPath: [
      [-146.5, -53.5],
      [-152.0, -66.0],
      [-153.5, -76.0],
      [-148.0, -83.5],
    ],
    triggerWidth: 7.4,
    triggerThick: 5.0,
    actionBarLockOutlineZY: [
      [-109, -53.5],
      [-96.5, -56.5],
      [-100.0, -71.5],
      [-109.5, -66.5],
    ],
    actionBarLockX: [8.0, 15.8],
    safety: { z: -164.0, y: -66.5, r: 3.9, x0: -9.6, x1: 9.6 },
    safetyBand: { z: -164.0, y: -66.5, r: 4.1, x0: 7.4, x1: 9.2 },
  },

  forend: {
    axisY: -35.0,
    innerR: 17.8,
    outerFacets: 7,
    innerFacets: 4,
    zStart: 58,
    zEnd: 252,
    outerR: 31.2,
    topY: -16.4,
    endOuterR: 25.4,
    endTopY: -21.0,
    grooveCount: 6,
    grooveFirstZ: 84,
    groovePitch: 25.0,
    grooveHalfWidth: 5.2,
    grooveDepth: 4.5,
    tubeNut: { axisY: -35.0, z0: 250, z1: 258, r0: 19.2, r1: 18.2 },
    actionBars: { xInner: 15.4, xOuter: 19.2, y: [-39.6, -30.4], z: [-4, 66], bevel: 0 },
  },

  stock: {
    // Coherently thickened buttstock preserving authentic comb/heel drop & grip angle (~41 mm wrist width)
    stations: [
      { z: -177, zBotShift: 10.5, yTop: -1.5,  yBot: -53.2,  topW: 14.2, midW: 21.5, upperW: 21.1, lowerW: 21.5, botW: 17.8 },
      { z: -187, zBotShift: 8.0,  yTop: -11.5, yBot: -59.0,  topW: 13.6, midW: 21.0, upperW: 20.6, lowerW: 21.1, botW: 18.0 },
      { z: -205, zBotShift: 2.0,  yTop: -25.0, yBot: -87.0,  topW: 12.2, midW: 20.4, upperW: 19.8, lowerW: 20.4, botW: 18.8, bellyFrac: 0.70 },
      { z: -224, zBotShift: 0.0,  yTop: -26.0, yBot: -118.0, topW: 12.0, midW: 20.8, upperW: 19.6, lowerW: 20.8, botW: 20.2, bellyFrac: 0.78 },
      { z: -254, zBotShift: -3.0, yTop: -24.5, yBot: -106.5, topW: 11.8, midW: 21.0, upperW: 19.8, lowerW: 20.6, botW: 19.2, bellyFrac: 0.76 },
      { z: -274, zBotShift: 0.0,  yTop: -24.5, yBot: -108.5, topW: 11.8, midW: 21.8, upperW: 20.6, lowerW: 20.8, botW: 17.2, bellyFrac: 0.62 },
      { z: -484, zBotShift: 8.0,  yTop: -54.0, yBot: -194.0, topW: 14.0, midW: 26.2, upperW: 24.5, lowerW: 25.5, botW: 19.0, bellyFrac: 0.58 },
    ],
    padAssembly: [
      { z: -484.0, zBotShift: 8, yTop: -54.0, yBot: -194.0, topW: 14.0, midW: 26.2, upperW: 24.5, lowerW: 25.5, botW: 19.0, matKey: 'spacer' },
      { z: -487.2, zBotShift: 8, yTop: -54.2, yBot: -194.2, topW: 14.0, midW: 26.3, upperW: 24.6, lowerW: 25.6, botW: 19.1, matKey: 'spacer' },
      { z: -498.5, zBotShift: 8, yTop: -55.1, yBot: -194.0, topW: 12.8, midW: 24.2, upperW: 22.8, lowerW: 23.5, botW: 17.8, matKey: 'rubber', role: 'groove' },
      { z: -508.5, zBotShift: 8, yTop: -55.6, yBot: -193.8, topW: 13.2, midW: 25.4, upperW: 23.8, lowerW: 24.6, botW: 18.2, matKey: 'rubber', role: 'bevel' },
      { z: -512.0, zBotShift: 8, yTop: -59.0, yBot: -190.0, topW: 10.8, midW: 21.8, upperW: 20.2, lowerW: 21.0, botW: 15.8, matKey: 'rubber', role: 'bevel' },
    ],
    // Flush-fitted angled oval grip cap aligned strictly to the station 3..4 grip bottom slope (-224,-118) -> (-257,-106.5)
    gripCap: {
      center: [0, -112.0, -240.5],
      tangentZY: [-0.9443, 0.3291],
      normalZY: [-0.3291, -0.9443],
      halfLen: 15.6,
      halfWidth: 16.5,
      spacerThick: 2.2,
      capThick: 3.6,
    },
    rearSwivel: null,
  },
};

/** Builds a multi-station angled oval cap (used for the pistol grip cap & spacer). */
function buildOvalCap(gun, { center, tangentZY, normalZY, halfLen, halfWidth }, stations, defaultMat, partName) {
  const N = 6;
  const ring = (d, s) => Array.from({ length: N }, (_, k) => {
    const a = ((k + 0.5) / N) * 2 * Math.PI;
    const lx = Math.cos(a) * halfWidth * s;
    const lt = Math.sin(a) * halfLen * s;
    return [
      center[0] + lx,
      center[1] + tangentZY[1] * lt + normalZY[1] * d,
      center[2] + tangentZY[0] * lt + normalZY[0] * d,
    ];
  });
  const rings = stations.map((st) => ring(st.d, st.s));
  const faces = [];
  for (let i = 0; i + 1 < rings.length; i++) {
    const mat = stations[i + 1].mat ?? stations[i].mat ?? defaultMat;
    const role = stations[i + 1].role ?? 'body';
    for (let k = 0; k < N; k++) {
      const next = (k + 1) % N;
      faces.push({ points: [rings[i][k], rings[i][next], rings[i + 1][next], rings[i + 1][k]], role, mat });
    }
  }
  const c0 = [center[0], center[1] + normalZY[1] * stations[0].d, center[2] + normalZY[0] * stations[0].d];
  const c1 = [center[0], center[1] + normalZY[1] * stations.at(-1).d, center[2] + normalZY[0] * stations.at(-1).d];
  for (let k = 0; k < N; k++) {
    const next = (k + 1) % N;
    faces.push({ points: [c0, rings[0][next], rings[0][k]], role: 'end', mat: stations[0].mat ?? defaultMat });
    faces.push({ points: [c1, rings.at(-1)[k], rings.at(-1)[next]], role: 'end', mat: stations.at(-1).mat ?? defaultMat });
  }
  gun.emitSolid(faces, defaultMat, { partName });
}

/** Builds any Remington 870 blueprint spec into modelling.mjs facets and returns gunsmith telemetry. */
export function buildRem870({ scale: gunScale = 1.0, spec = REM870_SPEC, bone = STATIC } = {}) {
  const gun = createGun({ name: spec.name, gripOriginMm: spec.gripOriginMm, scale: gunScale, bone });
  const m = spec.materials;

  const blued = bluedSteel(m.blued.hex, m.blued);
  const housingMat = bluedSteel(m.triggerHousing.hex, m.triggerHousing);
  const boltMat = brushedSteel(m.bolt.hex, m.bolt);
  const carrierMat = brushedSteel(m.carrier.hex, m.carrier);
  const barMat = brushedSteel(m.actionBar.hex, m.actionBar);
  const pinMat = brushedSteel(m.pin.hex, m.pin);
  const furniture = m.furniture.kind === 'polymer'
    ? mattePolymer(m.furniture.hex, m.furniture)
    : walnutWood(m.furniture.hex, m.furniture);
  const rubber = matteRubber(m.rubber.hex, m.rubber);
  const spacer = spacerIvory(m.spacer.hex);
  const brass = brassBead(m.brass.hex);
  const sightDotMat = spacerIvory((m.sightDot ?? m.spacer).hex);
  const cavity = darkCavity(m.cavity.hex);
  const redSafety = safetyRed(m.safetyRed.hex);

  // 1. Barrel with true 3D hollow 12-gauge bore.
  gun.part('barrel', () => {
    gun.lathe(spec.barrel.stations, blued, {
      axisY: spec.barrel.axisY,
      sides: spec.barrel.sides,
      hollowBore: { ...spec.barrel.hollowBore, boreMat: cavity, faceMat: blued },
    });
  });

  // 2. Front sight (brazed ramp + brass bead OR winged tactical high-visibility post).
  gun.part('front_sight', () => {
    const fs = spec.frontSight;
    gun.prismX(fs.rampOutlineZY, -fs.rampHalfWidth, fs.rampHalfWidth, blued, { bevel: 0 });
    if (fs.bead) {
      gun.sphere(0, fs.bead.y, fs.bead.z, fs.bead.r, brass, { rings: 3, sides: 6 });
    }
    if (fs.wings) {
      for (const s of [-1, 1]) {
        const x0 = s > 0 ? fs.wings.xInner : -fs.wings.xOuter;
        const x1 = s > 0 ? fs.wings.xOuter : -fs.wings.xInner;
        gun.prismX(fs.wings.outlineZY, x0, x1, blued, { bevel: 0 });
      }
    }
    if (fs.post) {
      gun.boxMm(fs.post.x, fs.post.y, fs.post.z, 0, blued);
      if (fs.post.dot) gun.boxMm(fs.post.dot.x, fs.post.dot.y, fs.post.dot.z, 0, sightDotMat);
    }
  });

  // 2b. Optional rear sight (e.g. receiver-top ghost-ring aperture on Police Tactical).
  if (spec.rearSight) {
    gun.part('rear_sight', () => {
      const rs = spec.rearSight;
      gun.boxMm(rs.base.x, rs.base.y, rs.base.z, rs.base.bevel ?? 0, blued);
      if (rs.ears) {
        for (const s of [-1, 1]) {
          const x0 = s > 0 ? rs.ears.xInner : -rs.ears.xOuter;
          const x1 = s > 0 ? rs.ears.xOuter : -rs.ears.xInner;
          gun.prismX(rs.ears.outlineZY, x0, x1, blued, { bevel: 0 });
        }
      }
      if (rs.ring) {
        gun.lathe([
          { z: rs.ring.z0, r: rs.ring.rOuter, rInner: rs.ring.rInner },
          { z: rs.ring.z1, r: rs.ring.rOuter, rInner: rs.ring.rInner },
        ], blued, { axisY: rs.ring.axisY, sides: rs.ring.sides ?? 8 });
      }
    });
  }

  // 3. Magazine tube.
  gun.part('mag_tube', () => {
    gun.lathe(spec.magTube.stations, blued, {
      axisY: spec.magTube.axisY,
      sides: spec.magTube.sides,
    });
  });

  // 4. Barrel guide ring & brazed lug stem.
  gun.part('guide_ring', () => {
    const gr = spec.guideRing;
    gun.prismX(gr.stemOutlineZY, -gr.stemHalfWidth, gr.stemHalfWidth, blued, { bevel: 0 });
    gun.lathe(gr.ringStations, blued, {
      axisY: gr.ringAxisY,
      sides: gr.ringSides,
    });
  });

  // 5. Knurled magazine cap (or +2 magazine extension) & optional front sling swivel stud.
  gun.part('mag_cap', () => {
    const mc = spec.magCap;
    gun.lathe(mc.stations, blued, {
      axisY: mc.axisY,
      flutes: mc.flutes,
    });
    if (mc.frontSwivel) {
      const sw = mc.frontSwivel;
      gun.lathe([
        { z: sw.zBase, r: sw.rBase ?? 3.8 },
        { z: sw.zTip, r: sw.rTip ?? 3.0, role: 'bevel' },
      ], blued, { axisY: sw.y, sides: 4 });
      const span = sw.pinHalfSpan ?? 4.0;
      gun.cylinderX(sw.zTip - (sw.pinOffset ?? 2.2), sw.y, -span, span, sw.pinR ?? 1.35, 4, pinMat);
    }
  });

  // 5b. Optional bolted barrel-to-magazine extension clamp.
  if (spec.magClamp) {
    gun.part('mag_clamp', () => {
      const cl = spec.magClamp;
      gun.lathe([
        { z: cl.z0, r: cl.barrelROuter, rInner: cl.barrelRInner },
        { z: cl.z1, r: cl.barrelROuter, rInner: cl.barrelRInner },
      ], blued, { axisY: cl.barrelAxisY, sides: 10 });
      gun.lathe([
        { z: cl.z0, r: cl.tubeROuter, rInner: cl.tubeRInner },
        { z: cl.z1, r: cl.tubeROuter, rInner: cl.tubeRInner },
      ], blued, { axisY: cl.tubeAxisY, sides: 10 });
      gun.boxMm(cl.bridge.x, cl.bridge.y, cl.bridge.z, cl.bridge.bevel ?? 0, blued);
      gun.cylinderX(cl.bolt.z, cl.bolt.y, cl.bolt.x0, cl.bolt.x1, cl.bolt.r, 6, pinMat);
    });
  }

  // 6. Milled steel receiver with true 3D recessed ejection port & bottom loading port.
  gun.part('receiver', () => {
    gun.milledReceiver({
      stations: spec.receiver.stations,
      mat: blued,
      cavityMat: cavity,
      ejectionPort: spec.receiver.ejectionPort,
      loadingPort: spec.receiver.loadingPort,
    });
  });

  // 7. Internal action details & receiver pins (closed bolt, extractor, shell carrier, twin pins, ejector rivet).
  gun.part('action_hardware', () => {
    const act = spec.action;
    gun.boxMm(act.bolt.x, act.bolt.y, act.bolt.z, act.bolt.bevel, boltMat);
    gun.boxMm(act.extractor.x, act.extractor.y, act.extractor.z, act.extractor.bevel, housingMat);
    gun.sweepStrip(act.carrierPath, act.carrierWidth, act.carrierThick, carrierMat, { bevel: 0 });
    for (const p of [act.rearPin, act.frontPin]) {
      gun.cylinderX(p.z, p.y, p.x0, p.x1, p.r, 6, pinMat);
    }
    if (act.ejectorRivet) {
      const r = act.ejectorRivet;
      gun.cylinderX(r.z, r.y, r.x0, r.x1, r.r, 6, pinMat);
    }
  });

  // 8. Trigger plate housing, rear safety shoulder, teardrop guard, curved trigger, action bar lock & safety.
  gun.part('trigger_group', () => {
    const tg = spec.triggerGroup;
    gun.boxMm(tg.housing.x, tg.housing.y, tg.housing.z, tg.housing.bevel, housingMat);
    if (tg.safetyShoulderOutlineZY) {
      gun.prismX(tg.safetyShoulderOutlineZY, -tg.guardWidth * 0.5, tg.guardWidth * 0.5, housingMat, { bevel: 0 });
    }
    gun.sweepStrip(tg.guardPath, tg.guardWidth, tg.guardThick, housingMat, { bevel: 0 });
    gun.sweepStrip(tg.triggerPath, tg.triggerWidth, tg.triggerThick, blued, { bevel: 0 });
    gun.prismX(tg.actionBarLockOutlineZY, tg.actionBarLockX[0], tg.actionBarLockX[1], barMat, { bevel: 0 });
    const sf = tg.safety;
    gun.cylinderX(sf.z, sf.y, sf.x0, sf.x1, sf.r, 6, housingMat);
    const sb = tg.safetyBand;
    gun.cylinderX(sb.z, sb.y, sb.x0, sb.x1, sb.r, 6, redSafety);
  });

  // 9. Open-top U-channel forend (corncob walnut or tactical ribbed), steel tube nut & twin steel action bars.
  gun.part('forend', () => {
    const fe = spec.forend;
    const endR = fe.endOuterR ?? 19.6;
    const endTopY = fe.endTopY ?? -14.2;
    const stations = [
      { z: fe.zStart, outerR: endR, topY: endTopY, role: 'bevel' },
      { z: fe.zStart + 10, outerR: fe.outerR, topY: fe.topY },
    ];
    for (let i = 0; i < fe.grooveCount; i++) {
      const gz = fe.grooveFirstZ + i * fe.groovePitch;
      stations.push(
        { z: gz - fe.grooveHalfWidth, outerR: fe.outerR, topY: fe.topY },
        { z: gz, outerR: fe.outerR - fe.grooveDepth, topY: fe.topY, groove: true },
        { z: gz + fe.grooveHalfWidth, outerR: fe.outerR, topY: fe.topY },
      );
    }
    stations.push(
      { z: fe.zEnd - 10, outerR: fe.outerR, topY: fe.topY },
      { z: fe.zEnd, outerR: endR, topY: endTopY, role: 'bevel' },
    );
    gun.uChannelLathe(stations, furniture, {
      axisY: fe.axisY,
      innerR: fe.innerR,
      outerFacets: fe.outerFacets,
      innerFacets: fe.innerFacets,
    });
  });

  gun.part('forend_nut', () => {
    const nut = spec.forend.tubeNut;
    gun.lathe([
      { z: nut.z0, r: nut.r0 },
      { z: nut.z1, r: nut.r1, role: 'bevel' },
    ], barMat, { axisY: nut.axisY, sides: 6 });
  });

  gun.part('action_bars', () => {
    const ab = spec.forend.actionBars;
    for (const s of [-1, 1]) {
      const x0 = s > 0 ? ab.xInner : -ab.xOuter;
      const x1 = s > 0 ? ab.xOuter : -ab.xInner;
      gun.boxMm([x0, x1], ab.y, ab.z, ab.bevel, barMat);
    }
  });

  // 10. Sculpted buttstock, grip cap, spacer, contoured recoil pad & rear swivel stud.
  gun.part('buttstock', () => {
    gun.sculptedStock(spec.stock.stations, furniture);
  });

  if (spec.stock.gripCap) {
    gun.part('grip_cap', () => {
      const gc = spec.stock.gripCap;
      buildOvalCap(gun, gc, [
        { d: -2.5, s: 0.99, mat: spacer },
        { d: gc.spacerThick, s: 1.00, mat: spacer },
        { d: gc.spacerThick + gc.capThick * 0.65, s: 1.00, mat: rubber },
        { d: gc.spacerThick + gc.capThick, s: 0.84, mat: rubber, role: 'bevel' },
      ], rubber, 'grip_cap');
    });
  }

  gun.part('recoil_pad', () => {
    const padMats = { spacer, rubber };
    gun.sculptedStock(
      spec.stock.padAssembly.map((s) => ({ ...s, mat: padMats[s.matKey] })),
      rubber,
    );
    if (spec.stock.rearSwivel) {
      const rs = spec.stock.rearSwivel;
      const postLen = rs.postLen ?? 10.0;
      const embed = rs.embedDepth ?? 2.0;
      const pinHalf = rs.pinHalfSpan ?? 4.3;
      gun.cylinderY(0, rs.z, rs.yAttach - postLen, rs.yAttach + embed, rs.postR ?? 3.0, 4, blued);
      gun.cylinderX(rs.z, rs.yAttach - (rs.pinDrop ?? 7.5), -pinHalf, pinHalf, rs.pinR ?? 1.4, 4, pinMat);
    }
  });

  return gun;
}

/** Creates an arms.mjs-compatible hold for any Remington 870 spec without mutating ARMS permanently. The stances of the default
    hands were set by eye to where `held` leaves them; those of the refined hands are measured, and need `place` to be `seated`. */
export function holdRem870(opts, gunScale = 1.15, spec = REM870_SPEC, place = held) {
  const build = () => buildRem870({ scale: gunScale, spec });
  const before = ARMS._rem870;
  ARMS._rem870 = {
    build,
    second: scale(spec.leftHandLocalM, gunScale),
    lean: spec.gripLeanDeg,
  };
  try {
    const grip = rightHand('_rem870', opts.fist);
    const { rows } = place('_rem870', opts);
    return { rows, hold: () => carry(build, on1('hand_r'), grip.by, grip.turn) };
  } finally {
    if (before === undefined) delete ARMS._rem870;
    else ARMS._rem870 = before;
  }
}

/** Standard survivor stances holding the new Remington 870. */
export function rem870Holds(gunScale = 1.15, spec = REM870_SPEC) {
  const bladed = { spine_01: [2, -14, 0], spine_02: [4, -14, 0], spine_03: [4, -12, 0], neck_01: [6, 14, 0], Head: [4, 22, -10] };
  return {
    'rem870, low': holdRem870({
      clip: 'Idle_Loop',
      bends: { spine_01: [2, -8, 0], spine_02: [3, -8, 0], neck_01: [0, 8, 0], Head: [0, 10, 0] },
      at: [-0.170, 1.135, 0.245],
      aim: [15, 60, 0],
      elbow: [-1, -0.2, -0.8],
      left: { fingers: [-0.50, 0.25, 0.83], thumb: [0.8, 0.2, 0.5], shift: [0, 0, 0.015], off: 0.074, far: 0.092, curl: [70, 60], elbow: [0.8, -1, 0] },
    }, gunScale, spec),
    'rem870, aimed': holdRem870({
      clip: 'Idle_Loop',
      bends: bladed,
      at: [-0.116, 1.442, 0.305],
      aim: [0, 0, 0],
      elbow: [-0.85, -0.95, -0.20],
      left: { fingers: [-0.50, 0.25, 0.83], thumb: [0.8, 0.2, 0.5], shift: [0, 0, -0.010], off: 0.074, far: 0.092, curl: [70, 60], elbow: [0.35, -1, 0] },
    }, gunScale, spec),
  };
}

/** The holds of the 2x2 study. The refined cells tune how the hands lie and how the soldier leans over the sights; the default ones
    keep the stance that `held` was set by eye with. */
export function rem870MatrixHolds({ spec = REM870_SPEC, handStyle = 'default', gunScale = 1.0 } = {}) {
  const refined = handStyle === 'refined', size = gunScale / 1000, { receiver, forend, frontSight, rearSight, grasp: { low, aimed }, gripOriginMm: [, gy, gz] } = spec;
  // What the refined palms lie on: the receiver's wall, and the forend's underside from where the left hand takes it.
  const wall = Math.max(...receiver.stations.map((s) => s.halfWidth)) * size, foot = spec.leftHandLocalM[1] * gunScale - (forend.axisY - forend.outerR - gy) * size;
  // The eye looks through the ghost ring; without one over the bead, from where the arch behind the receiver ends and its flat top
  // begins.
  const [sightY, sightZ] = rearSight ? [rearSight.ring.axisY, rearSight.ring.z0] : [frontSight.bead.y, receiver.stations.find(({ z }) => z !== undefined).z];
  const bladed = { spine_01: [2, -14, 0], spine_02: [4, -14, 0], spine_03: [4, -12, 0], neck_01: [6, 14, 0], Head: [4, 22, -10] };
  return {
    'rem870, low': holdRem870({
      clip: 'Idle_Loop',
      bends: { spine_01: [2, -8, 0], spine_02: [3, -8, 0], neck_01: [0, 8, 0], Head: [0, 10, 0] },
      at: [-0.170, 1.135, 0.245],
      aim: [15, 60, 0],
      elbow: [-1, -0.2, -0.8],
      ...(refined && { ...low.right, fist: add(low.right.fist, [0, wall, 0]) }),
      left: {
        fingers: [-0.50, 0.25, 0.83], thumb: [0.8, 0.2, 0.5], off: 0.074, far: 0.092, curl: [70, 60],
        ...(refined && { ...low.left, off: foot + low.left.off }),
        shift: [0, 0, 0.015], elbow: [0.8, -1, 0],
      },
    }, gunScale, spec, refined ? seated : held),
    'rem870, aimed': holdRem870({
      clip: 'Idle_Loop',
      bends: bladed,
      at: [-0.116, 1.442, 0.305],
      aim: [0, 0, 0],
      elbow: [-0.85, -0.95, -0.20],
      // The refined elbow hangs lower, so that the upper arm's sleeve does not come between the butt and the shoulder.
      ...(refined && { ...sighted(aimed, [(sightY - gy) * size, (sightZ - gz) * size]), elbow: [-1, -0.70, -0.20], ...aimed.right, fist: add(aimed.right.fist, [0, wall, 0]) }),
      left: {
        fingers: [-0.50, 0.25, 0.83], thumb: [0.8, 0.2, 0.5], off: 0.074, far: 0.092, curl: [70, 60],
        ...(refined && { ...aimed.left, off: foot + aimed.left.off }),
        shift: [0, 0, -0.010], elbow: [0.35, -1, 0],
      },
    }, gunScale, spec, refined ? seated : held),
  };
}

/** Compact 2-gun vertical comparison wall: Row 1 (top) 1:1 REM870_SPEC vs Row 2 (bottom) REM870_STYLIZED_SPEC at 1.0x. */
export function rem870CompareBench() {
  seed('rem870-compare-bench');
  const plank = stuff(0x909082, { shift: 0.08, dirt: 0x7c7666, soiled: (at) => (at[1] < 0.72 ? 0.65 : 0) });
  const post = stuff(0x5a4938, { shift: 0.12 });
  const benchTop = stuff(0x7c684d, { shift: 0.10 });
  const peg = stuff(0x36302a, { shift: 0.08 });

  // Timber backboard (6 horizontal planks, 1.64 m wide, y = 0.74..2.12 m)
  const rows = 6, low = 0.74, high = 0.23;
  for (let i = 0; i < rows; i++) {
    const y = low + (i + 0.5) * high;
    hull(moved(block([0, 0, 0], [0.82, high / 2 - 0.004, 0.018]), [0, y, -0.022], [0, 0, 0.2 * (i % 2 ? 1 : -1)]), STATIC, plank);
  }
  for (const x of [-0.66, 0, 0.66]) hull(block([x, 1.06, -0.075], [0.045, 1.06, 0.038]), STATIC, post);
  hull(block([0, 0.72, 0.16], [0.86, 0.030, 0.22]), STATIC, benchTop);
  for (const x of [-0.70, 0.70]) for (const z of [0.02, 0.30]) hull(block([x, 0.35, z], [0.038, 0.36, 0.038]), STATIC, post);

  const gunScale = 1.0;
  // Exact underside pegs (stock belly at z = -360 mm, exposed mag tube bottom flat at z = +268 mm)
  const [, gy1, gz1] = REM870_SPEC.gripOriginMm;
  const specPegs = [
    [(-360 - gz1) * 0.001 * gunScale, (-125.77 - gy1) * 0.001 * gunScale],
    [(268 - gz1) * 0.001 * gunScale, (-39.38 - gy1) * 0.001 * gunScale],
  ];
  const [, gy2, gz2] = REM870_STYLIZED_SPEC.gripOriginMm;
  const stylizedPegs = [
    [(-360 - gz2) * 0.001 * gunScale, (-144.90 - gy2) * 0.001 * gunScale],
    [(268 - gz2) * 0.001 * gunScale, (-50.34 - gy2) * 0.001 * gunScale],
  ];

  const hang = (build, gx, gy, localPegs) => {
    carry(build, STATIC, [gx, gy, 0.052], [0, 90, 0]);
    for (const [lz, ly] of localPegs) {
      hull(block([gx + lz, gy + ly - 0.009, 0.036], [0.009, 0.009, 0.048]), STATIC, peg);
    }
  };

  // Both guns centered horizontally at gx = -0.183 (OAL 978 mm spanning x = [-0.489, +0.489])
  hang(() => buildRem870({ scale: gunScale, spec: REM870_SPEC }), -0.183, 1.66, specPegs);
  hang(() => buildRem870({ scale: gunScale, spec: REM870_STYLIZED_SPEC }), -0.183, 1.26, stylizedPegs);

  return finish({ height: -0.01, reach: 0.16 });
}

/** Wooden gunsmith display wall & bench showing Classic Walnut R/L, Police Tactical +2, and old arms.mjs shotgun. */
export function rem870Bench() {
  seed('rem870-bench');
  const plank = stuff(0x909082, { shift: 0.08, dirt: 0x7c7666, soiled: (at) => (at[1] < 0.72 ? 0.65 : 0) });
  const post = stuff(0x5a4938, { shift: 0.12 });
  const benchTop = stuff(0x7c684d, { shift: 0.10 });
  const peg = stuff(0x36302a, { shift: 0.08 });

  // Timber backboard (7 horizontal planks, 2.0 m wide, y = 0.56..2.24 m)
  const rows = 7, low = 0.56, high = 0.24;
  for (let i = 0; i < rows; i++) {
    const y = low + (i + 0.5) * high;
    hull(moved(block([0, 0, 0], [0.98, high / 2 - 0.004, 0.018]), [0, y, -0.022], [0, 0, 0.25 * (i % 2 ? 1 : -1)]), STATIC, plank);
  }
  for (const x of [-0.82, 0, 0.82]) hull(block([x, 1.12, -0.075], [0.048, 1.12, 0.038]), STATIC, post);
  // Sturdy gunsmith workbench shelf along the bottom
  hull(block([0, 0.54, 0.18], [1.02, 0.032, 0.24]), STATIC, benchTop);
  for (const x of [-0.84, 0.84]) for (const z of [0.02, 0.34]) hull(block([x, 0.26, z], [0.04, 0.27, 0.04]), STATIC, post);

  // Exact underside peg coordinates in gun-local metres (scaled by 1.15x) so every peg seats 100% flush.
  const gunScale = 1.15;
  const [, gy0, gz0] = REM870_SPEC.gripOriginMm;
  // Rear peg under straight stock belly at z = -360 mm (y = -125.77 mm), front peg under exposed mag tube at z = +268 mm (y = -39.38 mm).
  const remPegs = [
    [(-360 - gz0) * 0.001 * gunScale, (-125.77 - gy0) * 0.001 * gunScale],
    [(268 - gz0) * 0.001 * gunScale, (-39.38 - gy0) * 0.001 * gunScale],
  ];
  // Old arms.mjs shotgun exact pegs from arms.mjs rack() (scaled by 1.15x).
  const oldPegs = [[-0.140 * gunScale, -0.062 * gunScale], [0.275 * gunScale, 0.009 * gunScale]];

  const hang = (build, gx, gy, dir, localPegs) => {
    carry(build, STATIC, [gx, gy, 0.052], [0, dir * 90, 0]);
    for (const [lz, ly] of localPegs) {
      hull(block([gx + dir * lz, gy + ly - 0.009, 0.036], [0.009, 0.009, 0.048]), STATIC, peg);
    }
  };

  // Row 1 (Top): Classic Walnut Remington 870, right (ejection port) side facing viewer (+z)
  hang(() => buildRem870({ scale: gunScale, spec: REM870_SPEC }), -0.21, 2.02, 1, remPegs);
  // Row 2: Classic Walnut Remington 870, left (action bar lock) side facing viewer (+z)
  hang(() => buildRem870({ scale: gunScale, spec: REM870_SPEC }), 0.21, 1.64, -1, remPegs);
  // Row 3: Police Tactical +2 Remington 870, right side facing viewer (+z) — same builder, data-only spec override!
  hang(() => buildRem870({ scale: gunScale, spec: REM870_TACTICAL_SPEC }), -0.21, 1.26, 1, remPegs);
  // Row 4 (Bottom): Previous arms.mjs shotgun, right side facing viewer (+z)
  seed('shotgun');
  hang(ARMS.shotgun.build, -0.24, 0.86, 1, oldPegs);

  return finish({ height: -0.01, reach: 0.16 });
}

function logBlueprintTelemetry(tag, gun, mesh) {
  const st = gun.stats();
  if (st.overall.defectSolids.length > 0) {
    console.warn(`WARNING (${tag}): invalid solids:`, JSON.stringify(st.overall.defectSolids));
  }
  console.log(
    `${tag} blueprint (mm): OAL=${st.overall.length.toFixed(1)} ` +
    `x=[${st.overall.x.map((v) => v.toFixed(1)).join('..')}] ` +
    `y=[${st.overall.y.map((v) => v.toFixed(1)).join('..')}] ` +
    `z=[${st.overall.z.map((v) => v.toFixed(1)).join('..')}] ` +
    `solids=${st.overall.solids} flipped=${st.overall.flippedSolids} ` +
    `boundary=${st.overall.boundaryEdges} nonManifold=${st.overall.nonManifoldEdges} zeroVol=${st.overall.zeroVolumeSolids} ` +
    `rawTris=${st.overall.triangles} finalTris=${mesh.count / 3}`,
  );
  for (const [pName, p] of Object.entries(st.parts)) {
    console.log(
      `  part ${pName.padEnd(16)} tris=${String(p.triangles).padStart(4)} ` +
      `x=[${p.x[0].toFixed(1)},${p.x[1].toFixed(1)}] ` +
      `y=[${p.y[0].toFixed(1)},${p.y[1].toFixed(1)}] ` +
      `z=[${p.z[0].toFixed(1)},${p.z[1].toFixed(1)}]`,
    );
  }
}

/** Stage `rem870` for `figures.mjs --stage rem870`: standalone 1:1 Walnut & Tactical 870, old shotgun, held stances, bench. */
export function rem870() {
  stance(pose('Idle_Loop', 0));
  const models = {}, show = [];

  // Index 0: Standalone 1:1 life-scale Classic Walnut Remington 870
  const gun = buildRem870({ scale: 1.0, spec: REM870_SPEC });
  const remMesh = finish({ height: -0.01, reach: 0.10, dark: 0.48, floor: false });
  models.rem870 = remMesh;
  show.push([remMesh, 0, 0, 0, 90, 1.0]);
  logBlueprintTelemetry('rem870-walnut', gun, remMesh);

  // Index 1: Previous arms.mjs shotgun normalized to 1:1 life scale for fair comparison
  seed('shotgun');
  carry(ARMS.shotgun.build, STATIC, [0, 0, 0], [0, 0, 0], 1 / 1.15);
  const oldMesh = finish({ height: -0.01, reach: 0.10, floor: false });
  models['old shotgun'] = oldMesh;
  show.push([oldMesh, 0, 1.5, 0, 90, 1.0]);

  // Index 2 & 3: Survivors holding the new Remington 870 (1.15x game-hand scale)
  const h = rem870Holds(1.15);
  const lowMesh = farmHand([h['rem870, low'].rows], { torch: false, hold: h['rem870, low'].hold });
  models['rem870 low'] = lowMesh;
  show.push([lowMesh, stance(h['rem870, low'].rows), 3.4, 0, 0, 0]);

  const aimMesh = soldier([h['rem870, aimed'].rows], { torch: false, hold: h['rem870, aimed'].hold });
  models['rem870 aimed'] = aimMesh;
  show.push([aimMesh, stance(h['rem870, aimed'].rows), 5.2, 0, 0, 0]);

  // Index 4: 4-gun Gunsmith Display Wall & Bench
  const benchMesh = rem870Bench();
  models['rem870 bench'] = benchMesh;
  show.push([benchMesh, 0, 8.0, 0, 0, 0]);

  // Index 5: Standalone 1:1 life-scale Police Tactical (+2 Mag Extension) Remington 870
  const tacGun = buildRem870({ scale: 1.0, spec: REM870_TACTICAL_SPEC });
  const tacMesh = finish({ height: -0.01, reach: 0.10, dark: 0.48, floor: false });
  models['rem870 tactical'] = tacMesh;
  show.push([tacMesh, 0, 11.0, 0, 90, 1.0]);
  logBlueprintTelemetry('rem870-tactical', tacGun, tacMesh);

  // Index 6: Standalone 1:1-length Stylized-Authentic Remington 870
  const styGun = buildRem870({ scale: 1.0, spec: REM870_STYLIZED_SPEC });
  const styMesh = finish({ height: -0.01, reach: 0.10, dark: 0.48, floor: false });
  models['rem870 stylized'] = styMesh;
  show.push([styMesh, 0, 12.8, 0, 90, 1.0]);
  logBlueprintTelemetry('rem870-stylized', styGun, styMesh);

  return { models, show };
}
