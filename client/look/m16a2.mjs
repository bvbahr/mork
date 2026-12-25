// Millimetre-true blueprint for the USGI Colt M16A2 (MIL-R-63997B, 20" Government profile, 5.56x45mm NATO).
// Parameterized cleanly inside M16A2_SPEC so a future C4 stylized spec (M16A2_STYLIZED_SPEC) plugs directly into
// buildM16A2({ spec, scale, bone }) with zero builder rework.
// All dimensions in millimetres relative to gunsmith datums:
//   x = 0   symmetry plane (-x = right / ejection port, brass deflector, forward assist, mag fence, windage knob;
//                           +x = left / bolt catch paddle, thumb safety, pivot/takedown pin heads)
//   y = 0   barrel bore centerline (+y = up)
//   z = 0   upper receiver front face where delta ring seats (+z = muzzle, -z = buttstock)
import {
  STATIC, block, carry, finish, hull, moved, on1, pose, scale, seed, stance, stuff, vertices,
} from './modelling.mjs';
import { ARMS, held, rightHand } from './arms.mjs';
import { farmHand, soldier } from './gear.mjs';
import {
  createGun, bluedSteel, brushedSteel, mattePolymer, matteRubber, darkCavity,
} from './gunsmith.mjs';

const DEG = Math.PI / 180;

export const M16A2_SPEC = {
  name: 'Colt M16A2 5.56mm (USGI MIL-R-63997B, 20" Rifle)',
  // Right-hand grip origin seated squarely on the A2 pistol grip web so wrist aligns and index reaches the trigger.
  gripOriginMm: [0, -98, -200],
  // Left-hand support grip on the underside of the ribbed A2 handguard (z = +166 mm, y = -26 mm -> local metres).
  leftHandLocalM: [0, 0.072, 0.366],
  // Matches AR-15 ~27 deg pistol grip rake with natural wrist alignment toward the horizontal trigger.
  gripLeanDeg: 73,

  // 4-material military hierarchy (avoids monochrome black blob):
  //   anodized charcoal aluminum receiver > dark parkerized steel > matte black polymer > dry-film grey STANAG mag.
  materials: {
    receiver: { hex: 0x3c424b, bevelHex: 0x606875, knurlDark: 0x252a30, shift: 0.024 },
    parkerized: { hex: 0x282c31, bevelHex: 0x484f58, knurlDark: 0x1b1e22, shift: 0.022 },
    polymer: { hex: 0x202226, bevelHex: 0x343840, grooveHex: 0x111215, shift: 0.016 },
    buttplate: { hex: 0x18191c, bevelHex: 0x2c2e34, grooveHex: 0x0e0f11, shift: 0.016 },
    magazine: { hex: 0x5c646d, bevelHex: 0x828c96, knurlDark: 0x3f454c, shift: 0.022 },
    steel: { hex: 0x8e969e, bevelHex: 0xb8c0c8, shift: 0.024 },
    boltCarrier: { hex: 0x4e555e, bevelHex: 0x747d88, shift: 0.022 },
    cavity: { hex: 0x0f1012, shift: 0.010 },
  },

  // 20" Government A2 barrel profile along y = 0 (light under handguard, 0.750" gas journal, heavy exposed muzzle).
  barrel: {
    axisY: 0,
    sides: 10,
    stations: [
      { z: -10.0, r: 8.10 },                  // under-handguard Government light profile
      { z: 303.0, r: 8.10 },
      { z: 305.0, r: 9.53, role: 'bevel' },   // 0.750" gas block journal
      { z: 353.0, r: 9.53 },
      { z: 355.0, r: 9.25, role: 'bevel' },   // exposed heavy A2 Government profile (18.5 mm OD)
      { z: 470.5, r: 9.25 },
      { z: 471.2, r: 9.80, role: 'bevel' },   // crush washer
      { z: 474.0, r: 9.80, role: 'bevel' },
      { z: 475.0, r: 8.00 },                  // tenon seated into A2 birdcage
    ],
  },

  // A2 Birdcage Flash Suppressor (z = +474..+520 mm, 22.2 mm OD, 5 truly open upper compensator slots into hollow bore + closed solid bottom).
  muzzle: {
    axisY: 0,
    sides: 10,
    // Rear solid body with recessed 5.56 barrel muzzle face & hollow bore opening at z = +491.2 mm.
    rearStations: [
      { z: 474.0, r: 10.2, role: 'bevel' },
      { z: 475.5, r: 11.1 },                  // rear wrench-flat collar
      { z: 486.5, r: 11.1 },
      { z: 487.2, r: 9.7, role: 'bevel' },    // grenade-retaining groove
      { z: 490.0, r: 9.7, role: 'bevel' },
      { z: 491.2, r: 11.1 },                  // slotted middle rear shoulder (recessed muzzle face)
    ],
    hollowBore: { rInner: 4.5, depth: 16.0, crownChamfer: 0.5 },
    // Annular front crown ring leaving a true open hollow expansion chamber behind it -> exact OAL front datum (+520.0 mm).
    frontRingStations: [
      { z: 513.8, r: 11.1, rInner: 7.6 },
      { z: 519.2, r: 11.1, rInner: 7.6 },
      { z: 520.0, r: 10.3, rInner: 7.6, role: 'bevel' },
    ],
    // 4 upper radial ribs + closed solid bottom arc -> 5 truly open upper compensator slots into hollow bore, solid bottom.
    ribs: {
      z0: 490.8,
      z1: 514.2,
      rInner: 7.6,
      rOuter: 11.15,
      thick: 2.5,
      anglesDeg: [36, 72, 108, 144],
    },
    closedBottom: {
      z0: 490.8,
      z1: 514.2,
      rInner: 7.6,
      rOuter: 11.15,
      a0Deg: 172,
      a1Deg: 368,
      segs: 5,
    },
  },

  // Tapered A2 delta ring, round ribbed polymer handguard (12 carved circumferential grooves + 3D top/bottom vents),
  // and stamped steel front handguard cap.
  handguard: {
    axisY: 0,
    deltaRing: {
      sides: 10,
      stations: [
        { z: -5.0, r: 21.6 },
        { z: 0.0, r: 22.8, role: 'bevel' },
        { z: 16.5, r: 19.6 },
        { z: 19.0, r: 18.8, role: 'bevel' },
      ],
    },
    sides: 10,
    angleOffset: 0, // flat horizontal top & bottom parting planes along the A2 clamshell seam
    zStart: 16.0,
    zRibStart: 27.0,
    zRibEnd: 291.0,
    zEnd: 301.5,
    rRear: 28.0,
    rFront: 25.0,
    rRearLip: 21.4,
    rFrontLip: 24.0,
    grooveCount: 11, // 11 deep carved circumferential grooves -> 12 crisp raised A2 cooling ribs
    grooveFirstZ: 40.5,
    groovePitch: 23.6,
    grooveHalfWidth: 3.3,
    grooveDepth: 1.85,
    ventRail: {
      zStart: 27.5,
      zEnd: 290.5,
      halfOuterX: 7.6,
      halfInnerX: 3.8,
      protrude: 1.5,
      embed: 2.8,
      slotCount: 4,
      crossBarLen: 16.0,
    },
    frontCap: {
      sides: 10,
      stations: [
        { z: 300.5, r: 25.4, role: 'bevel' },
        { z: 304.8, r: 25.4, role: 'bevel' },
      ],
    },
  },

  // Forged A-frame Front Sight Base (z = +305..+353 mm) with true open daylight triangle, visible stainless gas tube,
  // protective ears, front sight post at y = +66.0 mm, bayonet lug & open front sling swivel loop.
  frontSight: {
    rearCollar: { z0: 305.0, z1: 318.0, r: 12.2, sides: 8 },
    frontCollar: { z0: 336.0, z1: 353.0, r: 12.2, sides: 8 },
    lowerSpine: { x: [-6.4, 6.4], y: [-12.5, -5.8], z: [312.0, 344.0] },
    // Gas boss starts at z = 311 so gleaming stainless gas tube bridges visibly from handguard cap (z = 304.8) into FSB.
    gasBoss: { x: [-5.6, 5.6], y: [7.2, 19.6], z: [311.0, 350.5] },
    gasTube: { z0: 296.0, z1: 320.0, y: 14.6, r: 2.35, sides: 6 },
    // True open triangular A-frame arch (clean ~21 mm x 34 mm daylight opening between legs).
    rearLeg: { path: [[312.5, 14.5], [334.5, 57.5]], width: 8.2, thick: 8.6 },
    frontLeg: { path: [[346.5, 14.5], [344.0, 57.5]], width: 8.2, thick: 8.2 },
    tower: { x: [-7.8, 7.8], y: [54.0, 60.0], z: [331.0, 348.2], bevel: 0.6 },
    ears: {
      xInner: 5.4,
      xOuter: 7.8,
      outlineZY: [
        [333.2, 59.4],
        [346.2, 59.4],
        [344.4, 75.2],
        [335.0, 75.2],
      ],
    },
    detentCollar: { z: 339.5, y0: 59.6, y1: 61.6, r: 3.4, sides: 6 },
    // Front sight post tip at exact y = +66.0 mm (2.60" over bore), z = +339.5 mm (502.5 mm sight radius from z = -163).
    post: { x: [-1.05, 1.05], y: [60.8, 66.0], z: [338.45, 340.55] },
    bayonetLug: {
      stem: { x: [-4.0, 4.0], y: [-18.5, -10.2], z: [337.0, 355.0] },
      flange: { x: [-7.2, 7.2], y: [-21.5, -17.4], z: [337.0, 355.5] },
    },
    slingSwivel: {
      mount: { x: [-5.4, 5.4], y: [-19.2, -10.8], z: [310.0, 321.0] },
      pin: { z: 315.5, y: -17.4, x0: -9.6, x1: 9.6, r: 1.7, sides: 6 },
      loopXInner: 7.2,
      loopXOuter: 10.2,
      loopYBot: -32.0,
      loopYTop: -17.2,
      loopBarH: 3.0,
      loopZ: [313.6, 317.4],
    },
  },

  // Forged M16A2 upper receiver (z = -194..0 mm) with TRUE 3D recessed ejection port, machined bolt carrier,
  // flipped-open dust cover, triangular brass deflector, angled A2 round-plunger forward assist & T-charging handle.
  upperReceiver: {
    stations: [
      { z: -194.0, yTop: 29.5, yBot: -18.2, halfWidth: 15.5, crestFrac: 0.62, shoulderFrac: 0.88, bevelBot: 0 },
      { z: -102.0, yTop: 29.5, yBot: -18.2, halfWidth: 15.5, crestFrac: 0.62, shoulderFrac: 0.88, bevelBot: 0 },
      { z: -99.8,  yTop: 29.5, yBot: -18.2, halfWidth: 15.5, crestFrac: 0.62, shoulderFrac: 0.88, bevelBot: 0 },
      { z: -24.2,  yTop: 29.5, yBot: -18.2, halfWidth: 15.5, crestFrac: 0.62, shoulderFrac: 0.88, bevelBot: 0 },
      { z: -22.0,  yTop: 29.5, yBot: -18.2, halfWidth: 15.5, crestFrac: 0.62, shoulderFrac: 0.88, bevelBot: 0 },
      { z: 0.0,    yTop: 29.5, yBot: -18.2, halfWidth: 15.5, crestFrac: 0.62, shoulderFrac: 0.88, bevelBot: 0 },
    ],
    ejectionPort: {
      zStart: -102.0, zEnd: -22.0, // 80 mm USGI M16 ejection port
      yBot: -8.0, yTop: 11.0,      // 19 mm height
      chamfer: 2.2,
      depth: 7.5,
      bevelIn: 1.4,
      inset: 0.7,
    },
    boltCarrier: {
      body: { x: [-12.6, -8.2], y: [-6.2, 9.2], z: [-100.4, -23.6], bevel: 0 },
      thumbCut: { x: [-13.1, -12.1], y: [-2.4, 4.4], z: [-65.0, -47.0] },
      ventPorts: [
        { x: [-13.1, -12.1], y: [-0.2, 2.8], z: [-39.5, -36.5] },
        { x: [-13.1, -12.1], y: [-0.2, 2.8], z: [-33.5, -30.5] },
      ],
    },
    dustCover: {
      hingeRod: { z0: -104.0, z1: -20.0, x: -16.5, y: -9.4, r: 1.5, sides: 6 },
      pivot: [-16.5, -9.4, -62.0],
      openDeg: -26, // flipped open ~116 deg from closed vertical (hanging outward-downward clear of mag fence)
      plate: { x: [-18.0, -15.6], y: [-28.0, -9.4], z: [-101.4, -22.6] },
      latch: { x: [-19.6, -17.4], y: [-25.6, -20.8], z: [-66.5, -57.5] },
    },
    // Forged triangular brass deflector immediately behind ejection port (-x right side).
    brassDeflector: {
      xRoot: -14.8,
      xNose: -26.2,
      rootZY: [[-126.0, -11.0], [-103.0, -11.0], [-103.0, 12.0], [-126.0, 12.0]],
      noseZY: [[-120.5, -7.8], [-113.5, -7.8], [-113.5, 9.0], [-120.5, 9.0]],
    },
    // M16A2 angled forward assist housing + ROUND A2 plunger (-x right side, behind brass deflector, x -> -30 mm).
    forwardAssist: {
      axisX: -10.5,
      axisY: -3.5,
      pivot: [-10.5, -3.5, -134.0],
      rot: [0, 16, 0], // angles -z rearward & outward to x ~ -30.2 mm
      housingSides: 8,
      housingStations: [
        { z: -175.0, r: 8.2, role: 'bevel' },
        { z: -142.0, r: 8.6 },
        { z: -125.0, r: 7.4 },
      ],
      web: { x: [-21.5, -14.5], y: [-9.5, 2.5], z: [-168.0, -129.0] },
      plungerSides: 8,
      plungerStations: [
        { z: -182.5, r: 7.0, role: 'bevel' }, // round A2 plunger button (r = 7.0 mm)
        { z: -178.0, r: 7.0 },
        { z: -177.2, r: 5.2, role: 'bevel' }, // stem entering housing
        { z: -171.0, r: 5.2 },
      ],
    },
    chargingHandle: {
      stem: { x: [-7.4, 7.4], y: [18.4, 25.4], z: [-204.0, -189.0] },
      center: { x: [-10.0, 10.0], y: [18.2, 26.8], z: [-209.0, -200.5] },
      wings: { xInner: 9.0, xOuter: 26.0, y: [18.5, 26.5], z: [-208.0, -201.5] },
      latchLeft: { x: [14.0, 27.6], y: [19.2, 25.8], z: [-202.5, -197.5] },
    },
  },

  // Fixed A2 Carry Handle with true see-through gripping tunnel, unobstructed y = +66.0 mm sighting trough,
  // A2 protective rear sight ears, peep flip-aperture at exact y = +66.0 mm, exposed elevation drum & right windage knob.
  carryHandle: {
    frontRiser: {
      halfWidth: 9.6,
      outlineZY: [[-6.0, 28.0], [-27.5, 28.0], [-32.5, 58.0], [-18.5, 58.0]],
    },
    // Bridge floor stays <= 59.5 mm across x = 0 (6.5 mm below the 66.0 mm optical sightline).
    bridgeCore: {
      halfWidth: 10.5,
      outlineZY: [[-144.0, 52.5], [-18.0, 52.5], [-20.0, 59.5], [-146.0, 59.5]],
    },
    // Twin top rails flanking a true 3D 10mm-wide open central sighting trough down the spine of the handle.
    topGrooveRails: {
      xInner: 5.0,
      xOuter: 10.5,
      outlineZY: [[-146.0, 59.5], [-20.0, 59.5], [-23.5, 68.5], [-144.0, 68.5]],
    },
    rearTower: {
      halfWidth: 11.2,
      outlineZY: [[-188.0, 28.0], [-128.0, 28.0], [-134.0, 53.2], [-182.0, 53.2]],
    },
    // Open-sided A2 rear-sight housing recess exposing the circular elevation drum on both right (-x) and left (+x) sides.
    sightHousing: {
      frontWall: { x: [-12.2, 12.2], y: [52.5, 60.5], z: [-150.4, -144.0] },
      rearWall: { x: [-12.2, 12.2], y: [52.5, 60.5], z: [-179.0, -175.6] },
      topDeck: { x: [-12.2, 12.2], y: [60.5, 62.2], z: [-179.0, -144.0] },
      centerStem: { x: [-6.0, 6.0], y: [52.5, 60.5], z: [-175.6, -150.4] },
    },
    rearEars: {
      xInner: 7.8,
      xOuter: 12.2,
      outlineZY: [[-179.0, 62.2], [-144.0, 62.2], [-148.0, 77.5], [-174.0, 77.5]],
    },
    // Rear A2 peep flip-aperture centered at exact y = +66.0 mm, z = -163.0 mm (matches front post y = +66.0 mm).
    aperture: {
      z0: -165.0, z1: -161.0,
      axisY: 66.0,
      rOuter: 4.5, rInner: 2.0, sides: 8,
      base: { x: [-7.4, 7.4], y: [61.2, 62.6], z: [-168.0, -158.0] },
      foldedLeaf: { x: [-4.0, 4.0], y: [62.0, 63.4], z: [-160.0, -153.5] },
    },
    // Exposed circular A2 elevation drum wheel clearly visible on both flanks directly under the rear sight ears.
    elevationDrum: { z: -163.0, y0: 53.4, y1: 60.3, r: 12.4, sides: 10, bevel: 0.4 },
    windageKnob: {
      z: -163.0, y: 64.5,
      shaft: { x0: -15.5, x1: -11.5, r: 3.1, sides: 6 },
      drum: { x0: -20.5, x1: -14.8, r: 5.4, sides: 8, bevel: 0 },
    },
  },

  // Forged M16A2 Lower Receiver (z = -196..-11 mm), buffer tower collar, flared STANAG magwell & A2 full mag fence.
  lowerReceiver: {
    // 0.04 mm inset from upperReceiver (±15.5) avoids coplanar z-fighting while overlapping y=[-18.2,-16.8] seamlessly.
    body: { x: [-15.46, 15.46], y: [-48.0, -16.8], z: [-196.0, -94.0], bevel: 0 },
    bufferTower: { z0: -196.0, z1: -174.0, r: 18.4, sides: 10 },
    bufferNeck: { x: [-15.35, 15.35], y: [-24.0, 2.0], z: [-196.0, -174.0] },
    magwell: {
      // Split into upper band (behind upper fence/dust cover), clean lower flank, and angled lower wedge so AO stays crisp.
      upperBand: { x: [-16.8, 16.8], y: [-31.0, -16.5], z: [-96.0, -20.0] },
      lowerMain: { x: [-16.8, 16.8], y: [-75.4, -31.0], z: [-96.0, -20.0] },
      lowerWedge: {
        halfWidth: 16.8,
        outlineZY: [[-96.0, -75.4], [-20.0, -75.4], [-20.0, -76.0], [-96.0, -82.0]],
      },
      frontContour: { x: [-14.2, 14.2], y: [-73.5, -34.0], z: [-21.5, -16.5] },
      pivotBoss: { x: [-16.2, 16.2], y: [-35.5, -16.5], z: [-26.0, -11.0] },
      flaredLipHalfWidth: 18.4,
      flaredLipZY: [[-97.5, -75.5], [-18.5, -69.5], [-18.5, -76.5], [-97.5, -83.5]],
    },
    // A2 full magwell fence on right (-x) side completely framing the oval magazine release button.
    magFence: {
      upper: { x: [-19.2, -15.0], y: [-31.0, -26.8], z: [-102.0, -24.0] },
      lower: { x: [-19.2, -15.0], y: [-46.2, -42.0], z: [-102.0, -74.5] },
      rear: { x: [-19.2, -15.0], y: [-46.2, -26.8], z: [-102.0, -94.0] },
      front: { x: [-19.2, -15.0], y: [-46.2, -26.8], z: [-78.5, -74.5] },
    },
  },

  // External controls & proud pins (exact 161.9 mm / 6.375" pivot-to-takedown spacing).
  controls: {
    magRelease: { x: [-19.8, -15.2], y: [-40.8, -32.2], z: [-91.5, -80.5], bevel: 1.5 },
    boltCatch: {
      lug: { x: [15.0, 18.8], y: [-34.0, -24.0], z: [-89.5, -80.5] },
      upperPad: { x: [16.5, 20.8], y: [-22.5, -11.5], z: [-93.5, -76.5], bevel: 0 },
      waist: { x: [16.5, 20.0], y: [-28.5, -21.5], z: [-88.5, -81.5] },
      lowerPad: { x: [16.5, 20.6], y: [-34.5, -27.5], z: [-91.0, -79.0] },
    },
    safety: {
      drum: { z: -163.0, y: -32.0, x0: -16.8, x1: 18.8, r: 5.4, sides: 8 },
      leverX: [17.5, 21.8],
      leverZY: [[-166.0, -34.8], [-145.5, -33.2], [-145.5, -30.4], [-166.0, -29.2]],
    },
    pins: {
      frontPivot: { z: -20.0, y: -27.5, x0: -18.0, x1: 19.2, r: 3.6, sides: 6 },
      rearTakedown: { z: -181.9, y: -27.5, x0: -18.0, x1: 19.2, r: 3.6, sides: 6 },
      hammer: { z: -114.0, y: -40.0, x0: -16.8, x1: 16.8, r: 2.35, sides: 6 },
      trigger: { z: -146.0, y: -40.0, x0: -16.8, x1: 16.8, r: 2.35, sides: 6 },
    },
  },

  // Flat A2 winter trigger guard & curved trigger blade (front face at z = -139.5 mm -> ~344.5 mm LOP).
  triggerGroup: {
    frontEars: { x: [-10.4, 10.4], y: [-77.5, -62.0], z: [-103.5, -94.5] },
    rearEars: { x: [-10.4, 10.4], y: [-77.5, -47.0], z: [-163.0, -154.0] },
    guardBar: { x: [-7.6, 7.6], y: [-77.2, -72.8], z: [-159.0, -98.0] },
    triggerPath: [
      [-144.0, -47.0],
      [-142.8, -54.5],
      [-141.6, -61.5],
      [-139.5, -68.5],
    ],
    triggerWidth: 6.2,
    triggerThick: 4.2,
    // Nominal trigger finger contact datum for LOP telemetry.
    triggerContactZ: -139.5,
  },

  // 30-Round Curved USGI STANAG 5.56mm Aluminum Magazine (dry-film military grey).
  magazine: {
    width: 22.6,
    depth: 61.5,
    bevel: 1.5,
    // Straight upper tower in magwell (-32 -> -78) transitioning into 4-segment constant-curve sweep (~135 mm exposed).
    curveStartZ: -57.0,
    topY: -32.0,
    exitY: -78.0,
    segLen: 34.0,
    segAnglesDeg: [6, 12, 18, 24],
    // Twin stamped vertical reinforcing ribs pressed along both flanks.
    ribs: [
      { normalOffset: -12.5, thick: 14.5, width: 2.6, xProtrude: 1.3 }, // wide rear rib
      { normalOffset: 13.5, thick: 8.0, width: 2.4, xProtrude: 1.2 },   // narrow forward rib
    ],
    floorplate: { len: 5.5, width: 25.4, depth: 65.5, bevel: 0.9 },
  },

  // Matte black polymer A2 Pistol Grip (~27 deg rake, sculpted ergonomic palm swell/heel + proud A2 front finger nub).
  pistolGrip: {
    width: 30.2,
    depth: 39.0,
    bevel: 4.2,
    path: [
      [-176.0, -47.0, 0.90, 0.85],
      [-182.5, -60.5, 0.94, 0.90],
      [-191.0, -77.5, 1.00, 0.98],
      [-201.5, -97.0, 1.04, 1.05],
      [-211.0, -116.5, 1.03, 1.04],
      [-217.5, -131.5, 1.06, 1.08],
      [-219.8, -136.8, 0.90, 0.92],
    ],
    fingerNub: {
      halfWidth: 11.6,
      bevel: 1.2,
      outlineZY: [
        [-176.0, -74.0],
        [-163.2, -81.8],
        [-164.0, -85.2],
        [-174.5, -91.5],
        [-184.5, -93.0],
      ],
    },
    rearWeb: { x: [-13.4, 13.4], y: [-58.0, -46.5], z: [-195.8, -184.0] },
  },

  // A2 Fixed Polymer Buttstock: zero-drop inline top comb (y = +18.0 mm), swept belly (-24 -> -118 mm),
  // contoured checkered buttplate (z = -486.5..-476 mm -> exact 1006.5 mm OAL), and fixed rear sling swivel loop.
  // Stations ordered in INCREASING z for native outward CCW winding (flipped = 0).
  stock: {
    buttplateCenterZ: -484.25,
    buttplateStations: [
      { z: -482.0, zBotShift: -4.5, yTop: 14.5, yBot: -115.0, topW: 11.2, midW: 17.6, upperW: 16.5, lowerW: 17.2, botW: 13.0, role: 'bevel' },
      { z: -480.0, zBotShift: -4.5, yTop: 18.0, yBot: -118.0, topW: 13.0, midW: 19.6, upperW: 18.4, lowerW: 19.2, botW: 14.8, role: 'body' },
      { z: -475.5, zBotShift: -4.0, yTop: 18.0, yBot: -118.0, topW: 13.0, midW: 19.5, upperW: 18.4, lowerW: 19.2, botW: 14.8, role: 'bevel' },
    ],
    trapdoor: { x: [-9.2, 9.2], y: [-62.0, -14.0], z: [-485.8, -481.2] },
    bodyStations: [
      { z: -476.0, zBotShift: -4.0, yTop: 18.0, yBot: -118.0, topW: 13.0, midW: 19.5, upperW: 18.4, lowerW: 19.2, botW: 14.8, bellyFrac: 0.62 },
      { z: -420.0, zBotShift: -2.5, yTop: 18.0, yBot: -102.0, topW: 12.8, midW: 19.2, upperW: 18.2, lowerW: 18.8, botW: 14.4, bellyFrac: 0.62 },
      { z: -310.0, zBotShift: -1.0, yTop: 18.0, yBot: -66.5,  topW: 12.5, midW: 18.5, upperW: 17.8, lowerW: 18.0, botW: 13.8, bellyFrac: 0.62 },
      { z: -222.0, zBotShift: 0.0,  yTop: 18.0, yBot: -36.5,  topW: 12.6, midW: 17.8, upperW: 17.4, lowerW: 17.2, botW: 13.4, bellyFrac: 0.65 },
      { z: -195.0, zBotShift: 0.0,  yTop: 17.8, yBot: -24.0,  topW: 12.2, midW: 17.4, upperW: 17.2, lowerW: 16.8, botW: 12.8, bellyFrac: 0.68 },
    ],
    rearSwivel: {
      mount: { x: [-6.8, 6.8], y: [-112.5, -101.0], z: [-446.0, -424.0] },
      pin: { z: -435.0, y: -110.5, x0: -7.8, x1: 7.8, r: 1.7, sides: 6 },
      barHalfX: 3.0,
      zRear: [-444.0, -441.0],
      zFront: [-429.0, -426.0],
      yTop: -111.0,
      yBot: -125.5,
      yBottomBar: [-125.5, -122.2],
    },
  },
};

/** Watertight partial annular shell extruded along +z (native outward CCW, flipped = 0). */
function arcShell(gun, { z0, z1, rInner, rOuter, a0Deg, a1Deg, segs = 5, axisX = 0, axisY = 0 }, mat, partName) {
  const a0 = a0Deg * DEG, a1 = a1Deg * DEG;
  const ring = (r, z) => Array.from({ length: segs + 1 }, (_, k) => {
    const a = a0 + (a1 - a0) * (k / segs);
    return [axisX + Math.cos(a) * r, axisY + Math.sin(a) * r, z];
  });
  const o0 = ring(rOuter, z0), o1 = ring(rOuter, z1);
  const i0 = ring(rInner, z0), i1 = ring(rInner, z1);
  const faces = [];
  for (let k = 0; k < segs; k++) {
    faces.push({ points: [o0[k], o0[k + 1], o1[k + 1], o1[k]], role: 'body', mat });
    faces.push({ points: [i0[k + 1], i0[k], i1[k], i1[k + 1]], role: 'cavity', mat });
    faces.push({ points: [o0[k + 1], o0[k], i0[k], i0[k + 1]], role: 'bevel', mat });
    faces.push({ points: [o1[k], o1[k + 1], i1[k + 1], i1[k]], role: 'bevel', mat });
  }
  faces.push({ points: [i0[0], o0[0], o1[0], i1[0]], role: 'bevel', mat });
  faces.push({ points: [o0[segs], i0[segs], i1[segs], o1[segs]], role: 'bevel', mat });
  gun.emitSolid(faces, mat, { partName, refCenter: [axisX, axisY, 0.5 * (z0 + z1)] });
}

/** Watertight tapered loft between two 2D [z, y] convex profiles at x0 < x1 (native outward CCW, flipped = 0). */
function loftX(gun, x0, ring0ZY, x1, ring1ZY, mat, partName) {
  const lo = Math.min(x0, x1), hi = Math.max(x0, x1);
  const r0Raw = x0 <= x1 ? ring0ZY : ring1ZY;
  const r1Raw = x0 <= x1 ? ring1ZY : ring0ZY;
  const area2 = r0Raw.reduce((s, [z, y], i) => {
    const [z2, y2] = r0Raw[(i + 1) % r0Raw.length];
    return s + z * y2 - z2 * y;
  }, 0);
  // Require area2 < 0 in (z, y) so rings are CCW in (y, z) looking from +x.
  const pts0 = area2 <= 0 ? r0Raw : [...r0Raw].reverse();
  const pts1 = area2 <= 0 ? r1Raw : [...r1Raw].reverse();
  const n = pts0.length;
  const R0 = pts0.map(([z, y]) => [lo, y, z]);
  const R1 = pts1.map(([z, y]) => [hi, y, z]);
  const faces = [];
  for (let i = 0; i < n; i++) {
    const next = (i + 1) % n;
    faces.push({ points: [R0[i], R0[next], R1[next], R1[i]], role: i === 1 ? 'bevel' : 'body', mat });
  }
  const c0 = [lo, pts0.reduce((s, p) => s + p[1], 0) / n, pts0.reduce((s, p) => s + p[0], 0) / n];
  const c1 = [hi, pts1.reduce((s, p) => s + p[1], 0) / n, pts1.reduce((s, p) => s + p[0], 0) / n];
  for (let i = 0; i < n; i++) {
    const next = (i + 1) % n;
    faces.push({ points: [c0, R0[next], R0[i]], role: 'body', mat });
    faces.push({ points: [c1, R1[i], R1[next]], role: 'body', mat });
  }
  gun.emitSolid(faces, mat, { partName, refCenter: [0.5 * (lo + hi), 0.5 * (c0[1] + c1[1]), 0.5 * (c0[2] + c1[2])] });
}

/** Exact unit-circle polygon extents (+y and -y boundary distances at x = 0, and max |x|) matching gunsmith.lathe(). */
function polygonExtents(sides, angleOffset) {
  const off = angleOffset ?? (sides % 4 === 0 ? 0.5 : 0);
  const verts = Array.from({ length: sides }, (_, k) => {
    const a = ((k + off) / sides) * 2 * Math.PI;
    return [Math.cos(a), Math.sin(a)];
  });
  let maxX = 0;
  const yCross = [];
  for (let i = 0; i < sides; i++) {
    const [x0, y0] = verts[i];
    const [x1, y1] = verts[(i + 1) % sides];
    if (Math.abs(x0) > maxX) maxX = Math.abs(x0);
    if (Math.abs(x0) < 1e-12) {
      yCross.push(y0);
    } else if ((x0 > 0 && x1 < 0) || (x0 < 0 && x1 > 0)) {
      const t = -x0 / (x1 - x0);
      yCross.push(y0 + t * (y1 - y0));
    }
  }
  return { topY: Math.max(...yCross), botY: -Math.min(...yCross), maxX };
}

/** Exact radius of the tapered A2 handguard at longitudinal coordinate z. */
function handguardRadiusAt(hg, z) {
  const t = Math.min(Math.max((z - hg.zRibStart) / (hg.zRibEnd - hg.zRibStart), 0), 1);
  return hg.rRear + (hg.rFront - hg.rRear) * t;
}

/** Exact longitudinal bounds [zMin, zMax] and midpoint derived directly from spec stock & muzzle stations. */
function rifleZBounds(spec) {
  let zMin = Infinity;
  for (const s of [...spec.stock.buttplateStations, ...spec.stock.bodyStations]) {
    zMin = Math.min(zMin, s.z, s.z + (s.zBotShift ?? 0));
  }
  if (spec.stock.trapdoor?.z) zMin = Math.min(zMin, spec.stock.trapdoor.z[0]);
  let zMax = -Infinity;
  const mzStations = [
    ...(spec.muzzle.rearStations ?? []),
    ...(spec.muzzle.frontRingStations ?? []),
    ...(spec.muzzle.stations ?? []),
  ];
  for (const s of mzStations) zMax = Math.max(zMax, s.z);
  return { zMin, zMax, zMid: 0.5 * (zMin + zMax) };
}

/** Exact underside y coordinate of the A2 buttstock belly at longitudinal coordinate z (for flush bench/cradle pegs). */
function stockBellyYAt(spec, z) {
  const pts = spec.stock.bodyStations.map((s) => [s.z + (s.zBotShift ?? 0), s.yBot]);
  if (z <= pts[0][0]) return pts[0][1];
  for (let i = 0; i + 1 < pts.length; i++) {
    const [z0, y0] = pts[i], [z1, y1] = pts[i + 1];
    if (z >= z0 && z <= z1) return y0 + ((z - z0) / (z1 - z0)) * (y1 - y0);
  }
  return pts.at(-1)[1];
}

/** Maximum half-width (mm) of the sculpted buttstock cross-section interpolated at longitudinal coordinate z. */
function stockHalfWidthAt(spec, z) {
  const stationHalfW = (s) => Math.max(
    s.topW,
    s.upperW ?? (s.midW * 0.94),
    s.lowerW ?? (s.midW * 0.97),
    s.botW * (s.bellyFrac ?? 0.58),
  );
  const pts = spec.stock.bodyStations.map((s) => [s.z + (s.zBotShift ?? 0) * 0.5, stationHalfW(s)]);
  if (z <= pts[0][0]) return pts[0][1];
  for (let i = 0; i + 1 < pts.length; i++) {
    const [z0, w0] = pts[i], [z1, w1] = pts[i + 1];
    if (z >= z0 && z <= z1) return w0 + ((z - z0) / (z1 - z0)) * (w1 - w0);
  }
  return pts.at(-1)[1];
}

/** Exact underside y coordinate of the A2 handguard bottom vent rail at z (respecting hg.axisY, sides & angleOffset). */
function handguardUndersideYAt(spec, z) {
  const hg = spec.handguard;
  const { botY } = polygonExtents(hg.sides, hg.angleOffset);
  return (hg.axisY ?? 0) - (handguardRadiusAt(hg, z) * botY + hg.ventRail.protrude);
}

/** Maximum half-width (mm) of the handguard cross-section at z (respecting sides & angleOffset). */
function handguardHalfWidthAt(spec, z) {
  const hg = spec.handguard;
  const { maxX } = polygonExtents(hg.sides, hg.angleOffset);
  return handguardRadiusAt(hg, z) * maxX;
}

/** Builds any M16A2 blueprint spec into modelling.mjs facets and returns gunsmith telemetry. */
export function buildM16A2({ scale: gunScale = 1.0, spec = M16A2_SPEC, bone = STATIC } = {}) {
  const gun = createGun({ name: spec.name, gripOriginMm: spec.gripOriginMm, scale: gunScale, bone });
  const m = spec.materials;

  const receiver = bluedSteel(m.receiver.hex, m.receiver);
  const parkerized = bluedSteel(m.parkerized.hex, m.parkerized);
  const polymer = mattePolymer(m.polymer.hex, m.polymer);
  const buttplateMat = matteRubber(m.buttplate.hex, m.buttplate);
  const magMat = bluedSteel(m.magazine.hex, m.magazine);
  const steelMat = brushedSteel(m.steel.hex, m.steel);
  const boltMat = brushedSteel(m.boltCarrier.hex, m.boltCarrier);
  const cavity = darkCavity(m.cavity.hex, m.cavity);
  const matByKey = { receiver, parkerized, polymer, buttplate: buttplateMat, magazine: magMat, steel: steelMat, boltCarrier: boltMat, cavity };

  // 1. Barrel (20" Government A2 profile + crush washer).
  gun.part('barrel', () => {
    gun.lathe(spec.barrel.stations, parkerized, {
      axisY: spec.barrel.axisY,
      sides: spec.barrel.sides,
    });
  });

  // 2. A2 Birdcage Flash Suppressor (5 truly open upper compensator slots into hollow bore + closed solid bottom).
  gun.part('muzzle', () => {
    const mz = spec.muzzle;
    const axisY = mz.axisY ?? 0;
    const mapMat = (s) => (s.matKey ? { ...s, mat: matByKey[s.matKey] } : s);
    if (mz.rearStations && mz.frontRingStations) {
      gun.lathe(mz.rearStations.map(mapMat), parkerized, {
        axisY,
        sides: mz.sides,
        hollowBore: { ...mz.hollowBore, boreMat: cavity, faceMat: parkerized },
      });
      gun.lathe(mz.frontRingStations.map(mapMat), parkerized, {
        axisY,
        sides: mz.sides,
        endMat: parkerized,
      });
    } else {
      gun.lathe(mz.stations.map(mapMat), parkerized, {
        axisY,
        sides: mz.sides,
        hollowBore: { ...mz.hollowBore, boreMat: cavity, faceMat: parkerized },
      });
    }
    const r = mz.ribs;
    const zMid = 0.5 * (r.z0 + r.z1);
    for (const deg of r.anglesDeg) {
      gun.boxMm(
        [r.rInner, r.rOuter],
        [axisY - r.thick * 0.5, axisY + r.thick * 0.5],
        [r.z0, r.z1],
        0,
        parkerized,
        { rot: [0, 0, deg], pivot: [0, axisY, zMid] },
      );
    }
    arcShell(gun, { ...mz.closedBottom, axisY }, parkerized, 'muzzle');
  });

  // 3. Tapered Delta Ring, Round Ribbed Polymer Handguard with 3D Vents, & Stamped Steel Front Cap.
  gun.part('handguard', () => {
    const hg = spec.handguard;
    gun.lathe(hg.deltaRing.stations, receiver, {
      axisY: hg.axisY,
      sides: hg.deltaRing.sides,
    });

    // Ribbed A2 handguard body via tapered lathe stations with carved circumferential grooves.
    const stations = [
      { z: hg.zStart, r: hg.rRearLip, role: 'bevel' },
      { z: hg.zRibStart, r: hg.rRear },
    ];
    for (let i = 0; i < hg.grooveCount; i++) {
      const gz = hg.grooveFirstZ + i * hg.groovePitch;
      const rA = handguardRadiusAt(hg, gz - hg.grooveHalfWidth);
      const rM = handguardRadiusAt(hg, gz);
      const rB = handguardRadiusAt(hg, gz + hg.grooveHalfWidth);
      stations.push(
        { z: gz - hg.grooveHalfWidth, r: rA },
        { z: gz, r: rM - hg.grooveDepth, role: 'groove' },
        { z: gz + hg.grooveHalfWidth, r: rB },
      );
    }
    stations.push(
      { z: hg.zRibEnd, r: hg.rFront },
      { z: hg.zEnd, r: hg.rFrontLip, role: 'bevel' },
    );
    gun.lathe(stations, polymer, {
      axisY: hg.axisY,
      sides: hg.sides,
      angleOffset: hg.angleOffset,
    });

    // Top & bottom raised polymer vent rails framing true 3D dark recessed heat-vent slots along the clamshell seam.
    const vr = hg.ventRail;
    const axisY = hg.axisY ?? 0;
    const { topY, botY } = polygonExtents(hg.sides, hg.angleOffset);
    for (const sY of [1, -1]) {
      const extent = sY > 0 ? topY : botY;
      const ySurf = (z) => axisY + sY * (handguardRadiusAt(hg, z) * extent);
      const yOuter0 = ySurf(vr.zStart) + sY * vr.protrude;
      const yOuter1 = ySurf(vr.zEnd) + sY * vr.protrude;
      const yInner0 = ySurf(vr.zStart) - sY * vr.embed;
      const yInner1 = ySurf(vr.zEnd) - sY * vr.embed;
      const railOutline = [[vr.zStart, yInner0], [vr.zEnd, yInner1], [vr.zEnd, yOuter1], [vr.zStart, yOuter0]];
      for (const sX of [-1, 1]) {
        const x0 = sX > 0 ? vr.halfInnerX : -vr.halfOuterX;
        const x1 = sX > 0 ? vr.halfOuterX : -vr.halfInnerX;
        gun.prismX(railOutline, x0, x1, polymer, { bevel: 0 });
      }
      // Dark recessed vent channel floor seated slightly below the polymer rail crest.
      const yCav0 = ySurf(vr.zStart) + sY * vr.protrude * 0.25;
      const yCav1 = ySurf(vr.zEnd) + sY * vr.protrude * 0.25;
      gun.prismX(
        [[vr.zStart + 2, yInner0], [vr.zEnd - 2, yInner1], [vr.zEnd - 2, yCav1], [vr.zStart + 2, yCav0]],
        -vr.halfInnerX - 0.3,
        vr.halfInnerX + 0.3,
        cavity,
        { bevel: 0 },
      );
      // Transverse polymer cross-bars separating the recessed cooling vent slots.
      const span = vr.zEnd - vr.zStart;
      const barCount = vr.slotCount + 1;
      for (let i = 0; i < barCount; i++) {
        const zc = vr.zStart + (span - vr.crossBarLen) * (i / (barCount - 1)) + vr.crossBarLen * 0.5;
        const za = zc - vr.crossBarLen * 0.5;
        const zb = zc + vr.crossBarLen * 0.5;
        const yMin = sY > 0 ? ySurf(zc) - vr.embed * 0.6 : ySurf(zc) - vr.protrude;
        const yMax = sY > 0 ? ySurf(zc) + vr.protrude : ySurf(zc) + vr.embed * 0.6;
        gun.boxMm([-vr.halfInnerX - 0.4, vr.halfInnerX + 0.4], [yMin, yMax], [za, zb], 0, polymer);
      }
    }

    // Stamped steel front handguard cap seating cleanly against the FSB rear ring.
    gun.lathe(hg.frontCap.stations, parkerized, {
      axisY: hg.axisY,
      sides: hg.frontCap.sides,
      angleOffset: hg.angleOffset,
    });
  });

  // 4. Forged A-Frame Front Sight Base, Visible Stainless Gas Tube, Bayonet Lug & Front Sling Swivel.
  gun.part('front_sight', () => {
    const fs = spec.frontSight;
    gun.lathe([{ z: fs.rearCollar.z0, r: fs.rearCollar.r }, { z: fs.rearCollar.z1, r: fs.rearCollar.r }], parkerized, {
      axisY: 0, sides: fs.rearCollar.sides,
    });
    gun.lathe([{ z: fs.frontCollar.z0, r: fs.frontCollar.r }, { z: fs.frontCollar.z1, r: fs.frontCollar.r }], parkerized, {
      axisY: 0, sides: fs.frontCollar.sides,
    });
    gun.boxMm(fs.lowerSpine.x, fs.lowerSpine.y, fs.lowerSpine.z, 0, parkerized);
    gun.boxMm(fs.gasBoss.x, fs.gasBoss.y, fs.gasBoss.z, 0, parkerized);
    gun.lathe([{ z: fs.gasTube.z0, r: fs.gasTube.r }, { z: fs.gasTube.z1, r: fs.gasTube.r }], steelMat, {
      axisY: fs.gasTube.y, sides: fs.gasTube.sides,
    });

    // Open triangular A-frame legs (clean see-through daylight triangle above gas boss).
    gun.sweepStrip(fs.rearLeg.path, fs.rearLeg.width, fs.rearLeg.thick, parkerized, { bevel: 0 });
    gun.sweepStrip(fs.frontLeg.path, fs.frontLeg.width, fs.frontLeg.thick, parkerized, { bevel: 0 });

    // Top sight tower, twin protective front sight ears, detent collar & front sight post (y = +66.0 mm).
    gun.boxMm(fs.tower.x, fs.tower.y, fs.tower.z, fs.tower.bevel ?? 0, parkerized);
    for (const s of [-1, 1]) {
      const x0 = s > 0 ? fs.ears.xInner : -fs.ears.xOuter;
      const x1 = s > 0 ? fs.ears.xOuter : -fs.ears.xInner;
      gun.prismX(fs.ears.outlineZY, x0, x1, parkerized, { bevel: 0 });
    }
    const dc = fs.detentCollar;
    gun.cylinderY(0, dc.z, dc.y0, dc.y1, dc.r, dc.sides, parkerized);
    gun.boxMm(fs.post.x, fs.post.y, fs.post.z, 0, parkerized);

    // Underside T-flanged bayonet lug.
    gun.boxMm(fs.bayonetLug.stem.x, fs.bayonetLug.stem.y, fs.bayonetLug.stem.z, 0, parkerized);
    gun.boxMm(fs.bayonetLug.flange.x, fs.bayonetLug.flange.y, fs.bayonetLug.flange.z, 0, parkerized);

    // Open front sling swivel loop under rear FSB collar.
    const sw = fs.slingSwivel;
    gun.boxMm(sw.mount.x, sw.mount.y, sw.mount.z, 0, parkerized);
    gun.cylinderX(sw.pin.z, sw.pin.y, sw.pin.x0, sw.pin.x1, sw.pin.r, sw.pin.sides, steelMat);
    for (const s of [-1, 1]) {
      const x0 = s > 0 ? sw.loopXInner : -sw.loopXOuter;
      const x1 = s > 0 ? sw.loopXOuter : -sw.loopXInner;
      gun.boxMm([x0, x1], [sw.loopYBot, sw.loopYTop], sw.loopZ, 0, parkerized);
    }
    gun.boxMm([-sw.loopXOuter, sw.loopXOuter], [sw.loopYBot, sw.loopYBot + sw.loopBarH], sw.loopZ, 0, parkerized);
  });

  // 5. Forged M16A2 Upper Receiver, Recessed Ejection Port, Bolt Carrier, Open Dust Cover, Brass Deflector,
  //    Angled Forward Assist w/ Round Plunger & T-Shaped Charging Handle.
  gun.part('upper_receiver', () => {
    const up = spec.upperReceiver;
    gun.milledReceiver({
      stations: up.stations,
      mat: receiver,
      cavityMat: cavity,
      ejectionPort: up.ejectionPort,
      loadingPort: null,
    });

    // Machined bolt carrier recessed inside the 3D ejection port.
    const bc = up.boltCarrier;
    gun.boxMm(bc.body.x, bc.body.y, bc.body.z, bc.body.bevel ?? 0, boltMat);
    gun.boxMm(bc.thumbCut.x, bc.thumbCut.y, bc.thumbCut.z, 0, cavity);
    for (const vp of bc.ventPorts) {
      gun.boxMm(vp.x, vp.y, vp.z, 0, cavity);
    }

    // Hinged ejection port dust cover flipped open downward-outward on -x right side.
    const dc = up.dustCover;
    gun.lathe(
      [{ z: dc.hingeRod.z0, r: dc.hingeRod.r }, { z: dc.hingeRod.z1, r: dc.hingeRod.r }],
      parkerized,
      { axisX: dc.hingeRod.x, axisY: dc.hingeRod.y, sides: dc.hingeRod.sides },
    );
    gun.boxMm(dc.plate.x, dc.plate.y, dc.plate.z, 0, parkerized, { rot: [0, 0, dc.openDeg], pivot: dc.pivot });
    gun.boxMm(dc.latch.x, dc.latch.y, dc.latch.z, 0, parkerized, { rot: [0, 0, dc.openDeg], pivot: dc.pivot });

    // Triangular forged brass / case deflector immediately behind the ejection port.
    const bd = up.brassDeflector;
    loftX(gun, bd.xNose, bd.noseZY, bd.xRoot, bd.rootZY, receiver, 'upper_receiver');

    // Angled M16A2 forward assist housing & round A2 plunger behind the brass deflector.
    const fa = up.forwardAssist;
    gun.boxMm(fa.web.x, fa.web.y, fa.web.z, 0, receiver);
    gun.lathe(fa.housingStations, receiver, {
      axisX: fa.axisX, axisY: fa.axisY, sides: fa.housingSides, rot: fa.rot, pivot: fa.pivot,
    });
    gun.lathe(fa.plungerStations, parkerized, {
      axisX: fa.axisX, axisY: fa.axisY, sides: fa.plungerSides, rot: fa.rot, pivot: fa.pivot,
    });

    // T-shaped charging handle with left-side (+x) spring latch bump.
    const ch = up.chargingHandle;
    gun.boxMm(ch.stem.x, ch.stem.y, ch.stem.z, 0, parkerized);
    gun.boxMm(ch.center.x, ch.center.y, ch.center.z, 0, parkerized);
    for (const s of [-1, 1]) {
      const x0 = s > 0 ? ch.wings.xInner : -ch.wings.xOuter;
      const x1 = s > 0 ? ch.wings.xOuter : -ch.wings.xInner;
      gun.boxMm([x0, x1], ch.wings.y, ch.wings.z, 0, parkerized);
    }
    gun.boxMm(ch.latchLeft.x, ch.latchLeft.y, ch.latchLeft.z, 0, parkerized);
  });

  // 6. Fixed A2 Carry Handle (True See-Through Tunnel, Top Sighting Groove, A2 Rear Sight Assembly).
  gun.part('carry_handle', () => {
    const ch = spec.carryHandle;
    gun.prismX(ch.frontRiser.outlineZY, -ch.frontRiser.halfWidth, ch.frontRiser.halfWidth, receiver, { bevel: 0 });
    gun.prismX(ch.bridgeCore.outlineZY, -ch.bridgeCore.halfWidth, ch.bridgeCore.halfWidth, receiver, { bevel: 0 });
    for (const s of [-1, 1]) {
      const x0 = s > 0 ? ch.topGrooveRails.xInner : -ch.topGrooveRails.xOuter;
      const x1 = s > 0 ? ch.topGrooveRails.xOuter : -ch.topGrooveRails.xInner;
      gun.prismX(ch.topGrooveRails.outlineZY, x0, x1, receiver, { bevel: 0 });
    }
    gun.prismX(ch.rearTower.outlineZY, -ch.rearTower.halfWidth, ch.rearTower.halfWidth, receiver, { bevel: 0 });
    const sh = ch.sightHousing;
    if (sh.frontWall) {
      gun.boxMm(sh.frontWall.x, sh.frontWall.y, sh.frontWall.z, 0, receiver);
      gun.boxMm(sh.rearWall.x, sh.rearWall.y, sh.rearWall.z, 0, receiver);
      gun.boxMm(sh.topDeck.x, sh.topDeck.y, sh.topDeck.z, 0, receiver);
      gun.boxMm(sh.centerStem.x, sh.centerStem.y, sh.centerStem.z, 0, receiver);
    } else {
      gun.boxMm(sh.x, sh.y, sh.z, 0, receiver);
    }
    for (const s of [-1, 1]) {
      const x0 = s > 0 ? ch.rearEars.xInner : -ch.rearEars.xOuter;
      const x1 = s > 0 ? ch.rearEars.xOuter : -ch.rearEars.xInner;
      gun.prismX(ch.rearEars.outlineZY, x0, x1, receiver, { bevel: 0 });
    }

    // A2 flip-aperture peep sight aligned at exact y = +66.0 mm.
    const ap = ch.aperture;
    gun.lathe([
      { z: ap.z0, r: ap.rOuter, rInner: ap.rInner },
      { z: ap.z1, r: ap.rOuter, rInner: ap.rInner },
    ], parkerized, { axisY: ap.axisY, sides: ap.sides });
    gun.boxMm(ap.base.x, ap.base.y, ap.base.z, 0, parkerized);
    gun.boxMm(ap.foldedLeaf.x, ap.foldedLeaf.y, ap.foldedLeaf.z, 0, parkerized);

    // Recessed horizontal elevation drum wheel & knurled right-side (-x) windage knob.
    const ed = ch.elevationDrum;
    gun.cylinderY(0, ed.z, ed.y0, ed.y1, ed.r, ed.sides, parkerized, { bevel: ed.bevel ?? 0 });
    const wk = ch.windageKnob;
    gun.cylinderX(wk.z, wk.y, wk.shaft.x0, wk.shaft.x1, wk.shaft.r, wk.shaft.sides, parkerized);
    gun.cylinderX(wk.z, wk.y, wk.drum.x0, wk.drum.x1, wk.drum.r, wk.drum.sides, parkerized, { bevel: wk.drum.bevel ?? 0 });
  });

  // 7. Forged M16A2 Lower Receiver, Buffer Tower Collar, Flared STANAG Magwell & A2 Full Fence.
  gun.part('lower_receiver', () => {
    const lr = spec.lowerReceiver;
    gun.boxMm(lr.body.x, lr.body.y, lr.body.z, lr.body.bevel ?? 0, receiver);
    gun.lathe([{ z: lr.bufferTower.z0, r: lr.bufferTower.r }, { z: lr.bufferTower.z1, r: lr.bufferTower.r }], receiver, {
      axisY: 0, sides: lr.bufferTower.sides,
    });
    gun.boxMm(lr.bufferNeck.x, lr.bufferNeck.y, lr.bufferNeck.z, 0, receiver);

    const mw = lr.magwell;
    gun.boxMm(mw.upperBand.x, mw.upperBand.y, mw.upperBand.z, 0, receiver);
    gun.boxMm(mw.lowerMain.x, mw.lowerMain.y, mw.lowerMain.z, 0, receiver);
    gun.prismX(mw.lowerWedge.outlineZY, -mw.lowerWedge.halfWidth, mw.lowerWedge.halfWidth, receiver, { bevel: 0 });
    gun.boxMm(mw.frontContour.x, mw.frontContour.y, mw.frontContour.z, 0, receiver);
    gun.boxMm(mw.pivotBoss.x, mw.pivotBoss.y, mw.pivotBoss.z, 0, receiver);
    gun.prismX(mw.flaredLipZY, -mw.flaredLipHalfWidth, mw.flaredLipHalfWidth, receiver, { bevel: 0 });

    const mf = lr.magFence;
    gun.boxMm(mf.upper.x, mf.upper.y, mf.upper.z, 0, receiver);
    gun.boxMm(mf.lower.x, mf.lower.y, mf.lower.z, 0, receiver);
    gun.boxMm(mf.rear.x, mf.rear.y, mf.rear.z, 0, receiver);
    gun.boxMm(mf.front.x, mf.front.y, mf.front.z, 0, receiver);
  });

  // 8. Controls & Receiver Pins (Mag Release, Left Bolt Catch Paddle, Thumb Safety, Pivot/Takedown/FCG Pins).
  gun.part('controls', () => {
    const ct = spec.controls;
    gun.boxMm(ct.magRelease.x, ct.magRelease.y, ct.magRelease.z, ct.magRelease.bevel ?? 0, parkerized);

    const bc = ct.boltCatch;
    gun.boxMm(bc.lug.x, bc.lug.y, bc.lug.z, 0, receiver);
    gun.boxMm(bc.upperPad.x, bc.upperPad.y, bc.upperPad.z, bc.upperPad.bevel ?? 0, parkerized);
    gun.boxMm(bc.waist.x, bc.waist.y, bc.waist.z, 0, parkerized);
    gun.boxMm(bc.lowerPad.x, bc.lowerPad.y, bc.lowerPad.z, 0, parkerized);

    const sf = ct.safety;
    gun.cylinderX(sf.drum.z, sf.drum.y, sf.drum.x0, sf.drum.x1, sf.drum.r, sf.drum.sides, parkerized);
    gun.prismX(sf.leverZY, sf.leverX[0], sf.leverX[1], parkerized, { bevel: 0 });

    for (const p of Object.values(ct.pins)) {
      gun.cylinderX(p.z, p.y, p.x0, p.x1, p.r, p.sides, steelMat);
    }
  });

  // 9. Flat A2 Winter Trigger Guard & Curved Trigger Blade.
  gun.part('trigger_group', () => {
    const tg = spec.triggerGroup;
    gun.boxMm(tg.frontEars.x, tg.frontEars.y, tg.frontEars.z, 0, receiver);
    gun.boxMm(tg.rearEars.x, tg.rearEars.y, tg.rearEars.z, 0, receiver);
    gun.boxMm(tg.guardBar.x, tg.guardBar.y, tg.guardBar.z, 0, receiver);
    gun.sweepStrip(tg.triggerPath, tg.triggerWidth, tg.triggerThick, parkerized, { bevel: 0 });
  });

  // 10. 30-Round Curved USGI STANAG 5.56mm Magazine (Dry-Film Grey Aluminum + Stamped Ribs + Floorplate).
  gun.part('magazine', () => {
    const mg = spec.magazine;
    const spine = [[mg.curveStartZ, mg.topY], [mg.curveStartZ, mg.exitY]];
    for (const deg of mg.segAnglesDeg) {
      const [zPrev, yPrev] = spine.at(-1);
      const a = deg * DEG;
      spine.push([zPrev + Math.sin(a) * mg.segLen, yPrev - Math.cos(a) * mg.segLen]);
    }
    gun.sweepStrip(spine, mg.width, mg.depth, magMat, { bevel: mg.bevel });

    // Stamped vertical reinforcing ribs following the exposed curve on both flanks.
    const exposed = spine.slice(1);
    const segAngles = [0, ...mg.segAnglesDeg];
    for (const rib of mg.ribs) {
      const ribPath = exposed.map(([z, y], idx) => {
        const a = segAngles[idx] * DEG;
        // Normal pointing forward (+z) perpendicular to downward-forward magazine curve.
        return [z + Math.cos(a) * rib.normalOffset, y + Math.sin(a) * rib.normalOffset];
      });
      for (const s of [-1, 1]) {
        const xOff = s * (mg.width * 0.5 + rib.xProtrude - rib.width * 0.5);
        gun.sweepStrip(ribPath, rib.width, rib.thick, magMat, { bevel: 0, xOffset: xOff });
      }
    }

    // Lipped angled aluminum floorplate at the base of the 30-round curve.
    const [zEnd, yEnd] = spine.at(-1);
    const aEnd = mg.segAnglesDeg.at(-1) * DEG;
    const fp = mg.floorplate;
    const fpPath = [
      [zEnd - Math.sin(aEnd) * 1.0, yEnd + Math.cos(aEnd) * 1.0],
      [zEnd + Math.sin(aEnd) * fp.len, yEnd - Math.cos(aEnd) * fp.len],
    ];
    gun.sweepStrip(fpPath, fp.width, fp.depth, magMat, { bevel: fp.bevel });
  });

  // 11. Matte Polymer A2 Pistol Grip (27 deg rake, ergonomic bevels, A2 finger bump & rear web).
  gun.part('pistol_grip', () => {
    const pg = spec.pistolGrip;
    gun.sweepStrip(pg.path, pg.width, pg.depth, polymer, { bevel: pg.bevel });
    gun.prismX(pg.fingerNub.outlineZY, -pg.fingerNub.halfWidth, pg.fingerNub.halfWidth, polymer, {
      bevel: pg.fingerNub.bevel ?? 0,
    });
    gun.boxMm(pg.rearWeb.x, pg.rearWeb.y, pg.rearWeb.z, 0, polymer);
  });

  // 12. A2 Fixed Polymer Buttstock (Zero-Drop Inline Comb, Contoured Buttplate & Fixed Rear Sling Swivel Loop).
  gun.part('buttstock', () => {
    const st = spec.stock;
    gun.sculptedStock(st.bodyStations, polymer);
    gun.sculptedStock(st.buttplateStations, buttplateMat);
    gun.boxMm(st.trapdoor.x, st.trapdoor.y, st.trapdoor.z, 0, buttplateMat);

    const rs = st.rearSwivel;
    gun.boxMm(rs.mount.x, rs.mount.y, rs.mount.z, 0, parkerized);
    gun.cylinderX(rs.pin.z, rs.pin.y, rs.pin.x0, rs.pin.x1, rs.pin.r, rs.pin.sides, steelMat);
    gun.boxMm([-rs.barHalfX, rs.barHalfX], [rs.yBot, rs.yTop], rs.zRear, 0, parkerized);
    gun.boxMm([-rs.barHalfX, rs.barHalfX], [rs.yBot, rs.yTop], rs.zFront, 0, parkerized);
    gun.boxMm([-rs.barHalfX, rs.barHalfX], rs.yBottomBar, [rs.zRear[0], rs.zFront[1]], 0, parkerized);
  });

  return gun;
}

/** Creates an arms.mjs-compatible hold for any M16A2 spec without mutating ARMS permanently. */
export function holdM16A2(opts, gunScale = 1.0, spec = M16A2_SPEC) {
  const build = () => buildM16A2({ scale: gunScale, spec });
  const hadPrev = Object.prototype.hasOwnProperty.call(ARMS, '_m16a2');
  const prev = ARMS._m16a2;
  ARMS._m16a2 = {
    build,
    second: scale(spec.leftHandLocalM, gunScale),
    lean: spec.gripLeanDeg,
  };
  let grip, rows;
  try {
    grip = rightHand('_m16a2', opts.fist);
    ({ rows } = held('_m16a2', opts));
  } finally {
    if (hadPrev) ARMS._m16a2 = prev;
    else delete ARMS._m16a2;
  }
  return { rows, hold: () => carry(build, on1('hand_r'), grip.by, grip.turn) };
}

/** Tuned survivor stances holding the M16A2 (Soldier aimed & Farm Hand low-ready with trigger discipline). */
export function m16a2Holds({ spec = M16A2_SPEC, handStyle = 'refined', gunScale = 1.0 } = {}) {
  const refined = handStyle === 'refined';
  const bladed = { spine_01: [2, -14, 0], spine_02: [4, -14, 0], spine_03: [4, -12, 0], neck_01: [6, 14, 0], Head: [4, 22, -10] };
  return {
    'm16a2, aimed': holdM16A2({
      clip: 'Idle_Loop',
      bends: bladed,
      at: [-0.118, 1.418, 0.264],
      aim: [0, 0, 0],
      elbow: [-0.88, -0.95, -0.20],
      ...(refined && { fist: [0.084, 0.044, 0], curl: [80, 84], index: [44, 52, -28], thumb: 10 }),
      left: {
        fingers: [-0.52, 0.24, 0.82],
        thumb: [0.78, 0.18, 0.60],
        shift: [0, 0, -0.006],
        off: refined ? 0.050 : 0.068,
        far: refined ? 0.088 : 0.092,
        curl: refined ? [78, 72] : [70, 60],
        index: refined ? [78, 72] : [70, 60],
        elbow: [0.35, -1, 0],
      },
    }, gunScale, spec),
    'm16a2, low': holdM16A2({
      clip: 'Idle_Loop',
      bends: { spine_01: [2, -8, 0], spine_02: [3, -8, 0], neck_01: [0, 8, 0], Head: [0, 10, 0] },
      at: [-0.172, 1.118, 0.234],
      aim: [16, 58, 0],
      elbow: [-1, -0.25, -0.78],
      ...(refined && { fist: [0.084, 0.040, 0], curl: [80, 84], index: [3, 3, -32], thumb: 10 }),
      left: {
        fingers: [-0.52, 0.24, 0.82],
        thumb: [0.78, 0.18, 0.60],
        shift: [0, 0, 0.008],
        off: refined ? 0.036 : 0.068,
        far: refined ? 0.084 : 0.092,
        curl: refined ? [82, 74] : [70, 60],
        index: refined ? [82, 74] : [70, 60],
        elbow: [0.8, -1, 0],
      },
    }, gunScale, spec),
  };
}

/** Computes exact flush underside peg coordinates in gun-local metres for M16A2 display bench & stand. */
function m16a2PegCoords(spec, gunScale = 1.0, zRear = -355, zFront = 185) {
  const [, gy0, gz0] = spec.gripOriginMm;
  const yRear = stockBellyYAt(spec, zRear);
  const yFront = handguardUndersideYAt(spec, zFront);
  return [
    [(zRear - gz0) * 0.001 * gunScale, (yRear - gy0) * 0.001 * gunScale],
    [(zFront - gz0) * 0.001 * gunScale, (yFront - gy0) * 0.001 * gunScale],
  ];
}

/** 3-row timber gunsmith display wall (parameterized by spec & gunScale):
    Row 1 (Top) M16A2 Right (-x), Row 2 (Mid) M16A2 Left (+x), Row 3 (Bot) Old arms.mjs Service Rifle normalized to 1.0x. */
export function m16a2Bench({ spec = M16A2_SPEC, gunScale = 1.0 } = {}) {
  seed('m16a2-bench');
  const plank = stuff(0x909082, { shift: 0.08, dirt: 0x7c7666, soiled: (at) => (at[1] < 0.72 ? 0.65 : 0) });
  const post = stuff(0x5a4938, { shift: 0.12 });
  const benchTop = stuff(0x7c684d, { shift: 0.10 });
  const peg = stuff(0x36302a, { shift: 0.08 });

  // Timber backboard (7 horizontal planks, 1.88 m wide, y = 0.58..2.26 m) + gunsmith bench top.
  const rows = 7, low = 0.58, high = 0.24;
  for (let i = 0; i < rows; i++) {
    const y = low + (i + 0.5) * high;
    hull(moved(block([0, 0, 0], [0.94, high / 2 - 0.004, 0.018]), [0, y, -0.022], [0, 0, 0.22 * (i % 2 ? 1 : -1)]), STATIC, plank);
  }
  for (const x of [-0.78, 0, 0.78]) hull(block([x, 1.13, -0.075], [0.046, 1.13, 0.038]), STATIC, post);
  hull(block([0, 0.56, 0.18], [0.98, 0.032, 0.24]), STATIC, benchTop);
  for (const x of [-0.80, 0.80]) for (const z of [0.02, 0.34]) hull(block([x, 0.27, z], [0.04, 0.28, 0.04]), STATIC, post);

  const m16Pegs = m16a2PegCoords(spec, gunScale, -355, 185);
  const { zMid } = rifleZBounds(spec);
  const cx = (zMid - spec.gripOriginMm[2]) * 0.001 * gunScale;
  // Old service rifle normalized to 1.0x (arms.mjs ARMS scales firearms by 1.15x).
  const oldPegs = [[-0.075, 0.0268], [0.300, 0.0245]];

  const hang = (build, gx, gy, dir, localPegs) => {
    carry(build, STATIC, [gx, gy, 0.056], [0, dir * 90, 0]);
    for (const [lz, ly] of localPegs) {
      hull(block([gx + dir * lz, gy + ly - 0.009, 0.038], [0.009, 0.009, 0.052]), STATIC, peg);
    }
  };

  // Row 1 (Top): M16A2 Right (-x) side facing viewer (+z)
  hang(() => buildM16A2({ scale: gunScale, spec }), -cx, 1.88, 1, m16Pegs);
  // Row 2 (Middle): M16A2 Left (+x) side facing viewer (+z)
  hang(() => buildM16A2({ scale: gunScale, spec }), cx, 1.40, -1, m16Pegs);
  // Row 3 (Bottom): Old arms.mjs service rifle normalized to 1.0x, right side facing viewer (+z)
  seed('service rifle');
  hang(() => carry(ARMS['service rifle'].build, STATIC, [0, 0, 0], [0, 0, 0], 1 / 1.15), -0.183, 0.90, 1, oldPegs);

  return finish({ height: -0.01, reach: 0.16 });
}

/** Minimal unobstructed 360-deg wooden gunsmith cradle holding any M16A2 spec at bore height `boreY`. */
export function m16a2DisplayStand({ spec = M16A2_SPEC, gunScale = 1.0, boreY = 1.30 } = {}) {
  seed('m16a2-display-stand');
  const timber = stuff(0x6c563f, { shift: 0.10 });
  const darkWood = stuff(0x4a3b2c, { shift: 0.08 });

  const [, gy0, gz0] = spec.gripOriginMm;
  const { zMid } = rifleZBounds(spec);
  // Place barrel bore centerline (y_gun = 0) at exact y = boreY, centered horizontally at x = 0.
  const gx = -((zMid - gz0) * 0.001 * gunScale);
  const gy = boreY + gy0 * 0.001 * gunScale;

  carry(() => buildM16A2({ scale: gunScale, spec }), STATIC, [gx, gy, 0], [0, 90, 0]);

  const zRear = -355, zFront = 225;
  const xRear = gx + (zRear - gz0) * 0.001 * gunScale;
  const xFront = gx + (zFront - gz0) * 0.001 * gunScale;
  const yRear = boreY + stockBellyYAt(spec, zRear) * 0.001 * gunScale;
  const yFront = boreY + handguardUndersideYAt(spec, zFront) * 0.001 * gunScale;
  const rearCheekHalfZ = (stockHalfWidthAt(spec, zRear) + 2.5) * 0.001 * gunScale;
  const frontCheekHalfZ = (handguardHalfWidthAt(spec, zFront) + 2.5) * 0.001 * gunScale;

  // Compact workshop floor base: longitudinal rail + two cross-feet (no backboard anywhere!).
  const baseMid = 0.5 * (xRear + xFront);
  const baseHalf = 0.5 * (xFront - xRear) + 0.09;
  hull(block([baseMid, 0.022, 0], [baseHalf, 0.022, 0.032]), STATIC, darkWood);
  for (const fx of [xRear, xFront]) {
    hull(block([fx, 0.020, 0], [0.032, 0.020, 0.18]), STATIC, darkWood);
  }

  // Slender vertical cradle posts rising flush to the stock belly & handguard underside with spec-derived side cheeks.
  for (const [px, py, cheekHalfZ] of [[xRear, yRear, rearCheekHalfZ], [xFront, yFront, frontCheekHalfZ]]) {
    const postH = py - 0.040;
    hull(block([px, 0.040 + postH * 0.5, 0], [0.014, postH * 0.5, 0.014]), STATIC, timber);
    hull(block([px, py - 0.008, 0], [0.018, 0.008, cheekHalfZ]), STATIC, darkWood);
    for (const s of [-1, 1]) {
      hull(block([px, py + 0.012, s * (cheekHalfZ + 0.006)], [0.016, 0.022, 0.006]), STATIC, darkWood);
    }
  }

  return finish({ height: -0.01, reach: 0.14, dark: 0.48 });
}

/** Clips a 3D polygon against a half-space fn(p) >= 0 (Sutherland-Hodgman) to measure exact triangle height inside a sight corridor. */
function clipPolyHalfSpace(poly, fn) {
  if (poly.length === 0) return [];
  const out = [];
  for (let i = 0; i < poly.length; i++) {
    const a = poly[i], b = poly[(i + 1) % poly.length];
    const da = fn(a), db = fn(b);
    if (da >= 0) out.push(a);
    if ((da >= 0) !== (db >= 0)) {
      const t = da / (da - db);
      out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]), a[2] + t * (b[2] - a[2])]);
    }
  }
  return out;
}

/** Scans the finished mesh for optical sightline ray hits & sight-corridor obstructions between rear peep and front post. */
export function auditM16A2Sightline(spec, mesh, gunScale = 1.0) {
  const [gx0, gy0, gz0] = spec.gripOriginMm;
  const invScale = 1000 / gunScale;
  const rearApY = spec.carryHandle.aperture.axisY;
  const rearApZ = 0.5 * (spec.carryHandle.aperture.z0 + spec.carryHandle.aperture.z1);
  const frontPostZ = 0.5 * (spec.frontSight.post.z[0] + spec.frontSight.post.z[1]);
  const zStart = Math.max(rearApZ + 2.0, spec.carryHandle.aperture.z1 + 0.1);
  const zEnd = Math.min(frontPostZ - 1.5, spec.frontSight.post.z[0] - 0.1);
  const corridorHalfX = 1.5;
  const minClearY = rearApY - 2.0;

  let rayHits = 0;
  let corridorHits = 0;
  let channelMaxY = -Infinity;
  const toMm = (idx) => {
    const o = idx * 14;
    return [vertices[o] * invScale + gx0, vertices[o + 1] * invScale + gy0, vertices[o + 2] * invScale + gz0];
  };

  for (let i = mesh.first; i < mesh.first + mesh.count; i += 3) {
    const a = toMm(i), b = toMm(i + 1), c = toMm(i + 2);
    const minZ = Math.min(a[2], b[2], c[2]), maxZ = Math.max(a[2], b[2], c[2]);
    if (maxZ < zStart || minZ > zEnd) continue;
    const minX = Math.min(a[0], b[0], c[0]), maxX = Math.max(a[0], b[0], c[0]);
    if (maxX < -corridorHalfX || minX > corridorHalfX) continue;

    // 1. Exact Moller-Trumbore ray-triangle test along optical ray (0, rearApY, zStart) -> +z to zEnd.
    const e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    const e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    // D = [0, 0, 1] => h = D x e2 = [-e2y, e2x, 0]
    const hx = -e2[1], hy = e2[0];
    const det = e1[0] * hx + e1[1] * hy;
    if (Math.abs(det) > 1e-8) {
      const sx = -a[0], sy = rearApY - a[1], sz = zStart - a[2];
      const u = (sx * hx + sy * hy) / det;
      if (u >= -1e-6 && u <= 1 + 1e-6) {
        const qx = sy * e1[2] - sz * e1[1];
        const qy = sz * e1[0] - sx * e1[2];
        const qz = sx * e1[1] - sy * e1[0];
        const v = qz / det;
        if (v >= -1e-6 && u + v <= 1 + 1e-6) {
          const t = (e2[0] * qx + e2[1] * qy + e2[2] * qz) / det;
          if (t >= 0 && t <= (zEnd - zStart)) rayHits++;
        }
      }
    }

    // 2. Exact corridor intersection in (|x| <= 1.5 mm, zStart <= z <= zEnd).
    let poly = [a, b, c];
    poly = clipPolyHalfSpace(poly, (p) => p[0] + corridorHalfX);
    poly = clipPolyHalfSpace(poly, (p) => corridorHalfX - p[0]);
    poly = clipPolyHalfSpace(poly, (p) => p[2] - zStart);
    poly = clipPolyHalfSpace(poly, (p) => zEnd - p[2]);
    if (poly.length > 0) {
      let triMaxY = -Infinity;
      for (const p of poly) if (p[1] > triMaxY) triMaxY = p[1];
      if (triMaxY > channelMaxY) channelMaxY = triMaxY;
      if (triMaxY >= minClearY) corridorHits++;
    }
  }

  return {
    rayHits,
    corridorHits,
    channelMaxY,
    clearanceMm: rearApY - channelMaxY,
    zStart,
    zEnd,
  };
}

function logM16A2Telemetry(tag, spec, gun, mesh, gunScale = 1.0) {
  const st = gun.stats();
  if (st.overall.defectSolids.length > 0) {
    console.warn(`WARNING (${tag}): invalid solids:`, JSON.stringify(st.overall.defectSolids));
  }
  const frontPostY = spec.frontSight.post.y[1];
  const rearApY = spec.carryHandle.aperture.axisY;
  const frontPostZ = 0.5 * (spec.frontSight.post.z[0] + spec.frontSight.post.z[1]);
  const rearApZ = 0.5 * (spec.carryHandle.aperture.z0 + spec.carryHandle.aperture.z1);
  const sightRadius = frontPostZ - rearApZ;
  const pinSpacing = spec.controls.pins.frontPivot.z - spec.controls.pins.rearTakedown.z;
  const lop = spec.triggerGroup.triggerContactZ - spec.stock.buttplateCenterZ;
  const sc = auditM16A2Sightline(spec, mesh, gunScale);

  console.log(
    `${tag} blueprint (mm): OAL=${st.overall.length.toFixed(1)} ` +
    `x=[${st.overall.x.map((v) => v.toFixed(1)).join('..')}] ` +
    `y=[${st.overall.y.map((v) => v.toFixed(1)).join('..')}] ` +
    `z=[${st.overall.z.map((v) => v.toFixed(1)).join('..')}] ` +
    `solids=${st.overall.solids} flipped=${st.overall.flippedSolids} ` +
    `boundary=${st.overall.boundaryEdges} nonManifold=${st.overall.nonManifoldEdges} zeroVol=${st.overall.zeroVolumeSolids} ` +
    `rawTris=${st.overall.triangles} finalTris=${mesh.count / 3}`,
  );
  console.log(
    `${tag} checks (mm): sightHeight(front=${frontPostY.toFixed(1)}, rear=${rearApY.toFixed(1)}, delta=${Math.abs(frontPostY - rearApY).toFixed(2)}) ` +
    `sightRadius=${sightRadius.toFixed(1)} pinSpacing=${pinSpacing.toFixed(1)} LOP=${lop.toFixed(1)} ` +
    `sightClearance(rayHits=${sc.rayHits}, corridorHits=${sc.corridorHits}, channelMaxY=${sc.channelMaxY.toFixed(1)}, clearanceMm=${sc.clearanceMm.toFixed(2)})`,
  );
  if (sc.rayHits > 0 || sc.corridorHits > 0) {
    throw new Error(
      `${tag}: sightline obstructed between z=${sc.zStart.toFixed(1)}..${sc.zEnd.toFixed(1)} mm ` +
      `(rayHits=${sc.rayHits}, corridorHits=${sc.corridorHits}, channelMaxY=${sc.channelMaxY.toFixed(1)} mm)`,
    );
  }
  for (const [pName, p] of Object.entries(st.parts)) {
    console.log(
      `  part ${pName.padEnd(16)} tris=${String(p.triangles).padStart(4)} ` +
      `x=[${p.x[0].toFixed(1)},${p.x[1].toFixed(1)}] ` +
      `y=[${p.y[0].toFixed(1)},${p.y[1].toFixed(1)}] ` +
      `z=[${p.z[0].toFixed(1)},${p.z[1].toFixed(1)}]`,
    );
  }
}

/** Stage `m16a2` for `figures.mjs --stage m16a2`: standalone 1:1 M16A2, old service rifle, held stances, stand & bench. */
export function m16a2() {
  stance(pose('Idle_Loop', 0));
  const models = {}, show = [];

  // Index 0: Standalone 1:1 USGI Colt M16A2
  const gun = buildM16A2({ scale: 1.0, spec: M16A2_SPEC });
  const m16Mesh = finish({ height: -0.01, reach: 0.10, dark: 0.48, floor: false });
  models.m16a2 = m16Mesh;
  show.push([m16Mesh, 0, 0, 0, 90, 1.0]);
  logM16A2Telemetry('m16a2', M16A2_SPEC, gun, m16Mesh);

  // Index 1: Old arms.mjs service rifle normalized to 1.0x life scale
  seed('service rifle');
  carry(ARMS['service rifle'].build, STATIC, [0, 0, 0], [0, 0, 0], 1 / 1.15);
  const oldMesh = finish({ height: -0.01, reach: 0.10, floor: false });
  models['old service rifle'] = oldMesh;
  show.push([oldMesh, 0, 1.5, 0, 90, 1.0]);

  // Index 2 & 3: Survivors holding 1.0x M16A2 (refined hands)
  const h = m16a2Holds({ spec: M16A2_SPEC, handStyle: 'refined', gunScale: 1.0 });
  const aimMesh = soldier([h['m16a2, aimed'].rows], { torch: false, hold: h['m16a2, aimed'].hold, handStyle: 'refined' });
  models['m16a2 aimed'] = aimMesh;
  show.push([aimMesh, stance(h['m16a2, aimed'].rows), 3.4, 0, 0, 0]);

  const lowMesh = farmHand([h['m16a2, low'].rows], { torch: false, hold: h['m16a2, low'].hold, handStyle: 'refined' });
  models['m16a2 low'] = lowMesh;
  show.push([lowMesh, stance(h['m16a2, low'].rows), 5.2, 0, 0, 0]);

  // Index 4: Unobstructed 360-deg display stand
  const standMesh = m16a2DisplayStand();
  models['m16a2 stand'] = standMesh;
  show.push([standMesh, 0, 7.2, 0, 0, 0]);

  // Index 5: 3-row Gunsmith Display Wall & Bench
  const benchMesh = m16a2Bench();
  models['m16a2 bench'] = benchMesh;
  show.push([benchMesh, 0, 9.6, 0, 0, 0]);

  return { models, show };
}
