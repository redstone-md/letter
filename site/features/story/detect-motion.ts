/**
 * Writes data-story="live" on html where the scene may run. Without it the story is the finished still page: for
 * reduced motion, data saver, weak computers, no WebGL 2 and no script. ?still and ?live choose by hand.
 * Self-contained: see Boot.
 */
export function detectMotion(): void {
  const query = new URLSearchParams(location.search);
  const machine = navigator as { connection?: { saveData?: boolean }; deviceMemory?: number };
  const able =
    !matchMedia("(prefers-reduced-motion: reduce)").matches &&
    !machine.connection?.saveData &&
    (machine.deviceMemory ?? 8) > 2 &&
    (navigator.hardwareConcurrency || 8) > 2 &&
    "WebGL2RenderingContext" in window;
  if (!query.has("still") && (able || query.has("live"))) document.documentElement.dataset.story = "live";
}
