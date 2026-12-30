import RAPIER from "@dimforge/rapier3d-compat";
import { Quaternion, Vector3 } from "three";
import { hill } from "@/features/scene/heap/hill";
import { THICK } from "@/features/scene/heap/kinds";
import { HERO_SIZE, REST_TAB, tracePaths } from "@/features/scene/letter/path";
import { mix, PULL } from "@/features/scene/letter/timeline";
import { Chance, type Letter, type Pose, sizeOf } from "./letters";

const CARPET = 190;
const COUNT = 980;
/** Letters that fall while the visitor looks. */
const LAST = 34;
const FALL_KEYS = 42;
const PULL_KEYS = 40;
const PULL_STEPS = 10;
const UP = new Vector3(0, 0, 1);

interface Loose {
  body: RAPIER.RigidBody;
  kind: number;
  look: number;
}

/** Lets the letters fall over the hill, then pulls three out, and records both. */
export class Fall {
  private readonly world = new RAPIER.World({ x: 0, y: -9.8, z: 0 });
  private readonly chance = new Chance(4);
  private readonly paths = tracePaths();
  private readonly loose: Loose[] = [];
  private readonly heroes: RAPIER.RigidBody[];

  constructor() {
    this.world.timestep = 1 / 60;
    this.world.numSolverIterations = 10;
    this.ground();
    this.heroes = this.paths.map((_, i) => this.hero(i));
  }

  run(): Letter[] {
    this.carpet();
    for (let i = 0; i < COUNT - LAST; i++) {
      this.drop(this.somewhere(), 1.1 + this.chance.next() * 0.9 + (i / COUNT) * 1.4);
      this.step(6);
    }
    this.step(700);
    for (let i = 0; i < LAST; i++) {
      this.drop([0.6 + this.chance.gauss() * 2.6, -0.6 + this.chance.gauss() * 1.2], 10 + i * 0.2);
    }
    const fall = [this.shot()];
    while (fall.length < FALL_KEYS) {
      this.step(4);
      fall.push(this.shot());
    }
    this.step(200);
    const rest = this.shot();
    land(fall, rest);
    this.holdFarLetters(rest);
    const pull = this.pull(rest);
    return this.loose.map(({ kind, look }, i) => ({
      kind,
      look,
      rest: rest[i] as Pose,
      fall: fall.map((key) => key[i] as Pose),
      pull: pull.map((key) => key[i] as Pose),
    }));
  }

  private step(times: number): void {
    for (let i = 0; i < times; i++) this.world.step();
  }

  private shot(): Pose[] {
    return this.loose.map(({ body }) => {
      const { x, y, z } = body.translation();
      const turn = body.rotation();
      return [x, y, z, turn.x, turn.y, turn.z, turn.w];
    });
  }

  private ground(): void {
    const corners: number[] = [];
    const index: number[] = [];
    const [columns, rows] = [60, 40];
    for (let j = 0; j <= rows; j++) {
      for (let i = 0; i <= columns; i++) {
        const [x, z] = [-18 + i * 0.6, -12 + j * 0.6];
        corners.push(x, hill(x, z), z);
        if (i === columns || j === rows) continue;
        const a = j * (columns + 1) + i;
        const b = a + columns + 1;
        index.push(a, b, a + 1, a + 1, b, b + 1);
      }
    }
    const slope = RAPIER.ColliderDesc.trimesh(new Float32Array(corners), new Uint32Array(index)).setFriction(1.3);
    this.world.createCollider(slope);
    this.world.createCollider(RAPIER.ColliderDesc.cuboid(30, 1, 30).setTranslation(0, -1, 0).setFriction(1));
  }

  private hero(i: number): RAPIER.RigidBody {
    const { at, turn } = this.heroPose(i, 0);
    const kinematic = RAPIER.RigidBodyDesc.kinematicPositionBased()
      .setTranslation(...at)
      .setRotation(turn);
    const body = this.world.createRigidBody(kinematic);
    const { w, h } = HERO_SIZE;
    // The bulge of the envelope lies before its middle.
    const letter = RAPIER.ColliderDesc.cuboid(w / 2, h / 2, 0.07)
      .setTranslation(0, 0, 0.03)
      .setFriction(0.35);
    this.world.createCollider(letter, body);
    // The flag that already looks out keeps its place too.
    const flag = RAPIER.ColliderDesc.cuboid(0.2, REST_TAB / 2, 0.1).setTranslation(0, (h + REST_TAB) / 2, 0);
    this.world.createCollider(flag.setFriction(0.2), body);
    return body;
  }

  private heroPose(i: number, progress: number) {
    const place = new Vector3();
    const turn = new Quaternion();
    this.paths[i]?.letterMatrix(progress).decompose(place, turn, new Vector3());
    return { at: place.toArray(), turn };
  }

  private somewhere(): [number, number] {
    const { chance } = this;
    if (chance.next() < 0.4) return [0.4 + chance.gauss() * 3.4, 0.4 + chance.gauss() * 1.9];
    return [-11 + chance.next() * 24, -4.5 + chance.next() * 10.5];
  }

  private drop([x, z]: [number, number], height: number): void {
    const { chance } = this;
    const kind = chance.next() < 0.48 ? 0 : chance.next() < 0.5 ? 1 : chance.next() < 0.55 ? 2 : 3;
    const { w, h } = sizeOf(kind);
    // Most letters lie so that their print can be read from the front.
    const facing = new Vector3(chance.gauss() * 0.38, chance.next() < 0.66 ? 1 : -1, chance.gauss() * 0.38);
    const turn = new Quaternion()
      .setFromUnitVectors(UP, facing.normalize())
      .multiply(new Quaternion().setFromAxisAngle(UP, chance.gauss() * 0.8));
    const body = this.world.createRigidBody(
      RAPIER.RigidBodyDesc.dynamic()
        .setTranslation(x, hill(x, z) + height, z)
        .setRotation(turn)
        .setLinearDamping(0.5)
        .setAngularDamping(0.7)
        .setCcdEnabled(true),
    );
    const paper = RAPIER.ColliderDesc.cuboid(w / 2, h / 2, THICK / 2)
      .setFriction(0.42)
      .setRestitution(0);
    this.world.createCollider(paper.setDensity(1), body);
    this.loose.push({ body, kind, look: Math.floor(chance.next() * 256) });
  }

  /** The lowest layer lies flat on the hill, so that no gap ever shows the ground. */
  private carpet(): void {
    const { chance } = this;
    const feet = this.heroes.map((hero) => hero.translation());
    for (let i = 0; i < CARPET; i++) {
      const x = -11.4 + (i % 19) * 1.3 + chance.next() * 0.5;
      const z = -4.6 + Math.floor(i / 19) * 1.15 + chance.next() * 0.4;
      const e = 0.1;
      const slope = [hill(x - e, z) - hill(x + e, z), hill(x, z - e) - hill(x, z + e)] as const;
      const up = new Vector3(slope[0], 2 * e, slope[1]).normalize();
      const spin = chance.gauss() * 0.5;
      const look = Math.floor(chance.next() * 256);
      if (feet.some((foot) => Math.hypot(foot.x - x, foot.z - z) < 0.9 && hill(x, z) > foot.y - 0.5)) continue;
      const at = new Vector3(x, hill(x, z), z).addScaledVector(up, 0.03 + (i % 3) * 0.04);
      const turn = new Quaternion().setFromUnitVectors(UP, up).multiply(new Quaternion().setFromAxisAngle(UP, spin));
      const kind = i % 2;
      const { w, h } = sizeOf(kind);
      const fixed = RAPIER.RigidBodyDesc.fixed().setTranslation(at.x, at.y, at.z).setRotation(turn);
      const body = this.world.createRigidBody(fixed);
      this.world.createCollider(RAPIER.ColliderDesc.cuboid(w / 2, h / 2, THICK / 2).setFriction(0.8), body);
      this.loose.push({ body, kind, look });
    }
  }

  /** Only neighbours may move, or the whole hill creeps while the three are pulled. */
  private holdFarLetters(rest: Pose[]): void {
    const feet = this.paths.map((path) => path.frame(-HERO_SIZE.h / 2).at);
    this.loose.forEach(({ body }, i) => {
      const [x, y, z] = rest[i] as Pose;
      const place = new Vector3(x, y, z);
      body.setLinvel({ x: 0, y: 0, z: 0 }, false);
      body.setAngvel({ x: 0, y: 0, z: 0 }, false);
      if (feet.every((foot) => foot.distanceTo(place) >= 1.75)) body.setBodyType(RAPIER.RigidBodyType.Fixed, false);
    });
  }

  private pull(rest: Pose[]): Pose[][] {
    const keys = [rest];
    for (let k = 1; k < PULL_KEYS; k++) {
      for (let s = 1; s <= PULL_STEPS; s++) {
        const progress = mix(PULL.from, PULL.to + 0.02, (k - 1 + s / PULL_STEPS) / (PULL_KEYS - 1));
        this.heroes.forEach((hero, i) => {
          const { at, turn } = this.heroPose(i, progress);
          hero.setNextKinematicTranslation({ x: at[0], y: at[1], z: at[2] });
          hero.setNextKinematicRotation(turn);
        });
        this.world.step();
      }
      keys.push(this.shot());
    }
    return keys;
  }
}

/** The film of the fall ends exactly where the rest begins. */
function land(fall: Pose[][], rest: Pose[]): void {
  const ease = 14;
  for (let k = 0; k < ease; k++) {
    const share = (k + 1) / ease;
    const key = fall[fall.length - ease + k] as Pose[];
    rest.forEach((end, i) => {
      const from = key[i] as Pose;
      const same = end.slice(3).reduce((sum, value, c) => sum + value * (from[c + 3] ?? 0), 0);
      const sign = same < 0 ? -1 : 1;
      key[i] = from.map((value, c) => mix(value, (c > 2 ? sign : 1) * (end[c] ?? 0), share)) as Pose;
    });
  }
}
