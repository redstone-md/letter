import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { build } from "esbuild";

const site = new URL("../../../", import.meta.url);
const PAGE = `<!doctype html><style>html,body{margin:0;overflow:hidden}canvas{display:block;width:100vw;height:100vh}</style>
<canvas></canvas><script type="module" src="/studio.js"></script>`;
const GPU = ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"];

/** Playwright is not a dependency of the site: it is taken from where the machine has it. */
const { chromium } = createRequire(process.env.PLAYWRIGHT ?? import.meta.url)("playwright");

/** Opens the stage in a browser without a page around it. */
export class Studio {
  static async open() {
    const bundle = await build({
      entryPoints: [new URL("studio.ts", import.meta.url).pathname],
      bundle: true,
      write: false,
      format: "esm",
      target: "es2022",
      alias: { "@": site.pathname.replace(/\/$/, "") },
    });
    const files = { "/": ["text/html", PAGE], "/studio.js": ["text/javascript", bundle.outputFiles[0].text] };
    const server = createServer(async (request, response) => {
      const { pathname } = new URL(request.url, "http://studio");
      const [type, body] = files[pathname] ?? ["application/octet-stream", await readPublic(pathname)];
      response.writeHead(body ? 200 : 404, { "content-type": type }).end(body);
    });
    await new Promise((done) => server.listen(0, done));
    return new Studio(server, await chromium.launch({ args: GPU }));
  }

  constructor(server, browser) {
    this.server = server;
    this.browser = browser;
    this.origin = `http://localhost:${server.address().port}`;
  }

  /** A set for one language, light and size; every take is a picture with a transparent ground. */
  async set({ width, height, sharp = 1, locale, theme, small }) {
    const page = await this.browser.newPage({ viewport: { width, height }, deviceScaleFactor: sharp });
    page.setDefaultTimeout(180_000);
    page.on("console", (message) => console.log(message.type(), message.text().slice(0, 1200)));
    page.on("pageerror", (error) => console.log("error", error.message));
    await page.goto(`${this.origin}/?locale=${locale}&theme=${theme}${small ? "&small" : ""}`);
    await page.waitForFunction(() => "take" in window);
    return {
      take: async (moment) => {
        const cost = await page.evaluate((m) => window.take(m), moment);
        return { cost, image: await page.screenshot({ omitBackground: true }) };
      },
      close: () => page.close(),
    };
  }

  async close() {
    await this.browser.close();
    this.server.close();
  }
}

async function readPublic(pathname) {
  try {
    return await readFile(new URL(`public${pathname.replace(/^\/letter/, "")}`, site));
  } catch {
    return undefined;
  }
}
