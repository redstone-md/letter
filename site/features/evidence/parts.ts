type Box = readonly [left: number, top: number, width: number, height: number];

interface Part {
  /** Height of the line of the card that the leader starts from. */
  row: number;
  /** Height of the first line of the note. */
  note: number;
  /** What lights up: the place in the card and the words of the message it comes from. */
  boxes: readonly Box[];
}

/** Where the explained parts stand, in pixels of docs/assets/case-*.webp. The crops use the same numbers. */
export const PARTS = {
  until: {
    row: 508,
    note: 150,
    boxes: [
      [1786, 222, 706, 386],
      [520, 594, 730, 46],
    ],
  },
  otherwise: {
    row: 632,
    note: 580,
    boxes: [
      [1804, 610, 676, 44],
      [935, 750, 456, 46],
    ],
  },
  answer: {
    row: 684,
    note: 860,
    boxes: [
      [1804, 662, 676, 80],
      [1804, 942, 676, 86],
      [1350, 594, 202, 46],
    ],
  },
  wrong: { row: 1712, note: 1590, boxes: [[1804, 1686, 540, 52]] },
} as const satisfies Record<string, Part>;

export type PartId = keyof typeof PARTS;
