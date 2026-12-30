import type { BufferGeometry } from "three";
import { SheetBuilder } from "./sheet";

/** Half of the paper, and how much an envelope bulges with what is in it. */
const HALF = 0.006;
const PUFF = 0.009;
const COLUMNS = 8;
const ROWS = 5;

/** Depth of the flap at `u`, as a part of the height. */
export const flapDepth = (u: number) => 0.6 * (1 - Math.abs(u * 2 - 1)) ** 0.94;

const puff = (u: number, v: number) => (1 - (u * 2 - 1) ** 6) * (1 - (v * 2 - 1) ** 6) * PUFF;

/** Flat paper: the shader bends every letter in its own way with the stored heights. */
function faces(w: number, h: number, bulge: (u: number, v: number) => number): SheetBuilder {
  const builder = new SheetBuilder();
  for (const side of [0, 1] as const) {
    builder.grid({
      columns: COLUMNS,
      rows: ROWS,
      side,
      flip: side === 1,
      point: (u, v) => ({
        at: [(u - 0.5) * w, (v - 0.5) * h, (side ? -1 : 1) * (HALF + bulge(u, v))],
        uv: [side ? 1 - u : u, 1 - v],
      }),
    });
  }
  const edges: ((t: number) => [number, number])[] = [
    (t) => [t, 0],
    (t) => [1, t],
    (t) => [1 - t, 1],
    (t) => [0, 1 - t],
  ];
  edges.forEach((edge, i) => {
    builder.grid({
      columns: i % 2 ? ROWS : COLUMNS,
      rows: 1,
      side: 0,
      point: (t, k) => {
        const [u, v] = edge(t);
        return { at: [(u - 0.5) * w, (v - 0.5) * h, k ? HALF : -HALF], uv: [0.5, 0.02] };
      },
    });
  });
  return builder;
}

export function writtenSheet(w: number, h: number): BufferGeometry {
  return faces(w, h, () => 0).build();
}

/** The flap is paper of its own: it stands off the back and catches light on its edge. */
export function envelope(w: number, h: number): BufferGeometry {
  const builder = faces(w, h, puff);
  for (const inner of [true, false]) {
    builder.grid({
      columns: 8,
      rows: 3,
      side: 1,
      flip: inner,
      point: (u, t) => {
        const hinge = t * flapDepth(u);
        const z = -HALF - puff(u, 1 - hinge) - (inner ? 0.003 : 0.007);
        return { at: [(u - 0.5) * w, (0.5 - hinge) * h, z], uv: [1 - u, 0.03], hinge };
      },
    });
  }
  return builder.build();
}
