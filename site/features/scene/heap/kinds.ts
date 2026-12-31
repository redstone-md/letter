/** Sizes of the paper in the heap and its cells in the print: envelope, long envelope, written sheet, square envelope. */
export const KINDS = [
  { w: 1.7, h: 1.2, fronts: [0, 1, 2, 3, 4], back: 11, sheet: false },
  { w: 2.1, h: 1.1, fronts: [5, 6, 7, 2], back: 12, sheet: false },
  { w: 1.95, h: 1.42, fronts: [8, 9, 10], back: 13, sheet: true },
  { w: 1.35, h: 1.3, fronts: [0, 3, 5], back: 11, sheet: false },
] as const;

export type Kind = (typeof KINDS)[number];

/** Thickness that the physics gives to a letter. The drawn paper is thinner, so that two never share a place. */
export const THICK = 0.035;

/** Stored light: texels for one side of one letter, and sides in one row of the picture. */
export const LIGHT_CELL = { w: 14, h: 10, columns: 72 };

/** Stored bend: heights for one letter, letters in one row of the picture, and the height that 127 stands for. */
export const BEND_CELL = { w: 7, h: 5, columns: 36, most: 0.32 };
