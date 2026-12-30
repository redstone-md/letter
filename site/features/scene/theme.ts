/** Light of the stage by day and by night. */
export const THEMES = {
  light: {
    ambient: "#eef3ff",
    open: "#b9caff",
    power: 0.68,
    sun: "#fff1da",
    sunPower: 1.45,
    shade: "#2f4079",
    glow: 0.3,
    slab: "#24346f",
  },
  dark: {
    ambient: "#b9c8ff",
    open: "#4e62ad",
    power: 0.58,
    sun: "#fff3df",
    sunPower: 1.75,
    shade: "#02061c",
    glow: 0.42,
    slab: "#5f7be6",
  },
} as const;

export type Theme = keyof typeof THEMES;
