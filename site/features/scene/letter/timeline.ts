/** The part of the scroll during which the letters leave the heap; the recorded physics covers it. */
export const PULL = { from: 0.4, to: 0.64 };

export const clamp = (value: number) => Math.min(1, Math.max(0, value));

/** Eased way from 0 to 1 while `value` goes from `from` to `to`. */
export function smooth(from: number, to: number, value: number): number {
  const t = clamp((value - from) / (to - from));
  return t * t * t * (t * (t * 6 - 15) + 10);
}

export const mix = (a: number, b: number, t: number) => a + (b - a) * t;
