import { type Matrix4, Vector3 } from "three";
import { hill } from "@/features/scene/heap/hill";
import { BEND_CELL } from "@/features/scene/heap/kinds";
import { mix } from "@/features/scene/letter/timeline";
import { Chance, type Letter, matrixOf, sizeOf } from "./letters";
import { heroSheets } from "./view";

const { w: COLUMNS, h: ROWS, most: MOST } = BEND_CELL;
/** Two papers never come nearer than this. */
const CLEAR = 0.032;
const ROUNDS = 60;
/** How strongly the free parts of a letter hang down. */
const WEIGHT = 0.016;

/** What lies next to a point of a letter, along its normal: another letter, or something stiff. */
interface Neighbour {
  distance: number;
  sheet?: Sheet;
  /** Place on the neighbour, in steps of its grid, and how its bend moves the hit along the ray. */
  column: number;
  row: number;
  slant: number;
}

interface Sheet {
  matrix: Matrix4;
  inverse: Matrix4;
  w: number;
  h: number;
  middle: Vector3;
  reach: number;
  heights: Float32Array;
  wish: Float32Array;
  above: (Neighbour | undefined)[];
  below: (Neighbour | undefined)[];
  /** 1 when the front looks up. */
  up: number;
  folded: boolean;
}

export interface Drape {
  heights: Float32Array;
  flap: number;
}

/** Bends every letter in its own way and lets it hang over what lies below, so that no two share a place. */
export function drape(letters: Letter[]): Drape[] {
  const chance = new Chance(7);
  const sheets = letters.map(({ rest, kind }) => makeSheet(matrixOf(rest), sizeOf(kind), sizeOf(kind).sheet));
  const heroes = heroSheets().map(({ matrix, w, h }) => makeSheet(matrix, { w, h }, false));
  for (const sheet of sheets) {
    wishFor(sheet, chance);
    const near = [...sheets, ...heroes].filter(
      (other) => other !== sheet && other.middle.distanceTo(sheet.middle) < other.reach + sheet.reach,
    );
    each((column, row, i) => {
      const from = pointAt(sheet, column, row);
      sheet.above[i] = nearest(from, axis(sheet, 1), near, heroes);
      sheet.below[i] = nearest(from, axis(sheet, -1), near, heroes);
    });
  }
  for (let round = 0; round < ROUNDS; round++) for (const sheet of sheets) relax(sheet);
  return sheets.map((sheet) => ({ heights: sheet.heights, flap: openFlap(sheet, chance) }));
}

function makeSheet(matrix: Matrix4, { w, h }: { w: number; h: number }, folded: boolean): Sheet {
  const points = COLUMNS * ROWS;
  return {
    matrix,
    inverse: matrix.clone().invert(),
    w,
    h,
    middle: new Vector3().setFromMatrixPosition(matrix),
    reach: Math.hypot(w, h) / 2,
    heights: new Float32Array(points),
    wish: new Float32Array(points),
    above: [],
    below: [],
    up: matrix.elements[9] ?? 0,
    folded,
  };
}

function each(visit: (column: number, row: number, i: number) => void): void {
  for (let row = 0; row < ROWS; row++)
    for (let column = 0; column < COLUMNS; column++) visit(column, row, row * COLUMNS + column);
}

const pointAt = ({ w, h, matrix }: Sheet, column: number, row: number) =>
  new Vector3((column / (COLUMNS - 1) - 0.5) * w, (row / (ROWS - 1) - 0.5) * h, 0).applyMatrix4(matrix);

const axis = ({ matrix }: Sheet, sign: number) => new Vector3(0, 0, sign).transformDirection(matrix);

/** The shape the paper would take alone: a bend, a twist, one curled corner, and two folds in a written sheet. */
function wishFor(sheet: Sheet, chance: Chance): void {
  const bend = chance.gauss() * 0.045;
  const twist = chance.gauss() * 0.03;
  const corner = chance.next() < 0.45 ? chance.between(0.05, 0.16) * Math.sign(sheet.up || 1) : 0;
  const [sideX, sideY] = [chance.next() < 0.5 ? -1 : 1, chance.next() < 0.5 ? -1 : 1];
  const fold = sheet.folded ? chance.between(0.03, 0.08) : 0;
  each((column, row, i) => {
    const u = column / (COLUMNS - 1);
    const a = u * 2 - 1;
    const b = (row / (ROWS - 1)) * 2 - 1;
    const curl = Math.max(0, (a * sideX + b * sideY) * 0.62 - 0.35) ** 2 * 1.26;
    const ridge = 1 - Math.abs(((u * 3) % 2) - 1) * 2;
    sheet.wish[i] = bend * (a * a - 0.4) + twist * a * b + corner * curl + fold * ridge;
  });
}

function nearest(from: Vector3, direction: Vector3, near: Sheet[], stiff: Sheet[]): Neighbour | undefined {
  let best: Neighbour | undefined;
  const origin = new Vector3();
  const along = new Vector3();
  for (const sheet of near) {
    origin.copy(from).applyMatrix4(sheet.inverse);
    along.copy(direction).transformDirection(sheet.inverse);
    if (Math.abs(along.z) < 0.25) continue;
    const distance = -origin.z / along.z;
    if (distance < 0 || distance > 1.5 || (best && distance > best.distance)) continue;
    const u = (origin.x + along.x * distance) / sheet.w + 0.5;
    const v = (origin.y + along.y * distance) / sheet.h + 0.5;
    if (Math.min(u, v) < -0.03 || Math.max(u, v) > 1.03) continue;
    const place = { column: u * (COLUMNS - 1), row: v * (ROWS - 1), slant: 1 / along.z };
    best = stiff.includes(sheet) ? { distance: distance - 0.09, ...place } : { distance, sheet, ...place };
  }
  // The ground is a neighbour too.
  const depth = from.y - (hill(from.x, from.z) - 0.05);
  if (direction.y < -0.3 && depth / -direction.y < (best?.distance ?? 1.5)) {
    best = { distance: Math.max(0, depth / -direction.y), column: 0, row: 0, slant: 0 };
  }
  return best;
}

function heightAt({ heights }: Sheet, column: number, row: number): number {
  const c = Math.min(COLUMNS - 1.001, Math.max(0, column));
  const r = Math.min(ROWS - 1.001, Math.max(0, row));
  const i = Math.floor(r) * COLUMNS + Math.floor(c);
  const at = (step: number) => heights[i + step] ?? 0;
  return mix(mix(at(0), at(1), c % 1), mix(at(COLUMNS), at(COLUMNS + 1), c % 1), r % 1);
}

const room = (neighbour: Neighbour | undefined) =>
  neighbour
    ? neighbour.distance +
      (neighbour.sheet ? heightAt(neighbour.sheet, neighbour.column, neighbour.row) * neighbour.slant : 0)
    : MOST;

function relax(sheet: Sheet): void {
  const { heights, wish } = sheet;
  const off = (column: number, row: number) => {
    const c = Math.min(COLUMNS - 1, Math.max(0, column));
    const r = Math.min(ROWS - 1, Math.max(0, row));
    return (heights[r * COLUMNS + c] ?? 0) - (wish[r * COLUMNS + c] ?? 0);
  };
  each((column, row, i) => {
    const around = off(column - 1, row) + off(column + 1, row) + off(column, row - 1) + off(column, row + 1);
    const wanted = (wish[i] ?? 0) + (around / 4) * 0.93 - WEIGHT * sheet.up;
    const high = Math.min(MOST, room(sheet.above[i]) - CLEAR);
    const low = -Math.min(MOST, room(sheet.below[i]) - CLEAR);
    const height = low > high ? (low + high) / 2 : Math.min(high, Math.max(low, wanted));
    heights[i] = Math.min(MOST, Math.max(-MOST, height));
  });
}

/** Some flaps stand open, as far as there is room behind them. */
function openFlap(sheet: Sheet, chance: Chance): number {
  const wanted = chance.next() < 0.4 ? chance.between(0.25, 0.75) : 0.03;
  let least = wanted;
  each((column, row, i) => {
    const hinge = 1 - row / (ROWS - 1);
    const depth = 0.6 * (1 - Math.abs((column / (COLUMNS - 1)) * 2 - 1));
    if (hinge < 0.2 || hinge > depth + 0.15) return;
    const space = room(sheet.below[i]) + (sheet.heights[i] ?? 0) - CLEAR;
    least = Math.min(least, Math.max(0, space) / (1.2 * hinge * hinge));
  });
  return least;
}
