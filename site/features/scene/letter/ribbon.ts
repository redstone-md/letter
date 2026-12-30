import {
  BufferAttribute,
  BufferGeometry,
  Color,
  DoubleSide,
  Mesh,
  MeshStandardMaterial,
  type Texture,
  Vector3,
} from "three";
import { splice } from "../paper/material";
import { FLAGS, SHEET_LEFT } from "../window/measures";
import type { Path } from "./path";

const STEPS = 110;
const YELLOW = "#ffc72c";

const FRAGMENT_HEAD = /* glsl */ `
varying vec2 vPixel;
varying float vAcross;
uniform sampler2D screen;
uniform vec4 frame;
uniform float landed;
uniform float glow;
uniform sampler2D grain;
`;

/** The front end shows the flag of the real screenshot; behind it there is plain paper. */
const COLOR = /* glsl */ `
  vec3 fibre = texture2D(grain, vec2(vPixel.x * 0.004, vAcross * 0.11)).rgb;
  if (vPixel.x > ${SHEET_LEFT + 7}.0 && gl_FrontFacing) {
    diffuseColor.rgb = texture2D(screen, vec2(vPixel.x - frame.x, frame.w - vPixel.y + frame.y) / frame.zw).rgb;
  }
  vec3 dye = diffuseColor.rgb;
  float onSheet = landed * smoothstep(${SHEET_LEFT - 22}.0, ${SHEET_LEFT}.0, vPixel.x);`;

/** The ribbon is a little hollow and has the fibres of paper. */
const NORMAL = /* glsl */ `
  normal = normalize(normal + vec3((fibre.rg - 0.5) * 0.12, 0.0) - vec3(dFdx(vAcross), dFdy(vAcross), 0.0) * 2.8 * vAcross);`;

/** On its row the flag has exactly the yellow of the program; in the open air it is lit paper. */
const OUTPUT = /* glsl */ `
  float sun = clamp(reflectedLight.directDiffuse.r / max(dye.r, 0.01), 0.0, 1.0);
  float turn = 0.5 + 0.5 * dot(normal, normalize(vec3(-0.35, 0.8, 0.5)));
  vec3 lit = dye * (0.5 + 0.34 * turn + 0.74 * sun) * (0.82 + glow * 0.5) * (0.97 + 0.06 * fibre.b);
  outgoingLight = mix(lit, dye, onSheet);`;

/** What the ribbons share with the window and the theme. */
export interface RibbonLook {
  screen: { value: Texture };
  /** Left and top edge, width and height of the picture on the window, in px. */
  frame: { value: [number, number, number, number] };
  grain: { value: Texture };
  glow: { value: number };
}

/** A yellow strip on the way of its letter. Its front end is the flag, cut from the real screenshot. */
export class Ribbon extends Mesh<BufferGeometry, MeshStandardMaterial> {
  private readonly landed = { value: 0 };
  private readonly place = new BufferAttribute(new Float32Array((STEPS + 1) * 2 * 3), 3);
  private readonly pixel = new BufferAttribute(new Float32Array((STEPS + 1) * 2 * 2), 2);
  private readonly side = new Vector3();

  constructor(
    private readonly path: Path,
    look: RibbonLook,
  ) {
    super(
      new BufferGeometry(),
      new MeshStandardMaterial({ color: new Color(YELLOW), roughness: 0.6, side: DoubleSide }),
    );
    const index: number[] = [];
    for (let a = 0; a < STEPS * 2; a += 2) index.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
    const across = Float32Array.from({ length: (STEPS + 1) * 2 }, (_, i) => (i % 2 ? -1 : 1));
    this.geometry.setIndex(index);
    this.geometry.setAttribute("position", this.place);
    this.geometry.setAttribute("pixel", this.pixel);
    this.geometry.setAttribute("across", new BufferAttribute(across, 1));
    this.castShadow = this.receiveShadow = true;
    this.frustumCulled = false;
    this.material.onBeforeCompile = (shader) => {
      Object.assign(shader.uniforms, look, { landed: this.landed });
      const head = "attribute vec2 pixel;\nattribute float across;\nvarying vec2 vPixel;\nvarying float vAcross;";
      const body = "vPixel = pixel;\nvAcross = across;";
      shader.vertexShader = splice(splice(shader.vertexShader, "common", head), "uv_vertex", body);
      let source = splice(shader.fragmentShader, "common", FRAGMENT_HEAD);
      source = splice(source, "map_fragment", COLOR);
      source = splice(source, "normal_fragment_maps", NORMAL);
      shader.fragmentShader = splice(source, "opaque_fragment", OUTPUT, "before");
    };
  }

  update(progress: number, sway: number): void {
    const { path, side } = this;
    const flag = FLAGS[path.index];
    const head = path.head(progress);
    const tail = path.tail(progress);
    const landed = path.docked(progress);
    const half = (flag.bottom - flag.top) / 200;
    for (let i = 0; i <= STEPS; i++) {
      const t = i / STEPS;
      const swing = Math.sin(Math.min(1, t * 1.3) * Math.PI) * sway * (1 - landed);
      for (let edge = 0; edge < 2; edge++) {
        // The flag ends on a slant, so its lower edge is shorter.
        const s = tail + (head - (edge ? path.flagSlant : 0) - tail) * t;
        const { at, along, normal } = path.frame(s);
        side.crossVectors(normal, along).multiplyScalar(edge ? -half : half);
        at.add(side).addScaledVector(normal, swing);
        this.place.setXYZ(i * 2 + edge, at.x, at.y, at.z);
        this.pixel.setXY(i * 2 + edge, flag.rightTop - (head - s) * 100, edge ? flag.bottom : flag.top);
      }
    }
    this.landed.value = landed;
    this.place.needsUpdate = this.pixel.needsUpdate = true;
    this.geometry.computeVertexNormals();
  }
}
