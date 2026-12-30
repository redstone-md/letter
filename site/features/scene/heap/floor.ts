import { type Color, Mesh, PlaneGeometry, ShaderMaterial, type Texture } from "three";
import { FLOOR, hill } from "./hill";

const VERTEX = /* glsl */ `
varying vec2 vPlace;
void main() {
  vPlace = uv;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}`;

const FRAGMENT = /* glsl */ `
uniform sampler2D stored;
uniform vec3 shade;
varying vec2 vPlace;
void main() {
  float light = texture2D(stored, vec2(vPlace.x, 1.0 - vPlace.y)).r;
  vec2 rim = smoothstep(vec2(0.0), vec2(0.12, 0.2), vPlace) * smoothstep(vec2(0.0), vec2(0.12, 0.02), 1.0 - vPlace);
  float dark = clamp(1.0 - light * light * 1.43, 0.0, 1.0);
  gl_FragColor = vec4(shade, dark * 0.9 * rim.x * rim.y);
  #include <colorspace_fragment>
}`;

/** The page itself goes on below the heap: only the shade of the letters is drawn. */
export class Floor extends Mesh<PlaneGeometry, ShaderMaterial> {
  constructor(stored: Texture, shade: { value: Color }) {
    const ground = new PlaneGeometry(FLOOR.w, FLOOR.d, 64, 40)
      .rotateX(-Math.PI / 2)
      .translate(FLOOR.x + FLOOR.w / 2, 0, FLOOR.z + FLOOR.d / 2);
    const place = ground.getAttribute("position");
    for (let i = 0; i < place.count; i++) {
      place.setY(i, Math.max(0, hill(place.getX(i), place.getZ(i)) - 0.06) - 0.02);
    }
    const uniforms = { stored: { value: stored }, shade };
    const look = { uniforms, vertexShader: VERTEX, fragmentShader: FRAGMENT, transparent: true, depthWrite: false };
    super(ground, new ShaderMaterial(look));
    this.renderOrder = -1;
  }
}
