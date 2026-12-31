// Follows every link, picture, script and style of the export as GitHub Pages would serve it.
import { readFile } from "node:fs/promises";
import { parse } from "node-html-parser";
import { serve } from "./serve.mjs";

const SITE = /^url = "(.+)"$/m.exec(await readFile(new URL("../volt.toml", import.meta.url), "utf8"))[1];
const { server, origin, base } = await serve();
const problems = [];
const seen = new Map();

const expect = (truth, problem) => truth || problems.push(problem);

async function load(url) {
  if (!seen.has(url)) {
    const response = await fetch(url);
    const type = response.headers.get("content-type") ?? "";
    seen.set(url, { status: response.status, type, body: /html|css/.test(type) ? await response.text() : "" });
  }
  return seen.get(url);
}

function addresses(page) {
  const found = page.querySelectorAll("[href], [src]").flatMap((e) => [e.getAttribute("href"), e.getAttribute("src")]);
  const sets = page
    .querySelectorAll("[srcset], [imagesrcset]")
    .flatMap((e) => (e.getAttribute("srcset") ?? e.getAttribute("imagesrcset")).split(","))
    .map((candidate) => candidate.trim().split(/\s+/)[0]);
  const social = page
    .querySelectorAll('meta[property="og:image"], meta[property="og:url"], meta[name="twitter:image"]')
    .map((e) => e.getAttribute("content"));
  return [...found, ...sets, ...social].filter((address) => address && !address.startsWith("mailto:"));
}

async function follow(address, from) {
  const url = new URL(address.replace(SITE, origin), from);
  if (url.origin !== origin) return;
  const { hash } = url;
  url.hash = "";
  const { status, type, body } = await load(url.href);
  expect(status === 200, `${from}: ${address} answers ${status}`);
  if (hash) expect(parse(body).querySelector(`[id="${hash.slice(1)}"]`), `${from}: nothing has the id ${hash}`);
  if (type.includes("css")) {
    for (const [, inner] of body.matchAll(/url\(["']?(?!data:)([^"')]+)/g)) await follow(inner, url.href);
  }
}

async function checkPage(path, language) {
  const url = `${origin}${base}${path}`;
  const { status, body } = await load(url);
  const page = parse(body);
  const attribute = (selector, name) => page.querySelector(selector)?.getAttribute(name);
  expect(status === (path === "/missing/" ? 404 : 200), `${path}: status ${status}`);
  expect(attribute("html", "lang") === language, `${path}: the language is not ${language}`);
  expect(page.querySelectorAll("h1").length === 1, `${path}: not exactly one h1`);
  const outside = page.querySelectorAll("script[src], link[rel=stylesheet], link[rel=preload], img, source, iframe");
  for (const e of outside) {
    const address = e.getAttribute("src") ?? e.getAttribute("href") ?? e.getAttribute("srcset");
    expect(address?.startsWith(`${base}/`), `${path}: ${address} is not on this site`);
  }
  for (const address of addresses(page)) await follow(address, url);
  return attribute;
}

const PAGES = ["", "privacy/"];
for (const [page, language] of PAGES.flatMap((page) => ["en", "ru"].map((language) => [page, language]))) {
  const path = `/${language === "ru" ? "ru/" : ""}${page}`;
  const attribute = await checkPage(path, language);
  expect(attribute("link[rel=canonical]", "href") === `${SITE}${base}${path}`, `${path}: wrong canonical address`);
  for (const [code, target] of [
    ["en", `/${page}`],
    ["ru", `/ru/${page}`],
    ["x-default", `/${page}`],
  ]) {
    const href = attribute(`link[rel=alternate][hreflang=${code}]`, "href");
    expect(href === `${SITE}${base}${target}`, `${path}: hreflang ${code} is ${href}`);
  }
}
await checkPage("/missing/", "en");

const sitemap = await (await fetch(`${origin}${base}/sitemap.xml`)).text();
const listed = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map(([, address]) => address).sort();
const wanted = PAGES.flatMap((page) => [`${SITE}${base}/${page}`, `${SITE}${base}/ru/${page}`]).sort();
expect(listed.join() === wanted.join(), `sitemap.xml lists ${listed}`);

server.close();
if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`${seen.size} addresses answer below ${base}/`);
