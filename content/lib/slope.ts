// The steepest ground a body walks up, as `worldgen.json` holds it: the squared tangent of the slope in 65536ths,
// rounded up, so that a whole number says it and neither end takes a tangent (D-276Z5EFVMZJ73CIW).
export function walkSlope(degrees: number): number {
  if (!(degrees > 0 && degrees < 90)) throw new Error(`walkSlope: ${degrees} degrees is not between 0 and 90`);
  const tangent = Math.tan((degrees * Math.PI) / 180);
  return Math.ceil(tangent * tangent * 65536);
}
