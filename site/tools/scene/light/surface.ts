import { type Matrix4, Vector3 } from "three";
import type { Heap } from "@/features/scene/heap/data";
import { BEND_CELL, KINDS, THICK } from "@/features/scene/heap/kinds";
import { mix } from "@/features/scene/letter/timeline";

/** A bent letter of the heap, read back from heap.bin as the shader reads it. */
export class Surface {
  private readonly kind;
  private readonly corner: number;

  constructor(
    private readonly heap: Heap,
    letter: number,
    private readonly matrix: Matrix4,
  ) {
    this.kind = KINDS[heap.kind[letter] ?? 0] as (typeof KINDS)[number];
    const { w, h, columns } = BEND_CELL;
    this.corner = Math.floor(letter / columns) * h * heap.bend.width + (letter % columns) * w;
  }

  private height(u: number, v: number): number {
    const { w, h, most } = BEND_CELL;
    const { data, width } = this.heap.bend;
    const x = Math.min(w - 1.001, Math.max(0, u * (w - 1)));
    const y = Math.min(h - 1.001, Math.max(0, v * (h - 1)));
    const at = (i: number, j: number) =>
      (((data[this.corner + (Math.floor(y) + j) * width + Math.floor(x) + i] ?? 128) - 128) / 127) * most;
    return mix(mix(at(0, 0), at(1, 0), x % 1), mix(at(0, 1), at(1, 1), x % 1), y % 1);
  }

  private flat(u: number, v: number): Vector3 {
    return new Vector3((u - 0.5) * this.kind.w, (v - 0.5) * this.kind.h, this.height(u, v));
  }

  point(u: number, v: number): Vector3 {
    return this.flat(u, v).applyMatrix4(this.matrix);
  }

  /** A point just above one side, and where that side looks. */
  lit(u: number, v: number, side: 1 | -1): { at: Vector3; normal: Vector3 } {
    const e = 0.06;
    const across = this.flat(Math.min(1, u + e), v).sub(this.flat(Math.max(0, u - e), v));
    const along = this.flat(u, Math.min(1, v + e)).sub(this.flat(u, Math.max(0, v - e)));
    const normal = across.cross(along).normalize().multiplyScalar(side);
    const at = this.flat(u, v).addScaledVector(normal, THICK * 0.4);
    return { at: at.applyMatrix4(this.matrix), normal: normal.transformDirection(this.matrix) };
  }

  /** Corners of the triangles of the paper, one after another. */
  triangles(): number[] {
    const [columns, rows] = [BEND_CELL.w - 1, BEND_CELL.h - 1];
    const corners: number[] = [];
    for (let j = 0; j < rows; j++) {
      for (let i = 0; i < columns; i++) {
        for (const [x, y] of [
          [0, 0],
          [1, 0],
          [0, 1],
          [0, 1],
          [1, 0],
          [1, 1],
        ] as const) {
          corners.push(...this.point((i + x) / columns, (j + y) / rows).toArray());
        }
      }
    }
    return corners;
  }
}
