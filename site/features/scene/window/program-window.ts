import {
  Color,
  ExtrudeGeometry,
  Group,
  Mesh,
  MeshBasicMaterial,
  MeshStandardMaterial,
  PlaneGeometry,
  ShadowMaterial,
  Shape,
  ShapeGeometry,
  type Texture,
} from "three";
import { splice } from "../paper/material";
import { FLAGS, flagRow, type Screen, SHEET_LEFT, WINDOW } from "./measures";

type Box = Screen["slab"];
const HALF_ROW = 27;

/** A box of px as a shape in units, y up from the lower edge of the desktop window. */
function rounded({ left, top, right, bottom }: Box, radius: number, inset = 0): Shape {
  const x0 = left / 100 + inset;
  const x1 = right / 100 - inset;
  const y0 = (WINDOW.height - bottom) / 100 + inset;
  const y1 = (WINDOW.height - top) / 100 - inset;
  const quarter = Math.PI / 2;
  return new Shape()
    .moveTo(x0 + radius, y0)
    .lineTo(x1 - radius, y0)
    .absarc(x1 - radius, y0 + radius, radius, -quarter, 0, false)
    .lineTo(x1, y1 - radius)
    .absarc(x1 - radius, y1 - radius, radius, 0, quarter, false)
    .lineTo(x0 + radius, y1)
    .absarc(x0 + radius, y1 - radius, radius, quarter, Math.PI, false)
    .lineTo(x0, y0 + radius)
    .absarc(x0 + radius, y0 + radius, radius, Math.PI, Math.PI * 1.5, false) as Shape;
}

/** The real window of Letter as a slab. Rows wait empty until their flag has arrived. */
export class ProgramWindow extends Group {
  readonly slab = new MeshStandardMaterial({ roughness: 0.42 });
  private readonly arrived = { value: [0, 0, 0] };

  constructor(
    private readonly screen: Screen,
    picture: { value: Texture },
    frame: { value: [number, number, number, number] },
  ) {
    super();
    this.position.copy(WINDOW.origin);
    const { slab, sheet } = screen;
    const bevel = { bevelSize: 0.03, bevelThickness: 0.03, bevelSegments: 4, curveSegments: 10 };
    const body = new ExtrudeGeometry(rounded(slab, 0.17, 0.03), { depth: WINDOW.depth - 0.06, ...bevel });
    this.solid(body.translate(0, 0, -WINDOW.depth + 0.022), this.slab);
    const plate = { depth: WINDOW.sheet - 0.004, bevelEnabled: false, curveSegments: 8 };
    const edge = new MeshStandardMaterial({ color: new Color("#c4cfee"), roughness: 0.6 });
    this.solid(new ExtrudeGeometry(rounded(sheet, 0.1), plate), edge);

    const print = this.print(picture, frame);
    const face = new Mesh(new ShapeGeometry(rounded(slab, 0.2), 10), print);
    face.position.z = -0.004;
    const paper = new Mesh(new ShapeGeometry(rounded(sheet, 0.1), 8), print);
    paper.position.z = WINDOW.sheet;
    this.add(face, paper);
    this.shade(slab, 0);
    this.shade(sheet, WINDOW.sheet + 0.004);
  }

  /** How much of each row has been written, 0 to 1. */
  set rows(values: number[]) {
    this.arrived.value = values;
  }

  private solid(geometry: ExtrudeGeometry, material: MeshStandardMaterial): void {
    const mesh = new Mesh(geometry, material);
    mesh.castShadow = true;
    this.add(mesh);
  }

  /** The screenshot keeps its own colours; only the shadows of letters and ribbons fall on it. */
  private shade({ left, top, right, bottom }: Box, z: number): void {
    const plane = new PlaneGeometry((right - left) / 100, (bottom - top) / 100);
    const mesh = new Mesh(plane, new ShadowMaterial({ color: 0x0b1740, opacity: 0.3 }));
    mesh.position.set((left + right) / 200, (WINDOW.height * 2 - top - bottom) / 200, z);
    mesh.receiveShadow = true;
    this.add(mesh);
  }

  private print(picture: { value: Texture }, frame: { value: [number, number, number, number] }): MeshBasicMaterial {
    const material = new MeshBasicMaterial();
    const rows = FLAGS.map(flagRow).map((y) => `vec2(${(y - HALF_ROW).toFixed(1)}, ${(y + HALF_ROW).toFixed(1)})`);
    const { sheet, blank } = this.screen;
    const place = `vPixel = vec2(position.x * 100.0, ${WINDOW.height.toFixed(1)} - position.y * 100.0);`;
    material.onBeforeCompile = (shader) => {
      Object.assign(shader.uniforms, { screen: picture, frame, arrived: this.arrived });
      shader.vertexShader = splice(shader.vertexShader, "common", "varying vec2 vPixel;");
      shader.vertexShader = splice(shader.vertexShader, "uv_vertex", place);
      const head = /* glsl */ `
        varying vec2 vPixel;
        uniform sampler2D screen;
        uniform vec4 frame;
        uniform float arrived[3];
        vec4 at(vec2 p) { return texture2D(screen, vec2(p.x - frame.x, frame.w - p.y + frame.y) / frame.zw); }`;
      const color = /* glsl */ `
        diffuseColor = at(vPixel);
        vec2 rows[3] = vec2[3](${rows.join(", ")});
        vec3 empty = at(vec2(${blank.toFixed(1)}, vPixel.y)).rgb;
        for (int i = 0; i < 3; i++) {
          if (vPixel.y < rows[i].x || vPixel.y > rows[i].y) continue;
          if (vPixel.x < ${SHEET_LEFT.toFixed(1)} || vPixel.x > ${(sheet.right - 1.8).toFixed(1)}) continue;
          float words = clamp(arrived[i] * 2.4 - (vPixel.x - 180.0) / 620.0, 0.0, 1.0);
          diffuseColor.rgb = mix(empty, diffuseColor.rgb, vPixel.x < 176.0 ? step(0.999, arrived[i]) : words);
        }`;
      shader.fragmentShader = splice(splice(shader.fragmentShader, "common", head), "map_fragment", color);
    };
    return material;
  }
}
