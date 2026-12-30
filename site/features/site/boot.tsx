import { detectSystem } from "@/features/download/detect-system";
import { detectMotion } from "@/features/story/detect-motion";

/**
 * Runs before the first paint, so that the right button and the right height of the story are there at once.
 * The functions travel as their own source text: they must not use anything from outside.
 */
export function Boot() {
  const source = [detectSystem, detectMotion].map((detect) => `(${detect.toString()})();`).join("");
  return <script dangerouslySetInnerHTML={{ __html: source }} />;
}
