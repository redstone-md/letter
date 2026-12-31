import { MathUtils, PerspectiveCamera } from "three";
import { mix, smooth } from "./letter/timeline";

/**
 * One view of the stage. x, y, z is the middle of a picture of the height `frame`. A window shows at least `wide`
 * and `tall`; what it shows more or less is taken from the side that `hold` does not name (-1 holds the lower edge,
 * 1 the upper). The camera itself stays where it is, so the still picture lies exactly below the live one.
 */
interface Shot {
  at: number;
  x: number;
  y: number;
  z: number;
  frame: number;
  wide: number;
  tall: number;
  hold: number;
  pitch: number;
  yaw: number;
  /** Lifts the picture by so many units. */
  raise?: number;
}

export interface Look {
  x: number;
  y: number;
}

const DESK: Shot[] = [
  { at: 0, x: -2.9, y: 3.8, z: 0.5, frame: 8.5, wide: 13.6, tall: 8.2, hold: -1, pitch: -13, yaw: 0 },
  { at: 0.4, x: 1.9, y: 7.4, z: 0, frame: 12, wide: 19.4, tall: 11.8, hold: 0, pitch: -1, yaw: 8 },
  { at: 0.62, x: 1.8, y: 7.2, z: 0, frame: 12.2, wide: 19.8, tall: 11.4, hold: 0, pitch: -2, yaw: 6 },
  { at: 0.75, x: 2.6, y: 7.5, z: 0, frame: 12, wide: 19.5, tall: 11.4, hold: 0, pitch: -1.5, yaw: 4 },
  { at: 0.95, x: 4.45, y: 8.12, z: 0, frame: 10, wide: 16.7, tall: 9, hold: 0, pitch: 0, yaw: 0 },
];

const PHONE: Shot[] = [
  { at: 0, x: -1.5, y: 4.75, z: 0.5, frame: 14.3, wide: 6.6, tall: 11, hold: 1, pitch: -13, yaw: 0 },
  { at: 0.4, x: 0.1, y: 8.5, z: 0, frame: 18.6, wide: 8.6, tall: 14, hold: 1, pitch: -2, yaw: 5 },
  { at: 0.62, x: 0, y: 9.1, z: 0, frame: 20.8, wide: 9.6, tall: 15.6, hold: 1, pitch: -3, yaw: 4 },
  { at: 0.73, x: 0, y: 9.1, z: 0, frame: 20.8, wide: 9.6, tall: 15.6, hold: 1, pitch: -3, yaw: 3 },
  { at: 0.95, x: 3.6, y: 9.95, z: -0.4, frame: 7.5, wide: 3.64, tall: 7, hold: 1, pitch: 0, yaw: 0 },
];

/** A tablet held upright is wider: its words take less of the height, so everything stands higher. */
const HIGHER = [{ raise: 0.9 }, { raise: 2.8 }, { raise: 3 }, { raise: 3 }, { raise: 0.33, tall: 7.6 }];
const TABLET = PHONE.map((shot, i): Shot => ({ ...shot, ...HIGHER[i] }));
/** From this ratio of width to height on. The same number is in features/story/story.module.css. */
const TABLET_FROM = 5 / 8;

/** Half of the picture's height at one unit from the eye. */
const SPREAD = Math.tan(MathUtils.degToRad(13.5));
const NEAR = 2;
const FAR = 90;

type Measure = Exclude<keyof Shot, "at">;

/** The camera: it follows the progress of the story and leans a little after the pointer. */
export class Rig {
  readonly camera = new PerspectiveCamera();
  /** What the still pictures show at least, instead of the measures of the shot (tools/scene/stills.mjs). */
  field: { wide: number; tall: number } | undefined;
  private aspect = 1;

  constructor(private readonly small: boolean) {
    this.camera.near = NEAR;
    this.camera.far = FAR;
  }

  resize(width: number, height: number): void {
    this.aspect = width / height;
  }

  update(progress: number, look: Look): void {
    const { camera } = this;
    const view = this.view(progress);
    const distance = view("frame") / 2 / SPREAD;
    const calm = 1 - smooth(0.7, 0.95, progress);
    const pitch = MathUtils.degToRad(view("pitch") - look.y * 0.9 * calm);
    const yaw = MathUtils.degToRad(view("yaw") + look.x * 1.4 * calm);
    camera.rotation.set(pitch, -yaw, 0, "YXZ");
    camera.position.set(
      view("x") - Math.sin(yaw) * Math.cos(pitch) * distance,
      view("y") - Math.sin(pitch) * distance,
      view("z") + Math.cos(yaw) * Math.cos(pitch) * distance,
    );
    const { wide, tall } = this.field ?? { wide: view("wide"), tall: view("tall") };
    const height = Math.max(tall, wide / this.aspect);
    const shift = (-view("hold") * (height - view("frame"))) / 2 - view("raise");
    const scale = NEAR / distance;
    const half = (height * this.aspect) / 2;
    const top = (height / 2 + shift) * scale;
    camera.projectionMatrix.makePerspective(-half * scale, half * scale, top, top - height * scale, NEAR, FAR);
    camera.projectionMatrixInverse.copy(camera.projectionMatrix).invert();
  }

  private get shots(): Shot[] {
    if (!this.small) return DESK;
    return this.aspect < TABLET_FROM ? PHONE : TABLET;
  }

  private view(progress: number): (measure: Measure) => number {
    const shots = this.shots;
    let i = 0;
    while (i < shots.length - 2 && progress > (shots[i + 1] as Shot).at) i++;
    const from = shots[i] as Shot;
    const to = shots[i + 1] as Shot;
    const t = smooth(from.at, to.at, progress);
    return (measure) => mix(from[measure] ?? 0, to[measure] ?? 0, t);
  }
}
