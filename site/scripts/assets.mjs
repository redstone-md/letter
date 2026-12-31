// Cuts the pictures of the page out of docs/assets into public/, which is not in git.
// What to cut stands in features/shot/shots.json: a crop is [left, top, width, height] in the source.
import { mkdir, readFile, writeFile } from "node:fs/promises";
import sharp from "sharp";

const site = new URL("../", import.meta.url);
const source = new URL("../docs/assets/", site);
const target = new URL("public/shots/", site);

async function cut(name, { source: from, crop, widths }, look) {
  const input = sharp(await readFile(new URL(`${from}-${look}.webp`, source)));
  const { width, height } = await input.metadata();
  const [left, top, w, h] = crop ?? [0, 0, width, height];
  for (const size of widths) {
    await input
      .clone()
      .extract({ left, top, width: w, height: h })
      .resize({ width: size, withoutEnlargement: true })
      .webp({ quality: 82, effort: 5 })
      .toFile(new URL(`${name}-${look}-${size}.webp`, target).pathname);
  }
  return [w, h];
}

const shots = JSON.parse(await readFile(new URL("features/shot/shots.json", site), "utf8"));
const looks = ["light-en", "light-ru", "dark-en", "dark-ru"];
const sizes = {};

await mkdir(target, { recursive: true });
// Some messengers show no preview that weighs more than a few hundred kilobytes.
await sharp(new URL("social.png", source).pathname)
  .jpeg({ quality: 86, mozjpeg: true })
  .toFile(new URL("public/social.jpg", site).pathname);
for (const [name, shot] of Object.entries(shots)) {
  [sizes[name]] = await Promise.all(looks.map((look) => cut(name, shot, look)));
}
await writeFile(new URL("features/shot/sizes.json", site), `${JSON.stringify(sizes, null, 2)}\n`);
console.log(`cut ${Object.keys(shots).length} pictures in ${looks.length} looks`);
