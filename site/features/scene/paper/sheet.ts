import { BufferGeometry, Float32BufferAttribute } from "three";

/** Place and print of one point of a grid. `hinge` is how far it lies from the fold of a flap. */
export interface Point {
  at: readonly [x: number, y: number, z: number];
  uv: readonly [u: number, v: number];
  hinge?: number;
}

interface Grid {
  columns: number;
  rows: number;
  /** 0 for the printed face, 1 for the back: which print and which stored light it gets. */
  side: 0 | 1;
  /** Turns the visible face around. */
  flip?: boolean;
  point: (u: number, v: number) => Point;
}

/** Collects grids of quads into one geometry. */
export class SheetBuilder {
  private readonly position: number[] = [];
  private readonly uv: number[] = [];
  private readonly side: number[] = [];
  private readonly hinge: number[] = [];
  private readonly index: number[] = [];

  grid({ columns, rows, side, flip = false, point }: Grid): this {
    const base = this.position.length / 3;
    for (let j = 0; j <= rows; j++) {
      for (let i = 0; i <= columns; i++) {
        const { at, uv, hinge = 0 } = point(i / columns, j / rows);
        this.position.push(...at);
        this.uv.push(...uv);
        this.side.push(side);
        this.hinge.push(hinge);
        if (i === columns || j === rows) continue;
        const a = base + j * (columns + 1) + i;
        const b = a + 1;
        const c = a + columns + 1;
        const d = c + 1;
        this.index.push(...(flip ? [a, c, b, b, c, d] : [a, b, c, b, d, c]));
      }
    }
    return this;
  }

  build(): BufferGeometry {
    const geometry = new BufferGeometry();
    geometry.setAttribute("position", new Float32BufferAttribute(this.position, 3));
    geometry.setAttribute("uv", new Float32BufferAttribute(this.uv, 2));
    geometry.setAttribute("side", new Float32BufferAttribute(this.side, 1));
    geometry.setAttribute("hinge", new Float32BufferAttribute(this.hinge, 1));
    geometry.setIndex(this.index);
    geometry.computeVertexNormals();
    return geometry;
  }
}
