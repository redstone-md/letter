import { loadScreen, type SceneAssets } from "./assets";
import type { Stage, StageFrame, StageOptions } from "./contract";
import { Pace } from "./pace";
import { nightQuery, type Theme, themeOf } from "./theme";
import { type Moment, World } from "./world";

const FALL_SECONDS = 2.9;
const SOFTEST = 0.8;

/** Couples the world to the page: size, theme, pointer, the one fall of letters at the start, the sway of the ribbons. */
export class HeapStage implements Stage {
  private readonly world: World;
  private readonly pace = new Pace();
  private readonly events = new AbortController();
  private readonly pointer = { x: 0, y: 0 };
  private readonly moment: Moment = { progress: 0, fall: 0, sway: 0, look: { x: 0, y: 0 } };
  private swing = 0;
  private ratio: number;
  private running = false;
  /** For the pictures of tools/scene: ?live never gives up and never lowers the sharpness. */
  private readonly patient = new URLSearchParams(location.search).has("live");

  static async open(options: StageOptions, assets: SceneAssets, theme: Theme): Promise<HeapStage> {
    const stage = new HeapStage(options, assets, theme);
    await stage.world.prepare();
    return stage;
  }

  private constructor(
    private readonly options: StageOptions,
    assets: SceneAssets,
    private theme: Theme,
  ) {
    const { canvas, small, giveUp } = options;
    const { signal } = this.events;
    this.world = new World(canvas, assets, small);
    // On a phone the letters would fall across the heading, so the heap lies there from the start.
    if (small) this.moment.fall = 1;
    this.ratio = Math.min(devicePixelRatio, small ? 1.75 : 1.5);
    const night = nightQuery();
    this.world.theme = theme;
    const repaint = () => void this.repaint(themeOf(night));
    night.addEventListener("change", repaint, { signal });
    canvas.addEventListener("webglcontextlost", giveUp, { signal });
    if (matchMedia("(hover: hover)").matches) {
      addEventListener("pointermove", this.follow, { passive: true, signal });
    }
    this.resize();
    if (themeOf(night) !== theme) repaint();
  }

  /** The other look of the program is loaded when the system changes to it. */
  private async repaint(theme: Theme): Promise<void> {
    this.theme = theme;
    this.world.theme = theme;
    this.options.wake();
    const { locale, small } = this.options;
    const screen = await loadScreen(locale, theme, small).catch(() => undefined);
    if (!screen) return;
    if (this.events.signal.aborted || theme !== this.theme) {
      screen.dispose();
      return;
    }
    this.world.screen = screen;
    this.options.wake();
  }

  private readonly follow = ({ clientX, clientY }: PointerEvent) => {
    this.pointer.x = (clientX / innerWidth) * 2 - 1;
    this.pointer.y = (clientY / innerHeight) * 2 - 1;
    if (this.options.canvas.getBoundingClientRect().bottom > 0) this.options.wake();
  };

  resize(): void {
    const { clientWidth, clientHeight } = this.options.canvas;
    this.world.resize(clientWidth, clientHeight, this.ratio);
    this.options.wake();
  }

  draw({ progress, speed, seconds }: StageFrame): boolean {
    if (!this.keepsPace()) return false;
    const { moment } = this;
    moment.progress = progress;
    moment.fall = progress > 0.3 ? 1 : Math.min(1, moment.fall + seconds / FALL_SECONDS);
    const swaying = this.sway(speed, seconds);
    const leaning = this.lean(seconds);
    this.world.draw(moment);
    const { dataset } = this.options.canvas;
    dataset.drawn = "";
    if (moment.fall < 1) dataset.falling = "";
    else delete dataset.falling;
    this.running = moment.fall < 1 || swaying || leaning || speed !== 0;
    return moment.fall < 1 || swaying || leaning;
  }

  /** A damped spring that the scroll pushes. */
  private sway(speed: number, seconds: number): boolean {
    this.swing += (-this.moment.sway * 60 - this.swing * 7 - speed * 5) * seconds;
    this.moment.sway += this.swing * seconds;
    if (Math.abs(this.moment.sway) + Math.abs(this.swing) > 0.002) return true;
    this.moment.sway = this.swing = 0;
    return false;
  }

  private lean(seconds: number): boolean {
    const { look } = this.moment;
    const share = 1 - Math.exp(-seconds * 5);
    look.x += (this.pointer.x - look.x) * share;
    look.y += (this.pointer.y - look.y) * share;
    return Math.abs(this.pointer.x - look.x) + Math.abs(this.pointer.y - look.y) > 0.004;
  }

  /** Gives up sharpness before smoothness, and the moving picture last. */
  private keepsPace(): boolean {
    if (this.patient) return true;
    const verdict = this.pace.measure(performance.now(), this.running, this.ratio <= SOFTEST);
    if (verdict === "stop") {
      this.options.giveUp();
      return false;
    }
    if (verdict === "softer") {
      this.ratio = Math.max(SOFTEST, this.ratio * 0.8);
      this.resize();
    }
    return true;
  }

  dispose(): void {
    this.events.abort();
    delete this.options.canvas.dataset.drawn;
    delete this.options.canvas.dataset.falling;
    this.world.dispose();
  }
}
