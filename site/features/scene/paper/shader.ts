import { BEND_CELL, LIGHT_CELL } from "../heap/kinds";

const float = (value: number) => value.toFixed(4);

/**
 * The bend of every letter of the heap stands in a small picture, computed so that no two letters share a place
 * (tools/scene/heap/drape.ts). `drape` returns the height, and in y and z how fast it grows along the paper.
 */
const DRAPE = /* glsl */ `
attribute vec4 paper; // cell of the front, how far the flap stands open, number of the letter, share of stored light
attribute float hinge;
uniform sampler2D bend;
uniform vec2 bendSize;
uniform vec2 size;
vec3 drape(vec2 place) {
  const vec2 cell = vec2(${float(BEND_CELL.w)}, ${float(BEND_CELL.h)});
  vec2 corner = vec2(mod(paper.z, ${float(BEND_CELL.columns)}), floor(paper.z / ${float(BEND_CELL.columns)})) * cell + 0.5;
  vec2 last = cell - 1.0;
  vec2 at = clamp(place / size + 0.5, 0.0, 1.0) * last;
  #define HEIGHT(p) ((texture2D(bend, (corner + clamp(p, vec2(0.0), last)) / bendSize).r * 255.0 - 128.0) * ${float(BEND_CELL.most / 127)})
  vec2 unit = size / last;
  float height = HEIGHT(at);
  vec2 slope = vec2(
    HEIGHT(at + vec2(0.7, 0.0)) - HEIGHT(at - vec2(0.7, 0.0)),
    HEIGHT(at + vec2(0.0, 0.7)) - HEIGHT(at - vec2(0.0, 0.7))) / (1.4 * unit);
  float open = paper.y * 1.2;
  height -= open * hinge * hinge;
  slope.y += open * 2.0 * hinge / size.y;
  return vec3(height, slope);
}
`;

export const HEAP_VERTEX = {
  head: DRAPE,
  normal: /* glsl */ `
    vec3 bent = drape(position.xy);
    objectNormal = normalize(vec3(objectNormal.xy - objectNormal.z * bent.yz, objectNormal.z));`,
  place: /* glsl */ `transformed.z += drape(position.xy).x;`,
};

const VARYINGS = /* glsl */ `
varying vec2 vPrint;
varying vec2 vGrain;
varying vec3 vWorldNormal;
#ifdef HEAP
varying vec2 vLight;
varying float vStored;
#endif
`;

export const PAPER_VERTEX = {
  head: /* glsl */ `
${VARYINGS}
#ifdef HEAP
attribute float side;
uniform vec2 lightSize;
uniform float back;
#endif
`,
  /** After the normal is known. */
  body: /* glsl */ `
vGrain = position.xy * 0.62;
#ifdef HEAP
  float print = mix(paper.x, back, side);
  vPrint = (vec2(mod(print, 4.0), floor(print / 4.0)) + clamp(uv, 0.004, 0.996)) / 4.0;
  const vec2 lightCell = vec2(${float(LIGHT_CELL.w)}, ${float(LIGHT_CELL.h)});
  float slot = paper.z * 2.0 + side;
  vec2 lightCorner = vec2(mod(slot, ${float(LIGHT_CELL.columns)}), floor(slot / ${float(LIGHT_CELL.columns)})) * lightCell;
  vLight = (lightCorner + 0.5 + clamp(position.xy / size + 0.5, 0.0, 1.0) * (lightCell - 1.0)) / lightSize;
  vStored = paper.w;
  vGrain += vec2(paper.z * 0.37, paper.z * 0.71);
  vWorldNormal = mat3(modelMatrix) * mat3(instanceMatrix) * objectNormal;
#else
  vPrint = uv;
  vWorldNormal = mat3(modelMatrix) * objectNormal;
#endif
`,
};

export const PAPER_FRAGMENT = {
  head: /* glsl */ `
${VARYINGS}
uniform sampler2D printed;
uniform sampler2D grain;
uniform vec3 ambient;
uniform vec3 open;
#ifdef HEAP
uniform sampler2D stored;
#endif
`,
  color: /* glsl */ `
    vec3 fibre = texture2D(grain, vGrain).rgb;
    diffuseColor.rgb *= texture2D(printed, vPrint).rgb * (0.965 + 0.07 * fibre.b);`,
  normal: /* glsl */ `
    normal = normalize(normal + vec3((fibre.rg - 0.5) * 0.16, 0.0));`,
  /** What reaches a letter in the open air; the heap has this traced and stored instead. */
  light: /* glsl */ `
    vec3 facing = normalize(vWorldNormal) * (gl_FrontFacing ? 1.0 : -1.0);
    float sky = 0.74 + 0.22 * facing.y + 0.16 * facing.z - 0.16 * facing.x;
    #ifdef HEAP
      float traced = texture2D(stored, vLight).r;
      sky = mix(sky, max(traced * traced * 1.6, 0.09), vStored);
    #endif
    irradiance += mix(open, ambient, smoothstep(0.25, 0.95, sky)) * sky * PI;`,
  /** Bright paper keeps its fibres: the last quarter of the light is bent, not cut. */
  output: /* glsl */ `
    vec3 over = max(outgoingLight - 0.72, 0.0);
    outgoingLight = min(outgoingLight, 0.72) + 0.25 * (1.0 - exp(-over / 0.25));`,
};
