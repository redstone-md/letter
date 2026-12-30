import type { OpenStage } from "./contract";

/** Loaded with import() after the page: three.js may be imported only below this folder. */
export const openStage: OpenStage = async () => ({
  draw: () => false,
  resize: () => undefined,
  dispose: () => undefined,
});
