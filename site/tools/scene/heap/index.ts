/** The fall and the pull of the letters: public/scene/heap.bin. The light has to be made again after it. */
import { writeFileSync } from "node:fs";
import { gzipSync } from "node:zlib";
import RAPIER from "@dimforge/rapier3d-compat";
import { FLAP_STEP, POSE_SCALE } from "@/features/scene/heap/data";
import { BEND_CELL } from "@/features/scene/heap/kinds";
import { type Drape, drape } from "./drape";
import type { Letter, Pose } from "./letters";
import { Fall } from "./physics";
import { choose } from "./view";

const FILE = "../../public/scene/heap.bin";

const whole = (pose: Pose) => pose.map((v, c) => Math.round(v * (c < 3 ? POSE_SCALE.place : POSE_SCALE.turn)));

/** Writes the numbers in the order in which readHeap reads them. */
class Writer {
  private readonly ints: number[] = [];

  constructor(letters: Letter[], drapes: Drape[]) {
    const [first] = letters;
    if (!first) throw new Error("The heap is empty");
    this.ints.push(letters.length, first.fall.length, first.pull.length);
    letters.forEach(({ kind, look, rest }, i) => {
      const { heights, flap } = drapes[i] as Drape;
      this.ints.push(kind, look, Math.floor(flap / FLAP_STEP), ...whole(rest));
      let last = 128;
      for (const height of heights) {
        const value = Math.round(128 + (height / BEND_CELL.most) * 127);
        this.ints.push(value - last);
        last = value;
      }
    });
    this.film(letters, "fall", 0.05);
    this.film(letters, "pull", 0.16);
  }

  /** Keys as differences to the key before; a letter that hardly moves has none. */
  private film(letters: Letter[], name: "fall" | "pull", least: number): void {
    const far = ({ rest }: Letter, pose: Pose) => Math.hypot(pose[0] - rest[0], pose[1] - rest[1], pose[2] - rest[2]);
    const moving = letters.flatMap((letter, slot) =>
      letter[name].some((pose) => far(letter, pose) > least) ? [{ letter, slot }] : [],
    );
    this.ints.push(moving.length);
    for (const { letter, slot } of moving) {
      this.ints.push(slot);
      let last = whole(letter.rest);
      for (const pose of name === "fall" ? letter.fall.toReversed() : letter.pull) {
        let next = whole(pose);
        const same = next.slice(3).reduce((sum, v, c) => sum + v * (last[c + 3] ?? 0), 0);
        if (same < 0) next = next.map((v, c) => (c > 2 ? -v : v));
        this.ints.push(...next.map((v, c) => v - (last[c] ?? 0)));
        last = next;
      }
    }
    console.log(name, moving.length, "letters move");
  }

  pack(): Buffer {
    const wrong = this.ints.find((v) => !Number.isInteger(v) || Math.abs(v) > 32767);
    if (wrong !== undefined) throw new Error(`${wrong} does not fit into 16 bits`);
    return gzipSync(Buffer.from(new Int16Array(this.ints).buffer), { level: 9 });
  }
}

await RAPIER.init();
const all = new Fall().run();
const letters = choose(all);
const drapes = drape(letters);
const data = new Writer(letters, drapes).pack();
writeFileSync(FILE, data);
console.log(`${letters.length} of ${all.length} letters stay, ${(data.length / 1024).toFixed(1)} KB`);
