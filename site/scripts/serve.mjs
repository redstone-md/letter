import { createReadStream } from "node:fs";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import sirv from "sirv";

const out = new URL("../out/", import.meta.url);

/** Serves the export the way GitHub Pages does: below the base path if there is one, with 404.html for everything else. */
export async function serve(port = 0) {
  const config = await readFile(new URL("../volt.toml", import.meta.url), "utf8");
  const base = /^base_path = "(.+)"$/m.exec(config)?.[1] ?? "";
  const files = sirv(out.pathname, { dev: true, etag: true });
  const missing = (response) => {
    response.writeHead(404, { "content-type": "text/html; charset=utf-8" });
    createReadStream(new URL("404.html", out)).pipe(response);
  };
  const server = createServer((request, response) => {
    if (request.url === base) return response.writeHead(301, { location: `${base}/` }).end();
    if (!request.url.startsWith(`${base}/`)) return missing(response);
    request.url = request.url.slice(base.length);
    files(request, response, () => missing(response));
  });
  await new Promise((ready) => server.listen(port, ready));
  return { server, base, origin: `http://localhost:${server.address().port}` };
}
