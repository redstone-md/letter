import { Matrix4, Vector3 } from "three";
import { HERO_SIZE, tracePaths } from "@/features/scene/letter/path";
import { PULL } from "@/features/scene/letter/timeline";
import { Rig } from "@/features/scene/rig";
import { type Letter, matrixOf, type Pose, sizeOf } from "./letters";

/** Windows of visitors: width, height, and whether the page shows the phone's story there. */
const VISITORS = [
  [1440, 900, false],
  [1024, 768, false],
  [2300, 1000, false],
  [390, 844, true],
  [600, 800, true],
] as const;
const MOMENTS = [0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 1];
/** Rays along the longer side of a window. */
const FINE = 420;
/** Letters with less than this are only slivers between others. */
const LEAST_HITS = 2;

const STILL = { x: 0, y: 0 };

export function cameraAt(progress: number, width: number, height: number, small: boolean) {
  const rig = new Rig(small);
  rig.resize(width, height);
  rig.update(progress, STILL);
  rig.camera.updateMatrixWorld();
  return rig.camera;
}

/** Points of the three that must be seen: the flag, the name and the quoted words. */
const FLAG = [0.75, 1.2, 1.6, 2, 2.4].flatMap((y) => [-0.14, 0, 0.14].map((x) => [x, y] as const));
const FRONT = Array.from({ length: 11 }, (_, i) => 0.55 - i * 0.1).flatMap((y) =>
  Array.from({ length: 13 }, (_, i) => [-0.9 + i * 0.15, y] as const),
);
/** When the letters hang above the heap and are read. */
const HANGING = [0.64, 0.7];

/** Key of the film of the pull at a moment of the story. */
const keyOf = (progress: number) =>
  Math.round(Math.min(1, Math.max(0, (progress - PULL.from) / (PULL.to + 0.02 - PULL.from))) * 39);

interface Line {
  from: Vector3;
  to: Vector3;
}

/** How far the bend may bring a paper to either side. */
const BENT = [-0.12, 0, 0.12];

const covers = (lines: Line[], matrix: Matrix4, kind: number, margin: number, bent = BENT) =>
  bent.some((lift) => {
    const inverse = matrix
      .clone()
      .multiply(new Matrix4().makeTranslation(0, 0, lift))
      .invert();
    return lines.some((line) => crosses(line, inverse, kind, margin));
  });

/** Lines from the eye to what the visitor should read on the three at a moment of the story. */
function sightLines(progress: number, eye: Vector3, points: readonly (readonly [number, number])[]): Line[] {
  return tracePaths().flatMap((path) => {
    const matrix = path.letterMatrix(progress);
    return points.map(([x, y]) => ({ from: eye, to: new Vector3(x, y, 0.14).applyMatrix4(matrix) }));
  });
}

function crosses({ from, to }: Line, inverse: Matrix4, kind: number, margin: number): boolean {
  const a = from.clone().applyMatrix4(inverse);
  const b = to.clone().applyMatrix4(inverse);
  if (a.z * b.z > 0 || a.z === b.z) return false;
  a.lerp(b, a.z / (a.z - b.z));
  const { w, h } = sizeOf(kind);
  return Math.abs(a.x) < w / 2 + margin && Math.abs(a.y) < h / 2 + margin;
}

/** Short lines through front, flap and flag of a hero: a letter that crosses one would show through the paper. */
function stripsThrough(matrix: Matrix4): Line[] {
  const { w, h } = HERO_SIZE;
  const lines: Line[] = [];
  const add = (x: number, y: number, z: number, reach = 0.09) =>
    lines.push({
      from: new Vector3(x, y, z - reach).applyMatrix4(matrix),
      to: new Vector3(x, y, z + reach).applyMatrix4(matrix),
    });
  for (let y = -h / 2; y <= h / 2; y += 0.13) for (let x = -w / 2; x <= w / 2; x += 0.17) add(x, y, 0.05);
  for (let up = 0.06; up < 0.8; up += 0.09) {
    const half = (w / 2) * (1 - up / (0.62 * h));
    for (let x = -half; x <= half; x += 0.09) add(x, h / 2 + up, -0.34 * up ** 1.7, 0.16);
  }
  for (let y = 0.7; y < 2.65; y += 0.15) for (const x of [-0.18, 0, 0.18]) add(x, y, 0);
  return lines;
}

/** Lets only those letters stay that do not cover what must be read and that somebody can see. */
export function choose(letters: Letter[]): Letter[] {
  const eye = cameraAt(0, 1440, 900, false);
  const first = sightLines(0, eye.position, [...FLAG, ...FRONT]);
  const hanging = HANGING.flatMap((progress) =>
    VISITORS.slice(0, 4).map(([width, height, small]) => {
      const { position } = cameraAt(progress, width, height, small);
      return { key: keyOf(progress), lines: sightLines(progress, position, FRONT) };
    }),
  );
  const strips = tracePaths().flatMap((path) => stripsThrough(path.letterMatrix(0)));
  const stay = letters.filter(({ rest, kind, fall, pull }) => {
    const [x, y, z] = rest;
    if (y < -0.1 || Math.abs(x) > 15 || z > 8 || z < -7) return false;
    // One that is thrown up by the three, or flies out of the world, stays out.
    if (pull.some((pose) => pose[1] - y > 0.7 || Math.hypot(pose[0] - x, pose[2] - z) > 4)) return false;
    if (fall.some((pose) => Math.hypot(pose[0], pose[2]) > 17 || pose[1] > 17.5)) return false;
    const matrix = matrixOf(rest);
    // A letter that stands on its edge looks like a mistake.
    if (Math.abs(matrix.elements[9] ?? 0) < 0.4) return false;
    if (coversWords(matrix, kind, eye)) return false;
    // The bend keeps away from the three by itself (drape.ts).
    if (covers(strips, matrix, kind, 0.03, [0]) || covers(first, matrix, kind, 0.06)) return false;
    return !hanging.some(({ key, lines }) => covers(lines, matrixOf(pull[key] as Pose), kind, 0.02));
  });
  const hits = countHits(stay);
  return stay.filter((_, i) => (hits[i] ?? 0) >= LEAST_HITS);
}

/** The heading and the button of the page stand at the upper left. */
function coversWords(matrix: Matrix4, kind: number, eye: ReturnType<typeof cameraAt>): boolean {
  const { w, h } = sizeOf(kind);
  const corners = [-1, 1].flatMap((x) => [-1, 0, 1].map((y) => new Vector3((x * w) / 2, (y * h) / 2, 0)));
  return corners.some((corner) => {
    const { x, y } = corner.applyMatrix4(matrix).project(eye);
    return x < -0.1 && x > -1.3 && y > -0.36;
  });
}

interface Slab {
  inverse: Matrix4;
  w: number;
  h: number;
  x: number;
  y: number;
  reach: number;
}

/** How many rays from the windows of the visitors end at each letter. */
function countHits(letters: Letter[]): number[] {
  const hits = letters.map(() => 0);
  for (const [width, height, small] of VISITORS) {
    for (const progress of MOMENTS) {
      const camera = cameraAt(progress, width, height, small);
      const key = keyOf(progress);
      const slabs = letters.map((letter): Slab => {
        const matrix = matrixOf(letter.pull[key] ?? letter.rest);
        const { w, h } = sizeOf(letter.kind);
        const middle = new Vector3().applyMatrix4(matrix);
        const distance = middle.distanceTo(camera.position);
        const { x, y } = middle.project(camera);
        const scale = camera.projectionMatrix.elements;
        const reach = (Math.hypot(w, h) / 2 + 0.1) / (distance * 0.93);
        return { inverse: matrix.invert(), w: w / 2, h: h / 2, x: x / scale[0], y: y / scale[5], reach };
      });
      castGrid(camera, width / height, slabs, hits);
    }
  }
  return hits;
}

/** Tiles of the window hold the letters that may be there, so that a ray asks only a few. */
function castGrid(camera: ReturnType<typeof cameraAt>, aspect: number, slabs: Slab[], hits: number[]): void {
  const columns = Math.round(FINE * Math.min(1, aspect));
  const rows = Math.round(columns / aspect);
  const tile = 12;
  const [scaleX, , , , , scaleY] = camera.projectionMatrix.elements as unknown as number[];
  const origins = slabs.map(({ inverse }) => camera.position.clone().applyMatrix4(inverse));
  const direction = new Vector3();
  const local = new Vector3();
  for (let top = 0; top < rows; top += tile) {
    for (let left = 0; left < columns; left += tile) {
      const x = (((left + tile / 2) / columns) * 2 - 1) / (scaleX ?? 1);
      const y = (1 - ((top + tile / 2) / rows) * 2) / (scaleY ?? 1);
      const span = ((tile / columns) * 1.5) / (scaleX ?? 1);
      const near = slabs
        .map((_, i) => i)
        .filter((i) => {
          const slab = slabs[i] as Slab;
          return Math.hypot(slab.x - x, slab.y - y) < slab.reach + span;
        });
      if (!near.length) continue;
      for (let j = top; j < Math.min(rows, top + tile); j++) {
        for (let i = left; i < Math.min(columns, left + tile); i++) {
          direction.set(((i + 0.5) / columns) * 2 - 1, 1 - ((j + 0.5) / rows) * 2, 0.5).unproject(camera);
          direction.sub(camera.position).normalize();
          let best = -1;
          let distance = Number.POSITIVE_INFINITY;
          for (const id of near) {
            const { inverse, w, h } = slabs[id] as Slab;
            const origin = origins[id] as Vector3;
            local.copy(direction).transformDirection(inverse);
            const t = -origin.z / local.z;
            if (t <= 0 || t >= distance) continue;
            if (Math.abs(origin.x + local.x * t) > w || Math.abs(origin.y + local.y * t) > h) continue;
            distance = t;
            best = id;
          }
          if (best >= 0) hits[best] = (hits[best] ?? 0) + 1;
        }
      }
    }
  }
}

/** Boxes of the three that need the reader, for the light and for the bend of their neighbours. */
export const heroSheets = () => tracePaths().map((path) => ({ matrix: path.letterMatrix(0), ...HERO_SIZE }));
