import type { Locale } from "@/features/i18n/words";

/** What the story gives to the 3D when it opens it. */
export interface StageOptions {
  canvas: HTMLCanvasElement;
  /** The screenshot on the window and the names of the days on the flags follow the language. */
  locale: Locale;
  /** A phone gets its own camera, the small window and a small shadow map. */
  small: boolean;
  /** Asks for one more picture, for example after the pointer moved or the theme changed. */
  wake: () => void;
  /** The machine is too slow or the context is lost: the story goes back to the still page. */
  giveUp: () => void;
}

export interface StageFrame {
  /** Damped position in the story, 0 to 1. */
  progress: number;
  /** Change of progress in one second; the ribbons sway with it. */
  speed: number;
  /** Seconds since the picture before, at most 0.05. */
  seconds: number;
}

/** The 3D world as the story sees it. It never listens to the scroll and never starts a loop of its own. */
export interface Stage {
  /** Draws one picture and tells whether something still moves. */
  draw(frame: StageFrame): boolean;
  resize(): void;
  /** Frees the context, the textures and the listeners. */
  dispose(): void;
}

export type OpenStage = (options: StageOptions) => Promise<Stage>;
