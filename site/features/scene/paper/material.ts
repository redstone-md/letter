import {
  type Color,
  MeshDepthMaterial,
  MeshStandardMaterial,
  type Texture,
  type WebGLProgramParametersWithUniforms,
} from "three";
import type { Kind } from "../heap/kinds";
import { HEAP_VERTEX, PAPER_FRAGMENT, PAPER_VERTEX } from "./shader";

/** Light that the theme changes, shared by all paper. */
export interface Room {
  ambient: { value: Color };
  open: { value: Color };
}

interface Look {
  printed: Texture;
  grain: Texture;
  room: Room;
  color?: number;
}

/** What the letters of the heap have besides: their stored bend and light. */
export interface HeapLook {
  kind: Kind;
  bend: Texture;
  stored: Texture;
}

type Shader = WebGLProgramParametersWithUniforms;

/** Puts code before or after a part of the shader of three.js, and fails when that part has gone. */
export function splice(source: string, chunk: string, code: string, where: "before" | "after" = "after"): string {
  const name = `#include <${chunk}>`;
  if (!source.includes(name)) throw new Error(`The shader has no part ${chunk}`);
  return source.replace(name, where === "after" ? `${name}\n${code}` : `${code}\n${name}`);
}

function sizeOf(texture: Texture): [number, number] {
  const { width, height } = texture.image as { width: number; height: number };
  return [width, height];
}

function bendVertex(shader: Shader, { kind, bend }: HeapLook, normals: boolean): void {
  Object.assign(shader.uniforms, {
    bend: { value: bend },
    bendSize: { value: sizeOf(bend) },
    size: { value: [kind.w, kind.h] },
  });
  let source = splice(shader.vertexShader, "common", HEAP_VERTEX.head);
  if (normals) source = splice(source, "beginnormal_vertex", HEAP_VERTEX.normal);
  shader.vertexShader = splice(source, "begin_vertex", HEAP_VERTEX.place);
}

export function paperMaterial({ printed, grain, room, color = 0xffffff }: Look, heap?: HeapLook): MeshStandardMaterial {
  const material = new MeshStandardMaterial({ color, roughness: 0.82, metalness: 0 });
  if (heap) material.defines = { ...material.defines, HEAP: "" };
  material.customProgramCacheKey = () => (heap ? "heap" : "paper");
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, { printed: { value: printed }, grain: { value: grain }, ...room });
    if (heap) {
      bendVertex(shader, heap, true);
      const lightSize = { value: sizeOf(heap.stored) };
      Object.assign(shader.uniforms, { stored: { value: heap.stored }, lightSize, back: { value: heap.kind.back } });
    }
    shader.vertexShader = splice(shader.vertexShader, "common", PAPER_VERTEX.head);
    shader.vertexShader = splice(shader.vertexShader, "defaultnormal_vertex", PAPER_VERTEX.body);
    let source = splice(shader.fragmentShader, "common", PAPER_FRAGMENT.head);
    source = splice(source, "map_fragment", PAPER_FRAGMENT.color);
    source = splice(source, "normal_fragment_maps", PAPER_FRAGMENT.normal);
    source = splice(source, "lights_fragment_begin", PAPER_FRAGMENT.light);
    shader.fragmentShader = splice(source, "opaque_fragment", PAPER_FRAGMENT.output, "before");
  };
  return material;
}

/** The shadow of a bent letter is bent too. */
export function heapShadowMaterial(heap: HeapLook): MeshDepthMaterial {
  const material = new MeshDepthMaterial();
  material.customProgramCacheKey = () => "heap-shadow";
  material.onBeforeCompile = (shader) => bendVertex(shader, heap, false);
  return material;
}
