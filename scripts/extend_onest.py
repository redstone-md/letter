#!/usr/bin/env python3
"""Adds the letters that Onest lacks to the bundled fonts.

    python3 scripts/extend_onest.py INTER.ttf ONEST-FOLDER OUTPUT-FOLDER

Onest has every letter of our languages but the Greek ones. They come from
Inter (variable, https://github.com/google/fonts/tree/main/ofl/inter), scaled
to the height of Onest's small letters. The fonts stay one family, so no system
has to find a second one. Both are under the SIL Open Font License without a
reserved name, which allows this; OFL.txt names both.

Give it the original files of Onest. Needs fonttools.
"""

import pathlib
import sys

from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

WEIGHTS = {"Regular": 400, "Medium": 500, "SemiBold": 600, "Bold": 700}
GREEK = [*range(0x384, 0x3CF)]
SIGNS = [0x2020, 0x2021, 0x2032, 0x2033]
# Signs that look like others. Hyphens that do not break are common in dates.
SAME = {0x2010: 0x2D, 0x2011: 0x2D, 0x400: 0xC8, 0x450: 0xE8}
# Bulgarian writes "her" with it: a letter, and one that bears the accent.
ACCENTED = {0x40D: (0x418, 0xC8, 0x45), 0x45D: (0x438, 0xE8, 0x65)}


def outline(font, name, change):
    glyphs = font.getGlyphSet()
    recording = DecomposingRecordingPen(glyphs)
    glyphs[name].draw(recording)
    pen = TTGlyphPen(None)
    recording.replay(TransformPen(pen, change))
    return pen.glyph()


def add(font, code, glyph, width):
    name = f"uni{code:04X}"
    if name not in font["glyf"].glyphs:
        font.setGlyphOrder(font.getGlyphOrder() + [name])
    font["glyf"][name] = glyph
    glyph.recalcBounds(font["glyf"])
    font["hmtx"][name] = (width, getattr(glyph, "xMin", 0))
    show(font, code, name)


def show(font, code, name):
    for table in font["cmap"].tables:
        if table.isUnicode():
            table.cmap[code] = name


def accented(font, letter, bearer, bare):
    """The letter with the accent of another, in the middle above it."""
    names, glyphs = font.getBestCmap(), font.getGlyphSet()
    parts = font["glyf"][names[bearer]]
    if not parts.isComposite():
        raise SystemExit(f"{names[bearer]} is no letter with a separate accent")
    accent = next(it for it in parts.components if it.glyphName != names[bare])
    shift = (font["hmtx"][names[letter]][0] - font["hmtx"][names[bearer]][0]) / 2
    pen = TTGlyphPen(None)
    for name, x, y in [(names[letter], 0, 0), (accent.glyphName, accent.x + shift, accent.y)]:
        recording = DecomposingRecordingPen(glyphs)
        glyphs[name].draw(recording)
        recording.replay(TransformPen(pen, (1, 0, 0, 1, round(x), y)))
    return pen.glyph(), font["hmtx"][names[letter]][0]


def extend(onest, inter):
    names = inter.getBestCmap()
    scale = onest["OS/2"].sxHeight / inter["OS/2"].sxHeight
    for code in GREEK + SIGNS:
        if code in names and code not in onest.getBestCmap():
            glyph = outline(inter, names[code], (scale, 0, 0, scale, 0, 0))
            add(onest, code, glyph, round(inter["hmtx"][names[code]][0] * scale))
    for code, known in SAME.items():
        show(onest, code, onest.getBestCmap()[known])
    for code, parts in ACCENTED.items():
        add(onest, code, *accented(onest, *parts))
    # Greek and Coptic, so that Windows does not look for another font.
    onest["OS/2"].ulUnicodeRange1 |= 1 << 7


def main():
    inter, source, target = map(pathlib.Path, sys.argv[1:])
    for weight, value in WEIGHTS.items():
        letters = instantiateVariableFont(TTFont(inter), {"wght": value, "opsz": 14})
        font = TTFont(source / f"Onest-{weight}.ttf")
        extend(font, letters)
        font.save(target / f"Onest-{weight}.ttf")


main()
