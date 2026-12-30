/** The three captions of the story and the part of the scroll in which each one is read. */
export const BEATS = [
  { id: "waiting", from: 0.11, to: 0.4 },
  { id: "reason", from: 0.44, to: 0.76 },
  { id: "order", from: 0.84, to: 1 },
] as const;

export type BeatId = (typeof BEATS)[number]["id"];
