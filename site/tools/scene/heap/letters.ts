import { Matrix4, Quaternion, Vector3 } from "three";
import { KINDS } from "@/features/scene/heap/kinds";

/** Place and turn of a letter: x, y, z and a quaternion. */
export type Pose = [number, number, number, number, number, number, number];

export interface Letter {
  kind: number;
  look: number;
  rest: Pose;
  /** All letters have the same number of keys. */
  fall: Pose[];
  pull: Pose[];
}

const FULL = new Vector3(1, 1, 1);

export function matrixOf([x, y, z, ...turn]: Pose): Matrix4 {
  return new Matrix4().compose(new Vector3(x, y, z), new Quaternion(...turn), FULL);
}

export const sizeOf = (kind: number) => KINDS[kind] as (typeof KINDS)[number];

/** Repeatable chance: the same heap every time. */
export class Chance {
  constructor(private seed: number) {}

  next(): number {
    this.seed = (this.seed * 1664525 + 1013904223) >>> 0;
    return this.seed / 2 ** 32;
  }

  between(low: number, high: number): number {
    return low + this.next() * (high - low);
  }

  gauss(): number {
    return Math.sqrt(-2 * Math.log(this.next() + 1e-9)) * Math.cos(2 * Math.PI * this.next());
  }
}
