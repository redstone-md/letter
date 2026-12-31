# Website of Letter

The page at https://redstone-md.github.io/letter/ (English) and https://redstone-md.github.io/letter/ru/ (Russian), built with [volt.rs](https://github.com/redstone-md/volt.rs) and exported as static files. It loads nothing from other servers, sets no cookies and counts nobody. `privacy/` holds the privacy policy; Google wants its address for the sign-in with Google.

```bash
cd site
npm ci
npm run dev           # http://localhost:3000/letter/
npm run build         # static site in out/
npm run preview       # out/ below /letter/, as GitHub Pages serves it: http://localhost:8080/letter/
```

| Check                  | What it proves                                                                                                                                                  |
| ---------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `npm run lint`         | Format and rules of Biome; `npm run format` repairs                                                                                                             |
| `npm run typecheck`    | Types, and that every English text has a Russian one                                                                                                            |
| `npm run check:export` | Every link, picture, font and anchor of `out/` answers below `/letter/`, in both languages and on the 404 page; canonical, `hreflang` and the sitemap are right |

## Where things are

| Path                                                     | Content                                                                      |
| -------------------------------------------------------- | ---------------------------------------------------------------------------- |
| `app/`                                                   | Layout, page, 404, fonts, colours and measures (`tokens.css`)                |
| `features/story/`                                        | The first screen and the scroll through the heap, without 3D code            |
| `features/scene/`                                        | The 3D, loaded after the page. `contract.ts` is all the story knows about it |
| `features/download/`                                     | The button for the visitor's system, the tickets, the steps                  |
| `features/evidence/`, `places/`, `program/`, `declared/` | One section of the page each                                                 |
| `features/shot/`                                         | Screenshots; `shots.json` lists what is cut from `docs/assets`               |
| `features/motion/`                                       | The one small motion a section plays when it comes into sight                |
| `features/i18n/`                                         | All texts: `en/*.json` and `ru/*.json`, one file for each section            |
| `features/release/release.ts`                            | The version and the addresses of the files                                   |
| `features/site/`                                         | Header, footer, links and the script that runs before the first paint        |
| `tools/scene/`                                           | What makes the paper, the heap, its light and the still pictures             |

Pictures of the program stay in `docs/assets`. `scripts/assets.mjs` cuts them into `public/shots` before every build; that folder is not in git. The fonts are subsets of those in `crates/letter-app/assets/fonts`, made by `scripts/fonts.sh`.

## Trying it as another visitor

| Address                                             | Effect                                               |
| --------------------------------------------------- | ---------------------------------------------------- |
| `?system=windows`, `mac`, `linux`, `phone`, `other` | The button of that system                            |
| `?system=mac&chip=arm`, `x86`                       | A Mac whose browser tells the chip                   |
| `?still`                                            | The page without motion                              |
| `?live`                                             | The scene also where the page would choose the still |

## Rules

- Yellow means a date that needs the reader, and nothing else.
- Texts state what `README.md` and `docs/` of the repository say. The limits of the early version stand in one place, `declared.json`.
- The page works without a script: all text, all five files and all steps.
- Three.js is imported only below `features/scene/`.
- Languages change through plain links: the `Link` of volt.rs would set a cookie.

## Publishing

[`pages.yml`](../.github/workflows/pages.yml) publishes every push to `main` that touches `site/` or `docs/assets/`. In the settings of the repository, Pages must use **GitHub Actions** as its source. Change `VERSION` in `features/release/release.ts` only after a release is published, as [Releasing](../docs/releasing.md) says: the buttons lead to its files.
