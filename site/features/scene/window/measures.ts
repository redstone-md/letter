import { Vector3 } from "three";

/** One unit is 100 px of the program window; y points up, z to the viewer. */
export const WINDOW = { origin: new Vector3(1.6, 5.1, -0.4), width: 1010, height: 690, depth: 0.42, sheet: 0.13 };

/** Yellow flags in the picture of the program: top, bottom, right end above and below, in px. */
export const FLAGS = [
  { top: 153.3, bottom: 187.5, rightTop: 171.2, rightBottom: 159.6 },
  { top: 265.0, bottom: 299.2, rightTop: 147.5, rightBottom: 135.8 },
  { top: 320.8, bottom: 355.0, rightTop: 147.5, rightBottom: 135.8 },
] as const;

export type Flag = (typeof FLAGS)[number];
export const flagRow = (flag: Flag) => (flag.top + flag.bottom) / 2;

/** The white sheet begins here; every flag stands on this edge. */
export const SHEET_LEFT = 56;

interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/**
 * A window as it is drawn, in px of the desktop window. The phone shows the rows and the end of the day line only;
 * its flags stand at the same places, so the letters travel the same way.
 */
export interface Screen {
  slab: Box;
  sheet: Box;
  /** A column of the sheet without words: the empty rows take their colour from it. */
  blank: number;
}

export const SCREENS = {
  desk: {
    slab: { left: 0, top: 0, right: WINDOW.width, bottom: WINDOW.height },
    sheet: { left: SHEET_LEFT, top: 40.2, right: 1001.8, bottom: 533.6 },
    blank: 996,
  },
  phone: {
    slab: { left: 44, top: 89, right: 356, bottom: 582 },
    sheet: { left: SHEET_LEFT, top: 101, right: 344, bottom: 478 },
    blank: 340,
  },
} satisfies Record<string, Screen>;

/** Place in the world of a px of the window, `lift` in front of it. */
export function onWindow(x: number, y: number, lift = 0): Vector3 {
  return new Vector3(x / 100, (WINDOW.height - y) / 100, lift).add(WINDOW.origin);
}
