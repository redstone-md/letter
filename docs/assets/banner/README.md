# Banner

A real 3D scene, path traced with Blender Cycles on the processor.

    ./build.sh          # stills and films, dark and light, en and ru, and social.png
    ./build.sh --heap   # lets the letters fall anew (rigid bodies) before that

A full build takes one to two hours on four cores. Finished renders stay in `build/`; delete that folder after a change.

| File | Content |
|---|---|
| `scene.py` | studio, words, light, camera, the renderer |
| `layout.py`, `kit.py` | shared measures; materials, cut card, lamps |
| `program.py` | the window, its flags, the ribbons, the three opened letters |
| `letters.py`, `paper.py` | the letters of the heap and what is printed on them |
| `heap.py`, `heap.json` | the fall of the letters and where they came to rest |
| `calm.py` | takes focus and contrast from the lowest part of the picture |
| `motion.py` | the animated WebP: the ribbons grow once and stay |
| `screen-*.webp` | real screenshots of `letter --demo`, lossless, 1010 x 690 at scale 2.4 |
| `fonts.py` | where the fonts of the program lie |
| `social/` | the logo as a stamp: `social.png`, the preview of a link, set by hand under Settings, General, Social preview |

The screenshots use list density "Comfortable". After a new one, check `FLAGS` in `program.py`: it holds the places of the yellow flags.
All names and addresses are the invented ones of the demo. The font is Onest from `crates/letter-app/assets/fonts`.
