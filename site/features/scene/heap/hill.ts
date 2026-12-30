/** The hill below the letters. It is never seen; it saves some thousand letters. */
export function hill(x: number, z: number): number {
  return 2.5 * Math.exp(-(((x - 0.6) / 4.2) ** 2) - ((z + 0.9) / 2.9) ** 2);
}

/** The part of the ground that carries stored light, in units and texels. */
export const FLOOR = { x: -16, z: -10, w: 32, d: 20, texels: 160 };
