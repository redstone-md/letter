import { LinearFilter, LinearMipmapLinearFilter, RepeatWrapping, SRGBColorSpace, Texture } from "three";
import type { Locale } from "@/features/i18n/words";
import { asset } from "@/features/site/site";
import { type Heap, readHeap, unzip } from "./heap/data";
import type { Theme } from "./theme";

export interface SceneAssets {
  heap: Heap;
  textures: Record<"print" | "heroes" | "grain" | "light" | "floor" | "screen", Texture>;
}

const file = (name: string) => asset(`scene/${name}`);

async function texture(name: string, kind: "color" | "values", flipped = false): Promise<Texture> {
  const response = await fetch(file(`${name}.webp`));
  if (!response.ok) throw new Error(`${name} did not arrive: ${response.status}`);
  const image = await createImageBitmap(await response.blob(), {
    imageOrientation: flipped ? "flipY" : "none",
    colorSpaceConversion: "none",
    premultiplyAlpha: "none",
  });
  const result = new Texture(image);
  result.flipY = false;
  result.anisotropy = 8;
  result.minFilter = LinearMipmapLinearFilter;
  if (kind === "color") result.colorSpace = SRGBColorSpace;
  result.needsUpdate = true;
  return result;
}

/** The window of the program in the look, the language and the size of the page. */
export const loadScreen = (locale: Locale, theme: Theme, small: boolean): Promise<Texture> =>
  texture(`screen-${locale}${theme === "dark" ? "-dark" : ""}${small ? "-small" : ""}`, "color", true);

/** Everything the stage needs, in the size of the device and the language of the page. */
export async function loadAssets(locale: Locale, theme: Theme, small: boolean): Promise<SceneAssets> {
  const size = small ? "-small" : "";
  const [heap, print, heroes, grain, light, floor, screen] = await Promise.all([
    fetch(file("heap.bin")).then(unzip).then(readHeap),
    texture(`paper${size}`, "color"),
    texture(`heroes${size}`, "color"),
    texture("grain", "values"),
    texture("light", "values"),
    texture("floor", "values"),
    loadScreen(locale, theme, small),
  ]);
  grain.wrapS = grain.wrapT = RepeatWrapping;
  // Cells must not run into each other, so the stored light has no smaller copies.
  light.generateMipmaps = false;
  light.minFilter = LinearFilter;
  return { heap, textures: { print, heroes, grain, light, floor, screen } };
}
