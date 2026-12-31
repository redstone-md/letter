/** The captions of the story and the part of the scroll in which each one is read. */
export const BEATS = [
  { id: "waiting", from: 0.08, to: 0.4 },
  { id: "reason", from: 0.43, to: 0.8 },
  { id: "order", from: 0.845, to: 1 },
] as const;

/** The heading and the button leave before the first caption comes. */
export const OPENING = { from: 0, to: 0.085 } as const;
