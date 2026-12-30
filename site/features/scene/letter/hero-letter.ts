import { BoxGeometry, Group, Mesh, type MeshStandardMaterial, type Texture } from "three";
import { paperMaterial, type Room } from "../paper/material";
import { type Point, SheetBuilder } from "../paper/sheet";
import { HERO_SIZE, type Path } from "./path";

const { w, h } = HERO_SIZE;
const COLUMNS = 18;
const BLANK = [0.5, 0.5] as const;

/** The front bulges over what is in it, most in the middle and near the opening. */
function front(u: number, v: number): [number, number, number] {
  const across = 1 - (u * 2 - 1) ** 2;
  const body = (1 - (v * 2 - 1) ** 4) * (1 - (u * 2 - 1) ** 6);
  return [(u - 0.5) * w, (v - 0.5) * h, 0.012 + 0.055 * across * (0.35 + 0.65 * v) + 0.03 * body];
}

const back = (depth: number) => (u: number, v: number) =>
  [(u - 0.5) * w, (v - 0.5) * h, depth - 0.03 * (1 - (v * 2 - 1) ** 4) * (1 - (u * 2 - 1) ** 6)] as const;

/** The flap stands up behind the ribbon and leans back a little. */
const flap = (depth: number) => (u: number, v: number) => {
  const up = v * 0.62 * h * (1 - Math.abs(u * 2 - 1)) ** 0.95;
  return [(u - 0.5) * w, h / 2 + up, depth - 0.34 * up ** 1.7] as const;
};

interface Print {
  letter: Texture;
  blank: Texture;
  grain: Texture;
}

/** An opened envelope with a letter that needs the reader. */
export class HeroLetter extends Group {
  constructor(
    private readonly path: Path,
    { letter, blank, grain }: Print,
    room: Room,
  ) {
    super();
    const printed = paperMaterial({ printed: letter, grain, room });
    const inside = paperMaterial({ printed: blank, grain, room, color: 0xaebfe8 });
    const outside = paperMaterial({ printed: blank, grain, room, color: 0xfdfcf8 });
    const row = path.index;
    const blankAt = (at: Point["at"]): Point => ({ at, uv: BLANK });
    this.sheet(printed, 10, false, (u, v) => ({ at: front(u, v), uv: [u, (row + 1 - v) / 3] }));
    this.sheet(inside, 10, true, (u, v) => {
      const [x, y, z] = front(u, v);
      return blankAt([x, y, z - 0.012]);
    });
    this.sheet(inside, 10, false, (u, v) => blankAt(back(-0.004)(u, v)));
    this.sheet(outside, 10, true, (u, v) => blankAt(back(-0.02)(u, v)));
    this.sheet(inside, 6, false, (u, v) => blankAt(flap(-0.004)(u, v)));
    this.sheet(outside, 6, true, (u, v) => blankAt(flap(-0.018)(u, v)));
    for (const x of [-w / 2, w / 2]) {
      this.solid(new BoxGeometry(0.002, h, 0.034).translate(x, 0, -0.003), outside);
    }
    this.matrixAutoUpdate = false;
  }

  private sheet(material: MeshStandardMaterial, rows: number, flip: boolean, point: (u: number, v: number) => Point) {
    this.solid(new SheetBuilder().grid({ columns: COLUMNS, rows, side: 0, flip, point }).build(), material);
  }

  private solid(geometry: Mesh["geometry"], material: MeshStandardMaterial): void {
    const mesh = new Mesh(geometry, material);
    mesh.castShadow = mesh.receiveShadow = true;
    mesh.frustumCulled = false;
    this.add(mesh);
  }

  update(progress: number, sway: number): void {
    this.visible = progress < 0.965;
    this.matrix.copy(this.path.letterMatrix(progress, sway * 0.5));
    this.matrixWorldNeedsUpdate = true;
  }
}
