import { Matrix4, Quaternion, Vector3 } from "three";
import { hill } from "../heap/hill";
import { FLAGS, flagRow, onWindow, SHEET_LEFT, WINDOW } from "../window/measures";
import { mix, PULL, smooth } from "./timeline";

export const HERO_SIZE = { w: 1.9, h: 1.3 };
/** How far the flags look out of their letters before anything moves. */
export const REST_TAB = 1.95;

/** How deep a ribbon sits in its envelope. */
const TUCK = 0.45;
const CURVE_STEPS = 160;
const ROW_STEPS = 16;
const FRONT = new Vector3(0, 0, 1);

/** Where the three lie in the heap, how far they stick out, and how far they hang above it. */
const SOURCES = [
  { x: -3.75, z: 1.35, lift: 0.86, tilt: -0.2, roll: 0.13, yaw: 0.12, hang: 4.6 },
  { x: -1.45, z: 1.75, lift: 0.8, tilt: -0.16, roll: -0.08, yaw: -0.1, hang: 3.5 },
  { x: 0.75, z: 1.95, lift: 0.84, tilt: -0.2, roll: 0.07, yaw: 0.06, hang: 2.6 },
] as const;

export type LetterIndex = 0 | 1 | 2;

interface Frame {
  at: Vector3;
  along: Vector3;
  normal: Vector3;
}

/** The way of one letter: out of the heap, over the edge of the window, onto its row. */
export class Path {
  readonly length: number;
  readonly flagLength: number;
  readonly flagSlant: number;
  private readonly points: Vector3[] = [];
  private readonly reach: number[] = [0];
  private readonly startNormal: Vector3;
  private readonly startAlong: Vector3;
  private readonly hang: number;

  constructor(readonly index: LetterIndex) {
    const source = SOURCES[index];
    const flag = FLAGS[index];
    this.flagLength = (flag.rightTop - SHEET_LEFT) / 100;
    this.flagSlant = (flag.rightTop - flag.rightBottom) / 100;
    this.hang = source.hang;
    const turn = new Quaternion().setFromRotationMatrix(
      new Matrix4()
        .makeRotationY(source.yaw)
        .multiply(new Matrix4().makeRotationX(source.tilt))
        .multiply(new Matrix4().makeRotationZ(source.roll)),
    );
    this.startAlong = new Vector3(0, 1, 0).applyQuaternion(turn);
    this.startNormal = FRONT.clone().applyQuaternion(turn);
    this.trace(new Vector3(source.x, hill(source.x, source.z) + source.lift + HERO_SIZE.h / 2, source.z), flag);
    for (let i = 1; i < this.points.length; i++) {
      this.reach.push(this.reachOf(i - 1) + this.point(i).distanceTo(this.point(i - 1)));
    }
    this.length = this.reachOf(this.points.length - 1);
  }

  private trace(start: Vector3, flag: (typeof FLAGS)[number]): void {
    const lift = WINDOW.sheet + 0.022;
    const edge = onWindow(-30, flagRow(flag), lift);
    const tip = onWindow(flag.rightTop, flagRow(flag), lift);
    const first = start.clone().addScaledVector(this.startAlong, 4.6 - this.index * 0.9);
    const second = edge.clone().add(new Vector3(-3.6 + this.index * 0.9, 0, 0.5));
    for (let i = 0; i <= CURVE_STEPS; i++) {
      const t = i / CURVE_STEPS;
      const u = 1 - t;
      this.points.push(
        new Vector3()
          .addScaledVector(start, u ** 3)
          .addScaledVector(first, 3 * u * u * t)
          .addScaledVector(second, 3 * u * t * t)
          .addScaledVector(edge, t ** 3),
      );
    }
    for (let i = 1; i <= ROW_STEPS; i++) this.points.push(edge.clone().lerp(tip, i / ROW_STEPS));
  }

  private point(i: number): Vector3 {
    return this.points[Math.min(this.points.length - 1, Math.max(0, i))] as Vector3;
  }

  private reachOf(i: number): number {
    return this.reach[i] ?? 0;
  }

  private direction(i: number): Vector3 {
    return this.point(i + 1)
      .clone()
      .sub(this.point(i - 1))
      .normalize();
  }

  /** Place, direction and front after `s` units of the way; it goes on straight at both ends. */
  frame(s: number): Frame {
    if (s <= 0) {
      const at = this.point(0).clone().addScaledVector(this.startAlong, s);
      return { at, along: this.startAlong.clone(), normal: this.startNormal.clone() };
    }
    let low = 0;
    let high = this.points.length - 1;
    if (s >= this.length) {
      const at = this.point(high).clone();
      at.x += s - this.length;
      return { at, along: new Vector3(1, 0, 0), normal: FRONT.clone() };
    }
    while (high - low > 1) {
      const middle = (low + high) >> 1;
      if (this.reachOf(middle) <= s) low = middle;
      else high = middle;
    }
    const t = (s - this.reachOf(low)) / (this.reachOf(high) - this.reachOf(low));
    const along = this.direction(low).lerp(this.direction(high), t).normalize();
    const normal = this.startNormal.clone().lerp(FRONT, smooth(0, 0.55, s / this.length));
    normal.addScaledVector(along, -normal.dot(along)).normalize();
    return { at: this.point(low).clone().lerp(this.point(high), t), along, normal };
  }

  /** How far the yellow end has come. It already looks out of the heap before anything moves. */
  head(progress: number): number {
    const i = this.index;
    return mix(REST_TAB - i * 0.15, this.length, smooth(0.03 + i * 0.035, 0.36 + i * 0.045, progress));
  }

  /** Upper edge of the letter along the way. */
  letter(progress: number): number {
    const i = this.index;
    const out = this.hang * smooth(PULL.from + i * 0.03, PULL.to - 0.05 + i * 0.025, progress);
    const rest = this.length - this.flagLength + HERO_SIZE.h + 0.12 - this.hang;
    return out + rest * smooth(0.745 + i * 0.015, 0.84 + i * 0.015, progress);
  }

  /** The end of the ribbon in the envelope; it comes out when the letter goes below the sheet. */
  tail(progress: number): number {
    const edge = this.length - this.flagLength;
    const s = this.letter(progress);
    return Math.min(s - TUCK * (1 - smooth(edge - 2.4, edge - 0.9, s)), edge);
  }

  /** 1 when the flag has arrived on its row. */
  docked(progress: number): number {
    return smooth(0.355 + this.index * 0.045, 0.37 + this.index * 0.045, progress);
  }

  letterMatrix(progress: number, sway = 0): Matrix4 {
    const s = this.letter(progress);
    const top = this.frame(s);
    const edge = this.length - this.flagLength;
    const size = 1 - 0.95 * smooth(edge - 2.4, edge - 0.1, s);
    const centre = this.frame(s - (HERO_SIZE.h / 2) * size);
    const nearSheet = smooth(edge - 1.6, edge - 0.5, s);
    const along = s > edge ? centre.along : top.along.lerp(centre.along, 0.7).normalize();
    const normal = top.normal.lerp(centre.normal, 0.7);
    normal.addScaledVector(along, -normal.dot(along)).normalize();
    const matrix = new Matrix4().makeBasis(new Vector3().crossVectors(along, normal), along, normal);
    if (sway) matrix.multiply(new Matrix4().makeRotationZ(sway));
    const at = centre.at.addScaledVector(normal, -0.02 - (0.075 + this.index * 0.012) * nearSheet);
    // Below the sheet there is less room than in the open air.
    matrix.scale(new Vector3(1, 1, 1 - 0.68 * nearSheet));
    // On its last way the letter becomes as small as its flag, which then hides it: only the date stays on the row.
    matrix.scale(new Vector3().setScalar(size));
    return matrix.setPosition(at);
  }
}

export const tracePaths = () => ([0, 1, 2] as const).map((index) => new Path(index));
