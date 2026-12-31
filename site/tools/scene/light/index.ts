/** Path traces the soft light on both sides of every letter and on the ground: light.webp and floor.webp. */
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { cpus, tmpdir } from "node:os";
import { join } from "node:path";
import { gunzipSync } from "node:zlib";
import sharp from "sharp";
import { BoxGeometry, Matrix4, Vector3 } from "three";
import { readHeap, restMatrix } from "@/features/scene/heap/data";
import { FLOOR, hill } from "@/features/scene/heap/hill";
import { LIGHT_CELL, THICK } from "@/features/scene/heap/kinds";
import { heroSheets } from "../heap/view";
import { Surface } from "./surface";

const SCENE = "../../public/scene/";
const RAYS = process.env.RAYS ?? "320";
const { w: WIDE, h: HIGH, columns: COLUMNS } = LIGHT_CELL;
const CELL = WIDE * HIGH;
/** The brightest value that a texel can hold; the shader turns it back. */
const BRIGHTEST = 1.6;

const file = gunzipSync(readFileSync(`${SCENE}heap.bin`));
const heap = readHeap(new Int16Array(file.buffer, file.byteOffset, file.length / 2));
const sheets = Array.from({ length: heap.count }, (_, i) => new Surface(heap, i, restMatrix(heap, i, new Matrix4())));

function world(): number[] {
  const corners = sheets.flatMap((sheet) => sheet.triangles());
  const point = new Vector3();
  for (const { matrix, w, h } of heroSheets()) {
    const box = new BoxGeometry(w, h, THICK).toNonIndexed().getAttribute("position");
    for (let i = 0; i < box.count; i++)
      corners.push(...point.fromBufferAttribute(box, i).applyMatrix4(matrix).toArray());
  }
  const step = 0.5;
  for (let x = -30; x < 30; x += step) {
    for (let z = -20; z < 20; z += step) {
      for (const [a, b] of [
        [0, 0],
        [0, 1],
        [1, 0],
        [1, 0],
        [0, 1],
        [1, 1],
      ] as const) {
        const [px, pz] = [x + a * step, z + b * step];
        corners.push(px, hill(px, pz) - 0.05, pz);
      }
    }
  }
  return corners;
}

function places(): number[] {
  const points: number[] = [];
  for (const sheet of sheets) {
    for (const side of [1, -1] as const) {
      for (let y = 0; y < HIGH; y++) {
        for (let x = 0; x < WIDE; x++) {
          const inside = (value: number, count: number) => 0.0075 + (value / (count - 1)) * 0.985;
          const { at, normal } = sheet.lit(inside(x, WIDE), inside(y, HIGH), side);
          points.push(...at.toArray(), ...normal.toArray());
        }
      }
    }
  }
  for (let z = 0; z < FLOOR.texels; z++) {
    for (let x = 0; x < FLOOR.texels; x++) {
      const px = FLOOR.x + ((x + 0.5) / FLOOR.texels) * FLOOR.w;
      const pz = FLOOR.z + ((z + 0.5) / FLOOR.texels) * FLOOR.d;
      points.push(px, hill(px, pz), pz, 0, 1, 0);
    }
  }
  return points;
}

function trace(triangles: number[], points: number[]): Float32Array {
  const folder = mkdtempSync(join(tmpdir(), "light-"));
  const [tool, input, output] = ["trace", "in", "out"].map((name) => join(folder, name)) as [string, string, string];
  const head = new Int32Array([triangles.length / 9, points.length / 6]);
  const parts = [head, new Float32Array(triangles), new Float32Array(points)];
  writeFileSync(input, Buffer.concat(parts.map((part) => Buffer.from(part.buffer))));
  execFileSync("gcc", ["-O3", "-march=native", "-ffast-math", "light/trace.c", "-o", tool, "-lm", "-lpthread"]);
  execFileSync(tool, [input, output, RAYS, String(cpus().length)]);
  const raw = readFileSync(output);
  rmSync(folder, { recursive: true });
  return new Float32Array(raw.buffer, raw.byteOffset, raw.length / 4);
}

/** A small blur inside a cell takes away what is left of the noise. */
function calm(light: Float32Array, start: number, w: number, h: number): void {
  const from = light.slice(start, start + w * h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      let sum = 0;
      let weight = 0;
      for (let b = Math.max(0, y - 1); b <= Math.min(h - 1, y + 1); b++) {
        for (let a = Math.max(0, x - 1); a <= Math.min(w - 1, x + 1); a++) {
          const share = (a === x ? 1 : 0.6) * (b === y ? 1 : 0.6);
          sum += (from[b * w + a] ?? 0) * share;
          weight += share;
        }
      }
      light[start + y * w + x] = sum / weight;
    }
  }
}

const code = (value: number) => Math.max(0, Math.min(255, Math.round(Math.sqrt(value / BRIGHTEST) * 255)));

async function save(name: string, data: Uint8Array, width: number, height: number, quality: number): Promise<void> {
  const image = sharp(data, { raw: { width, height, channels: 1 } }).toColourspace("b-w");
  const { size } = await image.webp({ quality, effort: 6 }).toFile(`${SCENE}${name}.webp`);
  console.log(name, width, height, `${(size / 1024).toFixed(1)} KB`);
}

const light = trace(world(), places());
const sides = heap.count * 2;
for (let side = 0; side < sides; side++) calm(light, side * CELL, WIDE, HIGH);
for (let i = 0; i < 3; i++) calm(light, sides * CELL, FLOOR.texels, FLOOR.texels);

const width = COLUMNS * WIDE;
const height = Math.ceil(sides / COLUMNS) * HIGH;
const cells = new Uint8Array(width * height);
for (let side = 0; side < sides; side++) {
  const corner = Math.floor(side / COLUMNS) * HIGH * width + (side % COLUMNS) * WIDE;
  for (let i = 0; i < CELL; i++) {
    cells[corner + Math.floor(i / WIDE) * width + (i % WIDE)] = code(light[side * CELL + i] ?? 0);
  }
}
await save("light", cells, width, height, 80);
await save("floor", Uint8Array.from(light.subarray(sides * CELL), code), FLOOR.texels, FLOOR.texels, 85);
