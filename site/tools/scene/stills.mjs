// The still pictures of the page, from the same stage as the live one: public/scene/still-*.webp
import sharp from "sharp";
import { Studio } from "./studio/studio.mjs";

const OUT = new URL("../../public/scene/", import.meta.url).pathname;

// `field` is the part of the stage in units. The style sheet of the story lays the heap out by the same numbers.
const HEAP = {
  moment: { progress: 0, fall: 0, field: { wide: 19.2, tall: 8.2 } },
  width: 1920,
  height: 820,
  sharp: 1.15,
};
const HEAP_SMALL = {
  moment: { progress: 0, fall: 1, field: { wide: 8.4, tall: 14.6 } },
  width: 504,
  height: 876,
  sharp: 1.6,
};
const WIDE = { width: 1440, height: 900, sharp: 1.15 };
// Below the words of the caption, which stand above the picture on a phone.
const SMALL = { width: 390, height: 844, sharp: 2, below: 265 };

const PICTURES = [
  { name: "heap", themes: ["light", "dark"], wide: HEAP, small: HEAP_SMALL, quality: [82, 70] },
  {
    name: "reason",
    themes: ["light"],
    wide: { ...WIDE, moment: { progress: 0.7 } },
    small: { ...SMALL, moment: { progress: 0.7 } },
    quality: [80, 76],
  },
  {
    name: "order",
    themes: ["light"],
    wide: { ...WIDE, moment: { progress: 1 } },
    small: { ...SMALL, moment: { progress: 1 } },
    quality: [82, 80],
  },
];

const studio = await Studio.open();
for (const { name, themes, quality, ...sizes } of PICTURES) {
  for (const locale of ["en", "ru"]) {
    for (const theme of themes) {
      for (const [i, size] of ["wide", "small"].entries()) {
        const { moment, below = 0, ...view } = sizes[size];
        const set = await studio.set({ ...view, locale, theme, small: size === "small" });
        const { image } = await set.take({ fall: 1, ...moment });
        await set.close();
        const top = Math.round(below * view.sharp);
        const { width, height } = await sharp(image).metadata();
        const file = `still-${name}-${locale}${theme === "dark" ? "-dark" : ""}${size === "small" ? "-small" : ""}.webp`;
        const written = await sharp(image)
          .extract({ left: 0, top, width, height: height - top })
          .webp({ quality: quality[i], alphaQuality: 85, effort: 6 })
          .toFile(OUT + file);
        console.log(file, written.width, written.height, `${Math.round(written.size / 1024)} KB`);
      }
    }
  }
}
await studio.close();
