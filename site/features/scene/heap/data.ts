import { type Matrix4, Quaternion, Vector3 } from "three";
import { BEND_CELL } from "./kinds";

/** Integers for one unit of length and for one unit of a quaternion. */
export const POSE_SCALE = { place: 1800, turn: 32000 };
/** The flap of an envelope stands open by a number of these. */
export const FLAP_STEP = 0.02;

/** Letters that move for a while: seven numbers for each letter and key. */
export interface Film {
  keys: number;
  slots: Uint16Array;
  poses: Int16Array;
}

export interface Heap {
  count: number;
  kind: Uint8Array;
  look: Uint8Array;
  /** How far the flap stands open. */
  flap: Float32Array;
  rest: Int16Array;
  /** Heights of the bent paper as a picture, 128 is flat. */
  bend: { data: Uint8Array<ArrayBuffer>; width: number; height: number };
  fall: Film;
  pull: Film;
}

export async function unzip(response: Response): Promise<Int16Array> {
  if (!response.ok || !response.body) throw new Error(`The heap did not arrive: ${response.status}`);
  const stream = response.body.pipeThrough(new DecompressionStream("gzip"));
  return new Int16Array(await new Response(stream).arrayBuffer());
}

/** Reads what tools/scene/heap wrote; the order of the numbers is the same in both. */
export function readHeap(ints: Int16Array): Heap {
  let at = 0;
  const next = () => ints[at++] ?? 0;
  const count = next();
  const fallKeys = next();
  const pullKeys = next();
  const kind = new Uint8Array(count);
  const look = new Uint8Array(count);
  const flap = new Float32Array(count);
  const rest = new Int16Array(count * 7);
  const { w, h, columns } = BEND_CELL;
  const width = w * columns;
  const height = h * Math.ceil(count / columns);
  const bend = new Uint8Array(width * height).fill(128);
  for (let i = 0; i < count; i++) {
    kind[i] = next();
    look[i] = next();
    flap[i] = next() * FLAP_STEP;
    for (let c = 0; c < 7; c++) rest[i * 7 + c] = next();
    const corner = Math.floor(i / columns) * h * width + (i % columns) * w;
    for (let y = 0, value = 128; y < h; y++) {
      for (let x = 0; x < w; x++) {
        value += next();
        bend[corner + y * width + x] = value;
      }
    }
  }
  const film = (keys: number, reversed: boolean): Film => {
    const moving = next();
    const slots = new Uint16Array(moving);
    const poses = new Int16Array(moving * keys * 7);
    for (let m = 0; m < moving; m++) {
      const slot = next();
      slots[m] = slot;
      const last = Array.from(rest.subarray(slot * 7, slot * 7 + 7));
      for (let k = 0; k < keys; k++) {
        const key = reversed ? keys - 1 - k : k;
        for (let c = 0; c < 7; c++) {
          last[c] = (last[c] ?? 0) + next();
          poses[(m * keys + key) * 7 + c] = last[c] ?? 0;
        }
      }
    }
    return { keys, slots, poses };
  };
  return {
    count,
    kind,
    look,
    flap,
    rest,
    bend: { data: bend, width, height },
    fall: film(fallKeys, true),
    pull: film(pullKeys, false),
  };
}

const placeA = new Vector3();
const placeB = new Vector3();
const turnA = new Quaternion();
const turnB = new Quaternion();
const full = new Vector3(1, 1, 1);

function readPose(from: Int16Array, at: number, place: Vector3, turn: Quaternion): void {
  place.fromArray(from, at).divideScalar(POSE_SCALE.place);
  turn.fromArray(from, at + 3).normalize();
}

export function restMatrix(heap: Heap, letter: number, out: Matrix4): Matrix4 {
  readPose(heap.rest, letter * 7, placeA, turnA);
  return out.compose(placeA, turnA, full);
}

/** Pose of the moving letter `m` at `t`, 0 to 1. */
export function filmMatrix(film: Film, m: number, t: number, out: Matrix4): Matrix4 {
  const at = Math.min(1, Math.max(0, t)) * (film.keys - 1);
  const key = Math.min(Math.floor(at), film.keys - 2);
  readPose(film.poses, (m * film.keys + key) * 7, placeA, turnA);
  readPose(film.poses, (m * film.keys + key + 1) * 7, placeB, turnB);
  return out.compose(placeA.lerp(placeB, at - key), turnA.slerp(turnB, at - key), full);
}
