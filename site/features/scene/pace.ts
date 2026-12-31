/** What the drawing should do after the pace has been measured. */
export type Verdict = "fine" | "softer" | "stop";

const SAMPLE = 24;
const FIRST = 5;

/** Median milliseconds between two frames above which the picture gets softer, and above which it stops. */
const TOO_SLOW = 21;
const HOPELESS = 70;

/** Watches how fast the frames follow each other while the story moves. */
export class Pace {
  private readonly times: number[] = [];
  private last = 0;

  /** `running` is false for the first frame after a rest: the time before it says nothing. */
  measure(now: number, running: boolean, softest: boolean): Verdict {
    const took = now - this.last;
    this.last = now;
    if (!running) return "fine";
    this.times.push(took);
    // Five very long frames in a row are enough to know.
    if (this.times.length === FIRST && Math.min(...this.times) > 180) return "stop";
    if (this.times.length < SAMPLE) return "fine";
    const median = this.times.sort((a, b) => a - b)[SAMPLE / 2] ?? 0;
    this.times.length = 0;
    if (softest) return median > HOPELESS ? "stop" : "fine";
    return median > TOO_SLOW ? "softer" : "fine";
  }
}
