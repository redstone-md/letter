import { BEATS, OPENING } from "./beats";

/** Part of the scroll in which a caption comes or goes, and how far it moves then, in px. */
const FADE = 0.045;
const RISE = 18;

const clamp = (value: number) => Math.min(1, Math.max(0, value));

interface Caption {
  element: HTMLElement;
  from: number;
  to: number;
}

/** Shows the caption that belongs to the progress. A hidden one can be neither focused nor read aloud. */
export class Captions {
  private readonly captions: Caption[];

  /** `elements`: the opening, then the beats in their order. */
  constructor(elements: HTMLElement[]) {
    this.captions = [OPENING, ...BEATS].flatMap(({ from, to }, i) => {
      const element = elements[i];
      return element ? [{ element, from, to }] : [];
    });
  }

  show(progress: number): void {
    for (const { element, from, to } of this.captions) {
      const coming = from <= 0 ? 1 : clamp((progress - from) / FADE);
      const staying = to >= 1 ? 1 : clamp((to - progress) / FADE);
      const seen = Math.min(coming, staying);
      element.style.opacity = seen.toFixed(3);
      element.style.visibility = seen > 0.02 ? "visible" : "hidden";
      element.style.transform =
        seen === 1 ? "none" : `translateY(${((1 - seen) * (staying < 1 ? -RISE : RISE)).toFixed(2)}px)`;
    }
  }

  /** The caption that was read last at this progress. */
  nearest(progress: number): HTMLElement | undefined {
    return this.captions.findLast(({ from }) => progress >= from)?.element;
  }

  /** Leaves everything to the style sheet, for the still page. */
  release(): void {
    for (const { element } of this.captions) element.removeAttribute("style");
  }
}
