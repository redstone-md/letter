import {
  type BufferAttribute,
  Color,
  DataTexture,
  Group,
  InstancedBufferAttribute,
  InstancedMesh,
  LinearFilter,
  Matrix4,
  RedFormat,
  type Texture,
} from "three";
import { envelope, writtenSheet } from "../paper/letters";
import { type HeapLook, heapShadowMaterial, paperMaterial, type Room } from "../paper/material";
import { type Film, filmMatrix, type Heap, restMatrix } from "./data";
import { KINDS } from "./kinds";

/** White first; the darker papers are rare. */
const PAPERS = [
  ..."#ffffff #fcfbf7 #ffffff #f8f5ee #e6ecfb #ffffff #cbd6f3 #f9f6f0".split(" "),
  ..."#ffffff #93a8de #efe8da #eef1fa #ffffff #6d87cf #f8f4ea #ffffff".split(" "),
].map((name) => new Color(name));

/** A film that ends at rest gets the stored light at its end; one that begins there loses it. */
type Settled = "end" | "start";

/** All letters that nobody has to answer: one draw for each kind of paper, moved only while a film runs. */
export class HeapMesh extends Group {
  private readonly place: { mesh: InstancedMesh; at: number; paper: BufferAttribute }[] = [];
  private readonly pose = new Matrix4();
  private readonly shown = new Map<Film, number>();

  constructor(
    private readonly heap: Heap,
    textures: { print: Texture; grain: Texture; light: Texture },
    room: Room,
  ) {
    super();
    const bend = new DataTexture(heap.bend.data, heap.bend.width, heap.bend.height, RedFormat);
    bend.unpackAlignment = 1;
    bend.minFilter = bend.magFilter = LinearFilter;
    bend.needsUpdate = true;
    KINDS.forEach((kind, k) => {
      const members = Array.from(heap.kind.keys()).filter((id) => heap.kind[id] === k);
      const look: HeapLook = { kind, bend, stored: textures.light };
      const mesh = new InstancedMesh(
        kind.sheet ? writtenSheet(kind.w, kind.h) : envelope(kind.w, kind.h),
        paperMaterial({ printed: textures.print, grain: textures.grain, room }, look),
        members.length,
      );
      mesh.customDepthMaterial = heapShadowMaterial(look);
      const paper = new InstancedBufferAttribute(new Float32Array(members.length * 4), 4);
      members.forEach((id, at) => {
        const chance = heap.look[id] ?? 0;
        this.place[id] = { mesh, at, paper };
        paper.setXYZW(at, kind.fronts[chance % kind.fronts.length] ?? 0, heap.flap[id] ?? 0, id, 1);
        mesh.setMatrixAt(at, restMatrix(heap, id, this.pose));
        mesh.setColorAt(at, PAPERS[kind.sheet ? (chance >> 3) % 6 : chance >> 4] as Color);
      });
      mesh.geometry.setAttribute("paper", paper);
      mesh.castShadow = mesh.receiveShadow = true;
      mesh.frustumCulled = false;
      this.add(mesh);
    });
  }

  /** Puts the letters of a film to their places at `time`; tells whether anything had to move. */
  play(film: Film, time: number, settled: Settled): boolean {
    const t = Math.min(1, Math.max(0, time));
    if (this.shown.get(film) === t) return false;
    this.shown.set(film, t);
    // A letter can be in both films: the later one speaks last.
    if (settled === "end") this.shown.delete(this.heap.pull);
    const stored = settled === "end" ? Math.max(0, (t - 0.6) / 0.4) : Math.max(0.35, 1 - t * 3);
    film.slots.forEach((id, m) => {
      const { mesh, at, paper } = this.place[id] as (typeof this.place)[number];
      filmMatrix(film, m, t, this.pose);
      // Before the fall begins the sky is empty, like in the still picture.
      if (t === 0 && (this.pose.elements[13] ?? 0) > 8) this.pose.makeScale(0, 0, 0);
      mesh.setMatrixAt(at, this.pose);
      mesh.instanceMatrix.needsUpdate = true;
      paper.setW(at, stored);
      paper.needsUpdate = true;
    });
    return true;
  }
}
