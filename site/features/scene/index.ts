import { loadAssets } from "./assets";
import type { OpenStage } from "./contract";
import { HeapStage } from "./stage";
import { nightQuery, themeOf } from "./theme";

/** Loaded with import() after the page: three.js may be imported only below this folder. */
export const openStage: OpenStage = async (options) => {
  // Asked for here, so a computer without WebGL loads nothing more. The renderer gets the same context later.
  const look: WebGLContextAttributes = { alpha: true, antialias: true, powerPreference: "high-performance" };
  if (!options.canvas.getContext("webgl2", look)) throw new Error("WebGL 2 is missing");
  const theme = themeOf(nightQuery());
  return HeapStage.open(options, await loadAssets(options.locale, theme, options.small), theme);
};
