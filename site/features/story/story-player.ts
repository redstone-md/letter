import type { Locale } from "@/features/i18n/words";
import type { Stage } from "@/features/scene/contract";
import type { Captions } from "./captions";

/** The phone's story: its own camera, its own window and captions above the picture. The same query is in the CSS. */
export const NARROW = "(max-aspect-ratio: 4/5)";

const SETTLED = 0.00015;
const FOLLOW = 9;

/**
 * Couples the native scroll of the story to its captions and to the 3D. It follows the scroll softly and draws
 * nothing while nothing moves.
 */
export class StoryPlayer {
  private readonly narrow = matchMedia(NARROW);
  private stage: Stage | undefined;
  private target = 0;
  private shown = 0;
  private last = 0;
  private frame = 0;
  private seen = true;
  private closed = false;
  private readonly events = new AbortController();

  constructor(
    private readonly section: HTMLElement,
    private canvas: HTMLCanvasElement,
    private readonly captions: Captions,
    private readonly locale: Locale,
  ) {
    const { signal } = this.events;
    addEventListener("scroll", this.measure, { passive: true, signal });
    document.addEventListener("visibilitychange", this.measure, { signal });
    addEventListener("resize", this.resize, { signal });
    this.narrow.addEventListener("change", this.reopen, { signal });
    this.measure();
    this.shown = this.target;
    this.captions.show(this.shown);
  }

  /** Loads the 3D once the page itself has arrived. */
  async open(): Promise<void> {
    try {
      if (document.readyState !== "complete") {
        await new Promise((done) => addEventListener("load", done, { once: true, signal: this.events.signal }));
      }
      const small = this.narrow.matches;
      const { openStage } = await import("@/features/scene");
      if (this.closed) return;
      const stage = await openStage({
        canvas: this.canvas,
        locale: this.locale,
        small,
        wake: this.wake,
        giveUp: this.giveUp,
      });
      if (this.closed) {
        stage.dispose();
        return;
      }
      this.stage = stage;
      if (small === this.narrow.matches) this.wake();
      else this.reopen();
    } catch {
      this.giveUp();
    }
  }

  /** A turned phone needs the other window. A canvas whose context was freed cannot draw again, so it is replaced. */
  private readonly reopen = () => {
    if (!this.stage) return;
    this.stage.dispose();
    this.stage = undefined;
    const fresh = this.canvas.cloneNode() as HTMLCanvasElement;
    this.canvas.replaceWith(fresh);
    this.canvas = fresh;
    void this.open();
  };

  close(): void {
    this.closed = true;
    this.events.abort();
    cancelAnimationFrame(this.frame);
    this.stage?.dispose();
    this.stage = undefined;
  }

  /** Back to the still page, without moving what the reader is looking at. */
  private readonly giveUp = () => {
    if (this.closed) return;
    const { bottom } = this.section.getBoundingClientRect();
    const read = this.captions.nearest(this.shown);
    this.close();
    delete document.documentElement.dataset.story;
    this.captions.release();
    if (bottom < innerHeight) {
      scrollBy({ top: this.section.getBoundingClientRect().bottom - bottom, behavior: "instant" });
    } else if (this.shown > 0.05) {
      read?.scrollIntoView({ block: "start", behavior: "instant" });
    }
  };

  private readonly measure = () => {
    const { top, bottom, height } = this.section.getBoundingClientRect();
    this.target = Math.min(1, Math.max(0, -top / Math.max(1, height - innerHeight)));
    this.seen = bottom > 0 && !document.hidden;
    if (this.seen) this.wake();
  };

  private readonly resize = () => {
    this.stage?.resize();
    this.measure();
  };

  private readonly wake = () => {
    if (!this.frame && !this.closed) this.frame = requestAnimationFrame(this.tick);
  };

  private readonly tick = (now: number) => {
    this.frame = 0;
    const seconds = this.last ? Math.min(0.05, (now - this.last) / 1000) : 0.016;
    const before = this.shown;
    this.last = now;
    this.shown += (this.target - this.shown) * (1 - Math.exp(-seconds * FOLLOW));
    if (Math.abs(this.target - this.shown) < SETTLED) this.shown = this.target;
    this.captions.show(this.shown);
    const moving = this.stage?.draw({ progress: this.shown, speed: (this.shown - before) / seconds, seconds });
    if (this.seen && (moving || this.shown !== this.target)) this.wake();
    else this.last = 0;
  };
}
