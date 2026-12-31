# Tools of the scene

They make the files in `public/scene/`. The site itself needs none of them: the results are committed.

```sh
cd site/tools/scene
npm install
pip install pillow numpy fonttools
npm run print    # paper, heroes, grain and the window of the program
npm run heap     # the fall and the pull of the letters: heap.bin
npm run light    # path traced light: light.webp, floor.webp (needs cc)
npm run stills   # the still pictures (needs Playwright with Chromium)
```

If Playwright is installed elsewhere, name its folder: `PLAYWRIGHT=/path/to/node_modules/ npm run stills`.

## What to run after a change

| Changed                                                                                                                       | Run                       |
| ----------------------------------------------------------------------------------------------------------------------------- | ------------------------- |
| Texts or looks of the paper (`print.py`)                                                                                      | `print`, `stills`         |
| The window of the program (`source/screen-<language>[-dark].webp`, 2424 x 1656 px)                                            | `print`, `stills`         |
| The heap, its shape or the way of the three letters (`heap/`, `features/scene/heap/hill.ts`, `features/scene/letter/path.ts`) | `heap`, `light`, `stills` |
| Camera, colours, materials (`features/scene/`)                                                                                | `stills`                  |

`stills.mjs` and the style sheet of the story share the size of the first picture in units of the stage.
`features/story/story.module.css` names them, so the live stage takes the place of the picture without a jump.

## Folders

- `heap/`: physics, the choice of letters that hide no name or quote, the bend of every sheet
- `light/`: the path tracer in C and the code that feeds it
- `studio/`: opens the real stage in a browser and takes pictures of it
