/** The stage without the page: draws one exact moment when asked. Used by stills.mjs. */
import type { Locale } from "@/features/i18n/words";
import { loadAssets } from "@/features/scene/assets";
import type { Theme } from "@/features/scene/theme";
import { World } from "@/features/scene/world";

export interface Take {
  progress: number;
  fall: number;
  field?: { wide: number; tall: number };
}

const query = new URLSearchParams(location.search);
const small = query.has("small");
const canvas = document.querySelector("canvas") as HTMLCanvasElement;
const theme = query.get("theme") as Theme;
const world = new World(canvas, await loadAssets(query.get("locale") as Locale, theme, small), small);
world.theme = theme;
world.resize(innerWidth, innerHeight, devicePixelRatio);
await world.prepare();

Object.assign(window, {
  take({ progress, fall, field }: Take) {
    world.rig.field = field;
    world.draw({ progress, fall, sway: 0, look: { x: 0, y: 0 } });
    return world.cost;
  },
});
