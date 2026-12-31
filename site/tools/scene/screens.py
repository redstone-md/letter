"""The real window of Letter for the slab: whole for the desktop, and its rows with the end of the day line for a phone."""
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
OUT = HERE.parent.parent / "public" / "scene"
# source/ holds the window at 1010 x 690 px, taken at this scale. The boxes below are in px of the window and
# must be those of SCREENS.phone in features/scene/window/measures.ts.
SCALE = 2.4
SLAB = (44, 89, 356, 582)
SHEET = (56, 101, 344, 478)
DAY_LINE = (700, 562, 980, 650)
DAY_LINE_TOP = 488
PLAIN_COLUMN = 1006


def cut(img, box):
    return img.crop([round(v * SCALE) for v in box])


def phone(window):
    left, top, right, bottom = SLAB
    out = Image.new("RGB", (round((right - left) * SCALE), round((bottom - top) * SCALE)))
    # The dark ground gets darker downwards; it reaches the shade of the day line where that begins.
    stretch = DAY_LINE[1] / DAY_LINE_TOP
    column = cut(window, (PLAIN_COLUMN, 0, PLAIN_COLUMN + 1, window.height / SCALE)).resize((1, window.height))
    for y in range(out.height):
        source = min(window.height - 1, round((y + top * SCALE) * stretch))
        out.paste(column.getpixel((0, source)), (0, y, out.width, y + 1))

    def put(box, x, y):
        out.paste(cut(window, box), (round((x - left) * SCALE), round((y - top) * SCALE)))

    put(SHEET, SHEET[0], SHEET[1])
    put(DAY_LINE, (left + right - DAY_LINE[2] + DAY_LINE[0]) / 2, DAY_LINE_TOP)
    return out


for language in ("en", "ru"):
    for look in ("", "-dark"):
        window = Image.open(HERE / "source" / f"screen-{language}{look}.webp").convert("RGB")
        window.resize((1920, round(1920 * 690 / 1010)), Image.Resampling.LANCZOS).save(
            OUT / f"screen-{language}{look}.webp", quality=84, method=6)
        phone(window).save(OUT / f"screen-{language}{look}-small.webp", quality=84, method=6)
