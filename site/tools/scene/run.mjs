// Bundles one tool written in TypeScript and runs it: node run.mjs heap/index.ts
import { rm } from "node:fs/promises";
import { build } from "esbuild";

const outfile = new URL(".tool.mjs", import.meta.url);
await build({
  entryPoints: [process.argv[2]],
  outfile: outfile.pathname,
  bundle: true,
  platform: "node",
  format: "esm",
  packages: "external",
  alias: { "@": new URL("../..", import.meta.url).pathname.replace(/\/$/, "") },
  logLevel: "error",
});
try {
  await import(outfile.href);
} finally {
  await rm(outfile);
}
